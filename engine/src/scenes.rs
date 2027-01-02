use std::convert::Infallible;
use std::f64::consts::{PI, TAU};
use std::time::Instant;

use num_complex::Complex64;
use rayon::prelude::*;

use crate::beam::Beam;
use crate::cylinder::Cylinder;
use crate::error::{check_range, EngineError};
use crate::fdtd::{
    phase_error, stable_courant, steps_per_period, Envelope, Grid, Medium, Phasors, Run, Settled, Setup, Solver,
    Source, SAFE_COURANT,
};
use crate::films::{normal_wavenumber, Polarisation, Stack};
use crate::geometry::{Axis, Geometry, Shape};
use crate::job::{Forecast, Job};
use crate::materials::{Material, LONGEST_NM, SHORTEST_NM};
use crate::measure::{degrees, far_field, highest, phase_slope, refined_peak, width_at_half};
use crate::modes::{coupling_length, Slab};
use crate::optics::{Bench, BENCH_HALF, BENCH_LENGTH};

pub const LIGHT_UM_PER_FS: f64 = 0.299_792_458;
pub const STEEPEST_BEAM: f64 = 70.0;
pub const MOST_FILMS: usize = 40;
const MOST_WORK: f64 = 5e9;
const MOST_FINE_WORK: f64 = 1.5e10;
const FINE_POINTS: f64 = 30.0;
const FEWEST_POINTS: f64 = 9.0;
const PML_CELLS: usize = 16;
const MOST_CELLS: f64 = 2.6e6;
const VIEW_POINTS: usize = 1000;
const MOVIE_POINTS: usize = 270;
const MOVIE_FRAMES: usize = 128;
const FAR_ANGLES: usize = 1441;
const PATH_ROWS: usize = 40;

#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub wavelength_nm: f64,
    pub polarisation: Polarisation,
    pub points: f64,
}

impl Light {
    fn check(&self) -> Result<f64, EngineError> {
        check_range("the points per wavelength", self.points, 8.0, 60.0)?;
        Ok(check_range("the wavelength in nm", self.wavelength_nm, SHORTEST_NM, LONGEST_NM)? * 1e-3)
    }
}

#[derive(Clone, Debug)]
pub struct StackPlan {
    pub incident: &'static Material,
    pub films: Vec<(&'static Material, f64)>,
    pub exit: &'static Material,
}

impl StackPlan {
    pub fn at(&self, wavelength: f64) -> Result<Stack, EngineError> {
        if !self.incident.is_transparent() {
            return Err(EngineError::AbsorbingSource(self.incident.name));
        }
        if self.films.len() > MOST_FILMS {
            return Err(EngineError::TooManyFilms(MOST_FILMS));
        }
        let mut films = Vec::with_capacity(self.films.len());
        for (material, thickness) in &self.films {
            check_range("the thickness of a film in nm", *thickness, 0.0, 5000.0)?;
            films.push((material.permittivity(wavelength)?, thickness * 1e-3));
        }
        Ok(Stack { incident: self.incident.index(wavelength)?.re, films, exit: self.exit.permittivity(wavelength)? })
    }
}

#[derive(Clone, Debug)]
pub struct Row {
    pub key: &'static str,
    pub order: Option<i32>,
    pub ideal: Option<f64>,
    pub exact: Option<f64>,
    pub simulated: Option<f64>,
}

impl Row {
    fn new(key: &'static str, ideal: Option<f64>, exact: Option<f64>, simulated: Option<f64>) -> Self {
        Self { key, order: None, ideal, exact, simulated }
    }

    fn with_order(mut self, order: i32) -> Self {
        self.order = Some(order);
        self
    }
}

#[derive(Clone, Debug)]
pub struct Curve {
    pub key: &'static str,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub x0: f64,
    pub y0: f64,
    pub spacing: f64,
    pub width: usize,
    pub height: usize,
    pub re: Vec<f32>,
    pub im: Vec<f32>,
    pub material: Vec<u32>,
    pub legend: Vec<(&'static str, Complex64)>,
}

#[derive(Clone, Debug, Default)]
pub struct Movie {
    pub width: usize,
    pub height: usize,
    pub times_fs: Vec<f64>,
    pub frames: Vec<u8>,
    pub peak: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub cells_x: usize,
    pub cells_y: usize,
    pub cell_nm: f64,
    pub step_as: f64,
    pub steps: usize,
    pub courant: f64,
    pub points: f64,
    pub periods: usize,
    pub change: f64,
    pub converged: bool,
    pub phase_error: f64,
    pub seconds: f64,
}

#[derive(Clone, Debug)]
pub struct Solution {
    pub report: Report,
    pub picture: Picture,
    pub movie: Movie,
    pub rows: Vec<Row>,
    pub curves: Vec<Curve>,
}

impl Solution {
    pub fn drawing(picture: Picture) -> Self {
        Self { report: Report::default(), picture, movie: Movie::default(), rows: Vec::new(), curves: Vec::new() }
    }
}

pub struct Plan {
    pub grid: Grid,
    pub geometry: Geometry,
    pub materials: Vec<&'static Material>,
    pub media: Vec<Medium>,
    pub polarisation: Polarisation,
    pub wavelength: f64,
    pub densest: f64,
    pub source: Source,
    pub run: Run,
    pub frame: Option<f64>,
}

#[derive(Clone, Copy)]
struct Window {
    left: f64,
    right: f64,
    half_height: f64,
    frame: Option<f64>,
}

const TALLEST: f64 = 1.5;

impl Window {
    fn new(left: f64, right: f64, half_height: f64) -> Self {
        Self { left, right, half_height, frame: None }
    }

    fn fill(self, shape: Option<f64>, needed: f64) -> Self {
        let Some(shape) = shape else { return self };
        let shown =
            (0.5 * (self.left + self.right) / shape).clamp(needed.min(self.half_height), TALLEST * self.half_height);
        let right = self.right.max(2.0 * shape * shown - self.left);
        Self { right, half_height: self.half_height.max(shown), frame: Some(shown), ..self }
    }
}

fn slot(materials: &mut Vec<&'static Material>, wanted: &'static Material) -> usize {
    match materials.iter().position(|material| material.key == wanted.key) {
        Some(index) => index,
        None => {
            materials.push(wanted);
            materials.len() - 1
        }
    }
}

fn index_of(materials: &[&'static Material], wavelength: f64) -> Result<f64, EngineError> {
    let mut densest: f64 = 1.0;
    for material in materials {
        let index = material.index(wavelength)?;
        if !material.is_metal() {
            densest = densest.max(index.re);
        }
    }
    Ok(densest)
}

fn grid_for(
    window: &Window,
    dx: f64,
    wavelength: f64,
    background: f64,
    face_between_nodes: bool,
) -> Result<(Grid, usize), EngineError> {
    let period = steps_per_period(wavelength, dx, SAFE_COURANT);
    let left = (window.left / dx).ceil() as usize + PML_CELLS + 4;
    let right = (window.right / dx).ceil() as usize + PML_CELLS + 1;
    let half = (window.half_height / dx).ceil() as usize + PML_CELLS + 1;
    let (nx, ny) = (left + right + 1, 2 * half + 1);
    let millions = (nx * ny) as f64 * 1e-6;
    if millions * 1e6 > MOST_CELLS {
        return Err(EngineError::TooLarge { millions: (millions * 10.0).round() / 10.0, limit: MOST_CELLS * 1e-6 });
    }
    let shift = if face_between_nodes { 0.5 } else { 0.0 };
    let grid = Grid {
        nx,
        ny,
        x0: -(left as f64 - shift) * dx,
        y0: -(half as f64) * dx,
        dx,
        dt: wavelength / period as f64,
        pml: PML_CELLS,
        periodic: false,
        background,
    };
    Ok((grid, period))
}

fn steady_media(materials: &[&'static Material], wavelength: f64, dt: f64) -> Result<Vec<Medium>, EngineError> {
    let omega = TAU / wavelength;
    materials
        .iter()
        .map(|material| {
            Ok(if material.is_conductor() {
                Medium::perfect_conductor()
            } else {
                Medium::at_frequency(material.permittivity(wavelength)?, omega, dt)
            })
        })
        .collect()
}

pub fn source_column(grid: &Grid) -> usize {
    grid.pml + 4
}

fn travel(grid: &Grid, geometry: &Geometry, materials: &[&'static Material], wavelength: f64, angle: f64) -> f64 {
    let indices: Vec<f64> =
        materials.iter().map(|material| material.index(wavelength).map_or(1.0, |index| index.re.max(1.0))).collect();
    let row = |n: usize| -> f64 {
        let y = grid.y(n * (grid.ny - 1) / PATH_ROWS);
        (0..grid.nx).map(|i| indices[geometry.material_at(grid.x(i), y)] * grid.dx).sum()
    };
    (0..=PATH_ROWS).map(row).fold(0.0, f64::max) / angle.cos()
}

fn rise(wavelength: f64) -> Envelope {
    Envelope::Steady { rise: 6.0 * wavelength }
}

impl Plan {
    fn run_for(grid: &Grid, wavelength: f64, period: usize, path: f64) -> Run {
        let least = 8 + (path / wavelength).ceil() as usize;
        let one = (grid.nx * grid.ny * period) as f64;
        Run { period, least, most: ((2.0 * MOST_FINE_WORK / one) as usize).clamp(least + 4, 240), tolerance: 1e-3 }
    }

    pub fn incident_power(&self) -> f64 {
        let sign = if self.polarisation == Polarisation::S { 1.0 } else { -1.0 };
        self.source.power(self.grid.dx, self.grid.inner_rows(), sign)
    }

    fn work(&self) -> f64 {
        (self.grid.nx * self.grid.ny * self.run.period * self.run.least) as f64
    }

    fn solver(&self) -> Solver {
        let setup = Setup { grid: self.grid, geometry: &self.geometry, media: &self.media };
        Solver::new(&setup, self.polarisation, Some(self.source.clone()))
    }

    pub fn solve(&self) -> (Phasors, Settled, Solver) {
        let mut solver = self.solver();
        let Ok((phasors, settled)) = solver.settle(&self.run, self.run.period, |_, _| Ok::<(), Infallible>(()));
        (phasors, settled, solver)
    }

    fn sketch(&self, job: &Job) -> Result<(), EngineError> {
        if job.sketch {
            return Err(job.keep(self.picture(None)));
        }
        job.monitor.check()
    }

    fn record(&self, job: &Job) -> Result<(Phasors, Report, Picture, Movie), EngineError> {
        let started = Instant::now();
        self.sketch(job)?;
        let mut solver = self.solver();
        job.monitor.prepared();
        let every = (self.run.period / 8).max((self.run.least * self.run.period).div_ceil(MOVIE_FRAMES)).max(1);
        let mut camera = Camera::new(self, every);
        let mut forecast = Forecast::new(self.run);
        let (phasors, settled) = solver.settle(&self.run, every, |solver, settled| {
            camera.look(solver, MOVIE_FRAMES);
            job.monitor.advance(solver.step, forecast.steps(settled))
        })?;
        job.monitor.solved();
        let report = self.report(&solver, settled, started);
        let picture = self.picture(Some(&phasors));
        Ok((phasors, report, picture, camera.movie()))
    }

    fn report(&self, solver: &Solver, settled: Settled, started: Instant) -> Report {
        let grid = &self.grid;
        Report {
            cells_x: grid.nx,
            cells_y: grid.ny,
            cell_nm: grid.dx * 1e3,
            step_as: grid.dt / LIGHT_UM_PER_FS * 1e3,
            steps: solver.step,
            courant: grid.courant(),
            points: self.wavelength / (self.densest * grid.dx),
            periods: settled.periods,
            change: settled.change,
            converged: settled.converged,
            phase_error: phase_error(self.wavelength, self.densest, grid.dx, grid.dt),
            seconds: started.elapsed().as_secs_f64(),
        }
    }

    fn area(&self) -> Area {
        let grid = &self.grid;
        let mut area = visible(grid);
        if let Some(half) = self.frame {
            area.rows = area.rows.start.max(grid.row(-half))..area.rows.end.min(grid.row(half) + 1);
        }
        area
    }

    fn picture(&self, phasors: Option<&Phasors>) -> Picture {
        let grid = &self.grid;
        let area = self.area();
        let stride = (area.columns.len().max(area.rows.len())).div_ceil(VIEW_POINTS).max(1);
        let columns: Vec<_> = area.columns.step_by(stride).collect();
        let rows: Vec<_> = area.rows.step_by(stride).collect();
        let part = |pick: fn(Complex64) -> f64| -> Vec<f32> {
            let value = |i: usize, j: usize| phasors.map_or(0.0, |phasors| pick(phasors.at(i, j)) as f32);
            rows.iter().flat_map(|&j| columns.iter().map(move |&i| value(i, j))).collect()
        };
        let bodies = |j: &usize| -> Vec<u32> {
            columns.iter().map(|&i| self.geometry.material_at(grid.x(i), grid.y(*j)) as u32).collect()
        };
        Picture {
            x0: grid.x(columns[0]),
            y0: grid.y(rows[0]),
            spacing: stride as f64 * grid.dx,
            width: columns.len(),
            height: rows.len(),
            re: part(|value| value.re),
            im: part(|value| value.im),
            material: rows.par_iter().flat_map_iter(bodies).collect(),
            legend: self
                .materials
                .iter()
                .map(|material| (material.key, material.index(self.wavelength).unwrap_or_default()))
                .collect(),
        }
    }

    pub fn difference(&self, phasors: &Phasors, exact: impl Fn(&[f64], &[f64]) -> Vec<Complex64>) -> f64 {
        let grid = &self.grid;
        let area = visible(grid);
        let stride = (area.columns.len().max(area.rows.len()) / 160).max(1);
        let columns: Vec<_> = area.columns.step_by(stride).collect();
        let rows: Vec<_> = area.rows.step_by(stride).collect();
        let x: Vec<_> = columns.iter().map(|&i| grid.x(i)).collect();
        let y: Vec<_> = rows.iter().map(|&j| grid.y(j)).collect();
        let expected = exact(&x, &y);
        let (mut wrong, mut total) = (0.0, 0.0);
        for (at_row, &j) in rows.iter().enumerate() {
            for (at_column, &i) in columns.iter().enumerate() {
                let value = expected[at_row * columns.len() + at_column];
                wrong += (phasors.at(i, j) - value).norm_sqr();
                total += value.norm_sqr();
            }
        }
        (wrong / total).sqrt()
    }
}

struct Area {
    columns: std::ops::Range<usize>,
    rows: std::ops::Range<usize>,
}

fn visible(grid: &Grid) -> Area {
    Area { columns: source_column(grid) + 1..grid.nx - grid.pml - 1, rows: grid.pml + 1..grid.ny - grid.pml - 1 }
}

struct Camera {
    every: usize,
    columns: Vec<usize>,
    rows: Vec<usize>,
    values: Vec<Vec<f32>>,
    times: Vec<f64>,
}

impl Camera {
    fn new(plan: &Plan, every: usize) -> Self {
        let area = plan.area();
        let stride = (area.columns.len().max(area.rows.len())).div_ceil(MOVIE_POINTS).max(1);
        Self {
            every,
            columns: area.columns.step_by(stride).collect(),
            rows: area.rows.step_by(stride).collect(),
            values: Vec::new(),
            times: Vec::new(),
        }
    }

    fn look(&mut self, solver: &Solver, most: usize) {
        if solver.step % self.every != 0 || self.values.len() >= most {
            return;
        }
        let nx = solver.grid.nx;
        let frame = self.rows.iter().flat_map(|j| self.columns.iter().map(move |i| solver.out[j * nx + i]));
        self.values.push(frame.collect());
        self.times.push(solver.time() / LIGHT_UM_PER_FS);
    }

    fn movie(self) -> Movie {
        let peak = self.values.iter().flatten().fold(1e-12f32, |top, value| top.max(value.abs()));
        let pack = |value: &f32| (127.5 + 127.0 * value / peak).round() as u8;
        Movie {
            width: self.columns.len(),
            height: self.rows.len(),
            times_fs: self.times,
            frames: self.values.iter().flatten().map(pack).collect(),
            peak: f64::from(peak),
        }
    }
}

fn affordable<T>(
    light: &Light,
    build: impl Fn(&Light) -> Result<(Plan, T), EngineError>,
) -> Result<(Plan, T), EngineError> {
    within(light, if light.points > FINE_POINTS { MOST_FINE_WORK } else { MOST_WORK }, build)
}

fn within<T>(
    light: &Light,
    most: f64,
    build: impl Fn(&Light) -> Result<(Plan, T), EngineError>,
) -> Result<(Plan, T), EngineError> {
    let mut light = *light;
    loop {
        let built = build(&light);
        let heavy = match &built {
            Ok((plan, _)) => plan.work() > most,
            Err(EngineError::TooLarge { .. }) => true,
            Err(_) => false,
        };
        if !heavy || 0.88 * light.points < FEWEST_POINTS {
            return built;
        }
        light.points *= 0.88;
    }
}

pub fn stack_plan(
    plan: &StackPlan,
    light: &Light,
    angle: f64,
    shape: Option<f64>,
) -> Result<(Plan, (Stack, Beam)), EngineError> {
    let wavelength = light.check()?;
    let angle = check_range("the angle of a beam in degrees", angle, 0.0, STEEPEST_BEAM)?.to_radians();
    let stack = plan.at(wavelength)?;
    let mut materials = Vec::new();
    let mut order = vec![slot(&mut materials, plan.incident)];
    order.extend(plan.films.iter().map(|film| slot(&mut materials, film.0)));
    order.push(slot(&mut materials, plan.exit));
    let densest = index_of(&materials, wavelength)?;
    let mut dx = wavelength / (densest * light.points);
    if materials.iter().any(|material| material.is_metal()) {
        dx = dx.min(0.2 / light.points);
    }
    let anchor = plan.films.iter().find(|film| film.0.is_metal()).or(plan.films.first()).map(|film| film.1 * 1e-3);
    if let Some(thickness) = anchor.filter(|thickness| *thickness > dx) {
        dx = thickness / (thickness / dx).ceil();
    }
    let k0 = TAU / wavelength;
    let local = wavelength / stack.incident;
    let waist = 3.0 * local;
    let tall = |left: f64| (left * angle.tan() + 2.3 * waist / angle.cos()).max(2.4 * wavelength);
    let nearest = 4.5 * local;
    let depth = stack.thickness();
    let after = if plan.exit.is_metal() { 0.6 * wavelength } else { 4.0 * wavelength };
    let window = match shape {
        None => {
            let natural = nearest + depth + after;
            let right = depth + after + (2.3 * tall(nearest) - natural).clamp(0.0, 3.0 * wavelength);
            Window::new(nearest, right, tall(nearest))
        }
        Some(shape) => {
            let shown = 1.45 * waist / angle.cos();
            let width = (2.0 * shape * shown).max(nearest + depth + after);
            let before = if plan.exit.is_metal() { width - depth - after } else { 0.45 * (width - depth) };
            let highest = 22.0 * local - 2.3 * waist / angle.cos();
            let left = before.min(highest / angle.tan().max(1e-3)).max(nearest);
            let half_height = tall(left).max(0.5 * width / shape);
            Window { left, right: (width - left).max(depth + after), half_height, frame: Some(0.5 * width / shape) }
        }
    };
    let (grid, period) = grid_for(&window, dx, wavelength, densest.min(2.0), true)?;
    let mut faces = vec![0.0];
    for (_, thickness) in &stack.films {
        faces.push(faces[faces.len() - 1] + thickness);
    }
    let span = 6.0 * grid.ny as f64 * dx;
    let beam = Beam::gaussian(stack.incident * k0, angle, waist, span);
    let source = Source::beam(&grid, source_column(&grid), &beam, stack.incident, light.polarisation, rise(wavelength));
    let geometry = Geometry::Layers { axis: Axis::X, faces, materials: order };
    let path = travel(&grid, &geometry, &materials, wavelength, angle);
    let run = Plan::run_for(&grid, wavelength, period, path);
    let media = steady_media(&materials, wavelength, grid.dt)?;
    let frame = window.frame;
    let polarisation = light.polarisation;
    Ok((
        Plan { grid, geometry, materials, media, polarisation, wavelength, densest, source, run, frame },
        (stack, beam),
    ))
}

pub fn stack_field(
    stack: &Stack,
    k0: f64,
    beam: &Beam,
    polarisation: Polarisation,
    x: &[f64],
    y: &[f64],
) -> Vec<Complex64> {
    let waves: Vec<_> = beam
        .waves
        .iter()
        .map(|wave| {
            let response = stack.respond(k0, wave.ky, polarisation);
            (wave, x.iter().map(|x| response.field(*x) * wave.amplitude).collect::<Vec<_>>())
        })
        .collect();
    y.par_iter()
        .flat_map_iter(|y| {
            let mut line = vec![Complex64::new(0.0, 0.0); x.len()];
            for (wave, column) in &waves {
                let turn = Complex64::from_polar(1.0, wave.ky * y);
                line.iter_mut().zip(column).for_each(|(sum, value)| *sum += value * turn);
            }
            line
        })
        .collect()
}

pub fn exact_shares(plan: &Plan, stack: &Stack, beam: &Beam) -> (f64, f64) {
    let grid = &plan.grid;
    let k0 = TAU / plan.wavelength;
    let polarisation = plan.polarisation;
    let one = Complex64::new(1.0, 0.0);
    let weight = |permittivity: Complex64| if polarisation == Polarisation::S { one } else { permittivity };
    let inside = Complex64::new(stack.incident * stack.incident, 0.0);
    let start = grid.x(plan.source.column);
    let waves: Vec<_> = beam
        .waves
        .iter()
        .map(|wave| {
            let response = stack.respond(k0, wave.ky, polarisation);
            let back = response.r * Complex64::from_polar(wave.amplitude, -wave.kx * start);
            let kx = normal_wavenumber(stack.exit, k0, wave.ky);
            let onward = response.t * wave.amplitude;
            let here = Complex64::from_polar(wave.amplitude, wave.kx * start);
            let slope = wave.kx / weight(inside);
            (wave.ky, [back, back * slope, onward, onward * kx / weight(stack.exit), here, here * slope])
        })
        .collect();
    let (mut reflected, mut transmitted, mut incident) = (0.0, 0.0, 0.0);
    for j in grid.inner_rows() {
        let mut sums = [Complex64::new(0.0, 0.0); 6];
        for (ky, parts) in &waves {
            let turn = Complex64::from_polar(1.0, ky * grid.y(j));
            sums.iter_mut().zip(parts).for_each(|(sum, part)| *sum += part * turn);
        }
        reflected += (sums[0].conj() * sums[1]).re;
        transmitted += (sums[2].conj() * sums[3]).re;
        incident += (sums[4].conj() * sums[5]).re;
    }
    (reflected / incident, transmitted / incident)
}

pub fn stack_shares(plan: &Plan, phasors: &Phasors, depth: f64) -> (f64, f64) {
    let grid = &plan.grid;
    let rows = grid.inner_rows();
    let incident = plan.incident_power();
    let reflected = -phasors.power_right(plan.source.column - 3, rows.clone()) / incident;
    let transmitted = phasors.power_right(grid.column(depth) + 2, rows) / incident;
    (reflected, transmitted)
}

pub fn layers(plan: &StackPlan, light: &Light, angle: f64, task: &Job) -> Result<Solution, EngineError> {
    let (job, (stack, beam)) = affordable(light, |light| stack_plan(plan, light, angle, task.shape))?;
    let k0 = TAU / job.wavelength;
    let polarisation = light.polarisation;
    let ideal = stack.at_angle(k0, angle.to_radians(), polarisation);
    let (r, t) = exact_shares(&job, &stack, &beam);
    let (phasors, report, picture, movie) = job.record(task)?;
    let (seen_r, seen_t) = stack_shares(&job, &phasors, stack.thickness());
    let difference = job.difference(&phasors, |x, y| stack_field(&stack, k0, &beam, polarisation, x, y));
    let rows = vec![
        Row::new("reflected", Some(ideal.reflectance), Some(r), Some(seen_r)),
        Row::new("transmitted", Some(ideal.transmittance), Some(t), Some(seen_t)),
        Row::new("absorbed", Some(ideal.absorptance()), Some(1.0 - r - t), Some(1.0 - seen_r - seen_t)),
        Row::new("picture", None, Some(0.0), Some(difference)),
    ];
    Ok(Solution { report, picture, movie, rows, curves: Vec::new() })
}

#[derive(Clone, Copy, Debug)]
pub struct Slits {
    pub count: usize,
    pub width_nm: f64,
    pub spacing_nm: f64,
}

fn far_angles() -> Vec<f64> {
    (0..FAR_ANGLES).map(|n| PI * (n as f64 / (FAR_ANGLES - 1) as f64 - 0.5)).collect()
}

fn far_curve(phasors: &Phasors, column: usize, omega: f64, incident: f64) -> (Vec<f64>, Vec<f64>) {
    let angles = far_angles();
    let power = far_field(phasors, column, 1.0, omega, &angles).iter().map(|v| v / incident).collect();
    (angles, power)
}

fn open_plan(
    light: &Light,
    materials: &[&'static Material],
    geometry: &Geometry,
    window: Window,
    dx: f64,
    entry: &'static Material,
    (waist, angle): (f64, f64),
) -> Result<(Plan, Beam), EngineError> {
    let wavelength = light.wavelength_nm * 1e-3;
    let densest = index_of(materials, wavelength)?;
    let (grid, period) = grid_for(&window, dx, wavelength, densest.min(2.0), true)?;
    let index = entry.index(wavelength)?.re;
    let beam = Beam::gaussian(TAU / wavelength * index, angle, waist, 6.0 * grid.ny as f64 * dx);
    let source = Source::beam(&grid, source_column(&grid), &beam, index, light.polarisation, rise(wavelength));
    let path = travel(&grid, geometry, materials, wavelength, angle);
    let run = Plan::run_for(&grid, wavelength, period, path);
    let frame = window.frame;
    let media = steady_media(materials, wavelength, grid.dt)?;
    let polarisation = light.polarisation;
    let (geometry, materials) = (geometry.clone(), materials.to_vec());
    Ok((Plan { grid, geometry, materials, media, polarisation, wavelength, densest, source, run, frame }, beam))
}

fn in_degrees(angles: &[f64]) -> Vec<f64> {
    angles.iter().map(|angle| degrees(*angle)).collect()
}

pub fn slits(slits: &Slits, light: &Light, task: &Job) -> Result<Solution, EngineError> {
    let wavelength = light.check()?;
    let width = check_range("the slit width in nm", slits.width_nm, 100.0, 4000.0)? * 1e-3;
    let spacing = check_range("the slit spacing in nm", slits.spacing_nm, 200.0, 8000.0)? * 1e-3;
    check_range("the number of slits", slits.count as f64, 1.0, 6.0)?;
    if slits.count > 1 {
        check_range("the slit spacing in nm", slits.spacing_nm, slits.width_nm + 50.0, 8000.0)?;
    }
    let count = slits.count as f64;
    let reach = 0.5 * ((count - 1.0) * spacing + width);
    let waist = (1.6 * reach).max(2.0 * wavelength);
    let thickness = 0.25 * wavelength;
    let half_height = (1.7 * waist).max(reach + 4.0 * wavelength).max(6.0 * wavelength);
    let window = Window::new(2.0 * wavelength, 12.0 * wavelength, half_height)
        .fill(task.shape, (1.1 * waist).max(reach + 2.0 * wavelength));
    let materials = vec![Material::find("air")?, Material::find("conductor")?];
    let centres: Vec<f64> = (0..slits.count).map(|n| (n as f64 - 0.5 * (count - 1.0)) * spacing).collect();
    let mut shapes = vec![(Shape::Box { x: (0.0, thickness), y: (-1e3, 1e3) }, 1)];
    shapes
        .extend(centres.iter().map(|c| (Shape::Box { x: (0.0, thickness), y: (c - 0.5 * width, c + 0.5 * width) }, 0)));
    let geometry = Geometry::Shapes { background: 0, shapes };
    let air = Material::find("air")?;
    let (job, _) = affordable(light, |light| {
        let dx = wavelength / (1.2 * light.points);
        open_plan(light, &materials, &geometry, window, width / (width / dx).ceil(), air, (waist, 0.0))
    })?;
    let omega = TAU / wavelength;
    let (phasors, report, picture, movie) = job.record(task)?;
    let incident = job.incident_power();
    let column = job.grid.column(thickness) + 2;
    let (angles, power) = far_curve(&phasors, column, omega, incident);
    let through = phasors.power_right(column, job.grid.inner_rows()) / incident;
    let formula: Vec<f64> = angles
        .iter()
        .map(|angle| {
            let half = 0.5 * omega * width * angle.sin();
            let envelope = if half.abs() < 1e-9 { 1.0 } else { half.sin() / half };
            let sum: Complex64 = centres
                .iter()
                .map(|c| Complex64::from_polar((-(c / waist).powi(2)).exp(), -omega * c * angle.sin()))
                .sum();
            envelope * envelope * sum.norm_sqr()
        })
        .collect();
    let scale = power[highest(&power)] / formula[highest(&formula)];
    let mut rows = vec![Row::new("through", None, None, Some(through))];
    let step = angles[1] - angles[0];
    let nearest = |angle: f64| ((angle - angles[0]) / step).round() as usize;
    let extreme = |target: f64, window: f64, sign: f64, values: &[f64]| {
        let low = nearest((target - window).max(-1.5));
        let high = nearest((target + window).min(1.5));
        let slice: Vec<f64> = values[low..=high].iter().map(|v| sign * v).collect();
        let top = highest(&slice);
        (top > 0 && top + 1 < slice.len()).then(|| degrees(angles[0] + (low as f64 + refined_peak(&slice, top)) * step))
    };
    if slits.count == 1 {
        let sine = wavelength / width;
        if sine < 0.95 {
            let target = sine.asin();
            let seen = extreme(target, 0.35 * target, -1.0, &power);
            rows.push(Row::new("dark", Some(degrees(target)), None, seen).with_order(1));
        }
    } else {
        for order in 0..=3 {
            let sine = f64::from(order) * wavelength / spacing;
            let next = (f64::from(order) + 0.4) * wavelength / spacing;
            if next >= 1.0 {
                break;
            }
            let target = sine.asin();
            let seen = extreme(target, next.asin() - target, 1.0, &power);
            rows.push(Row::new("bright", Some(degrees(target)), None, seen).with_order(order));
        }
    }
    let x = in_degrees(&angles);
    let curves = vec![
        Curve { key: "simulated", x: x.clone(), y: power },
        Curve { key: "formula", x, y: formula.iter().map(|v| v * scale).collect() },
    ];
    Ok(Solution { report, picture, movie, rows, curves })
}

#[derive(Clone, Copy, Debug)]
pub struct Ridges {
    pub material: &'static Material,
    pub period_nm: f64,
    pub depth_nm: f64,
}

pub fn grating(ridges: &Ridges, light: &Light, task: &Job) -> Result<Solution, EngineError> {
    let wavelength = light.check()?;
    let period = check_range("the grating period in nm", ridges.period_nm, 300.0, 6000.0)? * 1e-3;
    let depth = check_range("the groove depth in nm", ridges.depth_nm, 0.0, 2000.0)? * 1e-3;
    if !ridges.material.is_transparent() {
        return Err(EngineError::AbsorbingSource(ridges.material.name));
    }
    let index = ridges.material.index(wavelength)?.re;
    let waist = (2.6 * period).max(4.0 * wavelength);
    let window =
        Window::new(3.0 * wavelength / index, depth + 11.0 * wavelength, 2.2 * waist).fill(task.shape, 1.2 * waist);
    let materials = vec![Material::find("air")?, ridges.material];
    let mut shapes = vec![(Shape::Box { x: (-1e3, 0.0), y: (-1e3, 1e3) }, 1)];
    let teeth = (1.4 * window.half_height / period).ceil() as i64 + 1;
    for n in -teeth..=teeth {
        let centre = n as f64 * period;
        shapes.push((Shape::Box { x: (-0.1, depth), y: (centre - 0.25 * period, centre + 0.25 * period) }, 1));
    }
    let geometry = Geometry::Shapes { background: 0, shapes };
    let (job, _) = affordable(light, |light| {
        let dx = wavelength / (index.max(1.2) * light.points);
        let dx = 0.25 * period / (0.25 * period / dx).ceil();
        open_plan(light, &materials, &geometry, window, dx, ridges.material, (waist, 0.0))
    })?;
    let omega = TAU / wavelength;
    let (phasors, report, picture, movie) = job.record(task)?;
    let incident = job.incident_power();
    let column = job.grid.column(depth) + 2;
    let (angles, power) = far_curve(&phasors, column, omega, incident);
    let reflected = -phasors.power_right(job.source.column - 3, job.grid.inner_rows()) / incident;
    let through = phasors.power_right(column, job.grid.inner_rows()) / incident;
    let mut rows =
        vec![Row::new("through", None, None, Some(through)), Row::new("reflected", None, None, Some(reflected))];
    let step = angles[1] - angles[0];
    let half_turn = PI * (index - 1.0) * depth / wavelength;
    let highest_order = (period / wavelength).floor() as i32;
    for order in 0..=highest_order.min(4) {
        let sine = f64::from(order) * wavelength / period;
        if sine > 0.99 {
            break;
        }
        let half = 0.5 * wavelength / period;
        let low = (sine - half).max(-1.0).asin();
        let high = (sine + half).min(1.0).asin();
        let inside: Vec<usize> = (0..angles.len()).filter(|n| angles[*n] >= low && angles[*n] <= high).collect();
        let values: Vec<f64> = inside.iter().map(|n| power[*n]).collect();
        let share = values.iter().sum::<f64>() * step;
        let mean = inside.iter().map(|n| power[*n] * angles[*n].sin()).sum::<f64>() * step / share;
        let thin = match order {
            0 => half_turn.cos().powi(2),
            _ if order % 2 == 0 => 0.0,
            _ => (2.0 * half_turn.sin() / (PI * f64::from(order))).powi(2),
        };
        let target = degrees(sine.asin());
        if share > 2e-3 {
            rows.push(Row::new("bright", Some(target), None, Some(degrees(mean.asin()))).with_order(order));
        }
        rows.push(Row::new("share", Some(thin), None, Some(share)).with_order(order));
    }
    let curves = vec![Curve { key: "simulated", x: in_degrees(&angles), y: power }];
    Ok(Solution { report, picture, movie, rows, curves })
}

#[derive(Clone, Copy, Debug)]
pub struct Glass {
    pub material: &'static Material,
    pub radius_um: f64,
    pub height_um: f64,
}

pub fn edge_ray(index: f64, radius: f64, thickness: f64, height: f64) -> Option<f64> {
    let enter = (height / radius).asin();
    let bend = (height / radius / index).asin() - enter;
    let offset = radius - 0.5 * thickness;
    let start = offset - radius * enter.cos();
    let turn = (height - start * bend.tan() - offset * bend.tan()) * bend.cos() / radius;
    let leave = turn.asin();
    let point = (radius * (leave + bend).cos() - offset, radius * (leave + bend).sin());
    let out = index * turn;
    if out.abs() >= 1.0 || turn.abs() >= 1.0 {
        return None;
    }
    let slope = (leave + bend - out.asin()).tan();
    (slope < 0.0).then_some(point.0 - point.1 / slope - 0.5 * thickness)
}

pub fn lens(glass: &Glass, light: &Light, task: &Job) -> Result<Solution, EngineError> {
    let wavelength = light.check()?;
    let height = check_range("the lens height in µm", glass.height_um, 2.0, 12.0)?;
    let radius = check_range("the radius of curvature in µm", glass.radius_um, 0.52 * height, 40.0)?;
    if !glass.material.is_transparent() {
        return Err(EngineError::AbsorbingSource(glass.material.name));
    }
    let index = glass.material.index(wavelength)?.re;
    let sag = radius - (radius * radius - 0.25 * height * height).sqrt();
    let thickness = 2.0 * sag;
    let focal = 1.0 / ((index - 1.0) * (2.0 / radius - (index - 1.0) * thickness / (index * radius * radius)));
    let back = focal * (1.0 - (index - 1.0) * thickness / (index * radius));
    let waist = 0.45 * height;
    let right = 0.5 * thickness + (1.8 * back).clamp(6.0 * wavelength, 16.0);
    let window = Window::new(0.5 * thickness + wavelength, right, 0.5 * height + 1.5 * wavelength)
        .fill(task.shape, 0.5 * height + 0.6 * wavelength);
    let materials = vec![Material::find("air")?, glass.material];
    let shape = Shape::Lens { x: 0.0, y: 0.0, radius, thickness, height };
    let geometry = Geometry::Shapes { background: 0, shapes: vec![(shape, 1)] };
    let air = Material::find("air")?;
    let (job, _) = affordable(light, |light| {
        open_plan(light, &materials, &geometry, window, wavelength / (index * light.points), air, (waist, 0.0))
    })?;
    let (phasors, report, picture, movie) = job.record(task)?;
    let grid = &job.grid;
    let axis = grid.row(0.0);
    let edge = 0.5 * thickness;
    let start = grid.column(edge) + 1;
    let end = grid.nx - grid.pml - 2;
    let along: Vec<f64> = (start..end).map(|i| phasors.at(i, axis).norm_sqr()).collect();
    let peak = highest(&along);
    let focus = grid.x(start) + refined_peak(&along, peak) * grid.dx - edge;
    let rows_inside: Vec<usize> = grid.inner_rows().collect();
    let cut: Vec<f64> = rows_inside.iter().map(|&j| phasors.at(start + peak, j).norm_sqr()).collect();
    let spot = width_at_half(&cut, axis - rows_inside[0]).map(|cells| cells * grid.dx * 1e3);
    let edge_focus = edge_ray(index, radius, thickness, 0.48 * height);
    let numerical = (0.5 * height).atan2(focal).sin();
    let limit = 0.443 * wavelength / numerical * 1e3;
    let rows = vec![
        Row::new("focus", Some(back), None, Some(focus)),
        Row::new("edge_ray", edge_focus, None, None),
        Row::new("spot", Some(limit), None, spot),
        Row::new("gain", None, None, Some(along[peak])),
    ];
    let curves = vec![
        Curve { key: "axis", x: (start..end).map(|i| grid.x(i) - edge).collect(), y: along },
        Curve { key: "across", x: rows_inside.iter().map(|&j| grid.y(j)).collect(), y: cut },
    ];
    Ok(Solution { report, picture, movie, rows, curves })
}

#[derive(Clone, Copy, Debug)]
pub struct Guide {
    pub core: &'static Material,
    pub cladding: &'static Material,
    pub width_nm: f64,
    pub order: usize,
    pub gap_nm: Option<f64>,
}

impl Guide {
    pub fn slab(&self, wavelength: f64, polarisation: Polarisation) -> Result<Slab, EngineError> {
        for material in [self.core, self.cladding] {
            if material.permittivity(wavelength)?.im > 1e-3 || material.is_conductor() {
                return Err(EngineError::AbsorbingSource(material.name));
            }
        }
        Ok(Slab {
            core: self.core.index(wavelength)?.re,
            cladding: self.cladding.index(wavelength)?.re,
            width: check_range("the guide width in nm", self.width_nm, 80.0, 3000.0)? * 1e-3,
            k0: TAU / wavelength,
            polarisation,
        })
    }
}

pub fn guide(guide: &Guide, light: &Light, task: &Job) -> Result<Solution, EngineError> {
    let wavelength = light.check()?;
    let polarisation = light.polarisation;
    let slab = guide.slab(wavelength, polarisation)?;
    let mode = slab.mode(guide.order)?;
    let gap = guide.gap_nm.map(|gap| check_range("the gap in nm", gap, 20.0, 3000.0)).transpose()?.map(|g| g * 1e-3);
    let pair = gap.map(|gap| slab.pair(gap)).transpose()?;
    let hop = pair.and_then(|(even, odd)| odd.map(|odd| coupling_length(even, odd, slab.k0)));
    let tail = (5.0 * mode.decay_length()).clamp(0.6 * wavelength, 3.0 * wavelength);
    let body = gap.map_or(slab.width, |gap| 2.0 * slab.width + gap);
    let length = match (gap, hop) {
        (Some(_), Some(hop)) => (2.2 * hop).clamp(10.0 * wavelength, 80.0 * wavelength / slab.core),
        (Some(_), None) => 20.0 * wavelength,
        _ => 14.0 * wavelength,
    };
    let half_height = (0.5 * body + tail).max(if gap.is_some() { 1.6 } else { 2.6 } * wavelength);
    let window = Window::new(0.0, length, half_height);
    let window = if gap.is_some() { window } else { window.fill(task.shape, half_height) };
    let frame = window.frame;
    let materials = vec![guide.cladding, guide.core];
    let (faces, order) = match gap {
        Some(gap) => {
            let (near, far) = (0.5 * gap, 0.5 * gap + slab.width);
            (vec![-far, -near, near, far], vec![0, 1, 0, 1, 0])
        }
        None => (vec![-0.5 * slab.width, 0.5 * slab.width], vec![0, 1, 0]),
    };
    let geometry = Geometry::Layers { axis: Axis::Y, faces, materials: order };
    let offset = gap.map_or(0.0, |gap| -0.5 * (gap + slab.width));
    let (job, ()) = affordable(light, |light| {
        let dx = wavelength / (slab.core * light.points);
        let dx = slab.width / (slab.width / dx).ceil();
        let (grid, period) = grid_for(&window, dx, wavelength, slab.cladding, false)?;
        let column = source_column(&grid);
        let media = steady_media(&materials, wavelength, grid.dt)?;
        let permittivity = |j: usize| {
            let blend = geometry.blend(grid.x(column), grid.y(j), grid.dx, |m| media[m].background);
            1.0 / blend.parts.iter().map(|(m, share)| share / media[*m].background).sum::<f64>()
        };
        let source = Source::mode(&grid, column, &mode, offset, slab.k0, polarisation, permittivity, rise(wavelength));
        let run = Plan::run_for(&grid, wavelength, period, slab.core * 1.15);
        let (geometry, materials) = (geometry.clone(), materials.clone());
        let plan =
            Plan { grid, geometry, materials, media, polarisation, wavelength, densest: slab.core, source, run, frame };
        Ok((plan, ()))
    })?;
    let grid = &job.grid;
    let column = job.source.column;
    let (phasors, report, picture, movie) = job.record(task)?;
    let first = grid.column(grid.x(column) + 1.5 * wavelength);
    let columns: Vec<usize> = (first..grid.nx - grid.pml - 4).collect();
    let project = |i: usize, centre: f64| -> Complex64 {
        grid.inner_rows().map(|j| phasors.at(i, j) * mode.profile(grid.y(j) - centre)).sum()
    };
    let norm: f64 = grid.inner_rows().map(|j| mode.profile(grid.y(j) - offset).powi(2)).sum();
    let near: Vec<Complex64> = columns.iter().map(|&i| project(i, offset) / norm).collect();
    let x: Vec<f64> = columns.iter().map(|&i| grid.x(i) - grid.x(column)).collect();
    let strength = |values: &[Complex64]| values.iter().map(|v| v.norm_sqr()).collect::<Vec<f64>>();
    if let Some((even, odd)) = pair {
        let far: Vec<Complex64> = columns.iter().map(|&i| project(i, -offset) / norm).collect();
        let join = |sign: f64| near.iter().zip(&far).map(|(a, b)| a + sign * b).collect::<Vec<_>>();
        let seen_even = phase_slope(&join(1.0), grid.dx) / slab.k0;
        let seen_odd = phase_slope(&join(-1.0), grid.dx) / slab.k0;
        let mut rows = vec![Row::new("even", Some(even), Some(even), Some(seen_even))];
        if let (Some(odd), Some(hop)) = (odd, hop) {
            rows.push(Row::new("odd", Some(odd), Some(odd), Some(seen_odd)));
            let seen = coupling_length(seen_even, seen_odd, slab.k0);
            rows.push(Row::new("hop", Some(hop), Some(hop), Some(seen)));
        }
        let (first, second) = (strength(&near), strength(&far));
        let total: Vec<f64> = first.iter().zip(&second).map(|(a, b)| a + b).collect();
        let part = |values: &[f64]| values.iter().zip(&total).map(|(v, t)| v / t).collect::<Vec<f64>>();
        let theory = |x: &f64| hop.map_or(0.0, |hop| (0.5 * PI * x / hop).sin().powi(2));
        let curves = vec![
            Curve { key: "first", x: x.clone(), y: part(&first) },
            Curve { key: "second", x: x.clone(), y: part(&second) },
            Curve { key: "formula", x: x.clone(), y: x.iter().map(theory).collect() },
        ];
        return Ok(Solution { report, picture, movie, rows, curves });
    }
    let seen = phase_slope(&near, grid.dx) / slab.k0;
    let middle = columns[columns.len() / 2];
    let cut: Vec<f64> = grid.inner_rows().map(|j| phasors.at(middle, j).norm_sqr()).collect();
    let y: Vec<f64> = grid.inner_rows().map(|j| grid.y(j)).collect();
    let expected: Vec<f64> = y.iter().map(|y| mode.profile(*y).powi(2)).collect();
    let top = cut[highest(&cut)] / expected[highest(&expected)];
    let inside = |values: &[f64]| {
        let core: f64 = values.iter().zip(&y).filter(|(_, y)| y.abs() <= 0.5 * slab.width).map(|(v, _)| v).sum();
        core / values.iter().sum::<f64>()
    };
    let (shown, wanted) = (inside(&cut), inside(&expected));
    let rows = vec![
        Row::new("mode_index", Some(mode.index), Some(mode.index), Some(seen)),
        Row::new("inside", Some(wanted), Some(wanted), Some(shown)),
        Row::new("tail", Some(mode.decay_length() * 1e3), None, None),
        Row::new("modes", Some(slab.mode_count() as f64), None, None),
    ];
    let curves = vec![
        Curve { key: "simulated", x: y.clone(), y: cut },
        Curve { key: "formula", x: y, y: expected.iter().map(|v| v * top).collect() },
    ];
    Ok(Solution { report, picture, movie, rows, curves })
}

#[derive(Clone, Copy, Debug)]
pub struct Rod {
    pub material: &'static Material,
    pub radius_nm: f64,
}

pub fn cylinder(rod: &Rod, light: &Light, task: &Job) -> Result<Solution, EngineError> {
    let (job, (exact, beam)) = affordable(light, |light| cylinder_plan(rod, light, task.shape))?;
    let radius = rod.radius_nm * 1e-3;
    let (phasors, report, picture, movie) = job.record(task)?;
    let lit = exact.lit_by(&beam);
    let difference = job.difference(&phasors, |x, y| cylinder_field(&lit, &beam, x, y));
    let grid = &job.grid;
    let reach = radius + 0.3 * job.wavelength;
    let (left, right) = (grid.column(-reach), grid.column(reach));
    let (low, high) = (grid.row(-reach), grid.row(reach));
    let incident = job.incident_power();
    let absorbed = -phasors.power_out((left, right), (low, high)) / incident;
    let theory = lit.absorbed_power() / incident;
    let rows = vec![
        Row::new("picture", None, Some(0.0), Some(difference)),
        Row::new("absorbed", None, Some(theory), Some(absorbed)),
        Row::new("scattering", Some(exact.scattering_efficiency()), None, None),
        Row::new("absorption", Some(exact.absorption_efficiency()), None, None),
    ];
    let angles: Vec<f64> = (0..=360).map(|n| f64::from(n - 180).to_radians()).collect();
    let circle = 1.25 * radius + 0.1 * job.wavelength;
    let sample = |angle: &f64| {
        let (x, y) = (circle * angle.cos(), circle * angle.sin());
        let (u, v) = ((x - grid.x0) / grid.dx, (y - grid.y0) / grid.dx);
        let (i, j) = (u as usize, v as usize);
        let (a, b) = (u - i as f64, v - j as f64);
        let value = phasors.at(i, j) * (1.0 - a) * (1.0 - b)
            + phasors.at(i + 1, j) * a * (1.0 - b)
            + phasors.at(i, j + 1) * (1.0 - a) * b
            + phasors.at(i + 1, j + 1) * a * b;
        value.norm_sqr()
    };
    let expected = |angle: &f64| lit.total(&beam, circle * angle.cos(), circle * angle.sin()).norm_sqr();
    let curves = vec![
        Curve { key: "simulated", x: in_degrees(&angles), y: angles.iter().map(sample).collect() },
        Curve { key: "formula", x: in_degrees(&angles), y: angles.iter().map(expected).collect() },
    ];
    Ok(Solution { report, picture, movie, rows, curves })
}

pub fn cylinder_field(lit: &crate::cylinder::CylinderField, beam: &Beam, x: &[f64], y: &[f64]) -> Vec<Complex64> {
    y.par_iter().flat_map_iter(|y| x.iter().map(move |x| lit.total(beam, *x, *y))).collect()
}

pub fn cylinder_plan(rod: &Rod, light: &Light, shape: Option<f64>) -> Result<(Plan, (Cylinder, Beam)), EngineError> {
    let wavelength = light.check()?;
    let radius = check_range("the radius in nm", rod.radius_nm, 30.0, 3000.0)? * 1e-3;
    let permittivity = rod.material.permittivity(wavelength)?;
    if rod.material.is_conductor() {
        return Err(EngineError::AbsorbingSource(rod.material.name));
    }
    let metal = rod.material.is_metal();
    let around = if metal { 1.1 } else { 3.5 } * wavelength;
    let waist = (1.5 * radius).max(2.0 * wavelength).min(1.2 * radius + 1.5 * wavelength);
    let half_height = (radius + around).max(1.9 * waist);
    let window = Window::new(radius + 0.6 * around, radius + 1.6 * around, half_height)
        .fill(shape, (radius + 0.4 * around).max(1.2 * waist));
    let materials = vec![Material::find("air")?, rod.material];
    let shapes = vec![(Shape::Disc { x: 0.0, y: 0.0, radius }, 1)];
    let geometry = Geometry::Shapes { background: 0, shapes };
    let mut dx = wavelength / (permittivity.sqrt().re.max(1.0) * light.points);
    if metal {
        let finest = if light.polarisation == Polarisation::S { 0.12 } else { 0.08 };
        dx = (finest / light.points).max(radius / 80.0).min(0.16 / light.points);
    }
    let (job, beam) = open_plan(light, &materials, &geometry, window, dx, Material::find("air")?, (waist, 0.0))?;
    let exact = Cylinder::new(TAU / wavelength, radius, permittivity, light.polarisation);
    Ok((job, (exact, beam)))
}

#[derive(Clone, Copy, Debug)]
pub struct Flash {
    pub material: &'static Material,
    pub length_um: f64,
    pub duration_fs: f64,
}

pub fn exact_delay(flash: &Flash, wavelength: f64) -> Result<f64, EngineError> {
    let width = flash.duration_fs * LIGHT_UM_PER_FS / (2.0 * 2f64.ln()).sqrt();
    let omega = TAU / wavelength;
    let transfer = |omega: f64| -> Result<Complex64, EngineError> {
        let permittivity = flash.material.permittivity(TAU / omega)?;
        let one = Complex64::new(1.0, 0.0);
        let stack = Stack { incident: 1.0, films: vec![(permittivity, flash.length_um)], exit: one };
        Ok(stack.respond(omega, 0.0, Polarisation::S).t)
    };
    let (low, high) = flash.material.range_um;
    let (mut top, mut bottom) = (0.0, 0.0);
    let steps = 4000;
    let reach = 5.0 / width;
    let step = 1e-4 / flash.length_um;
    for n in 0..=steps {
        let at = omega + reach * (2.0 * f64::from(n) / f64::from(steps) - 1.0);
        if at <= TAU / high * 1.001 || at >= TAU / low * 0.999 {
            continue;
        }
        let (before, after) = (transfer(at - step)?, transfer(at + step)?);
        let share = (-0.5 * (width * (at - omega)).powi(2)).exp() * transfer(at)?.norm_sqr();
        top += share * (after * before.conj()).arg() / (2.0 * step);
        bottom += share;
    }
    Ok(top / bottom - flash.length_um)
}

fn flat_delay(job: &Plan, length: f64, polarisation: Polarisation) -> f64 {
    let grid = Grid { ny: 4, periodic: true, ..job.grid };
    let beam = Beam::plane(TAU / job.wavelength);
    let source = Source::beam(&grid, source_column(&grid), &beam, 1.0, polarisation, job.source.envelope);
    let column = grid.column(length + 0.5 * job.wavelength);
    let steps = job.run.period + (6.0 * job.densest * length / grid.dt) as usize;
    let arrival = |block: usize| {
        let geometry = Geometry::Layers { axis: Axis::X, faces: vec![0.0, length], materials: vec![0, block, 0] };
        let setup = Setup { grid, geometry: &geometry, media: &job.media };
        let mut solver: Solver = Solver::new(&setup, polarisation, Some(source.clone()));
        solver.listen(column, 1);
        solver.advance(steps);
        let (mut top, mut total) = (0.0, 0.0);
        for (step, value) in solver.heard(1).iter().enumerate() {
            top += (step + 1) as f64 * grid.dt * value * value;
            total += value * value;
        }
        top / total
    };
    let (slow, free) = rayon::join(|| arrival(1), || arrival(0));
    slow - free
}

pub fn pulse(flash: &Flash, light: &Light, task: &Job) -> Result<Solution, EngineError> {
    let started = Instant::now();
    let wavelength = light.check()?;
    let length = check_range("the block length in µm", flash.length_um, 1.0, 10.0)?;
    let duration = check_range("the pulse duration in fs", flash.duration_fs, 4.0, 30.0)?;
    let material = flash.material;
    let index = material.index(wavelength)?.re;
    let group = material.group_index(wavelength)?;
    let theory = exact_delay(flash, wavelength)?;
    let width = duration * LIGHT_UM_PER_FS / (2.0 * 2f64.ln()).sqrt();
    let centre = 3.2 * width;
    let dx = wavelength / (index * light.points);
    let half_height = 0.27 * length + 3.4 * wavelength;
    let window =
        Window::new(1.5 * wavelength, length + 3.0 * wavelength, half_height).fill(task.shape, 0.6 * half_height);
    let (half_height, frame) = (window.half_height, window.frame);
    let (mut grid, _) = grid_for(&window, dx, wavelength, 1.0, true)?;
    let materials = vec![Material::find("air")?, material];
    let media = materials.iter().map(|material| Medium::for_pulse(material)).collect::<Result<Vec<_>, _>>()?;
    grid.dt = stable_courant(&media, dx, 0.6) * dx;
    let geometry =
        Geometry::Shapes { background: 0, shapes: vec![(Shape::Box { x: (0.0, length), y: (-1e3, 0.0) }, 1)] };
    let beam = Beam::gaussian(TAU / wavelength, 0.0, 1.35 * half_height, 8.0 * half_height);
    let envelope = Envelope::Pulse { centre, width };
    let source = Source::beam(&grid, source_column(&grid), &beam, 1.0, light.polarisation, envelope);
    let across = grid.nx as f64 * dx;
    let steps = ((centre + 3.2 * width + across + (group - 1.0) * length) / grid.dt).ceil() as usize;
    let run = Run { period: steps, least: 1, most: 1, tolerance: 1.0 };
    let polarisation = light.polarisation;
    let job = Plan { grid, geometry, materials, media, polarisation, wavelength, densest: index, source, run, frame };
    job.sketch(task)?;
    let mut solver = job.solver();
    task.monitor.prepared();
    let every = steps.div_ceil(MOVIE_FRAMES);
    let mut camera = Camera::new(&job, every);
    let column = grid.column(length + 0.5 * wavelength);
    let rows = [grid.row(0.5 * half_height), grid.row(-0.5 * half_height)];
    rows.iter().for_each(|row| solver.listen(column, *row));
    while solver.step < steps {
        solver.advance(every.min(steps - solver.step));
        camera.look(&solver, MOVIE_FRAMES);
        task.monitor.advance(solver.step, steps)?;
    }
    task.monitor.solved();
    let traces = rows.map(|row| solver.heard(row));
    let seen = flat_delay(&job, length, light.polarisation);
    let in_fs = |delay: f64| delay / LIGHT_UM_PER_FS;
    let rows = vec![
        Row::new("delay", Some(in_fs(length * (group - 1.0))), Some(in_fs(theory)), Some(in_fs(seen))),
        Row::new("group_index", Some(group), Some(1.0 + theory / length), Some(1.0 + seen / length)),
        Row::new("phase_index", Some(index), None, None),
    ];
    let every = (steps / 900).max(1);
    let x: Vec<f64> = (0..steps).step_by(every).map(|n| in_fs((n + 1) as f64 * grid.dt)).collect();
    let trace = |values: &[f64]| values.iter().step_by(every).copied().collect::<Vec<f64>>();
    let curves = vec![
        Curve { key: "free", x: x.clone(), y: trace(&traces[0]) },
        Curve { key: "slowed", x, y: trace(&traces[1]) },
    ];
    let settled = Settled { periods: 0, change: 0.0, converged: true };
    let zero = Phasors {
        grid,
        sign: solver.sign,
        out: solver.out.iter().map(|v| Complex64::new(f64::from(*v), 0.0)).collect(),
        along_x: Vec::new(),
        along_y: Vec::new(),
    };
    let report = job.report(&solver, settled, started);
    Ok(Solution { report, picture: job.picture(Some(&zero)), movie: camera.movie(), rows, curves })
}

const BENCH_POINTS: f64 = 18.0;
const BENCH_TOLERANCE: f64 = 4e-3;
const MOST_BENCH_WORK: f64 = 4e9;
const LONGEST_BENCH: f64 = 1.3 * BENCH_LENGTH;
const TALLEST_BENCH: f64 = 1.25 * BENCH_HALF;

pub fn bench(bench: &Bench, light: &Light, task: &Job) -> Result<Solution, EngineError> {
    let wavelength = light.check()?;
    bench.check()?;
    let (geometry, materials) = bench.geometry();
    let densest = index_of(&materials, wavelength)?;
    let air = Material::find("air")?;
    let right = task.shape.map_or(BENCH_LENGTH, |shape| (2.0 * BENCH_HALF * shape).clamp(BENCH_LENGTH, LONGEST_BENCH));
    let half_height = task.shape.map_or(BENCH_HALF, |shape| (0.5 * right / shape).clamp(BENCH_HALF, TALLEST_BENCH));
    let window = Window::new(0.0, right, half_height);
    let most = if light.points > FINE_POINTS { MOST_FINE_WORK } else { MOST_BENCH_WORK };
    let asked = Light { points: light.points.min(BENCH_POINTS), ..*light };
    let (mut job, _) = within(&asked, most, |light| {
        let dx = wavelength / (densest.max(1.2) * light.points);
        open_plan(light, &materials, &geometry, window, dx, air, (bench.waist(), bench.angle))
    })?;
    job.run.tolerance = BENCH_TOLERANCE;
    let paths = bench.trace(light.wavelength_nm, light.polarisation, 201, true)?;
    let rays = bench.read(&paths);
    let (phasors, report, picture, movie) = job.record(task)?;
    let grid = &job.grid;
    let last = grid.nx - grid.pml - 3;
    let rows: Vec<usize> = grid.inner_rows().collect();
    let incident = job.incident_power();
    let through = phasors.power_right(last, grid.inner_rows()) / incident;
    let omega = TAU / wavelength;
    let (angles, power) = far_curve(&phasors, last, omega, incident);
    let total: f64 = power.iter().sum();
    let sine = power.iter().zip(&angles).map(|(p, angle)| p * angle.sin()).sum::<f64>() / total;
    let brightness = |i: usize| rows.iter().map(|&j| phasors.at(i, j).norm_sqr()).fold(0.0, f64::max);
    let first = grid.column(bench.end() + 0.3).min(last - 1);
    let along: Vec<f64> = (first..last).map(brightness).collect();
    let peak = highest(&along);
    let inside = rays.focus.is_some_and(|x| x < BENCH_LENGTH) && peak > 0 && peak + 1 < along.len();
    let seen = inside.then(|| grid.x(first) + refined_peak(&along, peak) * grid.dx);
    let spot = if inside {
        let cut: Vec<f64> = rows.iter().map(|&j| phasors.at(first + peak, j).norm_sqr()).collect();
        width_at_half(&cut, highest(&cut)).map(|cells| cells * grid.dx * 1e3)
    } else {
        None
    };
    let mut found = vec![
        Row::new("bench_focus", bench.paraxial(light.wavelength_nm)?, rays.focus, seen),
        Row::new("direction", None, rays.direction, (rays.aside < 0.02).then(|| degrees(sine.asin()))),
        Row::new("leaves", None, Some(rays.through), Some(through)),
    ];
    if bench.pieces.is_empty() {
        found.remove(0);
    }
    if spot.is_some() {
        found.push(Row::new("spot", None, None, spot));
    }
    let curves = vec![Curve { key: "axis", x: (first..last).map(|i| grid.x(i)).collect(), y: along }];
    Ok(Solution { report, picture, movie, rows: found, curves })
}
