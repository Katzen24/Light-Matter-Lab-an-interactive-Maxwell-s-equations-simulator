use num_complex::Complex64;
use rayon::prelude::*;

use super::media::{Media, Row};
use super::pml::Absorber;
use super::{Grid, Setup, Source};
use crate::films::Polarisation;

pub struct Solver {
    pub grid: Grid,
    pub sign: f64,
    pub step: usize,
    pub out: Vec<f64>,
    pub along_x: Vec<f64>,
    pub along_y: Vec<f64>,
    media: Media,
    columns: Absorber,
    lines: Absorber,
    memory: Vec<Memory>,
    source: Option<Source>,
}

#[derive(Clone, Default)]
struct Memory {
    out_x: Vec<f64>,
    out_y: Vec<f64>,
    edge_x: Vec<f64>,
    edge_y: Vec<f64>,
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

struct Kernel<'a> {
    scale: f64,
    nx: usize,
    pml: usize,
    columns: &'a Absorber,
}

impl Kernel<'_> {
    fn absorb(
        &self,
        memory: &mut [f64],
        target: &mut [f64],
        coefficient: &[f64],
        factors: &[(f64, f64)],
        difference: impl Fn(usize) -> f64,
    ) {
        let strip = self.pml + 1;
        let left = 1..strip;
        let right = self.nx - strip..self.nx - 1;
        for (slot, i) in memory.iter_mut().zip(left.chain(right)) {
            let (b, c) = factors[i];
            *slot = b * *slot + c * difference(i);
            target[i] += self.scale * coefficient[i] * *slot;
        }
    }

    fn absorb_line(
        &self,
        memory: &mut [f64],
        target: &mut [f64],
        coefficient: &[f64],
        factor: (f64, f64),
        scale: f64,
        difference: impl Fn(usize) -> f64,
    ) {
        for i in 1..self.nx - 1 {
            memory[i] = factor.0 * memory[i] + factor.1 * difference(i);
            target[i] += scale * coefficient[i] * memory[i];
        }
    }
}

impl Solver {
    pub fn new(setup: &Setup, polarisation: Polarisation, source: Option<Source>) -> Self {
        let grid = setup.grid;
        let cells = grid.nx * grid.ny;
        let strip = 2 * grid.pml + 2;
        let memory = (0..grid.ny)
            .map(|j| {
                let edge = !grid.periodic && (j <= grid.pml || j + grid.pml + 1 >= grid.ny);
                let line = vec![0.0; if edge { grid.nx } else { 0 }];
                Memory { out_x: vec![0.0; strip], edge_x: vec![0.0; strip], out_y: line.clone(), edge_y: line }
            })
            .collect();
        Self {
            grid,
            sign: if polarisation == Polarisation::S { 1.0 } else { -1.0 },
            step: 0,
            out: vec![0.0; cells],
            along_x: vec![0.0; cells],
            along_y: vec![0.0; cells],
            media: Media::new(&grid, setup.geometry, setup.media, polarisation),
            columns: Absorber::new(grid.nx, grid.pml, &grid),
            lines: Absorber::new(grid.ny, grid.pml, &grid),
            memory,
            source,
        }
    }

    pub fn time(&self) -> f64 {
        self.step as f64 * self.grid.dt
    }

    fn chunk(&self) -> usize {
        (self.grid.ny / (4 * rayon::current_num_threads())).max(8)
    }

    fn update_edges(&mut self) {
        let (nx, ny, dt) = (self.grid.nx, self.grid.ny, self.grid.dt);
        let scale = self.sign / self.grid.dx;
        let least = self.chunk();
        let kernel = Kernel { scale, nx, pml: self.grid.pml, columns: &self.columns };
        let (out, lines, periodic) = (&self.out, &self.lines, self.grid.periodic);
        self.along_x
            .par_chunks_mut(nx)
            .zip(self.along_y.par_chunks_mut(nx))
            .zip(self.media.along_x.par_iter_mut().zip(self.media.along_y.par_iter_mut()))
            .zip(self.memory.par_iter_mut())
            .with_min_len(least)
            .enumerate()
            .for_each(|(j, (((u, v), (media_u, media_v)), memory))| {
                media_u.respond(u, dt);
                media_v.respond(v, dt);
                let here = &out[j * nx..(j + 1) * nx];
                let gap = |i: usize| here[i + 1] - here[i];
                let cv = &media_v.coefficient[..nx];
                for i in 0..nx - 1 {
                    v[i] += scale * cv[i] * (here[i + 1] - here[i]);
                }
                kernel.absorb(&mut memory.edge_x, v, cv, &kernel.columns.half, gap);
                if j + 1 == ny && !periodic {
                    return;
                }
                let next = (j + 1) % ny;
                let above = &out[next * nx..(next + 1) * nx];
                let cu = &media_u.coefficient[..nx];
                for i in 0..nx {
                    u[i] -= scale * cu[i] * (above[i] - here[i]);
                }
                if !memory.edge_y.is_empty() {
                    kernel.absorb_line(&mut memory.edge_y, u, cu, lines.half[j], -scale, |i| above[i] - here[i]);
                }
            });
        if let Some(source) = &self.source {
            let strength = source.envelope.at(self.step as f64 * dt);
            let (time, i) = (self.step as f64 * dt, source.column);
            for j in 0..ny {
                let wave = strength * Source::wave(&source.out[j], source.omega, time);
                self.along_y[j * nx + i - 1] -= scale * self.media.along_y[j].coefficient[i - 1] * wave;
            }
        }
    }

    fn update_out(&mut self) {
        let (nx, ny, dt) = (self.grid.nx, self.grid.ny, self.grid.dt);
        let scale = self.sign / self.grid.dx;
        let least = self.chunk();
        let kernel = Kernel { scale, nx, pml: self.grid.pml, columns: &self.columns };
        let (along_x, along_y, lines, periodic) = (&self.along_x, &self.along_y, &self.lines, self.grid.periodic);
        self.out
            .par_chunks_mut(nx)
            .zip(self.media.out.par_iter_mut())
            .zip(self.memory.par_iter_mut())
            .with_min_len(least)
            .enumerate()
            .for_each(|(j, ((f, media), memory)): (usize, ((&mut [f64], &mut Row), &mut Memory))| {
                if !periodic && (j == 0 || j + 1 == ny) {
                    return;
                }
                media.respond(f, dt);
                let v = &along_y[j * nx..(j + 1) * nx];
                let u = &along_x[j * nx..(j + 1) * nx];
                let before = (j + ny - 1) % ny;
                let below = &along_x[before * nx..(before + 1) * nx];
                let c = &media.coefficient[..nx];
                for i in 1..nx - 1 {
                    f[i] += scale * c[i] * ((v[i] - v[i - 1]) - (u[i] - below[i]));
                }
                kernel.absorb(&mut memory.out_x, f, c, &kernel.columns.whole, |i| v[i] - v[i - 1]);
                if !memory.out_y.is_empty() {
                    kernel.absorb_line(&mut memory.out_y, f, c, lines.whole[j], -scale, |i| u[i] - below[i]);
                }
            });
        if let Some(source) = &self.source {
            let time = (self.step as f64 + 0.5) * dt;
            let (strength, i) = (source.envelope.at(time + source.lead), source.column);
            let rows = if periodic { 0..ny } else { 1..ny - 1 };
            for j in rows {
                let wave = strength * Source::wave(&source.across[j], source.omega, time);
                self.out[j * nx + i] -= scale * self.media.out[j].coefficient[i] * wave;
            }
        }
    }

    pub fn advance(&mut self) {
        self.update_edges();
        self.update_out();
        self.step += 1;
    }

    pub fn energy(&self) -> f64 {
        [&self.out, &self.along_x, &self.along_y].iter().map(|field| field.iter().map(|v| v * v).sum::<f64>()).sum()
    }

    pub fn settle(&mut self, run: &Run, mut watch: impl FnMut(&Solver)) -> (Phasors, Settled) {
        let mut before = self.out.clone();
        let mut settled = Settled { periods: 0, change: f64::INFINITY, converged: false };
        while settled.periods < run.most && !settled.converged {
            for _ in 0..run.period {
                self.advance();
                watch(self);
            }
            settled.periods += 1;
            if settled.periods >= run.least {
                let (difference, largest) = self
                    .out
                    .par_iter()
                    .zip(&before)
                    .map(|(now, old)| ((now - old).abs(), now.abs()))
                    .reduce(|| (0.0, 0.0), |a, b| (a.0.max(b.0), a.1.max(b.1)));
                settled.change = difference / largest.max(1e-300);
                settled.converged = settled.change < run.tolerance;
            }
            before.copy_from_slice(&self.out);
        }
        (self.phasors(run.period), settled)
    }

    fn phasors(&mut self, period: usize) -> Phasors {
        let zero = vec![Complex64::new(0.0, 0.0); self.out.len()];
        let mut result =
            Phasors { grid: self.grid, sign: self.sign, out: zero.clone(), along_x: zero.clone(), along_y: zero };
        let start = self.step;
        let turns =
            [Complex64::new(0.5, 0.0), Complex64::new(0.0, 0.5), Complex64::new(-0.5, 0.0), Complex64::new(0.0, -0.5)];
        for turn in turns {
            let add = |total: &mut Vec<Complex64>, field: &[f64]| {
                total.par_iter_mut().zip(field).for_each(|(sum, value)| *sum += turn * value);
            };
            add(&mut result.out, &self.out);
            add(&mut result.along_x, &self.along_x);
            add(&mut result.along_y, &self.along_y);
            for _ in 0..period / 4 {
                self.advance();
            }
        }
        let angle = |steps: f64| Complex64::from_polar(1.0, std::f64::consts::TAU * steps / period as f64);
        let (whole, half) = (angle(start as f64), angle(start as f64 - 0.5));
        result.out.par_iter_mut().for_each(|value| *value *= whole);
        result.along_x.par_iter_mut().for_each(|value| *value *= half);
        result.along_y.par_iter_mut().for_each(|value| *value *= half);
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
