use num_complex::Complex64;

use crate::beam::Beam;

pub const I: Complex64 = Complex64::new(0.0, 1.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Polarisation {
    S,
    P,
}

#[derive(Clone, Debug)]
pub struct Stack {
    pub incident: f64,
    pub films: Vec<(Complex64, f64)>,
    pub exit: Complex64,
}

#[derive(Clone, Debug)]
pub struct Response {
    pub r: Complex64,
    pub t: Complex64,
    pub reflectance: f64,
    pub transmittance: f64,
    layers: Vec<LayerWave>,
}

#[derive(Clone, Copy, Debug)]
struct LayerWave {
    top: f64,
    forward: Complex64,
    kx: Complex64,
    reflection: Complex64,
    thickness: f64,
}

pub fn normal_wavenumber(permittivity: Complex64, k0: f64, along: f64) -> Complex64 {
    let square = permittivity * k0 * k0 - along * along;
    let root = Complex64::new(square.re, square.im.max(0.0)).sqrt();
    if root.im < 0.0 {
        -root
    } else {
        root
    }
}

fn admittance(permittivity: Complex64, kx: Complex64, polarisation: Polarisation) -> Complex64 {
    match polarisation {
        Polarisation::S => kx,
        Polarisation::P => kx / permittivity,
    }
}

impl Response {
    pub fn absorptance(&self) -> f64 {
        1.0 - self.reflectance - self.transmittance
    }

    pub fn field(&self, depth: f64) -> Complex64 {
        let inside = self.layers.iter().rposition(|layer| depth >= layer.top).unwrap_or(0);
        let layer = &self.layers[inside];
        let near = depth - layer.top;
        let forward = (I * layer.kx * near).exp();
        if inside == 0 {
            return forward + self.r * (-I * layer.kx * near).exp();
        }
        if inside + 1 == self.layers.len() {
            return layer.forward * forward;
        }
        let back = (I * layer.kx * (2.0 * layer.thickness - near)).exp();
        layer.forward * (forward + layer.reflection * back)
    }
}

impl Stack {
    pub fn interface(incident: f64, exit: Complex64) -> Self {
        Self { incident, films: Vec::new(), exit }
    }

    pub fn thickness(&self) -> f64 {
        self.films.iter().map(|film| film.1).sum()
    }

    pub fn respond(&self, k0: f64, along: f64, polarisation: Polarisation) -> Response {
        let mut media = vec![(Complex64::new(self.incident * self.incident, 0.0), 0.0)];
        media.extend(self.films.iter().copied());
        media.push((self.exit, 0.0));
        let last = media.len() - 1;
        let kx: Vec<_> = media.iter().map(|(eps, _)| normal_wavenumber(*eps, k0, along)).collect();
        let eta: Vec<_> = media.iter().zip(&kx).map(|((eps, _), kx)| admittance(*eps, *kx, polarisation)).collect();
        let phase: Vec<_> = media.iter().zip(&kx).map(|((_, depth), kx)| (I * kx * *depth).exp()).collect();
        let step = |j: usize| (eta[j] - eta[j + 1]) / (eta[j] + eta[j + 1]);
        let mut seen = vec![Complex64::new(0.0, 0.0); media.len()];
        for j in (0..last).rev() {
            let below = seen[j + 1] * phase[j + 1] * phase[j + 1];
            seen[j] = (step(j) + below) / (1.0 + step(j) * below);
        }
        let mut layers = vec![LayerWave {
            top: f64::NEG_INFINITY,
            forward: Complex64::new(1.0, 0.0),
            kx: kx[0],
            reflection: seen[0],
            thickness: 0.0,
        }];
        let (mut arriving, mut top) = (Complex64::new(1.0, 0.0), 0.0);
        for j in 0..last {
            let below = seen[j + 1] * phase[j + 1] * phase[j + 1];
            let forward = arriving * (1.0 + step(j)) / (1.0 + step(j) * below);
            let thickness = media[j + 1].1;
            layers.push(LayerWave { top, forward, kx: kx[j + 1], reflection: seen[j + 1], thickness });
            top += thickness;
            arriving = forward * phase[j + 1];
        }
        layers[0].top = 0.0;
        let t = layers[last].forward;
        let transmittance = (eta[last].re / eta[0].re) * t.norm_sqr();
        Response { r: seen[0], t, reflectance: seen[0].norm_sqr(), transmittance, layers }
    }

    pub fn at_angle(&self, k0: f64, angle: f64, polarisation: Polarisation) -> Response {
        self.respond(k0, self.incident * k0 * angle.sin(), polarisation)
    }

    pub fn beam_shares(&self, k0: f64, beam: &Beam, polarisation: Polarisation) -> (f64, f64) {
        let (mut reflected, mut transmitted, mut total) = (0.0, 0.0, 0.0);
        for wave in &beam.waves {
            let power = wave.amplitude * wave.amplitude * wave.kx;
            let response = self.respond(k0, wave.ky, polarisation);
            reflected += power * response.reflectance;
            transmitted += power * response.transmittance;
            total += power;
        }
        (reflected / total, transmitted / total)
    }
}

pub fn quarter_wave(index: f64, wavelength: f64) -> f64 {
    wavelength / (4.0 * index)
}

pub fn critical_angle(incident: f64, exit: f64) -> Option<f64> {
    (exit < incident).then(|| (exit / incident).asin())
}

pub fn brewster_angle(incident: f64, exit: f64) -> f64 {
    (exit / incident).atan()
}

pub fn decay_constant(incident: f64, gap: f64, angle: f64, k0: f64) -> Option<f64> {
    let square = (incident * angle.sin()).powi(2) - gap * gap;
    (square > 0.0).then(|| k0 * square.sqrt())
}
