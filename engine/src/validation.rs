use std::convert::Infallible;
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

use num_complex::Complex64;

use crate::barrier::{rectangular, Barrier, INSULATORS, MEASURED};
use crate::beam::Beam;
use crate::bessel::bessel_jy;
use crate::error::EngineError;
use crate::fdtd::{
    grid_wavenumber, growth_rate, steps_per_period, Envelope, Grid, Medium, Phasors, Run, Setup, Solver, Source,
    SAFE_COURANT,
};
use crate::films::{decay_constant, quarter_wave, Polarisation, Stack};
use crate::geometry::{Axis, Geometry};
use crate::job::Job;
use crate::materials::Material;
use crate::optics::{fresnel, Bench, Kind, Lamp, Piece};
use crate::packet::Electron;
use crate::scenes::{cylinder, exact_shares, guide, pulse, stack_plan, stack_shares};
use crate::scenes::{Flash, Guide, Light, Rod, StackPlan};

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub group: &'static str,
    pub name: &'static str,
    pub error: f64,
    pub limit: f64,
}

impl Check {
    pub fn passes(&self) -> bool {
        self.error <= self.limit
    }
}

pub struct FlatWave {
    pub reflectance: f64,
    pub transmittance: f64,
    pub phasors: Phasors,
}

const BOTH: [Polarisation; 2] = [Polarisation::S, Polarisation::P];

pub fn flat_wave(stack: &Stack, wavelength: f64, dx: f64, polarisation: Polarisation) -> FlatWave {
    let front = 40usize;
    let grid = Grid {
        nx: front + ((stack.thickness() + 1.0) / dx) as usize + 20,
        ny: 4,
        x0: -(front as f64 - 0.5) * dx,
        y0: 0.0,
        dx,
        dt: wavelength / steps_per_period(wavelength, dx, SAFE_COURANT) as f64,
        pml: 16,
        periodic: true,
        background: 1.0,
    };
    let omega = TAU / wavelength;
    let medium = |permittivity| Medium::at_frequency(permittivity, omega, grid.dt);
    let mut media = vec![medium(Complex64::new(stack.incident * stack.incident, 0.0))];
    let mut faces = vec![0.0];
    for (permittivity, thickness) in &stack.films {
        media.push(medium(*permittivity));
        faces.push(faces[faces.len() - 1] + thickness);
    }
    media.push(medium(stack.exit));
    let geometry = Geometry::Layers { axis: Axis::X, faces, materials: (0..media.len()).collect() };
    let beam = Beam::plane(omega * stack.incident);
    let envelope = Envelope::Steady { rise: 6.0 * wavelength };
    let source = Source::beam(&grid, 24, &beam, stack.incident, polarisation, envelope);
    let sign = if polarisation == Polarisation::S { 1.0 } else { -1.0 };
    let power = source.power(dx, 0..4, sign);
    let mut solver =
        Solver::<f64>::new(&Setup { grid, geometry: &geometry, media: &media }, polarisation, Some(source));
    let period = steps_per_period(wavelength, dx, SAFE_COURANT);
    let run = Run { period, least: 20, most: 600, tolerance: 1e-8 };
    let Ok((phasors, _)) = solver.settle(&run, period, |_, _| Ok::<(), Infallible>(()));
    let reflectance = -phasors.power_right(20, 0..4) / power;
    let transmittance = phasors.power_right(grid.nx - 22, 0..4) / power;
    FlatWave { reflectance, transmittance, phasors }
}

pub fn measured_growth(ratio: f64) -> f64 {
    let dx = 1.0;
    let grid = Grid {
        nx: 42,
        ny: 40,
        x0: 0.0,
        y0: 0.0,
        dx,
        dt: ratio * FRAC_1_SQRT_2 * dx,
        pml: 0,
        periodic: true,
        background: 1.0,
    };
    let geometry = Geometry::Shapes { background: 0, shapes: Vec::new() };
    let media = [Medium { background: 1.0, poles: Vec::new(), conductor: false }];
    let mut solver = Solver::<f64>::new(&Setup { grid, geometry: &geometry, media: &media }, Polarisation::S, None);
    for j in 0..grid.ny {
        for i in 1..grid.nx - 1 {
            solver.out[j * grid.nx + i] = if (i + j) % 2 == 0 { 1.0 } else { -1.0 };
        }
    }
    solver.advance(400);
    let before = solver.energy();
    solver.advance(400);
    (solver.energy() / before).powf(1.0 / 800.0)
}

pub fn tunnelling_formula(index: f64, gap: f64, angle: f64, k0: f64, polarisation: Polarisation) -> f64 {
    let kappa = k0 * ((index * angle.sin()).powi(2) - 1.0).sqrt();
    let kx = k0 * index * angle.cos();
    let (glass, air) = match polarisation {
        Polarisation::S => (kx, kappa),
        Polarisation::P => (kx / (index * index), kappa),
    };
    let factor = (glass * glass + air * air) / (2.0 * glass * air);
    1.0 / (1.0 + (factor * (kappa * gap).sinh()).powi(2))
}

fn mirror() -> StackPlan {
    let find = |key| Material::find(key).expect("listed material");
    let pair = [(find("titania"), 61.0), (find("silica"), 108.0)];
    StackPlan { incident: find("air"), films: pair.iter().copied().cycle().take(8).collect(), exit: find("bk7") }
}

fn exact_checks() -> Result<Vec<Check>, EngineError> {
    let glass = Material::find("bk7")?.index(0.633)?.re;
    let k0 = TAU / 0.633;
    let mut balance: f64 = 0.0;
    let mut closed: f64 = 0.0;
    let stack = mirror().at(0.633)?;
    for polarisation in BOTH {
        for step in 0..85 {
            let angle = f64::from(step).to_radians();
            let response = stack.at_angle(k0, angle, polarisation);
            balance = balance.max((response.reflectance + response.transmittance - 1.0).abs());
        }
        for step in 1..=60 {
            let gap = 0.02 * f64::from(step);
            let films = vec![(Complex64::new(1.0, 0.0), gap)];
            let double = Stack { incident: glass, films, exit: Complex64::new(glass * glass, 0.0) };
            let angle = 45f64.to_radians();
            let formula = tunnelling_formula(glass, gap, angle, k0, polarisation);
            closed = closed.max((double.at_angle(k0, angle, polarisation).transmittance / formula - 1.0).abs());
        }
    }
    let catalogue = [("bk7", 1.5168), ("sf11", 1.78472), ("silica", 1.45846)];
    let mut glasses: f64 = 0.0;
    for (key, value) in catalogue {
        glasses = glasses.max((Material::find(key)?.index(0.58756)?.re - value).abs());
    }
    let mut wronskian: f64 = 0.0;
    for x in [0.3, 2.0, 7.5, 24.0, 60.0] {
        let (j, y) = bessel_jy(x as usize + 10, x);
        for n in 0..j.len() - 1 {
            let value = (j[n + 1] * y[n] - j[n] * y[n + 1]) * PI * x / 2.0;
            wronskian = wronskian.max((value - 1.0).abs());
        }
    }
    let group = "Exact formulas";
    Ok(vec![
        Check {
            group,
            name: "Reflected plus transmitted light is 1, mirror of 8 films, 0° to 84°",
            error: balance,
            limit: 1e-12,
        },
        Check {
            group,
            name: "Films method against the closed formula for tunnelling, 60 gaps",
            error: closed,
            limit: 1e-10,
        },
        Check {
            group,
            name: "Index of BK7, SF11 and silica at 587.6 nm against the catalogue",
            error: glasses,
            limit: 1e-5,
        },
        Check {
            group,
            name: "Bessel functions of the cylinder solution, Wronskian identity",
            error: wronskian,
            limit: 1e-9,
        },
    ])
}

fn grid_checks() -> Result<Vec<Check>, EngineError> {
    let (wavelength, dx) = (0.6, 0.03);
    let free = Stack::interface(1.0, Complex64::new(1.0, 0.0));
    let (mut speed, mut echo): (f64, f64) = (0.0, 0.0);
    for polarisation in BOTH {
        let wave = flat_wave(&free, wavelength, dx, polarisation);
        let grid = wave.phasors.grid;
        let (a, b) = (wave.phasors.at(grid.nx - 40, 1), wave.phasors.at(grid.nx - 33, 1));
        let seen = (b * a.conj()).arg() / (7.0 * dx);
        speed = speed.max((seen / grid_wavenumber(TAU / wavelength, 1.0, 0.0, dx, grid.dt) - 1.0).abs());
        echo = echo.max(wave.reflectance.abs());
    }
    let air = Material::find("air")?;
    let empty = StackPlan { incident: air, films: Vec::new(), exit: air };
    let mut slanted: f64 = 0.0;
    for polarisation in BOTH {
        let light = Light { wavelength_nm: 600.0, polarisation, points: 14.0 };
        let (plan, _) = stack_plan(&empty, &light, 45.0, None)?;
        let (phasors, _, _) = plan.solve();
        slanted = slanted.max(stack_shares(&plan, &phasors, 0.0).0.abs());
    }
    let calm = (measured_growth(0.999) - 1.0).abs();
    let wild = (measured_growth(1.01) / growth_rate(1.01 * FRAC_1_SQRT_2) - 1.0).abs();
    let group = "Grid";
    Ok(vec![
        Check { group, name: "Wave speed on the grid against its own dispersion formula", error: speed, limit: 1e-5 },
        Check { group, name: "Light returned by the absorbing border, straight on", error: echo, limit: 1e-6 },
        Check { group, name: "Light returned by the absorbing border, beam at 45°", error: slanted, limit: 1e-4 },
        Check { group, name: "Growth per step just below the Courant limit, 0.999", error: calm, limit: 1e-3 },
        Check { group, name: "Growth per step just above it, 1.01, against theory", error: wild, limit: 1e-2 },
    ])
}

pub fn fresnel_error(dx: f64, polarisation: Polarisation) -> f64 {
    let glass = Stack::interface(1.0, Complex64::new(2.25, 0.0));
    (flat_wave(&glass, 0.6, dx, polarisation).reflectance / 0.04 - 1.0).abs()
}

fn beam_error(plan: &StackPlan, angle: f64, light: &Light) -> Result<(f64, f64), EngineError> {
    let (job, (stack, beam)) = stack_plan(plan, light, angle, None)?;
    let (phasors, _, _) = job.solve();
    let seen = stack_shares(&job, &phasors, stack.thickness());
    let exact = exact_shares(&job, &stack, &beam);
    Ok(((seen.0 - exact.0).abs().max((seen.1 - exact.1).abs()), (1.0 - seen.0 - seen.1).abs()))
}

fn interface_checks() -> Result<Vec<Check>, EngineError> {
    let glass = StackPlan { incident: Material::find("air")?, films: Vec::new(), exit: Material::find("bk7")? };
    let (mut straight, mut order, mut tilted, mut lost): (f64, f64, f64, f64) = (0.0, 0.0, 0.0, 0.0);
    for polarisation in BOTH {
        let (coarse, fine) = (fresnel_error(0.02, polarisation), fresnel_error(0.01, polarisation));
        straight = straight.max(fine * 0.04);
        order = order.max(((coarse / fine).log2() - 2.0).abs());
        let light = Light { wavelength_nm: 633.0, polarisation, points: 16.0 };
        let (error, missing) = beam_error(&glass, 45.0, &light)?;
        tilted = tilted.max(error);
        lost = lost.max(missing);
    }
    let group = "Interfaces";
    Ok(vec![
        Check { group, name: "Glass, straight on, against Fresnel, share of the light", error: straight, limit: 1e-3 },
        Check { group, name: "Halving the cell divides the error by 4, distance to order 2", error: order, limit: 0.1 },
        Check { group, name: "Glass at 45°, both polarisations, against Fresnel", error: tilted, limit: 5e-3 },
        Check { group, name: "Energy: 1 minus reflected minus transmitted, same runs", error: lost, limit: 1e-3 },
    ])
}

fn tunnelling_checks() -> Result<Vec<Check>, EngineError> {
    let (air, glass) = (Material::find("air")?, Material::find("bk7")?);
    let mut worst: f64 = 0.0;
    let mut slope: f64 = 0.0;
    for polarisation in BOTH {
        let light = Light { wavelength_nm: 633.0, polarisation, points: 14.0 };
        let shine = |gap: f64| -> Result<(f64, f64), EngineError> {
            let plan = StackPlan { incident: glass, films: vec![(air, gap)], exit: glass };
            let (job, (stack, beam)) = stack_plan(&plan, &light, 50.0, None)?;
            let (phasors, _, _) = job.solve();
            Ok((stack_shares(&job, &phasors, stack.thickness()).1, exact_shares(&job, &stack, &beam).1))
        };
        let runs = [40.0, 120.0, 250.0, 600.0, 800.0].map(shine);
        let runs = runs.into_iter().collect::<Result<Vec<_>, _>>()?;
        worst = runs.iter().fold(worst, |top, (seen, exact)| top.max((seen - exact).abs()));
        let fall = |pick: fn(&(f64, f64)) -> f64| (pick(&runs[3]) / pick(&runs[4])).ln() / 0.2;
        slope = slope.max((fall(|run| run.0) / fall(|run| run.1) - 1.0).abs());
    }
    let index = glass.index(0.633)?.re;
    let (k0, angle) = (TAU / 0.633, 50f64.to_radians());
    let kappa = decay_constant(index, 1.0, angle, k0).unwrap_or(f64::NAN);
    let far = |gap| tunnelling_formula(index, gap, angle, k0, Polarisation::S);
    let limit = ((far(2.0) / far(2.2)).ln() / 0.2 / (2.0 * kappa) - 1.0).abs();
    let group = "Tunnelling";
    Ok(vec![
        Check { group, name: "Light through gaps of 40 to 800 nm against the exact beam", error: worst, limit: 1e-2 },
        Check { group, name: "Decay rate between 600 and 800 nm, relative", error: slope, limit: 3e-2 },
        Check {
            group,
            name: "Exact decay tends to twice the evanescent constant, relative",
            error: limit,
            limit: 1e-6,
        },
    ])
}

fn film_checks() -> Result<Vec<Check>, EngineError> {
    let wavelength = 0.633;
    let omega = TAU / wavelength;
    let one = Complex64::new(1.0, 0.0);
    let glass = Material::find("bk7")?.permittivity(wavelength)?;
    let coat = Material::find("mgf2")?.permittivity(wavelength)?;
    let gold = Material::find("gold")?.permittivity(wavelength)?;
    let quarter = quarter_wave(coat.re.sqrt(), wavelength);
    let coated = Stack { incident: 1.0, films: vec![(coat, quarter)], exit: glass };
    let metal = Stack { incident: 1.0, films: vec![(gold, 0.05)], exit: one };
    let mirror = mirror().at(wavelength)?;
    let worst = |stack: &Stack, dx: f64| {
        BOTH.iter().fold(0.0f64, |top, polarisation| {
            let seen = flat_wave(stack, wavelength, dx, *polarisation);
            let exact = stack.respond(omega, 0.0, *polarisation);
            let gap = (seen.reflectance - exact.reflectance).abs();
            top.max(gap).max((seen.transmittance - exact.transmittance).abs())
        })
    };
    let group = "Films";
    Ok(vec![
        Check {
            group,
            name: "Anti-reflection film on glass, grid against films method",
            error: worst(&coated, quarter / 10.0),
            limit: 1e-3,
        },
        Check {
            group,
            name: "Mirror of 8 films, grid against films method",
            error: worst(&mirror, 0.061 / 6.0),
            limit: 5e-3,
        },
        Check {
            group,
            name: "Gold film of 50 nm, grid against films method",
            error: worst(&metal, 0.005),
            limit: 5e-3,
        },
    ])
}

fn row(rows: &[crate::scenes::Row], key: &str) -> f64 {
    rows.iter()
        .find(|row| row.key == key)
        .and_then(|row| Some((row.simulated? - row.exact?).abs() / if row.exact? == 0.0 { 1.0 } else { row.exact? }))
        .unwrap_or(f64::NAN)
}

fn body_checks() -> Result<Vec<Check>, EngineError> {
    let (core, cladding) = (Material::find("nitride")?, Material::find("silica")?);
    let mut errors = [0.0f64; 6];
    for polarisation in BOTH {
        let light = Light { wavelength_nm: 633.0, polarisation, points: 18.0 };
        let mut note =
            |place: usize, value: f64| errors[place] = if value.is_nan() { value } else { errors[place].max(value) };
        let single = Guide { core, cladding, width_nm: 400.0, order: 0, gap_nm: None };
        note(0, row(&guide(&single, &light, &Job::default())?.rows, "mode_index"));
        let pair = Guide { width_nm: 260.0, gap_nm: Some(120.0), ..single };
        note(1, row(&guide(&pair, &light, &Job::default())?.rows, "hop"));
        note(
            2,
            row(&cylinder(&Rod { material: cladding, radius_nm: 500.0 }, &light, &Job::default())?.rows, "picture"),
        );
        let flash = Flash { material: Material::find("sf11")?, length_um: 3.0, duration_fs: 6.0 };
        note(4, row(&pulse(&flash, &light, &Job::default())?.rows, "delay"));
    }
    let light = Light { wavelength_nm: 633.0, polarisation: Polarisation::S, points: 18.0 };
    let gold = cylinder(&Rod { material: Material::find("gold")?, radius_nm: 150.0 }, &light, &Job::default())?;
    errors[3] = row(&gold.rows, "picture");
    errors[5] = row(&gold.rows, "absorbed");
    Ok(vec![
        Check { group: "Guides", name: "Mode index of a nitride guide, relative", error: errors[0], limit: 1e-2 },
        Check { group: "Guides", name: "Distance for light to change guide, relative", error: errors[1], limit: 4e-2 },
        Check {
            group: "Cylinders",
            name: "Whole picture around a silica rod against the exact series",
            error: errors[2],
            limit: 0.1,
        },
        Check {
            group: "Cylinders",
            name: "Whole picture around a gold rod, s-polarised",
            error: errors[3],
            limit: 0.02,
        },
        Check { group: "Cylinders", name: "Light absorbed by that gold rod, relative", error: errors[5], limit: 0.02 },
        Check {
            group: "Pulses",
            name: "Delay of a 6 fs pulse in SF11 against its dispersion, relative",
            error: errors[4],
            limit: 5e-2,
        },
    ])
}

fn piece(kind: Kind, material: &str, x: f64, form: f64) -> Result<Piece, EngineError> {
    Ok(Piece { kind, material: Material::find(material)?, x, y: 0.0, height: 9.0, form, tilt: 0.0 })
}

fn ray_checks() -> Result<Vec<Check>, EngineError> {
    let on = |pieces: Vec<Piece>, width: f64| Bench { pieces, lamp: Lamp::Parallel, width, angle: 0.0 };
    let (nm, way) = (550.0, Polarisation::S);
    let row = on(vec![piece(Kind::Convex, "bk7", 5.0, 14.0)?, piece(Kind::Concave, "sf11", 12.0, 30.0)?], 1.0);
    let seen = row.read(&row.trace(nm, way, 21, false)?).focus.unwrap_or(f64::NAN);
    let lenses = (seen / row.paraxial(nm)?.unwrap_or(f64::NAN) - 1.0).abs();
    let prism = on(vec![piece(Kind::Prism, "sf11", 15.0, 40.0)?], 4.0);
    let index = prism.pieces[0].material.index(nm * 1e-3)?.re;
    let half = 20f64.to_radians();
    let turn = 2.0 * half - (half.sin() / index).asin();
    let expected = (half - (index * turn.sin()).asin()).to_degrees();
    let bent = prism.read(&prism.trace(nm, way, 11, false)?).direction.unwrap_or(f64::NAN);
    let plate = on(vec![piece(Kind::Plate, "sf11", 15.0, 3.0)?], 2.0);
    let single =
        fresnel(1.0, plate.pieces[0].material.index(nm * 1e-3)?.re, 1.0, way).map_or(f64::NAN, |found| found.0);
    let through = plate.read(&plate.trace(nm, way, 11, true)?).through;
    let echoes = (through - (1.0 - single) / (1.0 + single)).abs();
    let group = "Rays";
    Ok(vec![
        Check { group, name: "Thin beam through two lenses against the lens formulas", error: lenses, limit: 5e-3 },
        Check { group, name: "Turn of a prism against Snell, degrees", error: (bent - expected).abs(), limit: 1e-6 },
        Check { group, name: "Light through a plate against the sum of its echoes", error: echoes, limit: 5e-3 },
    ])
}

fn electron_checks() -> Result<Vec<Check>, EngineError> {
    let silica = &INSULATORS[0];
    let (mut closed, mut kept, mut moving): (f64, f64, f64) = (0.0, 0.0, 0.0);
    for thickness in [0.4, 1.2, 3.0, 6.0] {
        for energy in [0.05, 0.8, 2.9] {
            let flat = Barrier::new(silica, thickness, 0.0)?;
            let exact = rectangular(silica.barrier, silica.mass, thickness, energy);
            closed = closed.max((flat.crossing(energy).0 / exact - 1.0).abs());
            let (crosses, bounces) = Barrier::new(silica, thickness, 1.2)?.crossing(energy);
            kept = kept.max((crosses + bounces - 1.0).abs());
        }
    }
    for (thickness, voltage, energy) in [(0.6, 0.0, 1.0), (1.2, 1.0, 0.3), (2.0, 0.5, 0.5)] {
        let flight = Electron { energy, width: 3.0 }.fly(&Barrier::new(silica, thickness, voltage)?)?;
        moving = moving.max((flight.crossed / flight.expected - 1.0).abs());
    }
    let leak = |thickness: f64| Ok::<_, EngineError>(Barrier::new(silica, thickness, 1.5)?.current());
    let decade = 0.5 / (leak(1.3)? / leak(1.8)?).log10();
    let mut far: f64 = 0.0;
    for point in MEASURED {
        let found = Barrier::new(silica, point.thickness, point.voltage)?.current();
        far = far.max((found / point.current).log10().abs());
    }
    let group = "Electrons";
    Ok(vec![
        Check { group, name: "Flat barrier against the closed formula, relative", error: closed, limit: 1e-8 },
        Check { group, name: "Electrons that cross plus electrons that bounce is 1", error: kept, limit: 1e-9 },
        Check { group, name: "Moving electron against the exact crossing, relative", error: moving, limit: 2e-2 },
        Check {
            group,
            name: "Thickness that divides the leakage by ten, distance to the published 0.2 nm",
            error: (decade - 0.2).abs(),
            limit: 2e-2,
        },
        Check { group, name: "Leakage against two published measurements, powers of ten", error: far, limit: 5e-1 },
    ])
}

pub fn run() -> Result<Vec<Check>, EngineError> {
    let mut checks = exact_checks()?;
    checks.extend(grid_checks()?);
    checks.extend(interface_checks()?);
    checks.extend(tunnelling_checks()?);
    checks.extend(film_checks()?);
    checks.extend(body_checks()?);
    checks.extend(ray_checks()?);
    checks.extend(electron_checks()?);
    Ok(checks)
}
