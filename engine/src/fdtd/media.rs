use num_complex::Complex64;
use rayon::prelude::*;

use super::{Grid, Real};
use crate::error::EngineError;
use crate::films::Polarisation;
use crate::geometry::{Blend, Geometry};
use crate::materials::Material;

#[derive(Clone, Copy, Debug)]
pub struct Pole {
    pub strength: f64,
    pub omega: f64,
    pub gamma: f64,
}

#[derive(Clone, Debug)]
pub struct Medium {
    pub background: f64,
    pub poles: Vec<Pole>,
    pub conductor: bool,
}

impl Medium {
    pub fn at_frequency(permittivity: Complex64, omega: f64, dt: f64) -> Self {
        if permittivity.im < 1e-9 && permittivity.re >= 1.0 {
            return Self { background: permittivity.re, poles: Vec::new(), conductor: false };
        }
        let background = (permittivity.re + 1.0).max(1.0);
        let missing = background - permittivity.re;
        let step = 2.0 / dt * (0.5 * omega * dt).sin();
        let damping = step * permittivity.im / missing;
        let strength = missing * (step * step + damping * damping);
        let gamma = damping / (0.5 * omega * dt).cos();
        Self { background, poles: vec![Pole { strength, omega: 0.0, gamma }], conductor: false }
    }

    pub fn for_pulse(material: &Material) -> Result<Self, EngineError> {
        let (background, resonances) = material.resonances()?;
        let poles = resonances.iter().map(|r| Pole { strength: r.strength, omega: r.omega, gamma: 0.0 }).collect();
        Ok(Self { background, poles, conductor: false })
    }

    pub fn perfect_conductor() -> Self {
        Self { background: 1.0, poles: Vec::new(), conductor: true }
    }

    pub fn permittivity(&self, omega: f64, dt: f64) -> Complex64 {
        let step = 2.0 / dt * (0.5 * omega * dt).sin();
        let slow = (0.5 * omega * dt).cos();
        let mut total = Complex64::new(self.background, 0.0);
        for pole in &self.poles {
            total += pole.strength / Complex64::new(pole.omega * pole.omega - step * step, -pole.gamma * slow * step);
        }
        total
    }

    fn total_strength(&self) -> f64 {
        self.poles.iter().map(|pole| pole.strength / self.background + pole.omega * pole.omega).sum()
    }
}

pub fn stable_courant(media: &[Medium], dx: f64, wanted: f64) -> f64 {
    let stiffest = media.iter().map(Medium::total_strength).fold(0.0, f64::max);
    let mut courant = wanted;
    while 2.0 * courant * courant + 0.25 * stiffest * (courant * dx).powi(2) > 0.95 {
        courant *= 0.98;
    }
    courant
}

pub struct PoleCells<T> {
    damping: T,
    push: T,
    pull: T,
    first: usize,
    strength: Vec<T>,
    current: Vec<T>,
    charge: Vec<T>,
}

impl<T: Real> PoleCells<T> {
    fn new(pole: &Pole, cells: &[(usize, f64)], dt: f64) -> Self {
        let brake = 0.5 * pole.gamma * dt;
        let first = cells[0].0;
        let count = cells[cells.len() - 1].0 + 1 - first;
        let mut strength = vec![T::default(); count];
        for (cell, share) in cells {
            strength[cell - first] = T::of(share * pole.strength);
        }
        Self {
            damping: T::of((1.0 - brake) / (1.0 + brake)),
            push: T::of(dt / (1.0 + brake)),
            pull: T::of(pole.omega * pole.omega),
            first,
            strength,
            current: vec![T::default(); count],
            charge: vec![T::default(); count],
        }
    }

    #[inline(always)]
    fn drive(&mut self, field: &[T], dt: T) {
        let (damping, push, pull) = (self.damping, self.push, self.pull);
        let count = self.strength.len();
        let field = &field[self.first..self.first + count];
        let (current, charge) = (&mut self.current[..count], &mut self.charge[..count]);
        for i in 0..count {
            current[i] = (damping * current[i] + push * (self.strength[i] * field[i] - pull * charge[i])).flushed();
            charge[i] += dt * current[i];
        }
    }

    #[inline(always)]
    fn act(&self, field: &mut [T], coefficient: &[T]) {
        let count = self.current.len();
        let field = &mut field[self.first..self.first + count];
        let coefficient = &coefficient[self.first..self.first + count];
        for i in 0..count {
            field[i] -= coefficient[i] * self.current[i];
        }
    }
}

#[inline(always)]
pub fn respond<T: Real>(poles: &mut [PoleCells<T>], field: &mut [T], coefficient: &[T], dt: T) {
    for pole in poles.iter_mut() {
        pole.drive(field, dt);
    }
    for pole in poles.iter() {
        pole.act(field, coefficient);
    }
}

pub struct Coefficients<T> {
    values: Vec<T>,
    width: usize,
    uniform: bool,
}

impl<T: Real> Coefficients<T> {
    fn uniform(value: f64, width: usize) -> Self {
        Self { values: vec![T::of(value); width], width, uniform: true }
    }

    #[inline(always)]
    pub fn row(&self, j: usize) -> &[T] {
        let start = if self.uniform { 0 } else { j * self.width };
        &self.values[start..start + self.width]
    }
}

pub struct Side<T> {
    pub coefficients: Coefficients<T>,
    pub poles: Vec<Vec<PoleCells<T>>>,
}

pub struct Media<T> {
    pub out: Side<T>,
    pub along_x: Side<T>,
    pub along_y: Side<T>,
}

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    Out,
    X,
    Y,
}

impl<T: Real> Media<T> {
    pub fn new(grid: &Grid, geometry: &Geometry, media: &[Medium], polarisation: Polarisation) -> Self {
        let electric = |direction| side(grid, geometry, media, direction);
        let magnetic = || Side {
            coefficients: Coefficients::uniform(grid.dt, grid.nx),
            poles: (0..grid.ny).map(|_| Vec::new()).collect(),
        };
        match polarisation {
            Polarisation::S => Self { out: electric(Direction::Out), along_x: magnetic(), along_y: magnetic() },
            Polarisation::P => {
                Self { out: magnetic(), along_x: electric(Direction::X), along_y: electric(Direction::Y) }
            }
        }
    }
}

fn mix(blend: &Blend, media: &[Medium], direction: Direction) -> (f64, Vec<(usize, f64)>) {
    let main = blend.main();
    let facing = match direction {
        Direction::Out => 0.0,
        Direction::X => blend.normal.0 * blend.normal.0,
        Direction::Y => blend.normal.1 * blend.normal.1,
    };
    let dispersive = blend.parts.iter().any(|part| !media[part.0].poles.is_empty());
    if blend.parts.len() == 1 || (dispersive && facing > 0.02) {
        return (media[main].background, vec![(main, 1.0)]);
    }
    let mean: f64 = blend.parts.iter().map(|(m, share)| share * media[*m].background).sum();
    let inverse: f64 = blend.parts.iter().map(|(m, share)| share / media[*m].background).sum();
    if dispersive {
        return (mean, blend.parts.clone());
    }
    (1.0 / (facing * inverse + (1.0 - facing) / mean), Vec::new())
}

fn side<T: Real>(grid: &Grid, geometry: &Geometry, media: &[Medium], direction: Direction) -> Side<T> {
    let (shift_x, shift_y) = match direction {
        Direction::Out => (0.0, 0.0),
        Direction::X => (0.0, 0.5),
        Direction::Y => (0.5, 0.0),
    };
    let dt = grid.dt;
    let mut values = vec![T::default(); grid.nx * grid.ny];
    let poles = values
        .par_chunks_mut(grid.nx)
        .enumerate()
        .map(|(j, coefficient)| {
            let mut shares: Vec<Vec<(usize, f64)>> = vec![Vec::new(); media.len()];
            let y = grid.y0 + (j as f64 + shift_y) * grid.dx;
            for (i, slot) in coefficient.iter_mut().enumerate() {
                let x = grid.x0 + (i as f64 + shift_x) * grid.dx;
                let blend = geometry.blend(x, y, grid.dx, |m| media[m].background);
                let metal: f64 = blend.parts.iter().filter(|part| media[part.0].conductor).map(|part| part.1).sum();
                if metal > 0.5 - 1e-6 {
                    continue;
                }
                let (background, parts) = mix(&blend, media, direction);
                *slot = T::of(dt / background);
                for (material, share) in parts {
                    if !media[material].poles.is_empty() {
                        shares[material].push((i, share));
                    }
                }
            }
            let filled = media.iter().zip(&shares).filter(|(_, cells)| !cells.is_empty());
            filled.flat_map(|(medium, cells)| medium.poles.iter().map(|pole| PoleCells::new(pole, cells, dt))).collect()
        })
        .collect();
    Side { coefficients: Coefficients { values, width: grid.nx, uniform: false }, poles }
}
