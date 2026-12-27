use num_complex::Complex64;

use crate::beam::Beam;
use crate::bessel::{bessel_j, bessel_jy};
use crate::films::{Polarisation, I};

pub struct Cylinder {
    wavenumber: f64,
    inner: Complex64,
    radius: f64,
    orders: usize,
    scattered: Vec<Complex64>,
    inside: Vec<Complex64>,
}

pub struct CylinderField<'a> {
    cylinder: &'a Cylinder,
    incoming: Vec<Complex64>,
}

impl Cylinder {
    pub fn new(wavenumber: f64, radius: f64, permittivity: Complex64, polarisation: Polarisation) -> Self {
        let size = wavenumber * radius;
        let index = permittivity.sqrt();
        let inner = index * wavenumber;
        let orders = (size + 5.0 * size.cbrt() + 8.0).ceil() as usize;
        let (j, y) = bessel_jy(orders + 1, size);
        let h: Vec<_> = j.iter().zip(&y).map(|(&j, &y)| Complex64::new(j, y)).collect();
        let edge = bessel_j(orders + 1, inner * radius);
        let slope = match polarisation {
            Polarisation::S => index,
            Polarisation::P => index / permittivity,
        };
        let mut scattered = Vec::with_capacity(orders + 1);
        let mut inside = Vec::with_capacity(orders + 1);
        for n in 0..=orders {
            let order = n as f64;
            let q = slope * (order / (inner * radius) - edge[n + 1] / edge[n]);
            let dj = order / size * j[n] - j[n + 1];
            let dh = h[n] * (order / size) - h[n + 1];
            let a = (q * j[n] - dj) / (q * h[n] - dh);
            scattered.push(a);
            inside.push((j[n] - a * h[n]) / edge[n]);
        }
        Self { wavenumber, inner, radius, orders, scattered, inside }
    }

    pub fn scattering_efficiency(&self) -> f64 {
        2.0 / (self.wavenumber * self.radius) * self.sum(|a| a.norm_sqr())
    }

    pub fn absorption_efficiency(&self) -> f64 {
        2.0 / (self.wavenumber * self.radius) * self.sum(|a| a.re - a.norm_sqr())
    }

    fn sum(&self, term: impl Fn(Complex64) -> f64) -> f64 {
        self.scattered.iter().enumerate().map(|(n, a)| if n == 0 { term(*a) } else { 2.0 * term(*a) }).sum()
    }

    pub fn lit_by(&self, beam: &Beam) -> CylinderField<'_> {
        let highest = self.orders as i64;
        let incoming = (-highest..=highest)
            .map(|n| {
                let sum: Complex64 =
                    beam.waves.iter().map(|wave| (-I * n as f64 * wave.ky.atan2(wave.kx)).exp() * wave.amplitude).sum();
                sum * I.powi(n as i32)
            })
            .collect();
        CylinderField { cylinder: self, incoming }
    }
}

impl CylinderField<'_> {
    pub fn absorbed_power(&self) -> f64 {
        let orders = self.cylinder.orders as i64;
        let term = |(at, c): (usize, &Complex64)| {
            let a = self.cylinder.scattered[(at as i64 - orders).unsigned_abs() as usize];
            c.norm_sqr() * (a.re - a.norm_sqr())
        };
        2.0 / self.cylinder.wavenumber * self.incoming.iter().enumerate().map(term).sum::<f64>()
    }

    pub fn change(&self, x: f64, y: f64) -> Complex64 {
        let body = self.cylinder;
        let (r, angle) = (x.hypot(y), y.atan2(x));
        let orders = body.orders;
        let outside = r > body.radius;
        let radial: Vec<Complex64> = if outside {
            let (j, y) = bessel_jy(orders, body.wavenumber * r);
            (0..=orders).map(|n| -body.scattered[n] * Complex64::new(j[n], y[n])).collect()
        } else {
            let j = bessel_j(orders, body.inner * r);
            (0..=orders).map(|n| body.inside[n] * j[n]).collect()
        };
        let turn = Complex64::from_polar(1.0, angle);
        let mut total = self.incoming[orders] * radial[0];
        let mut spin = turn;
        for (n, value) in radial.iter().enumerate().skip(1) {
            let sign = if n % 2 == 0 { 1.0 } else { -1.0 };
            total += value * (self.incoming[orders + n] * spin + self.incoming[orders - n] * sign * spin.conj());
            spin *= turn;
        }
        total
    }

    pub fn total(&self, beam: &Beam, x: f64, y: f64) -> Complex64 {
        let change = self.change(x, y);
        if x.hypot(y) > self.cylinder.radius {
            change + beam_at(beam, x, y)
        } else {
            change
        }
    }
}

pub fn beam_at(beam: &Beam, x: f64, y: f64) -> Complex64 {
    beam.waves.iter().map(|wave| Complex64::from_polar(wave.amplitude, wave.kx * x + wave.ky * y)).sum()
}
