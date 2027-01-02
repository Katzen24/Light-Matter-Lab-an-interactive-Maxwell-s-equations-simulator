use std::collections::HashMap;
use std::f64::consts::TAU;

use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

use crate::barrier::{self, Barrier, Insulator, CHIPS, INSULATORS, MEASURED};
use crate::error::{check_range, EngineError};
use crate::films::{brewster_angle, critical_angle, decay_constant, Polarisation};
use crate::job::Job;
use crate::materials::{Material, LONGEST_NM, MATERIALS, SHORTEST_NM};
use crate::optics::{self, Bench, Kind, Lamp, Path, Piece, Reading};
use crate::packet::Electron;
use crate::scenes::{self, Flash, Glass, Guide, Light, Ridges, Rod, Slits, Solution, StackPlan};
use crate::validation;

type Payload<'py> = (Bound<'py, PyDict>, Bound<'py, PyBytes>);
type Films = Vec<(String, f64)>;
type Pieces = Vec<(String, String, f64, f64, f64, f64, f64)>;

create_exception!(light_engine, Stopped, PyException);

const CURVE_POINTS: usize = 361;

impl From<EngineError> for PyErr {
    fn from(error: EngineError) -> Self {
        PyValueError::new_err(error.to_string())
    }
}

fn polarisation(name: &str) -> Result<Polarisation, EngineError> {
    match name {
        "s" => Ok(Polarisation::S),
        "p" => Ok(Polarisation::P),
        _ => Err(EngineError::UnknownOption { kind: "polarisation", value: name.to_owned() }),
    }
}

fn plan(incident: &str, films: &Films, exit: &str) -> Result<StackPlan, EngineError> {
    let films = films.iter().map(|(key, nm)| Ok((Material::find(key)?, *nm))).collect::<Result<Vec<_>, _>>()?;
    Ok(StackPlan { incident: Material::find(incident)?, films, exit: Material::find(exit)? })
}

struct Request {
    numbers: HashMap<String, f64>,
    words: HashMap<String, String>,
    films: Films,
}

impl Request {
    fn number(&self, key: &str) -> Result<f64, EngineError> {
        self.numbers
            .get(key)
            .copied()
            .ok_or_else(|| EngineError::UnknownOption { kind: "request without the number", value: key.to_owned() })
    }

    fn word(&self, key: &str) -> Result<&str, EngineError> {
        self.words
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| EngineError::UnknownOption { kind: "request without the word", value: key.to_owned() })
    }

    fn material(&self, key: &str) -> Result<&'static Material, EngineError> {
        Material::find(self.word(key)?)
    }

    fn solve(&self, scene: &str, job: &Job) -> Result<Solution, EngineError> {
        let light = Light {
            wavelength_nm: self.number("wavelength")?,
            polarisation: polarisation(self.word("polarisation")?)?,
            points: self.number("points")?,
        };
        match scene {
            "layers" | "prisms" => {
                let plan = plan(self.word("incident")?, &self.films, self.word("exit")?)?;
                scenes::layers(&plan, &light, self.number("angle")?, job)
            }
            "slits" => {
                let slits = Slits {
                    count: self.number("count")? as usize,
                    width_nm: self.number("width")?,
                    spacing_nm: self.number("spacing")?,
                };
                scenes::slits(&slits, &light, job)
            }
            "grating" => {
                let ridges = Ridges {
                    material: self.material("material")?,
                    period_nm: self.number("period")?,
                    depth_nm: self.number("depth")?,
                };
                scenes::grating(&ridges, &light, job)
            }
            "lens" => {
                let glass = Glass {
                    material: self.material("material")?,
                    radius_um: self.number("curvature")?,
                    height_um: self.number("aperture")?,
                };
                scenes::lens(&glass, &light, job)
            }
            "guide" | "guides" => {
                let guide = Guide {
                    core: self.material("core")?,
                    cladding: self.material("cladding")?,
                    width_nm: self.number("core_width")?,
                    order: self.numbers.get("order").map_or(0, |order| *order as usize),
                    gap_nm: if scene == "guides" { Some(self.number("gap")?) } else { None },
                };
                scenes::guide(&guide, &light, job)
            }
            "cylinder" => {
                let rod = Rod { material: self.material("material")?, radius_nm: self.number("radius")? };
                scenes::cylinder(&rod, &light, job)
            }
            "pulse" => {
                let flash = Flash {
                    material: self.material("material")?,
                    length_um: self.number("length")?,
                    duration_fs: self.number("duration")?,
                };
                scenes::pulse(&flash, &light, job)
            }
            _ => Err(EngineError::UnknownOption { kind: "scene", value: scene.to_owned() }),
        }
    }
}

#[pyclass(name = "Solution", frozen)]
struct PySolution {
    inner: Solution,
}

fn floats(values: &[f32]) -> impl Iterator<Item = u8> + '_ {
    values.iter().flat_map(|value| value.to_le_bytes())
}

#[pymethods]
impl PySolution {
    fn field<'py>(&self, py: Python<'py>) -> PyResult<Payload<'py>> {
        let picture = &self.inner.picture;
        let meta = PyDict::new(py);
        meta.set_item("width", picture.width)?;
        meta.set_item("height", picture.height)?;
        meta.set_item("x0", picture.x0)?;
        meta.set_item("y0", picture.y0)?;
        meta.set_item("spacing", picture.spacing)?;
        let legend: Vec<_> = picture.legend.iter().map(|(key, index)| (*key, index.re, index.im)).collect();
        meta.set_item("materials", legend)?;
        let size = picture.re.len();
        meta.set_item("layout", vec![("re", "f32", size), ("im", "f32", size), ("material", "u32", size)])?;
        meta.set_item("rows", self.rows(py)?)?;
        meta.set_item("curves", self.curves(py)?)?;
        meta.set_item("report", self.report(py)?)?;
        let mut bytes = Vec::with_capacity(12 * size);
        bytes.extend(floats(&picture.re));
        bytes.extend(floats(&picture.im));
        bytes.extend(picture.material.iter().flat_map(|value| value.to_le_bytes()));
        Ok((meta, PyBytes::new(py, &bytes)))
    }

    fn movie<'py>(&self, py: Python<'py>) -> PyResult<Payload<'py>> {
        let movie = &self.inner.movie;
        let meta = PyDict::new(py);
        meta.set_item("width", movie.width)?;
        meta.set_item("height", movie.height)?;
        meta.set_item("times", &movie.times_fs)?;
        meta.set_item("peak", movie.peak)?;
        meta.set_item("layout", vec![("frames", "u8", movie.frames.len())])?;
        Ok((meta, PyBytes::new(py, &movie.frames)))
    }

    fn rows<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyDict>>> {
        let row = |row: &scenes::Row| {
            let entry = PyDict::new(py);
            entry.set_item("key", row.key)?;
            entry.set_item("order", row.order)?;
            entry.set_item("ideal", row.ideal)?;
            entry.set_item("exact", row.exact)?;
            entry.set_item("simulated", row.simulated)?;
            Ok(entry)
        };
        self.inner.rows.iter().map(row).collect()
    }

    fn curves<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let entry = PyDict::new(py);
        for curve in &self.inner.curves {
            entry.set_item(curve.key, (&curve.x, &curve.y))?;
        }
        Ok(entry)
    }

    fn report<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let report = &self.inner.report;
        let entry = PyDict::new(py);
        entry.set_item("cells_x", report.cells_x)?;
        entry.set_item("cells_y", report.cells_y)?;
        entry.set_item("cell_nm", report.cell_nm)?;
        entry.set_item("step_as", report.step_as)?;
        entry.set_item("steps", report.steps)?;
        entry.set_item("courant", report.courant)?;
        entry.set_item("points", report.points)?;
        entry.set_item("periods", report.periods)?;
        entry.set_item("change", report.change)?;
        entry.set_item("converged", report.converged)?;
        entry.set_item("phase_error", report.phase_error)?;
        entry.set_item("seconds", report.seconds)?;
        Ok(entry)
    }
}

#[pyclass(name = "Task", frozen)]
struct PyTask {
    job: Job,
}

#[pymethods]
impl PyTask {
    #[new]
    #[pyo3(signature = (shape = None, sketch = false))]
    fn new(shape: Option<f64>, sketch: bool) -> PyResult<Self> {
        if let Some(shape) = shape {
            check_range("the shape of the window", shape, 0.4, 4.0)?;
        }
        Ok(Self { job: Job { shape, sketch, ..Job::default() } })
    }

    fn stop(&self) {
        self.job.monitor.stop();
    }

    fn progress(&self) -> (f64, u64, u64) {
        let progress = self.job.monitor.progress();
        (progress.share, progress.step, progress.expected)
    }

    fn solve(
        &self,
        py: Python<'_>,
        scene: &str,
        numbers: HashMap<String, f64>,
        words: HashMap<String, String>,
        films: Films,
    ) -> PyResult<PySolution> {
        let request = Request { numbers, words, films };
        self.run(py, || request.solve(scene, &self.job))
    }

    fn solve_bench(
        &self,
        py: Python<'_>,
        numbers: HashMap<String, f64>,
        words: HashMap<String, String>,
        pieces: Pieces,
    ) -> PyResult<PySolution> {
        let (bench, light) = bench_of(&numbers, &words, &pieces)?;
        self.run(py, || scenes::bench(&bench, &light, &self.job))
    }
}

impl PyTask {
    fn run(&self, py: Python<'_>, work: impl FnOnce() -> Result<Solution, EngineError> + Send) -> PyResult<PySolution> {
        let inner = match py.detach(work) {
            Err(EngineError::Stopped) => return Err(Stopped::new_err("the simulation was stopped")),
            Err(EngineError::OnlySketched) => {
                let picture = self.job.drawn().ok_or(EngineError::OnlySketched)?;
                Solution::drawing(picture)
            }
            found => found?,
        };
        self.job.monitor.finished();
        Ok(PySolution { inner })
    }
}

#[pyfunction]
fn stack_facts<'py>(
    py: Python<'py>,
    incident: &str,
    films: Films,
    exit: &str,
    wavelength: f64,
    angle: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let wavelength = check_range("the wavelength in nm", wavelength, SHORTEST_NM, LONGEST_NM)? * 1e-3;
    let angle = check_range("the angle in degrees", angle, 0.0, 89.9)?.to_radians();
    let stack = plan(incident, &films, exit)?.at(wavelength)?;
    let k0 = TAU / wavelength;
    let entry = PyDict::new(py);
    for (name, way) in [("s", Polarisation::S), ("p", Polarisation::P)] {
        let response = stack.at_angle(k0, angle, way);
        entry.set_item(name, (response.reflectance, response.transmittance, response.absorptance()))?;
    }
    let last = stack.exit.sqrt();
    let sine = stack.incident * angle.sin() / last.re;
    entry.set_item("incident_index", stack.incident)?;
    entry.set_item("exit_index", (last.re, last.im))?;
    entry.set_item(
        "film_indices",
        stack.films.iter().map(|film| film.0.sqrt()).map(|n| (n.re, n.im)).collect::<Vec<_>>(),
    )?;
    let clear = last.im < 1e-6;
    entry.set_item("refracted", (clear && sine <= 1.0).then(|| sine.asin().to_degrees()))?;
    entry.set_item("critical", critical_angle(stack.incident, last.re).filter(|_| clear).map(f64::to_degrees))?;
    entry.set_item("brewster", clear.then(|| brewster_angle(stack.incident, last.re).to_degrees()))?;
    let gap = stack.films.first().map_or(1.0, |film| film.0.sqrt().re);
    entry.set_item("gap_critical", critical_angle(stack.incident, gap).map(f64::to_degrees))?;
    entry.set_item("decay_nm", decay_constant(stack.incident, gap, angle, k0).map(|kappa| 1e3 / kappa))?;
    Ok(entry)
}

#[pyfunction]
fn stack_curves<'py>(
    py: Python<'py>,
    kind: &str,
    incident: &str,
    films: Films,
    exit: &str,
    wavelength: f64,
    angle: f64,
) -> PyResult<Bound<'py, PyDict>> {
    check_range("the wavelength in nm", wavelength, SHORTEST_NM, LONGEST_NM)?;
    let angle = check_range("the angle in degrees", angle, 0.0, 89.9)?;
    let mut plan = plan(incident, &films, exit)?;
    let mut low = SHORTEST_NM;
    let mut high: f64 = 1000.0;
    if wavelength > 980.0 {
        high = LONGEST_NM;
    }
    let used = [plan.incident, plan.exit];
    for material in used.into_iter().chain(plan.films.iter().map(|film| film.0)) {
        low = low.max(material.range_um.0 * 1e3 + 0.1);
        high = high.min(material.range_um.1 * 1e3 - 0.1);
    }
    let widest = plan.films.first().map_or(0.0, |film| (2.0 * film.1).clamp(1000.0, 5000.0));
    let at = |n: usize| n as f64 / (CURVE_POINTS - 1) as f64;
    let mut x = Vec::with_capacity(CURVE_POINTS);
    let mut values: [Vec<f64>; 4] = Default::default();
    for n in 0..CURVE_POINTS {
        let (mut nm, mut degrees) = (wavelength, angle);
        match kind {
            "wavelength" => {
                nm = low + (high - low) * at(n);
                x.push(nm);
            }
            "angle" => {
                degrees = 89.9 * at(n);
                x.push(degrees);
            }
            "gap" => {
                let Some(film) = plan.films.first_mut() else {
                    return Err(EngineError::UnknownOption { kind: "gap", value: "no film".to_owned() }.into());
                };
                film.1 = widest * at(n);
                x.push(film.1);
            }
            _ => return Err(EngineError::UnknownOption { kind: "curve", value: kind.to_owned() }.into()),
        }
        let stack = plan.at(nm * 1e-3)?;
        let k0 = TAU / (nm * 1e-3);
        for (place, way) in [Polarisation::S, Polarisation::P].into_iter().enumerate() {
            let response = stack.at_angle(k0, degrees.to_radians(), way);
            values[2 * place].push(response.reflectance);
            values[2 * place + 1].push(response.transmittance);
        }
    }
    let entry = PyDict::new(py);
    entry.set_item("x", x)?;
    for (name, line) in ["rs", "ts", "rp", "tp"].into_iter().zip(values) {
        entry.set_item(name, line)?;
    }
    Ok(entry)
}

#[pyfunction]
fn materials(py: Python<'_>) -> PyResult<Vec<Bound<'_, PyDict>>> {
    MATERIALS
        .iter()
        .map(|material| {
            let entry = PyDict::new(py);
            entry.set_item("key", material.key)?;
            entry.set_item("name", material.name)?;
            entry.set_item("source", material.source)?;
            entry.set_item("link", material.link)?;
            entry.set_item("range", (material.range_um.0 * 1e3, material.range_um.1 * 1e3))?;
            entry.set_item("transparent", material.is_transparent())?;
            entry.set_item("metal", material.is_metal())?;
            entry.set_item("ideal", material.is_conductor())?;
            Ok(entry)
        })
        .collect()
}

#[pyfunction]
fn index(material: &str, wavelength: f64) -> PyResult<(f64, f64)> {
    let value = Material::find(material)?.index(wavelength * 1e-3)?;
    Ok((value.re, value.im))
}

#[pyfunction]
fn validate(py: Python<'_>) -> PyResult<Vec<Bound<'_, PyDict>>> {
    let checks = py.detach(validation::run)?;
    checks
        .into_iter()
        .map(|check| {
            let entry = PyDict::new(py);
            entry.set_item("group", check.group)?;
            entry.set_item("name", check.name)?;
            entry.set_item("error", check.error)?;
            entry.set_item("limit", check.limit)?;
            entry.set_item("passes", check.passes())?;
            Ok(entry)
        })
        .collect()
}

fn bench_of(
    numbers: &HashMap<String, f64>,
    words: &HashMap<String, String>,
    pieces: &Pieces,
) -> PyResult<(Bench, Light)> {
    let request = Request { numbers: numbers.clone(), words: words.clone(), films: Vec::new() };
    let pieces = pieces
        .iter()
        .map(|(kind, material, x, y, height, form, tilt)| {
            Ok(Piece {
                kind: Kind::find(kind)?,
                material: Material::find(material)?,
                x: *x,
                y: *y,
                height: *height,
                form: *form,
                tilt: tilt.to_radians(),
            })
        })
        .collect::<Result<Vec<_>, EngineError>>()?;
    let lamp = match request.word("lamp")? {
        "parallel" => Lamp::Parallel,
        "point" => Lamp::Point,
        other => return Err(EngineError::UnknownOption { kind: "lamp", value: other.to_owned() }.into()),
    };
    let bench = Bench { pieces, lamp, width: request.number("beam")?, angle: request.number("angle")?.to_radians() };
    let light = Light {
        wavelength_nm: request.number("wavelength")?,
        polarisation: polarisation(request.word("polarisation")?)?,
        points: request.number("points")?,
    };
    Ok((bench, light))
}

fn path_entry<'py>(py: Python<'py>, path: &Path) -> PyResult<Bound<'py, PyDict>> {
    let entry = PyDict::new(py);
    let short = |value: f64| (value * 1e4).round() / 1e4;
    entry.set_item("wavelength", path.wavelength_nm)?;
    entry.set_item("main", path.main)?;
    entry.set_item("points", path.points.iter().map(|p| (short(p.0), short(p.1), short(p.2))).collect::<Vec<_>>())?;
    entry.set_item("power", &path.power)?;
    Ok(entry)
}

fn reading_entry<'py>(py: Python<'py>, reading: &Reading, wavelength: f64) -> PyResult<Bound<'py, PyDict>> {
    let entry = PyDict::new(py);
    entry.set_item("wavelength", wavelength)?;
    entry.set_item("focus", reading.focus)?;
    entry.set_item("direction", reading.direction)?;
    entry.set_item("through", reading.through)?;
    entry.set_item("aside", reading.aside)?;
    Ok(entry)
}

#[pyfunction]
#[pyo3(signature = (numbers, words, pieces, white, reflections, rays))]
fn trace_bench<'py>(
    py: Python<'py>,
    numbers: HashMap<String, f64>,
    words: HashMap<String, String>,
    pieces: Pieces,
    white: bool,
    reflections: bool,
    rays: usize,
) -> PyResult<Bound<'py, PyDict>> {
    let (bench, light) = bench_of(&numbers, &words, &pieces)?;
    check_range("the number of rays", rays as f64, 1.0, 61.0)?;
    let (low, high) = bench.range_nm();
    let colours = if white { optics::WHITE_NM.to_vec() } else { vec![light.wavelength_nm] };
    let (mut paths, mut readings) = (Vec::new(), Vec::new());
    for wavelength in colours {
        let found = bench.trace(wavelength, light.polarisation, rays, reflections)?;
        paths.extend(found.iter().map(|path| path_entry(py, path)).collect::<PyResult<Vec<_>>>()?);
        let fine = bench.trace(wavelength, light.polarisation, 201, true)?;
        let entry = reading_entry(py, &bench.read(&fine), wavelength)?;
        entry.set_item("paraxial", bench.paraxial(wavelength)?)?;
        readings.push(entry);
    }
    let sweep: Vec<f64> = (0..=32).map(|n| 400.0 + 10.0 * f64::from(n)).filter(|nm| *nm > low && *nm < high).collect();
    let curves = sweep
        .iter()
        .map(|nm| reading_entry(py, &bench.read(&bench.trace(*nm, light.polarisation, 101, false)?), *nm))
        .collect::<PyResult<Vec<_>>>()?;
    let answer = PyDict::new(py);
    answer.set_item("paths", paths)?;
    answer.set_item("readings", readings)?;
    answer.set_item("sweep", curves)?;
    answer.set_item("outlines", bench.pieces.iter().map(Piece::outline).collect::<Vec<_>>())?;
    answer.set_item(
        "indices",
        bench
            .pieces
            .iter()
            .map(|piece| Ok(piece.material.index(light.wavelength_nm * 1e-3)?.re))
            .collect::<Result<Vec<_>, EngineError>>()?,
    )?;
    Ok(answer)
}

#[pyfunction]
fn insulators(py: Python<'_>) -> PyResult<Vec<Bound<'_, PyDict>>> {
    INSULATORS
        .iter()
        .map(|insulator| {
            let entry = PyDict::new(py);
            entry.set_item("key", insulator.key)?;
            entry.set_item("name", insulator.name)?;
            entry.set_item("permittivity", insulator.permittivity)?;
            entry.set_item("barrier", insulator.barrier)?;
            entry.set_item("mass", insulator.mass)?;
            entry.set_item("source", insulator.source)?;
            entry.set_item("link", insulator.link)?;
            Ok(entry)
        })
        .collect()
}

#[pyfunction]
fn chips(py: Python<'_>) -> PyResult<Vec<Bound<'_, PyDict>>> {
    CHIPS
        .iter()
        .map(|chip| {
            let entry = PyDict::new(py);
            let insulator = Insulator::find(chip.insulator)?;
            let thickness = chip.equivalent * insulator.permittivity / INSULATORS[0].permittivity;
            entry.set_item("node", chip.node)?;
            entry.set_item("year", chip.year)?;
            entry.set_item("insulator", chip.insulator)?;
            entry.set_item("equivalent", chip.equivalent)?;
            entry.set_item("thickness", (thickness * 100.0).round() / 100.0)?;
            entry.set_item("gate", chip.gate_nm)?;
            entry.set_item("voltage", chip.voltage)?;
            entry.set_item("current", Barrier::new(insulator, thickness, chip.voltage)?.current())?;
            entry.set_item("source", chip.source)?;
            entry.set_item("link", chip.link)?;
            Ok(entry)
        })
        .collect()
}

#[pyfunction]
fn measured(py: Python<'_>) -> PyResult<Vec<Bound<'_, PyDict>>> {
    MEASURED
        .iter()
        .map(|point| {
            let entry = PyDict::new(py);
            entry.set_item("thickness", point.thickness)?;
            entry.set_item("voltage", point.voltage)?;
            entry.set_item("measured", point.current)?;
            entry.set_item("model", Barrier::new(&INSULATORS[0], point.thickness, point.voltage)?.current())?;
            entry.set_item("source", point.source)?;
            entry.set_item("link", point.link)?;
            Ok(entry)
        })
        .collect()
}

#[pyfunction]
fn leakage<'py>(
    py: Python<'py>,
    insulator: &str,
    thickness: f64,
    voltage: f64,
    length: f64,
    width: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let insulator = Insulator::find(insulator)?;
    let barrier = Barrier::new(insulator, thickness, voltage)?;
    let area = check_range("the length of the gate in nm", length, 5.0, 500.0)?
        * check_range("the width of the gate in nm", width, 5.0, 2000.0)?
        * 1e-14;
    let current = barrier.current();
    let x: Vec<f64> = (0..=70).map(|n| 0.5 + 0.05 * f64::from(n)).collect();
    let silica = &INSULATORS[0];
    let (mine, usual) =
        py.detach(|| (barrier::leakage_curve(insulator, voltage, &x), barrier::leakage_curve(silica, voltage, &x)));
    let entry = PyDict::new(py);
    entry.set_item("density", current)?;
    entry.set_item("current", current * area)?;
    entry.set_item("rate", current * area / barrier::CHARGE)?;
    entry.set_item("power", current * voltage)?;
    entry.set_item("equivalent", insulator.equivalent(thickness))?;
    entry.set_item("crossing", barrier.crossing(barrier::FERMI).0)?;
    entry.set_item("wkb", barrier.wkb(barrier::FERMI))?;
    entry.set_item("sheet", barrier::sheet_density(insulator, thickness, voltage))?;
    entry.set_item("waiting", barrier::sheet_density(insulator, thickness, voltage) * area)?;
    entry.set_item("silica", Barrier::new(silica, insulator.equivalent(thickness).max(0.3), voltage)?.current())?;
    entry.set_item("x", x)?;
    entry.set_item("mine", mine?)?;
    entry.set_item("usual", usual?)?;
    Ok(entry)
}

#[pyfunction]
fn electron<'py>(
    py: Python<'py>,
    insulator: &str,
    thickness: f64,
    voltage: f64,
    energy: f64,
    width: f64,
) -> PyResult<Payload<'py>> {
    let barrier = Barrier::new(Insulator::find(insulator)?, thickness, voltage)?;
    let flight = py.detach(|| Electron { energy, width }.fly(&barrier))?;
    let meta = PyDict::new(py);
    meta.set_item("x", &flight.x)?;
    meta.set_item("times", &flight.times)?;
    meta.set_item("beyond", &flight.beyond)?;
    meta.set_item("inside", &flight.inside)?;
    meta.set_item("potential", flight.x.iter().map(|x| barrier.potential(*x)).collect::<Vec<_>>())?;
    meta.set_item("crossed", flight.crossed)?;
    meta.set_item("expected", flight.expected)?;
    meta.set_item("single", flight.single)?;
    meta.set_item("wkb", flight.wkb)?;
    meta.set_item("total", flight.total)?;
    meta.set_item("speed", flight.speed)?;
    meta.set_item("cells", flight.cells)?;
    meta.set_item("steps", flight.steps)?;
    meta.set_item("cell_nm", flight.cell_nm)?;
    meta.set_item("step_fs", flight.step_fs)?;
    meta.set_item("mass", barrier::ELECTRODE_MASS)?;
    meta.set_item("layout", vec![("re", "f32", flight.re.len()), ("im", "f32", flight.im.len())])?;
    let mut bytes = Vec::with_capacity(8 * flight.re.len());
    bytes.extend(floats(&flight.re));
    bytes.extend(floats(&flight.im));
    Ok((meta, PyBytes::new(py, &bytes)))
}

#[pymodule]
fn light_engine(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("SHORTEST_NM", SHORTEST_NM)?;
    module.add("LONGEST_NM", LONGEST_NM)?;
    module.add("STEEPEST_BEAM", scenes::STEEPEST_BEAM)?;
    module.add("MOST_FILMS", scenes::MOST_FILMS)?;
    module.add("BENCH_LENGTH", optics::BENCH_LENGTH)?;
    module.add("BENCH_HALF", optics::BENCH_HALF)?;
    module.add("MOST_PIECES", optics::MOST_PIECES)?;
    module.add("FERMI", barrier::FERMI)?;
    module.add("ELECTRODE_MASS", barrier::ELECTRODE_MASS)?;
    module.add("DENSITY_MASS", barrier::DENSITY_MASS)?;
    module.add_class::<PySolution>()?;
    module.add_class::<PyTask>()?;
    module.add("Stopped", module.py().get_type::<Stopped>())?;
    module.add_function(wrap_pyfunction!(trace_bench, module)?)?;
    module.add_function(wrap_pyfunction!(insulators, module)?)?;
    module.add_function(wrap_pyfunction!(chips, module)?)?;
    module.add_function(wrap_pyfunction!(measured, module)?)?;
    module.add_function(wrap_pyfunction!(leakage, module)?)?;
    module.add_function(wrap_pyfunction!(electron, module)?)?;
    module.add_function(wrap_pyfunction!(stack_facts, module)?)?;
    module.add_function(wrap_pyfunction!(stack_curves, module)?)?;
    module.add_function(wrap_pyfunction!(materials, module)?)?;
    module.add_function(wrap_pyfunction!(index, module)?)?;
    module.add_function(wrap_pyfunction!(validate, module)?)?;
    Ok(())
}
