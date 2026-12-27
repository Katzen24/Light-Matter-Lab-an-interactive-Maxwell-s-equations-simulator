use std::f64::consts::{PI, TAU};

const STEEPEST: f64 = 85.0 * PI / 180.0;
const FAINTEST: f64 = 1e-9;

#[derive(Clone, Copy, Debug)]
pub struct PlaneWave {
    pub kx: f64,
    pub ky: f64,
    pub amplitude: f64,
}

#[derive(Clone, Debug)]
pub struct Beam {
    pub wavenumber: f64,
    pub angle: f64,
    pub waist: f64,
    pub waves: Vec<PlaneWave>,
}

impl Beam {
    pub fn plane(wavenumber: f64) -> Self {
        let waves = vec![PlaneWave { kx: wavenumber, ky: 0.0, amplitude: 1.0 }];
        Self { wavenumber, angle: 0.0, waist: f64::INFINITY, waves }
    }

    pub fn gaussian(wavenumber: f64, angle: f64, waist: f64, span: f64) -> Self {
        let spacing = TAU / span;
        let reach = (wavenumber * STEEPEST.sin() / spacing).floor() as i64;
        let mut waves = Vec::new();
        for m in -reach..=reach {
            let ky = m as f64 * spacing;
            let direction = (ky / wavenumber).asin();
            let turned = direction - angle;
            if turned.abs() >= PI / 2.0 {
                continue;
            }
            let across = wavenumber * turned.sin();
            let amplitude = (-0.25 * (waist * across).powi(2)).exp() * turned.cos() / direction.cos();
            if amplitude > FAINTEST {
                waves.push(PlaneWave { kx: wavenumber * direction.cos(), ky, amplitude });
            }
        }
        let total: f64 = waves.iter().map(|wave| wave.amplitude).sum();
        waves.iter_mut().for_each(|wave| wave.amplitude /= total);
        Self { wavenumber, angle, waist, waves }
    }
}
