use std::f64::consts::PI;

use num_complex::Complex64;

use crate::barrier::{Barrier, ELECTRODE_MASS, HALF_SQUARE, HBAR};
use crate::error::{check_range, EngineError};

const CELL: f64 = 0.02;
const FRAMES: usize = 180;
const COLUMNS: usize = 640;
const APART: f64 = 8.5;
const NEAR: f64 = 4.0;
const PAST: f64 = 6.0;

#[derive(Clone, Copy, Debug)]
pub struct Electron {
    pub energy: f64,
    pub width: f64,
}

#[derive(Clone, Debug)]
pub struct Flight {
    pub x: Vec<f64>,
    pub times: Vec<f64>,
    pub re: Vec<f32>,
    pub im: Vec<f32>,
    pub beyond: Vec<f64>,
    pub inside: Vec<f64>,
    pub crossed: f64,
    pub expected: f64,
    pub single: f64,
    pub wkb: f64,
    pub total: f64,
    pub speed: f64,
    pub cells: usize,
    pub steps: usize,
    pub cell_nm: f64,
    pub step_fs: f64,
}

impl Electron {
    fn wavenumber(&self) -> f64 {
        (ELECTRODE_MASS * self.energy / HALF_SQUARE).sqrt()
    }

    pub fn expected(&self, barrier: &Barrier) -> f64 {
        let centre = self.wavenumber();
        let spread = 0.5 / self.width;
        let count = 1200;
        let step = 14.0 * spread / f64::from(count);
        (0..count)
            .map(|n| centre - 7.0 * spread + (f64::from(n) + 0.5) * step)
            .filter(|k| *k > 1e-6)
            .map(|k| {
                let share = (-0.5 * ((k - centre) / spread).powi(2)).exp() / (spread * (2.0 * PI).sqrt());
                share * step * barrier.crossing(HALF_SQUARE * k * k / ELECTRODE_MASS).0
            })
            .sum()
    }

    pub fn fly(&self, barrier: &Barrier) -> Result<Flight, EngineError> {
        check_range("the energy of the electron in eV", self.energy, 0.1, 5.0)?;
        check_range("the width of the packet in nm", self.width, 1.5, 6.0)?;
        let speed_of = |k: f64| 2.0 * HALF_SQUARE * k / (ELECTRODE_MASS * HBAR);
        let k = self.wavenumber();
        let fastest = k + 6.0 * 0.5 / self.width;
        let away = APART * self.width + 1.0;
        let speed = speed_of(k);
        let begin = (away - NEAR * self.width) / speed;
        let until = (away + PAST * self.width) / speed;
        let downhill = (fastest * fastest + ELECTRODE_MASS * barrier.voltage / HALF_SQUARE).sqrt();
        let left = (speed_of(fastest) * until - away).max(away + 6.0 * self.width) + 4.0;
        let right =
            barrier.thickness + speed_of(downhill) * (until - away / speed_of(fastest)).max(0.0) + 6.0 * self.width;
        let dx = barrier.thickness / (barrier.thickness / CELL).ceil();
        let zero = (left / dx).ceil() as usize;
        let count = zero + (right / dx).ceil() as usize;
        let edge = zero + (barrier.thickness / dx).round() as usize;
        let steps = (until / (0.03 * HBAR / self.energy).min(0.02)).ceil() as usize;
        let every = ((steps as f64 * (until - begin) / until) as usize).div_ceil(FRAMES).max(1);
        let dt = (until - begin) / (every * FRAMES) as f64;
        let skipped = (begin / dt).round() as usize;
        let steps = skipped + every * FRAMES;

        let place = |n: usize| (n as f64 - zero as f64) * dx;
        let potential = |n: usize| match n {
            _ if n == zero => 0.5 * barrier.height,
            _ if n == edge => 0.5 * (barrier.height - 2.0 * barrier.voltage),
            _ => barrier.potential(place(n)),
        };
        let link = |n: usize| {
            let mass = if (zero..edge).contains(&n) { barrier.mass } else { ELECTRODE_MASS };
            HALF_SQUARE / (mass * dx * dx)
        };
        let half = Complex64::new(0.0, 0.5 * dt / HBAR);
        let links: Vec<f64> = (0..count).map(link).collect();
        let stays: Vec<f64> = (0..count).map(|n| links[n] + links[n.saturating_sub(1)] + potential(n)).collect();
        let off: Vec<Complex64> = links.iter().map(|value| -half * value).collect();
        let mut scale = vec![Complex64::new(0.0, 0.0); count];
        let mut carry = scale.clone();
        for n in 0..count {
            let own = 1.0 + half * stays[n];
            let taken = if n > 0 { off[n - 1] * carry[n - 1] } else { Complex64::new(0.0, 0.0) };
            scale[n] = 1.0 / (own - taken);
            carry[n] = off[n] * scale[n];
        }

        let mut wave: Vec<Complex64> = (0..count)
            .map(|n| {
                let x = place(n) + away;
                Complex64::from_polar((-0.25 * (x / self.width).powi(2)).exp(), k * x)
            })
            .collect();
        let norm = (wave.iter().map(Complex64::norm_sqr).sum::<f64>() * dx).sqrt();
        wave.iter_mut().for_each(|value| *value /= norm);
        let peak = 1.0 / norm;

        let shown = (NEAR + 0.8) * self.width;
        let span = 2.0 * shown + barrier.thickness;
        let columns: Vec<(usize, f64)> = (0..COLUMNS)
            .map(|c| (c as f64 + 0.5) / COLUMNS as f64 * span - shown)
            .map(|x| (x / dx + zero as f64).clamp(0.0, (count - 2) as f64))
            .map(|at| (at as usize, at.fract()))
            .collect();
        let mut flight = Flight {
            x: columns.iter().map(|(n, share)| place(*n) + share * dx).collect(),
            times: Vec::with_capacity(FRAMES + 1),
            re: Vec::with_capacity((FRAMES + 1) * COLUMNS),
            im: Vec::with_capacity((FRAMES + 1) * COLUMNS),
            beyond: Vec::with_capacity(FRAMES + 1),
            inside: Vec::with_capacity(FRAMES + 1),
            crossed: 0.0,
            expected: self.expected(barrier),
            single: barrier.crossing(self.energy).0,
            wkb: barrier.wkb(self.energy),
            total: 0.0,
            speed,
            cells: count,
            steps,
            cell_nm: dx,
            step_fs: dt,
        };
        let part = |wave: &[Complex64]| wave.iter().map(Complex64::norm_sqr).sum::<f64>() * dx;
        let mut next = wave.clone();
        for step in 0..=steps {
            if step >= skipped && (step - skipped) % every == 0 {
                flight.times.push((step - skipped) as f64 * dt);
                for (n, share) in &columns {
                    let value = (wave[*n] * (1.0 - share) + wave[n + 1] * *share) / peak;
                    flight.re.push(value.re as f32);
                    flight.im.push(value.im as f32);
                }
                flight.inside.push(part(&wave[zero..edge]));
                flight.beyond.push(part(&wave[edge..]));
            }
            if step == steps {
                break;
            }
            let mut before = Complex64::new(0.0, 0.0);
            for n in 0..count {
                let taken = if n > 0 { off[n - 1] * before } else { Complex64::new(0.0, 0.0) };
                before = (2.0 * wave[n] - taken) * scale[n];
                next[n] = before;
            }
            let mut after = Complex64::new(0.0, 0.0);
            for n in (0..count).rev() {
                after = next[n] - carry[n] * after;
                wave[n] = after - wave[n];
            }
        }
        flight.crossed = part(&wave[edge..]);
        flight.total = part(&wave);
        Ok(flight)
    }
}
