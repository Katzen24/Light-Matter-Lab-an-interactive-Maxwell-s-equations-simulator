use num_complex::Complex64;
use rayon::prelude::*;

use crate::error::{check_range, EngineError};

pub const HALF_SQUARE: f64 = 0.038_099_821_2;
pub const HBAR: f64 = 0.658_211_957;
pub const CHARGE: f64 = 1.602_176_634e-19;
pub const THERMAL: f64 = 8.617_333_262e-5 * 300.0;
pub const RICHARDSON: f64 = 120.173_5 * 300.0 * 300.0;
pub const ELECTRODE_MASS: f64 = 0.26;
pub const DENSITY_MASS: f64 = 2.052;
pub const FERMI: f64 = 0.1;
pub const VACUUM_PERMITTIVITY: f64 = 8.854_187_812_8e-14;
const SLICES: usize = 90;
const ENERGIES: usize = 160;

#[derive(Clone, Copy, Debug)]
pub struct Insulator {
    pub key: &'static str,
    pub name: &'static str,
    pub permittivity: f64,
    pub barrier: f64,
    pub mass: f64,
    pub source: &'static str,
    pub link: &'static str,
}

const GEHRING: &str = "Gehring and Selberherr, Minimos-NT review (2004): barrier 3.2 eV, mass 0.5";
const SALMANI: &str = "Salmani-Jelodar et al., IEEE Trans. Electron Devices (2015), table I";
const SALMANI_LINK: &str = "https://arxiv.org/abs/1502.06178";

pub const INSULATORS: &[Insulator] = &[
    Insulator {
        key: "sio2",
        name: "Silicon dioxide, SiO₂",
        permittivity: 3.9,
        barrier: 3.2,
        mass: 0.5,
        source: GEHRING,
        link: "https://www.iue.tuwien.ac.at/pdf/ib_2005/JB2005_Gehring_1.pdf",
    },
    Insulator {
        key: "si3n4",
        name: "Silicon nitride, Si₃N₄",
        permittivity: 7.0,
        barrier: 2.4,
        mass: 0.4,
        source: SALMANI,
        link: SALMANI_LINK,
    },
    Insulator {
        key: "al2o3",
        name: "Aluminium oxide, Al₂O₃",
        permittivity: 9.0,
        barrier: 2.8,
        mass: 0.35,
        source: SALMANI,
        link: SALMANI_LINK,
    },
    Insulator {
        key: "hfo2",
        name: "Hafnium oxide, HfO₂",
        permittivity: 20.0,
        barrier: 1.5,
        mass: 0.11,
        source: SALMANI,
        link: SALMANI_LINK,
    },
];

impl Insulator {
    pub fn find(key: &str) -> Result<&'static Insulator, EngineError> {
        INSULATORS
            .iter()
            .find(|insulator| insulator.key == key)
            .ok_or_else(|| EngineError::UnknownOption { kind: "insulator", value: key.to_owned() })
    }

    pub fn equivalent(&self, thickness: f64) -> f64 {
        thickness * INSULATORS[0].permittivity / self.permittivity
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Barrier {
    pub height: f64,
    pub mass: f64,
    pub thickness: f64,
    pub voltage: f64,
}

impl Barrier {
    pub fn new(insulator: &Insulator, thickness: f64, voltage: f64) -> Result<Self, EngineError> {
        check_range("the thickness of the insulator in nm", thickness, 0.3, 25.0)?;
        check_range("the voltage across the insulator", voltage, 0.0, 3.0)?;
        Ok(Self { height: insulator.barrier, mass: insulator.mass, thickness, voltage })
    }

    pub fn potential(&self, x: f64) -> f64 {
        if x < 0.0 {
            0.0
        } else if x > self.thickness {
            -self.voltage
        } else {
            self.height - self.voltage * x / self.thickness
        }
    }

    pub fn crossing(&self, energy: f64) -> (f64, f64) {
        self.crossing_with(energy, SLICES)
    }

    pub fn crossing_with(&self, energy: f64, slices: usize) -> (f64, f64) {
        let step = self.thickness / slices as f64;
        let wave = |mass: f64, depth: f64| {
            let k = Complex64::new(mass * (energy - depth) / HALF_SQUARE, 0.0).sqrt();
            (k, k / mass)
        };
        let first = wave(ELECTRODE_MASS, 0.0).1;
        let last = wave(ELECTRODE_MASS, -self.voltage).1;
        let one = Complex64::new(1.0, 0.0);
        let (mut r, mut t) = (Complex64::new(0.0, 0.0), one);
        let mut beyond = last;
        for n in (0..=slices).rev() {
            let (turn, here) = if n == 0 {
                (one, first)
            } else {
                let (k, here) = wave(self.mass, self.potential((n as f64 - 0.5) * step));
                ((Complex64::i() * k * step).exp(), here)
            };
            let bounce = (here - beyond) / (here + beyond);
            let pass = 2.0 * here / (here + beyond);
            let common = one + bounce * r;
            t = pass * t / common * turn;
            r = (bounce + r) / common * turn * turn;
            beyond = here;
        }
        (t.norm_sqr() * last.re / first.re, r.norm_sqr())
    }

    pub fn wkb(&self, energy: f64) -> f64 {
        let slices = 2000;
        let step = self.thickness / f64::from(slices);
        let sum: f64 = (0..slices)
            .map(|n| (self.potential((f64::from(n) + 0.5) * step) - energy).max(0.0))
            .map(|gap| (self.mass * gap / HALF_SQUARE).sqrt() * step)
            .sum();
        (-2.0 * sum).exp()
    }

    pub fn current(&self) -> f64 {
        if self.voltage == 0.0 {
            return 0.0;
        }
        let top = FERMI + 26.0 * THERMAL;
        let step = top / ENERGIES as f64;
        let filled = |level: f64, energy: f64| ((level - energy) / THERMAL).exp().ln_1p();
        let sum: f64 = (0..ENERGIES)
            .map(|n| (n as f64 + 0.5) * step)
            .map(|energy| {
                let supply = filled(FERMI, energy) - filled(FERMI - self.voltage, energy);
                self.crossing(energy).0 * supply
            })
            .sum();
        RICHARDSON * DENSITY_MASS * sum * step / THERMAL
    }
}

pub fn rectangular(height: f64, mass: f64, thickness: f64, energy: f64) -> f64 {
    let k = (ELECTRODE_MASS * energy / HALF_SQUARE).sqrt() / ELECTRODE_MASS;
    let kappa = (mass * (height - energy) / HALF_SQUARE).sqrt();
    let ratio = kappa / mass;
    let factor = (k * k + ratio * ratio) / (2.0 * k * ratio);
    1.0 / (1.0 + (factor * (kappa * thickness).sinh()).powi(2))
}

pub fn leakage_curve(insulator: &Insulator, voltage: f64, equivalents: &[f64]) -> Result<Vec<f64>, EngineError> {
    let stretch = insulator.permittivity / INSULATORS[0].permittivity;
    equivalents
        .par_iter()
        .map(|equivalent| Ok(Barrier::new(insulator, equivalent * stretch, voltage)?.current()))
        .collect()
}

pub fn sheet_density(insulator: &Insulator, thickness: f64, voltage: f64) -> f64 {
    insulator.permittivity * VACUUM_PERMITTIVITY / (thickness * 1e-7) * voltage / CHARGE
}

#[derive(Clone, Copy, Debug)]
pub struct Chip {
    pub node: &'static str,
    pub year: u32,
    pub insulator: &'static str,
    pub equivalent: f64,
    pub gate_nm: f64,
    pub voltage: f64,
    pub source: &'static str,
    pub link: &'static str,
}

const WIKICHIP: &str = "WikiChip, Intel process technology history";
const WIKICHIP_LINK: &str = "https://en.wikichip.org/wiki/intel/process";
const MISTRY: &str = "Mistry et al., IEDM 2007";
const MISTRY_LINK: &str = "https://doi.org/10.1109/IEDM.2007.4418914";

pub const CHIPS: &[Chip] = &[
    Chip {
        node: "180 nm",
        year: 1999,
        insulator: "sio2",
        equivalent: 2.0,
        gate_nm: 130.0,
        voltage: 1.6,
        source: WIKICHIP,
        link: WIKICHIP_LINK,
    },
    Chip {
        node: "130 nm",
        year: 2001,
        insulator: "sio2",
        equivalent: 1.5,
        gate_nm: 60.0,
        voltage: 1.4,
        source: "Thompson et al., Intel Technology Journal 6, 2 (2002)",
        link: "https://www.intel.com/content/dam/www/public/us/en/documents/research/2002-vol06-iss-2-intel-technology-journal.pdf",
    },
    Chip {
        node: "90 nm",
        year: 2003,
        insulator: "sio2",
        equivalent: 1.2,
        gate_nm: 50.0,
        voltage: 1.2,
        source: "Thompson et al., IEDM 2002",
        link: "http://ieeexplore.ieee.org/document/1175779/",
    },
    Chip {
        node: "65 nm",
        year: 2005,
        insulator: "sio2",
        equivalent: 1.2,
        gate_nm: 35.0,
        voltage: 1.2,
        source: WIKICHIP,
        link: WIKICHIP_LINK,
    },
    Chip {
        node: "45 nm",
        year: 2007,
        insulator: "hfo2",
        equivalent: 1.0,
        gate_nm: 35.0,
        voltage: 1.1,
        source: MISTRY,
        link: MISTRY_LINK,
    },
];

#[derive(Clone, Copy, Debug)]
pub struct Measured {
    pub thickness: f64,
    pub voltage: f64,
    pub current: f64,
    pub source: &'static str,
    pub link: &'static str,
}

pub const MEASURED: &[Measured] = &[
    Measured {
        thickness: 1.2,
        voltage: 1.0,
        current: 100.0,
        source: "The Electrochemical Society Interface, summer 2005, p. 30",
        link: "https://www.electrochem.org/dl/interface/sum/sum05/IF08-05_Pg30-34.pdf",
    },
    Measured {
        thickness: 1.5,
        voltage: 1.2,
        current: 20.0,
        source: "Rafik and Najm, ISQED 2003",
        link: "https://www.eecg.utoronto.ca/~najm/papers/isqed03-rafik.pdf",
    },
];
