use num_complex::Complex64;
use pulp::Arch;
use rayon::prelude::*;

use super::media::Media;
use super::tiles::{Line, Rules, Tile};
use super::{Grid, Real, Setup, Source};
use crate::films::Polarisation;

pub struct Solver<T = f32> {
    pub grid: Grid,
    pub sign: f64,
    pub step: usize,
    pub out: Vec<T>,
    pub along_x: Vec<T>,
    pub along_y: Vec<T>,
    rules: Rules<T>,
    lines: Vec<Line<T>>,
    source: Option<Source>,
    arch: Arch,
}

#[derive(Clone)]
pub struct Phasors {
    pub grid: Grid,
    pub sign: f64,
    pub out: Vec<Complex64>,
    pub along_x: Vec<Complex64>,
    pub along_y: Vec<Complex64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Run {
    pub period: usize,
    pub least: usize,
    pub most: usize,
    pub tolerance: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Settled {
    pub periods: usize,
    pub change: f64,
    pub converged: bool,
}

impl<T: Real> Solver<T> {
    pub fn new(setup: &Setup, polarisation: Polarisation, source: Option<Source>) -> Self {
        let grid = setup.grid;
        let cells = grid.nx * grid.ny;
        let sign = if polarisation == Polarisation::S { 1.0 } else { -1.0 };
        let media = Media::new(&grid, setup.geometry, setup.media, polarisation);
        let (rules, lines) = Rules::new(grid, sign, media, source.as_ref());
        Self {
            grid,
            sign,
            step: 0,
            out: vec![T::default(); cells],
            along_x: vec![T::default(); cells],
            along_y: vec![T::default(); cells],
            rules,
            lines,
            source,
            arch: Arch::new(),
        }
    }

    pub fn time(&self) -> f64 {
        self.step as f64 * self.grid.dt
    }

    pub fn advance(&mut self, steps: usize) {
        let source = self.source.as_ref();
        let moments: Vec<_> = (self.step..self.step + steps).map(|step| self.rules.moment(source, step)).collect();
        let tile = Tile::new(&mut self.out, &mut self.along_x, &mut self.along_y, &mut self.lines);
        self.rules.advance(tile, &moments, self.arch);
        self.step += steps;
    }

    pub fn listen(&mut self, column: usize, row: usize) {
        self.lines[row].probe = Some((column, Vec::new()));
    }

    pub fn heard(&mut self, row: usize) -> Vec<f64> {
        self.lines[row].probe.take().map_or_else(Vec::new, |probe| probe.1)
    }

    pub fn energy(&self) -> f64 {
        let square = |field: &Vec<T>| field.iter().map(|v| v.wide() * v.wide()).sum::<f64>();
        square(&self.out) + square(&self.along_x) + square(&self.along_y)
    }

    pub fn settle<E>(
        &mut self,
        run: &Run,
        every: usize,
        mut watch: impl FnMut(&Self, &Settled) -> Result<(), E>,
    ) -> Result<(Phasors, Settled), E> {
        let mut before = self.out.clone();
        let mut settled = Settled { periods: 0, change: f64::INFINITY, converged: false };
        while settled.periods < run.most && !settled.converged {
            let end = self.step + run.period;
            while self.step < end {
                let next = (self.step / every + 1) * every;
                self.advance(next.min(end) - self.step);
                watch(self, &settled)?;
            }
            settled.periods += 1;
            let (difference, largest) = self
                .out
                .par_iter()
                .zip(&before)
                .with_min_len(1 << 14)
                .map(|(now, old)| ((now.wide() - old.wide()).abs(), now.wide().abs()))
                .reduce(|| (0.0, 0.0), |a, b| (a.0.max(b.0), a.1.max(b.1)));
            settled.change = difference / largest.max(1e-300);
            settled.converged = settled.periods >= run.least && settled.change < run.tolerance;
            before.copy_from_slice(&self.out);
        }
        Ok((self.phasors(run.period), settled))
    }

    fn phasors(&mut self, period: usize) -> Phasors {
        let zero = vec![Complex64::new(0.0, 0.0); self.out.len()];
        let mut result =
            Phasors { grid: self.grid, sign: self.sign, out: zero.clone(), along_x: zero.clone(), along_y: zero };
        let start = self.step;
        let turns =
            [Complex64::new(0.5, 0.0), Complex64::new(0.0, 0.5), Complex64::new(-0.5, 0.0), Complex64::new(0.0, -0.5)];
        for turn in turns {
            let add = |total: &mut Vec<Complex64>, field: &[T]| {
                let pairs = total.par_iter_mut().zip(field).with_min_len(1 << 14);
                pairs.for_each(|(sum, value)| *sum += turn * value.wide());
            };
            add(&mut result.out, &self.out);
            add(&mut result.along_x, &self.along_x);
            add(&mut result.along_y, &self.along_y);
            self.advance(period / 4);
        }
        let angle = |steps: f64| Complex64::from_polar(1.0, std::f64::consts::TAU * steps / period as f64);
        let (whole, half) = (angle(start as f64), angle(start as f64 - 0.5));
        for (values, turn) in [(&mut result.out, whole), (&mut result.along_x, half), (&mut result.along_y, half)] {
            values.par_iter_mut().with_min_len(1 << 14).for_each(|value| *value *= turn);
        }
        result
    }
}

impl Phasors {
    pub fn at(&self, i: usize, j: usize) -> Complex64 {
        self.out[j * self.grid.nx + i]
    }

    pub fn power_right(&self, i: usize, rows: std::ops::Range<usize>) -> f64 {
        let nx = self.grid.nx;
        let sum: f64 = rows.map(|j| (self.out[j * nx + i].conj() * self.along_y[j * nx + i]).re).sum();
        -0.5 * self.sign * self.grid.dx * sum
    }

    pub fn power_up(&self, j: usize, columns: std::ops::Range<usize>) -> f64 {
        let nx = self.grid.nx;
        let sum: f64 = columns.map(|i| (self.out[j * nx + i].conj() * self.along_x[j * nx + i]).re).sum();
        0.5 * self.sign * self.grid.dx * sum
    }

    pub fn power_out(&self, x: (usize, usize), y: (usize, usize)) -> f64 {
        self.power_right(x.1, y.0 + 1..y.1 + 1) - self.power_right(x.0, y.0 + 1..y.1 + 1)
            + self.power_up(y.1, x.0 + 1..x.1 + 1)
            - self.power_up(y.0, x.0 + 1..x.1 + 1)
    }

    pub fn column(&self, i: usize) -> Vec<Complex64> {
        (0..self.grid.ny).map(|j| self.at(i, j)).collect()
    }
}
