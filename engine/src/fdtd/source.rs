use num_complex::Complex64;

use super::{grid_wavenumber, Grid};
use crate::beam::Beam;
use crate::films::Polarisation;
use crate::modes::Mode;

#[derive(Clone, Copy, Debug)]
pub enum Envelope {
    Steady { rise: f64 },
    Pulse { centre: f64, width: f64 },
}

impl Envelope {
    pub fn at(&self, time: f64) -> f64 {
        match *self {
            Envelope::Steady { rise } => {
                let share = (time / rise).clamp(0.0, 1.0);
                share * share * share * (10.0 - 15.0 * share + 6.0 * share * share)
            }
            Envelope::Pulse { centre, width } => (-((time - centre) / width).powi(2)).exp(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Source {
    pub column: usize,
    pub omega: f64,
    pub envelope: Envelope,
    pub lead: f64,
    pub out: Vec<Complex64>,
    pub across: Vec<Complex64>,
}

fn across_amplitude(grid: &Grid, omega: f64, kx: f64, permittivity: f64, polarisation: Polarisation) -> f64 {
    let ratio = (0.5 * kx * grid.dx).sin() / grid.dx / ((0.5 * omega * grid.dt).sin() / grid.dt);
    match polarisation {
        Polarisation::S => -ratio,
        Polarisation::P => ratio / permittivity,
    }
}

impl Source {
    pub fn beam(
        grid: &Grid,
        column: usize,
        beam: &Beam,
        index: f64,
        polarisation: Polarisation,
        envelope: Envelope,
    ) -> Self {
        let omega = beam.wavenumber / index;
        let x = grid.x(column);
        let mut out = vec![Complex64::new(0.0, 0.0); grid.ny];
        let mut across = out.clone();
        for wave in &beam.waves {
            let kx = grid_wavenumber(omega, index, wave.ky, grid.dx, grid.dt);
            let strength = across_amplitude(grid, omega, kx, index * index, polarisation);
            for j in 0..grid.ny {
                let phase = Complex64::from_polar(wave.amplitude, kx * x + wave.ky * grid.y(j));
                out[j] += phase;
                across[j] += phase * strength * Complex64::from_polar(1.0, -0.5 * kx * grid.dx);
            }
        }
        Self { column, omega, envelope, lead: 0.5 * index * grid.dx, out, across }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn mode(
        grid: &Grid,
        column: usize,
        mode: &Mode,
        centre: f64,
        omega: f64,
        polarisation: Polarisation,
        permittivity: impl Fn(usize) -> f64,
        envelope: Envelope,
    ) -> Self {
        let largest = (0..grid.ny).map(|j| mode.profile(grid.y(j) - centre).abs()).fold(0.0, f64::max);
        let out: Vec<_> =
            (0..grid.ny).map(|j| Complex64::new(mode.profile(grid.y(j) - centre) / largest, 0.0)).collect();
        let half = Complex64::from_polar(1.0, -0.5 * mode.beta * grid.dx);
        let across = out
            .iter()
            .enumerate()
            .map(|(j, value)| value * half * across_amplitude(grid, omega, mode.beta, permittivity(j), polarisation))
            .collect();
        Self { column, omega, envelope, lead: 0.5 * mode.index * grid.dx, out, across }
    }

    pub fn wave(values: &Complex64, omega: f64, time: f64) -> f64 {
        (values * Complex64::from_polar(1.0, -omega * time)).re
    }

    pub fn power(&self, dx: f64, rows: std::ops::Range<usize>, sign: f64) -> f64 {
        let half = rows.map(|j| (self.out[j].conj() * self.across[j]).re).sum::<f64>();
        -0.5 * sign * dx * half
    }
}
