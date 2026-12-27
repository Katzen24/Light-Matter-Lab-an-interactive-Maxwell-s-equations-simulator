use num_complex::Complex64;

use crate::error::EngineError;

pub const SHORTEST_NM: f64 = 380.0;
pub const LONGEST_NM: f64 = 1600.0;

const SILVER: &[(f64, f64, f64)] = &[
    (0.3679, 0.07, 1.657),
    (0.3815, 0.05, 1.864),
    (0.3974, 0.05, 2.07),
    (0.4133, 0.05, 2.275),
    (0.4305, 0.04, 2.462),
    (0.4509, 0.04, 2.657),
    (0.4714, 0.05, 2.869),
    (0.4959, 0.05, 3.093),
    (0.5209, 0.05, 3.324),
    (0.5486, 0.06, 3.586),
    (0.5821, 0.05, 3.858),
    (0.6168, 0.06, 4.152),
    (0.6595, 0.05, 4.483),
    (0.7045, 0.04, 4.838),
    (0.756, 0.03, 5.242),
    (0.8211, 0.04, 5.727),
    (0.892, 0.04, 6.312),
    (0.984, 0.04, 6.992),
    (1.088, 0.04, 7.795),
    (1.216, 0.09, 8.828),
    (1.393, 0.13, 10.1),
    (1.61, 0.15, 11.85),
    (1.937, 0.24, 14.08),
];

const GOLD: &[(f64, f64, f64)] = &[
    (0.3679, 1.48, 1.895),
    (0.3815, 1.46, 1.933),
    (0.3974, 1.47, 1.952),
    (0.4133, 1.46, 1.958),
    (0.4305, 1.45, 1.948),
    (0.4509, 1.38, 1.914),
    (0.4714, 1.31, 1.849),
    (0.4959, 1.04, 1.833),
    (0.5209, 0.62, 2.081),
    (0.5486, 0.43, 2.455),
    (0.5821, 0.29, 2.863),
    (0.6168, 0.21, 3.272),
    (0.6595, 0.14, 3.697),
    (0.7045, 0.13, 4.103),
    (0.756, 0.14, 4.542),
    (0.8211, 0.16, 5.083),
    (0.892, 0.17, 5.663),
    (0.984, 0.22, 6.35),
    (1.088, 0.27, 7.15),
    (1.216, 0.35, 8.145),
    (1.393, 0.43, 9.519),
    (1.61, 0.56, 11.21),
    (1.937, 0.92, 13.78),
];

const ALUMINIUM: &[(f64, f64, f64)] = &[
    (0.36466, 0.39877, 4.3957),
    (0.41328, 0.52135, 5.0008),
    (0.4428, 0.6079, 5.3676),
    (0.47687, 0.7278, 5.7781),
    (0.5166, 0.8734, 6.2418),
    (0.56357, 1.0728, 6.7839),
    (0.61993, 1.366, 7.4052),
    (0.65225, 1.5724, 7.7354),
    (0.68881, 1.8301, 8.0601),
    (0.72932, 2.1606, 8.3565),
    (0.77491, 2.6154, 8.4914),
    (0.79478, 2.7675, 8.3866),
    (0.81569, 2.7668, 8.2573),
    (0.83774, 2.6945, 8.1878),
    (0.88561, 2.2802, 8.1134),
    (0.91166, 1.9739, 8.3058),
    (0.93928, 1.6784, 8.597),
    (0.96863, 1.4867, 9.0655),
    (0.99988, 1.4359, 9.4939),
    (1.0332, 1.3998, 9.8914),
    (1.1271, 1.3281, 10.969),
    (1.2399, 1.3157, 12.245),
    (1.3776, 1.3899, 13.784),
    (1.5498, 1.5782, 15.656),
    (1.7712, 1.9205, 17.991),
];

const SILICON: &[(f64, f64, f64)] = &[
    (0.35, 5.494, 2.938),
    (0.36, 6.026, 2.966),
    (0.37, 6.891, 2.171),
    (0.38, 6.616, 0.946),
    (0.39, 6.039, 0.445),
    (0.4, 5.613, 0.296),
    (0.41, 5.33, 0.227),
    (0.42, 5.119, 0.176),
    (0.43, 4.949, 0.138),
    (0.44, 4.812, 0.107),
    (0.45, 4.691, 0.086302),
    (0.46, 4.587, 0.071381),
    (0.47, 4.497, 0.062086),
    (0.48, 4.419, 0.055004),
    (0.49, 4.35, 0.049131),
    (0.5, 4.294, 0.044165),
    (0.51, 4.241, 0.039367),
    (0.52, 4.193, 0.036415),
    (0.53, 4.151, 0.033108),
    (0.54, 4.112, 0.030295),
    (0.55, 4.077, 0.027968),
    (0.56, 4.045, 0.025758),
    (0.57, 4.015, 0.024131),
    (0.58, 3.988, 0.022524),
    (0.59, 3.963, 0.021081),
    (0.6, 3.94, 0.019934),
    (0.61, 3.918, 0.018446),
    (0.62, 3.898, 0.017367),
    (0.63, 3.879, 0.016444),
    (0.64, 3.861, 0.015432),
    (0.65, 3.844, 0.014431),
    (0.66, 3.828, 0.013498),
    (0.67, 3.813, 0.012743),
    (0.68, 3.798, 0.011905),
    (0.69, 3.784, 0.011201),
    (0.7, 3.772, 0.010528),
    (0.71, 3.759, 0.010057),
    (0.72, 3.748, 0.0096257),
    (0.73, 3.737, 0.0089461),
    (0.74, 3.727, 0.008362),
    (0.75, 3.717, 0.0078185),
    (0.76, 3.708, 0.007197),
    (0.77, 3.699, 0.0067402),
    (0.78, 3.691, 0.0063933),
    (0.79, 3.683, 0.005834),
    (0.8, 3.675, 0.0054113),
    (0.81, 3.668, 0.0049955),
    (0.82, 3.661, 0.0046134),
    (0.83, 3.654, 0.0042734),
    (0.84, 3.647, 0.0039439),
    (0.85, 3.641, 0.003612),
    (0.86, 3.635, 0.0032781),
    (0.87, 3.63, 0.0029839),
    (0.88, 3.624, 0.0026821),
    (0.89, 3.619, 0.0024293),
    (0.9, 3.614, 0.0021701),
    (0.91, 3.609, 0.0019625),
    (0.92, 3.604, 0.0017571),
    (0.93, 3.6, 0.0015467),
    (0.94, 3.595, 0.0013689),
    (0.95, 3.591, 0.0011793),
    (0.96, 3.587, 0.0010237),
    (0.97, 3.583, 0.00087225),
    (0.98, 3.579, 0.00074866),
    (0.99, 3.575, 0.00062238),
    (1.0, 3.572, 0.0005093),
    (1.01, 3.568, 0.00041071),
    (1.02, 3.565, 0.00032386),
    (1.03, 3.562, 0.00024753),
    (1.04, 3.559, 0.00018704),
    (1.05, 3.556, 0.0001362),
    (1.06, 3.553, 9.3631e-05),
    (1.07, 3.55, 6.8118e-05),
    (1.08, 3.547, 5.3285e-05),
    (1.09, 3.545, 4.0768e-05),
    (1.1, 3.542, 3.0637e-05),
    (1.11, 3.54, 2.3849e-05),
    (1.12, 3.537, 1.7825e-05),
    (1.13, 3.535, 1.3488e-05),
    (1.14, 3.532, 9.0718e-06),
    (1.15, 3.53, 6.223e-06),
    (1.16, 3.528, 3.877e-06),
    (1.17, 3.526, 2.0483e-06),
    (1.18, 3.524, 6.1036e-07),
    (1.19, 3.522, 3.4091e-07),
    (1.2, 3.52, 2.1008e-07),
    (1.21, 3.518, 1.2518e-07),
    (1.22, 3.517, 7.9609e-08),
    (1.23, 3.515, 4.6004e-08),
    (1.24, 3.513, 2.3682e-08),
    (1.25, 3.511, 9.9472e-09),
    (1.26, 3.509, 3.6096e-09),
    (1.27, 3.508, 2.0213e-09),
    (1.28, 3.506, 1.2223e-09),
    (1.29, 3.505, 7.2885e-10),
    (1.3, 3.503, 4.6553e-10),
    (1.31, 3.502, 2.8147e-10),
    (1.32, 3.5, 1.6807e-10),
    (1.33, 3.499, 8.467e-11),
    (1.34, 3.497, 3.7322e-11),
    (1.35, 3.496, 1.8263e-11),
    (1.36, 3.495, 1.0281e-11),
    (1.37, 3.494, 6.5413e-12),
    (1.38, 3.492, 4.173e-12),
    (1.39, 3.491, 2.5441e-12),
    (1.4, 3.49, 1.5597e-12),
    (1.41, 3.489, 9.5374e-13),
    (1.42, 3.488, 5.65e-13),
    (1.43, 3.487, 2.8449e-13),
    (1.44, 3.486, 2.0626e-13),
    (1.45, 3.485, 1.3846e-13),
];

#[derive(Clone, Copy, Debug)]
enum Data {
    Vacuum,
    Conductor,
    Resonances { background: f64, terms: &'static [(f64, f64)] },
    Table(&'static [(f64, f64, f64)]),
}

#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub key: &'static str,
    pub name: &'static str,
    pub source: &'static str,
    pub link: &'static str,
    pub range_um: (f64, f64),
    data: Data,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resonance {
    pub strength: f64,
    pub omega: f64,
}

const fn squared(value: f64) -> f64 {
    value * value
}

pub const MATERIALS: &[Material] = &[
    Material {
        key: "air",
        name: "Air",
        source: "Taken as vacuum, n = 1 (real air: 1.0003)",
        link: "",
        range_um: (0.1, 10.0),
        data: Data::Vacuum,
    },
    Material {
        key: "water",
        name: "Water",
        source: "Daimon and Masumura, Applied Optics 46, 3811 (2007)",
        link: "https://doi.org/10.1364/AO.46.003811",
        range_um: (0.182, 1.129),
        data: Data::Resonances {
            background: 1.0,
            terms: &[
                (5.684027565e-1, 5.101829712e-3),
                (1.726177391e-1, 1.821153936e-2),
                (2.086189578e-2, 2.620722293e-2),
                (1.130748688e-1, 1.069792721e1),
            ],
        },
    },
    Material {
        key: "mgf2",
        name: "Magnesium fluoride",
        source: "Dodge, Applied Optics 23, 1980 (1984), ordinary ray",
        link: "https://doi.org/10.1364/AO.23.001980",
        range_um: (0.2, 7.0),
        data: Data::Resonances {
            background: 1.0,
            terms: &[
                (0.48755108, squared(0.04338408)),
                (0.39875031, squared(0.09461442)),
                (2.3120353, squared(23.793604)),
            ],
        },
    },
    Material {
        key: "silica",
        name: "Fused silica",
        source: "Malitson, J. Opt. Soc. Am. 55, 1205 (1965)",
        link: "https://doi.org/10.1364/JOSA.55.001205",
        range_um: (0.21, 3.71),
        data: Data::Resonances {
            background: 1.0,
            terms: &[(0.6961663, squared(0.0684043)), (0.4079426, squared(0.1162414)), (0.8974794, squared(9.896161))],
        },
    },
    Material {
        key: "bk7",
        name: "BK7 glass",
        source: "SCHOTT optical glass catalogue, N-BK7",
        link: "https://refractiveindex.info/?shelf=specs&book=SCHOTT-optical&page=N-BK7",
        range_um: (0.3, 2.5),
        data: Data::Resonances {
            background: 1.0,
            terms: &[(1.03961212, 0.00600069867), (0.231792344, 0.0200179144), (1.01046945, 103.560653)],
        },
    },
    Material {
        key: "sapphire",
        name: "Sapphire",
        source: "Malitson and Dodge, J. Opt. Soc. Am. 62, 1405 (1972), ordinary ray",
        link: "https://refractiveindex.info/?shelf=main&book=Al2O3&page=Malitson-o",
        range_um: (0.2, 5.0),
        data: Data::Resonances {
            background: 1.0,
            terms: &[
                (1.4313493, squared(0.0726631)),
                (0.65054713, squared(0.1193242)),
                (5.3414021, squared(18.028251)),
            ],
        },
    },
    Material {
        key: "sf11",
        name: "SF11 glass",
        source: "SCHOTT optical glass catalogue, N-SF11",
        link: "https://refractiveindex.info/?shelf=specs&book=SCHOTT-optical&page=N-SF11",
        range_um: (0.37, 2.5),
        data: Data::Resonances {
            background: 1.0,
            terms: &[(1.73759695, 0.013188707), (0.313747346, 0.0623068142), (1.89878101, 155.23629)],
        },
    },
    Material {
        key: "nitride",
        name: "Silicon nitride",
        source: "Luke et al., Optics Letters 40, 4823 (2015)",
        link: "https://doi.org/10.1364/OL.40.004823",
        range_um: (0.31, 5.504),
        data: Data::Resonances {
            background: 1.0,
            terms: &[(3.0249, squared(0.1353406)), (40314.0, squared(1239.842))],
        },
    },
    Material {
        key: "diamond",
        name: "Diamond",
        source: "Peter, Zeitschrift fuer Physik 15, 358 (1923)",
        link: "https://doi.org/10.1007/BF01330487",
        range_um: (0.226, 0.76),
        data: Data::Resonances { background: 1.0, terms: &[(0.3306, squared(0.175)), (4.3356, squared(0.106))] },
    },
    Material {
        key: "titania",
        name: "Titanium dioxide",
        source: "Devore, J. Opt. Soc. Am. 41, 416 (1951), rutile, ordinary ray",
        link: "https://doi.org/10.1364/JOSA.41.000416",
        range_um: (0.43, 1.53),
        data: Data::Resonances { background: 5.913 - 0.2441 / 0.0803, terms: &[(0.2441 / 0.0803, 0.0803)] },
    },
    Material {
        key: "silicon",
        name: "Silicon",
        source: "Green, Solar Energy Materials and Solar Cells 92, 1305 (2008)",
        link: "https://doi.org/10.1016/j.solmat.2008.06.009",
        range_um: (0.35, 1.45),
        data: Data::Table(SILICON),
    },
    Material {
        key: "silver",
        name: "Silver",
        source: "Johnson and Christy, Physical Review B 6, 4370 (1972)",
        link: "https://doi.org/10.1103/PhysRevB.6.4370",
        range_um: (0.3679, 1.937),
        data: Data::Table(SILVER),
    },
    Material {
        key: "gold",
        name: "Gold",
        source: "Johnson and Christy, Physical Review B 6, 4370 (1972)",
        link: "https://doi.org/10.1103/PhysRevB.6.4370",
        range_um: (0.3679, 1.937),
        data: Data::Table(GOLD),
    },
    Material {
        key: "aluminium",
        name: "Aluminium",
        source: "Rakic, Applied Optics 34, 4755 (1995)",
        link: "https://doi.org/10.1364/AO.34.004755",
        range_um: (0.3647, 1.7712),
        data: Data::Table(ALUMINIUM),
    },
    Material {
        key: "conductor",
        name: "Perfect conductor",
        source: "Idealisation: the electric field inside is zero",
        link: "",
        range_um: (0.1, 10.0),
        data: Data::Conductor,
    },
];

impl Material {
    pub fn find(key: &str) -> Result<&'static Material, EngineError> {
        MATERIALS
            .iter()
            .find(|material| material.key == key)
            .ok_or_else(|| EngineError::UnknownOption { kind: "material", value: key.to_owned() })
    }

    pub fn permittivity(&self, wavelength: f64) -> Result<Complex64, EngineError> {
        let (low, high) = self.range_um;
        if !(low..=high).contains(&wavelength) {
            return Err(EngineError::NoData {
                material: self.name,
                low: low * 1e3,
                high: high * 1e3,
                asked: (wavelength * 1e4).round() / 10.0,
            });
        }
        Ok(match self.data {
            Data::Vacuum | Data::Conductor => Complex64::new(1.0, 0.0),
            Data::Resonances { background, terms } => {
                let square = wavelength * wavelength;
                let sum: f64 = terms.iter().map(|(b, c)| b * square / (square - c)).sum();
                Complex64::new(background + sum, 0.0)
            }
            Data::Table(rows) => {
                let index = interpolate(rows, wavelength);
                index * index
            }
        })
    }

    pub fn index(&self, wavelength: f64) -> Result<Complex64, EngineError> {
        Ok(self.permittivity(wavelength)?.sqrt())
    }

    pub fn is_conductor(&self) -> bool {
        matches!(self.data, Data::Conductor)
    }

    pub fn is_transparent(&self) -> bool {
        matches!(self.data, Data::Vacuum | Data::Resonances { .. })
    }

    pub fn is_metal(&self) -> bool {
        matches!(self.key, "gold" | "silver" | "aluminium")
    }

    pub fn resonances(&self) -> Result<(f64, Vec<Resonance>), EngineError> {
        match self.data {
            Data::Vacuum => Ok((1.0, Vec::new())),
            Data::Resonances { background, terms } => {
                let resonance = |&(b, c): &(f64, f64)| {
                    let omega = std::f64::consts::TAU / c.sqrt();
                    Resonance { strength: b * omega * omega, omega }
                };
                Ok((background, terms.iter().map(resonance).collect()))
            }
            _ => Err(EngineError::NoPulseModel(self.name)),
        }
    }

    pub fn group_index(&self, wavelength: f64) -> Result<f64, EngineError> {
        let step = 1e-4 * wavelength;
        let slope = (self.index(wavelength + step)?.re - self.index(wavelength - step)?.re) / (2.0 * step);
        Ok(self.index(wavelength)?.re - wavelength * slope)
    }
}

fn interpolate(rows: &[(f64, f64, f64)], wavelength: f64) -> Complex64 {
    let upper = rows.partition_point(|row| row.0 < wavelength).clamp(1, rows.len() - 1);
    let (a, b) = (rows[upper - 1], rows[upper]);
    let share = (wavelength - a.0) / (b.0 - a.0);
    Complex64::new(a.1 + share * (b.1 - a.1), a.2 + share * (b.2 - a.2))
}
