use std::ops::Range;

use pulp::Arch;
use rayon::prelude::*;

use super::media::{respond, Coefficients, Media, PoleCells};
use super::pml::{Absorber, Factors};
use super::{Grid, Real, Source};

const DEPTH: usize = 20;
const TILE_BYTES: usize = 300_000;

pub struct Moment<T> {
    edge: (T, T),
    out: (T, T),
    front: usize,
}

pub struct Rules<T> {
    pub grid: Grid,
    dt: T,
    scale: T,
    out: Coefficients<T>,
    along_x: Coefficients<T>,
    along_y: Coefficients<T>,
    columns: Absorber<T>,
    lines: Absorber<T>,
    source: Option<Lamp<T>>,
}

struct Lamp<T> {
    column: usize,
    out: Vec<(T, T)>,
    across: Vec<(T, T)>,
}

pub struct Line<T> {
    out_poles: Vec<PoleCells<T>>,
    x_poles: Vec<PoleCells<T>>,
    y_poles: Vec<PoleCells<T>>,
    out_x: Vec<T>,
    out_y: Vec<T>,
    edge_x: Vec<T>,
    edge_y: Vec<T>,
    pub probe: Option<(usize, Vec<f64>)>,
}

pub struct Tile<'a, T> {
    first: usize,
    out: &'a mut [T],
    along_x: &'a mut [T],
    along_y: &'a mut [T],
    lines: &'a mut [Line<T>],
}

type Gap<'a, T> = (&'a [T], &'a [T]);

impl<'a, T> Tile<'a, T> {
    pub fn new(out: &'a mut [T], along_x: &'a mut [T], along_y: &'a mut [T], lines: &'a mut [Line<T>]) -> Self {
        Self { first: 0, out, along_x, along_y, lines }
    }

    fn split(&mut self, cuts: &[usize], nx: usize) -> Vec<Tile<'_, T>> {
        let mut parts = Vec::with_capacity(cuts.len() + 1);
        let mut rest = Tile {
            first: self.first,
            out: &mut *self.out,
            along_x: &mut *self.along_x,
            along_y: &mut *self.along_y,
            lines: &mut *self.lines,
        };
        for cut in cuts {
            let rows = cut - rest.first;
            let (out, out_rest) = rest.out.split_at_mut(rows * nx);
            let (along_x, x_rest) = rest.along_x.split_at_mut(rows * nx);
            let (along_y, y_rest) = rest.along_y.split_at_mut(rows * nx);
            let (lines, lines_rest) = rest.lines.split_at_mut(rows);
            parts.push(Tile { first: rest.first, out, along_x, along_y, lines });
            rest = Tile { first: *cut, out: out_rest, along_x: x_rest, along_y: y_rest, lines: lines_rest };
        }
        parts.push(rest);
        parts
    }
}

#[inline(always)]
fn absorb<T: Real>(memory: &mut [T], target: &mut [T], pull: &[T], factors: (&[T], &[T]), scale: T, gap: Gap<T>) {
    let count = memory.len();
    let (target, pull) = (&mut target[..count], &pull[..count]);
    let (keep, feed) = (&factors.0[..count], &factors.1[..count]);
    let (high, low) = (&gap.0[..count], &gap.1[..count]);
    for i in 0..count {
        memory[i] = (keep[i] * memory[i] + feed[i] * (high[i] - low[i])).flushed();
        target[i] += scale * pull[i] * memory[i];
    }
}

#[inline(always)]
fn absorb_line<T: Real>(memory: &mut [T], target: &mut [T], pull: &[T], factor: (T, T), scale: T, gap: Gap<T>) {
    let count = memory.len();
    let (target, pull) = (&mut target[..count], &pull[..count]);
    let (high, low) = (&gap.0[..count], &gap.1[..count]);
    for i in 1..count - 1 {
        memory[i] = (factor.0 * memory[i] + factor.1 * (high[i] - low[i])).flushed();
        target[i] -= scale * pull[i] * memory[i];
    }
}

impl<T: Real> Rules<T> {
    pub fn new(grid: Grid, sign: f64, media: Media<T>, source: Option<&Source>) -> (Self, Vec<Line<T>>) {
        let strip = 2 * grid.pml;
        let empty = |count: usize| vec![T::default(); count];
        let poles = media.out.poles.into_iter().zip(media.along_x.poles).zip(media.along_y.poles);
        let lines = poles
            .enumerate()
            .map(|(j, ((out_poles, x_poles), y_poles))| {
                let edge = !grid.periodic && (j <= grid.pml || j + grid.pml + 1 >= grid.ny);
                let width = if edge { grid.nx } else { 0 };
                let (out_x, out_y, edge_x, edge_y) = (empty(strip), empty(width), empty(strip), empty(width));
                Line { out_poles, x_poles, y_poles, out_x, out_y, edge_x, edge_y, probe: None }
            })
            .collect();
        let pair = |value: &num_complex::Complex64| (T::of(value.re), T::of(value.im));
        let rules = Self {
            grid,
            dt: T::of(grid.dt),
            scale: T::of(sign / grid.dx),
            out: media.out.coefficients,
            along_x: media.along_x.coefficients,
            along_y: media.along_y.coefficients,
            columns: Absorber::new(grid.nx, grid.pml, &grid),
            lines: Absorber::new(grid.ny, grid.pml, &grid),
            source: source.map(|source| Lamp {
                column: source.column,
                out: source.out.iter().map(pair).collect(),
                across: source.across.iter().map(pair).collect(),
            }),
        };
        (rules, lines)
    }

    pub fn moment(&self, source: Option<&Source>, step: usize) -> Moment<T> {
        let Some(source) = source else {
            return Moment { edge: Default::default(), out: Default::default(), front: self.grid.nx };
        };
        let pair = |strength: f64, time: f64| {
            let (sine, cosine) = (source.omega * time).sin_cos();
            (T::of(strength * cosine), T::of(strength * sine))
        };
        let (start, middle) = (step as f64 * self.grid.dt, (step as f64 + 0.5) * self.grid.dt);
        Moment {
            edge: pair(source.envelope.at(start), start),
            out: pair(source.envelope.at(middle + source.lead), middle),
            front: (source.column + step + 3).max(2 * self.grid.pml + 4).min(self.grid.nx),
        }
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn sides<'a>(
        &self,
        memory: &mut [T],
        target: &mut [T],
        pull: &[T],
        factors: &Factors<T>,
        moment: &Moment<T>,
        gap: impl Fn(usize) -> Gap<'a, T>,
    ) {
        let pml = self.grid.pml;
        let (left, right) = memory.split_at_mut(pml);
        let far = self.grid.nx - pml - 1;
        for (memory, start) in [(left, 1), (right, far)] {
            if moment.front > start {
                let factors = (&factors.keep[start..], &factors.feed[start..]);
                absorb(memory, &mut target[start..], &pull[start..], factors, self.scale, gap(start));
            }
        }
    }

    #[inline(always)]
    fn edges(&self, tile: &mut Tile<T>, j: usize, moment: &Moment<T>) {
        let Grid { nx, ny, periodic, .. } = self.grid;
        let at = j - tile.first;
        let line = &mut tile.lines[at];
        let u = &mut tile.along_x[at * nx..(at + 1) * nx];
        let v = &mut tile.along_y[at * nx..(at + 1) * nx];
        let (cu, cv) = (&self.along_x.row(j)[..nx], &self.along_y.row(j)[..nx]);
        respond(&mut line.x_poles, u, cu, self.dt);
        respond(&mut line.y_poles, v, cv, self.dt);
        let here = &tile.out[at * nx..(at + 1) * nx];
        let last = moment.front.min(nx - 1);
        {
            let (v, cv, low, high) = (&mut v[..last], &cv[..last], &here[..last], &here[1..last + 1]);
            for i in 0..last {
                v[i] += self.scale * cv[i] * (high[i] - low[i]);
            }
        }
        self.sides(&mut line.edge_x, v, cv, &self.columns.half, moment, |i| (&here[i + 1..], &here[i..]));
        if j + 1 < ny || periodic {
            let next = if j + 1 == ny { 0 } else { at + 1 };
            let above = &tile.out[next * nx..(next + 1) * nx];
            let last = moment.front;
            {
                let (u, cu, above, here) = (&mut u[..last], &cu[..last], &above[..last], &here[..last]);
                for i in 0..last {
                    u[i] -= self.scale * cu[i] * (above[i] - here[i]);
                }
            }
            if !line.edge_y.is_empty() {
                let factor = (self.lines.half.keep[j], self.lines.half.feed[j]);
                absorb_line(&mut line.edge_y, u, cu, factor, self.scale, (above, here));
            }
        }
        if let Some(lamp) = &self.source {
            let (i, (re, im)) = (lamp.column, lamp.out[j]);
            v[i - 1] -= self.scale * cv[i - 1] * (re * moment.edge.0 + im * moment.edge.1);
        }
    }

    #[inline(always)]
    fn outs(&self, tile: &mut Tile<T>, j: usize, moment: &Moment<T>) {
        let Grid { nx, ny, .. } = self.grid;
        let at = j - tile.first;
        let line = &mut tile.lines[at];
        let f = &mut tile.out[at * nx..(at + 1) * nx];
        let c = &self.out.row(j)[..nx];
        respond(&mut line.out_poles, f, c, self.dt);
        let v = &tile.along_y[at * nx..(at + 1) * nx];
        let u = &tile.along_x[at * nx..(at + 1) * nx];
        let before = if j == 0 { ny - 1 } else { at.wrapping_sub(1) };
        let below = &tile.along_x[before * nx..(before + 1) * nx];
        let count = moment.front.min(nx - 1) - 1;
        {
            let (f, c, u, below) = (&mut f[1..=count], &c[1..=count], &u[1..=count], &below[1..=count]);
            let (high, low) = (&v[1..=count], &v[..count]);
            for i in 0..count {
                f[i] = (f[i] + self.scale * c[i] * ((high[i] - low[i]) - (u[i] - below[i]))).flushed();
            }
        }
        self.sides(&mut line.out_x, f, c, &self.columns.whole, moment, |i| (&v[i..], &v[i - 1..]));
        if !line.out_y.is_empty() {
            let factor = (self.lines.whole.keep[j], self.lines.whole.feed[j]);
            absorb_line(&mut line.out_y, f, c, factor, self.scale, (u, below));
        }
        if let Some(lamp) = &self.source {
            let (i, (re, im)) = (lamp.column, lamp.across[j]);
            f[i] -= self.scale * c[i] * (re * moment.out.0 + im * moment.out.1);
        }
        if let Some((column, seen)) = &mut line.probe {
            seen.push(f[*column].wide());
        }
    }

    #[inline(always)]
    fn sweep(&self, tile: &mut Tile<T>, edges: Range<usize>, outs: Range<usize>, moment: &Moment<T>) {
        for j in edges.start.min(outs.start)..edges.end.max(outs.end) {
            if edges.contains(&j) {
                self.edges(tile, j, moment);
            }
            if outs.contains(&j) {
                self.outs(tile, j, moment);
            }
        }
    }

    pub fn advance(&self, mut tile: Tile<T>, moments: &[Moment<T>], arch: Arch) {
        let Grid { nx, ny, periodic, .. } = self.grid;
        let height = (TILE_BYTES / (4 * size_of::<T>() * nx)).max(2 * DEPTH + 4);
        let count = if periodic { 1 } else { (ny / height).min(8 * rayon::current_num_threads()) };
        if count < 2 {
            arch.dispatch(|| self.whole(&mut tile, moments));
            return;
        }
        let cuts: Vec<usize> = (0..=count).map(|n| n * ny / count).collect();
        let middles: Vec<usize> = cuts.windows(2).map(|pair| (pair[0] + pair[1]) / 2).collect();
        for moments in moments.chunks(DEPTH) {
            tile.split(&cuts[1..count], nx)
                .into_par_iter()
                .zip(cuts.par_windows(2))
                .with_max_len(1)
                .for_each(|(mut part, cut)| arch.dispatch(|| self.shrink(&mut part, (cut[0], cut[1]), moments)));
            let parts = tile.split(&middles, nx);
            parts.into_par_iter().skip(1).zip(&cuts[1..count]).with_max_len(1).for_each(|(mut part, cut)| {
                arch.dispatch(|| self.grow(&mut part, *cut, moments));
            });
        }
    }

    #[inline(always)]
    fn shrink(&self, tile: &mut Tile<T>, (from, to): (usize, usize), moments: &[Moment<T>]) {
        let ny = self.grid.ny;
        for (step, moment) in moments.iter().enumerate() {
            let low = if from == 0 { 0 } else { from + step };
            let high = if to == ny { ny } else { to - step - 1 };
            let first = if from == 0 { 1 } else { low + 1 };
            let last = if to == ny { ny - 1 } else { high };
            self.sweep(tile, low..high, first..last, moment);
        }
    }

    #[inline(always)]
    fn grow(&self, tile: &mut Tile<T>, cut: usize, moments: &[Moment<T>]) {
        for (step, moment) in moments.iter().enumerate() {
            self.sweep(tile, cut - 1 - step..cut + step, cut - 1 - step..cut + step + 1, moment);
        }
    }

    #[inline(always)]
    fn whole(&self, tile: &mut Tile<T>, moments: &[Moment<T>]) {
        let ny = self.grid.ny;
        for moment in moments {
            if self.grid.periodic {
                self.sweep(tile, 0..ny, 0..0, moment);
                self.sweep(tile, 0..0, 0..ny, moment);
            } else {
                self.sweep(tile, 0..ny, 1..ny - 1, moment);
            }
        }
    }
}
