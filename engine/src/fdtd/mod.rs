mod media;
mod number;
mod pml;
mod solver;
mod source;
mod tiles;

pub use media::{stable_courant, Media, Medium};
pub use number::Real;
pub use solver::{Phasors, Run, Settled, Solver};
pub use source::{Envelope, Source};

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use crate::geometry::Geometry;

pub const SAFE_COURANT: f64 = 0.95 * FRAC_1_SQRT_2;

#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub nx: usize,
    pub ny: usize,
    pub x0: f64,
    pub y0: f64,
    pub dx: f64,
    pub dt: f64,
    pub pml: usize,
    pub periodic: bool,
    pub background: f64,
}

impl Grid {
    pub fn x(&self, i: usize) -> f64 {
        self.x0 + i as f64 * self.dx
    }

    pub fn y(&self, j: usize) -> f64 {
        self.y0 + j as f64 * self.dx
    }

    pub fn column(&self, x: f64) -> usize {
        (((x - self.x0) / self.dx).round().max(0.0) as usize).min(self.nx - 2)
    }

    pub fn row(&self, y: f64) -> usize {
        (((y - self.y0) / self.dx).round().max(0.0) as usize).min(self.ny - 2)
    }

    pub fn courant(&self) -> f64 {
        self.dt / self.dx
    }

    pub fn inner_rows(&self) -> std::ops::Range<usize> {
        if self.periodic {
            0..self.ny
        } else {
            self.pml + 1..self.ny - self.pml - 1
        }
    }
}

pub struct Setup<'a> {
    pub grid: Grid,
    pub geometry: &'a Geometry,
    pub media: &'a [Medium],
}

pub fn steps_per_period(wavelength: f64, dx: f64, courant: f64) -> usize {
    4 * (wavelength / (4.0 * courant * dx)).ceil() as usize
}

pub fn grid_wavenumber(omega: f64, index: f64, ky: f64, dx: f64, dt: f64) -> f64 {
    let time = index * dx / dt * (0.5 * omega * dt).sin();
    let side = (0.5 * ky * dx).sin();
    2.0 / dx * (time * time - side * side).max(0.0).sqrt().min(1.0).asin()
}

pub fn growth_rate(courant: f64) -> f64 {
    let ratio = courant / FRAC_1_SQRT_2;
    if ratio <= 1.0 {
        1.0
    } else {
        (ratio + (ratio * ratio - 1.0).sqrt()).powi(2)
    }
}

pub fn phase_error(wavelength: f64, index: f64, dx: f64, dt: f64) -> f64 {
    let omega = 2.0 * PI / wavelength;
    grid_wavenumber(omega, index, 0.0, dx, dt) / (index * omega) - 1.0
}
