use std::collections::HashMap;
use std::f64::consts::TAU;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

use crate::error::{check_range, EngineError};
use crate::films::{brewster_angle, critical_angle, decay_constant, Polarisation};
use crate::materials::{Material, LONGEST_NM, MATERIALS, SHORTEST_NM};
use crate::scenes::{self, Flash, Glass, Guide, Light, Ridges, Rod, Slits, Solution, StackPlan};
use crate::validation;

type Payload<'py> = (Bound<'py, PyDict>, Bound<'py, PyBytes>);
type Films = Vec<(String, f64)>;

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

    fn solve(&self, scene: &str) -> Result<Solution, EngineError> {
        let light = Light {
            wavelength_nm: self.number("wavelength")?,
            polarisation: polarisation(self.word("polarisation")?)?,
            points: self.number("points")?,
        };
        match scene {
            "layers" | "prisms" => {
                let plan = plan(self.word("incident")?, &self.films, self.word("exit")?)?;
                scenes::layers(&plan, &light, self.number("angle")?)
            }
            "slits" => {
                let slits = Slits {
                    count: self.number("count")? as usize,
                    width_nm: self.number("width")?,
                    spacing_nm: self.number("spacing")?,
                };
                scenes::slits(&slits, &light)
            }
            "grating" => {
                let ridges = Ridges {
                    material: self.material("material")?,
                    period_nm: self.number("period")?,
                    depth_nm: self.number("depth")?,
                };
                scenes::grating(&ridges, &light)
            }
            "lens" => {
                let glass = Glass {
                    material: self.material("material")?,
                    radius_um: self.number("curvature")?,
                    height_um: self.number("aperture")?,
                };
                scenes::lens(&glass, &light)
            }
            "guide" | "guides" => {
                let guide = Guide {
                    core: self.material("core")?,
                    cladding: self.material("cladding")?,
                    width_nm: self.number("core_width")?,
                    order: self.numbers.get("order").map_or(0, |order| *order as usize),
                    gap_nm: if scene == "guides" { Some(self.number("gap")?) } else { None },
                };
                scenes::guide(&guide, &light)
            }
            "cylinder" => {
                let rod = Rod { material: self.material("material")?, radius_nm: self.number("radius")? };
                scenes::cylinder(&rod, &light)
            }
            "pulse" => {
                let flash = Flash {
                    material: self.material("material")?,
                    length_um: self.number("length")?,
                    duration_fs: self.number("duration")?,
                };
                scenes::pulse(&flash, &light)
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

#[pyfunction]
fn solve(
    py: Python<'_>,
    scene: &str,
    numbers: HashMap<String, f64>,
    words: HashMap<String, String>,
    films: Films,
) -> PyResult<PySolution> {
    let request = Request { numbers, words, films };
    Ok(PySolution { inner: py.detach(|| request.solve(scene))? })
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

#[pymodule]
fn light_engine(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("SHORTEST_NM", SHORTEST_NM)?;
    module.add("LONGEST_NM", LONGEST_NM)?;
    module.add("STEEPEST_BEAM", scenes::STEEPEST_BEAM)?;
    module.add("MOST_FILMS", scenes::MOST_FILMS)?;
    module.add_class::<PySolution>()?;
    module.add_function(wrap_pyfunction!(solve, module)?)?;
    module.add_function(wrap_pyfunction!(stack_facts, module)?)?;
    module.add_function(wrap_pyfunction!(stack_curves, module)?)?;
    module.add_function(wrap_pyfunction!(materials, module)?)?;
    module.add_function(wrap_pyfunction!(index, module)?)?;
    module.add_function(wrap_pyfunction!(validate, module)?)?;
    Ok(())
}
