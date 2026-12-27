use num_complex::Complex64;
use rayon::prelude::*;

use super::Grid;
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

pub struct PoleCells {
    pub damping: f64,
    pub push: f64,
    pub pull: f64,
    pub cells: Vec<u32>,
    pub strength: Vec<f64>,
    pub current: Vec<f64>,
    pub charge: Vec<f64>,
}

impl PoleCells {
    fn drive(&mut self, field: &[f64], dt: f64) {
        let (damping, push, pull) = (self.damping, self.push, self.pull);
        let states = self.current.iter_mut().zip(&mut self.charge);
        for ((cell, strength), (current, charge)) in self.cells.iter().zip(&self.strength).zip(states) {
            *current = damping * *current + push * (strength * field[*cell as usize] - pull * *charge);
            *charge += dt * *current;
        }
    }

    fn act(&self, field: &mut [f64], coefficient: &[f64]) {
        for (cell, current) in self.cells.iter().zip(&self.current) {
            let at = *cell as usize;
            field[at] -= coefficient[at] * current;
        }
    }
}

pub struct Row {
    pub coefficient: Vec<f64>,
    pub poles: Vec<PoleCells>,
}

impl Row {
    pub fn respond(&mut self, field: &mut [f64], dt: f64) {
        self.poles.iter_mut().for_each(|pole| pole.drive(field, dt));
        self.poles.iter().for_each(|pole| pole.act(field, &self.coefficient));
    }
}

pub struct Media {
    pub out: Vec<Row>,
    pub along_x: Vec<Row>,
    pub along_y: Vec<Row>,
}

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    Out,
    X,
    Y,
}

impl Media {
    pub fn new(grid: &Grid, geometry: &Geometry, media: &[Medium], polarisation: Polarisation) -> Self {
        let electric = |direction| rows(grid, geometry, media, direction);
        let magnetic = || -> Vec<Row> {
            (0..grid.ny).map(|_| Row { coefficient: vec![grid.dt; grid.nx], poles: Vec::new() }).collect()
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

fn rows(grid: &Grid, geometry: &Geometry, media: &[Medium], direction: Direction) -> Vec<Row> {
    let (shift_x, shift_y) = match direction {
        Direction::Out => (0.0, 0.0),
        Direction::X => (0.0, 0.5),
        Direction::Y => (0.5, 0.0),
    };
    let dt = grid.dt;
    (0..grid.ny)
        .into_par_iter()
        .map(|j| {
            let mut coefficient = vec![0.0; grid.nx];
            let mut shares: Vec<Vec<(u32, f64)>> = vec![Vec::new(); media.len()];
            let y = grid.y0 + (j as f64 + shift_y) * grid.dx;
            for (i, slot) in coefficient.iter_mut().enumerate() {
                let x = grid.x0 + (i as f64 + shift_x) * grid.dx;
                let blend = geometry.blend(x, y, grid.dx, |m| media[m].background);
                let metal: f64 = blend.parts.iter().filter(|part| media[part.0].conductor).map(|part| part.1).sum();
                if metal > 0.5 - 1e-6 {
                    continue;
                }
                let (background, parts) = mix(&blend, media, direction);
                *slot = dt / background;
                for (material, share) in parts {
                    if !media[material].poles.is_empty() {
                        shares[material].push((i as u32, share));
                    }
                }
            }
            let mut poles = Vec::new();
            for (medium, cells) in media.iter().zip(&shares) {
                if cells.is_empty() {
                    continue;
                }
                for pole in &medium.poles {
                    let brake = 0.5 * pole.gamma * dt;
                    poles.push(PoleCells {
                        damping: (1.0 - brake) / (1.0 + brake),
                        push: dt / (1.0 + brake),
                        pull: pole.omega * pole.omega,
                        cells: cells.iter().map(|cell| cell.0).collect(),
                        strength: cells.iter().map(|cell| cell.1 * pole.strength).collect(),
                        current: vec![0.0; cells.len()],
                        charge: vec![0.0; cells.len()],
                    });
                }
            }
            Row { coefficient, poles }
        })
        .collect()
}
