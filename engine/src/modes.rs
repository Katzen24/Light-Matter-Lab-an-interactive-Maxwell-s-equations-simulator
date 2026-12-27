use std::f64::consts::PI;

use crate::error::EngineError;
use crate::films::Polarisation;

#[derive(Clone, Copy, Debug)]
pub struct Slab {
    pub core: f64,
    pub cladding: f64,
    pub width: f64,
    pub k0: f64,
    pub polarisation: Polarisation,
}

#[derive(Clone, Copy, Debug)]
pub struct Mode {
    pub order: usize,
    pub index: f64,
    pub beta: f64,
    kappa: f64,
    gamma: f64,
    half: f64,
}

impl Mode {
    pub fn profile(&self, y: f64) -> f64 {
        let phase = self.order as f64 * PI / 2.0;
        let inside = |y: f64| (self.kappa * y - phase).cos();
        if y.abs() <= self.half {
            inside(y)
        } else {
            inside(self.half * y.signum()) * (-self.gamma * (y.abs() - self.half)).exp()
        }
    }

    pub fn decay_length(&self) -> f64 {
        1.0 / self.gamma
    }
}

impl Slab {
    fn numbers(&self, index: f64) -> (f64, f64) {
        let kappa = self.k0 * (self.core * self.core - index * index).max(0.0).sqrt();
        let gamma = self.k0 * (index * index - self.cladding * self.cladding).max(0.0).sqrt();
        (kappa, gamma)
    }

    fn ratio(&self) -> f64 {
        match self.polarisation {
            Polarisation::S => 1.0,
            Polarisation::P => (self.core / self.cladding).powi(2),
        }
    }

    pub fn mode_count(&self) -> usize {
        let aperture = (self.core * self.core - self.cladding * self.cladding).max(0.0).sqrt();
        (self.k0 * self.width * aperture / PI).floor() as usize + 1
    }

    fn solve(&self, mismatch: impl Fn(f64, f64) -> f64) -> Option<f64> {
        let (mut low, mut high) = (self.cladding, self.core);
        let value = |index: f64| {
            let (kappa, gamma) = self.numbers(index);
            mismatch(kappa, gamma)
        };
        if value(low) <= 0.0 {
            return None;
        }
        for _ in 0..200 {
            let middle = 0.5 * (low + high);
            if value(middle) > 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some(0.5 * (low + high))
    }

    pub fn mode(&self, order: usize) -> Result<Mode, EngineError> {
        if self.core <= self.cladding {
            return Err(EngineError::NoGuiding);
        }
        let highest = self.mode_count() - 1;
        let missing = EngineError::NoMode { order, highest };
        if order > highest {
            return Err(missing);
        }
        let offset = order as f64 * PI;
        let index = self
            .solve(|kappa, gamma| kappa * self.width - offset - 2.0 * (self.ratio() * gamma).atan2(kappa))
            .ok_or(missing)?;
        let (kappa, gamma) = self.numbers(index);
        Ok(Mode { order, index, beta: index * self.k0, kappa, gamma, half: 0.5 * self.width })
    }

    pub fn pair(&self, gap: f64) -> Result<(f64, Option<f64>), EngineError> {
        if self.core <= self.cladding {
            return Err(EngineError::NoGuiding);
        }
        let shared = |even: bool| {
            self.solve(|kappa, gamma| {
                let near = (0.5 * gamma * gap).tanh();
                let inner = if even { gamma * near } else { gamma / near.max(1e-300) };
                kappa * self.width - (self.ratio() * gamma).atan2(kappa) - (self.ratio() * inner).atan2(kappa)
            })
        };
        let even = shared(true).ok_or(EngineError::NoMode { order: 0, highest: 0 })?;
        Ok((even, shared(false)))
    }
}

pub fn coupling_length(even: f64, odd: f64, k0: f64) -> f64 {
    PI / (k0 * (even - odd))
}
