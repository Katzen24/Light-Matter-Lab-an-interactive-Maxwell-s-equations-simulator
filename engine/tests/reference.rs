use light_engine::barrier::Barrier;
use light_engine::bessel::{bessel_j, bessel_jy};
use light_engine::cylinder::Cylinder;
use light_engine::films::Polarisation;
use light_engine::Complex64;
use serde::Deserialize;

#[derive(Deserialize)]
struct Values {
    bessel: Vec<Bessel>,
    second_kind: Vec<SecondKind>,
    cylinder: Vec<Rod>,
    barrier: Vec<Slope>,
}

#[derive(Deserialize)]
struct Slope {
    height: f64,
    mass: f64,
    thickness: f64,
    voltage: f64,
    energy: f64,
    crossing: f64,
}

#[derive(Deserialize)]
struct Bessel {
    n: usize,
    z: [f64; 2],
    j: [f64; 2],
}

#[derive(Deserialize)]
struct SecondKind {
    n: usize,
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
struct Rod {
    size: f64,
    permittivity: [f64; 2],
    polarisation: String,
    scattering: f64,
    absorption: f64,
}

fn values() -> Values {
    serde_json::from_str(include_str!("reference_values.json")).unwrap()
}

#[test]
fn bessel_functions_match_40_digit_arithmetic() {
    for case in values().bessel {
        let exact = Complex64::new(case.j[0], case.j[1]);
        let found = bessel_j(case.n, Complex64::new(case.z[0], case.z[1]))[case.n];
        assert!((found - exact).norm() < 1e-12 * exact.norm().max(1e-2), "J{} at {:?}", case.n, case.z);
    }
    for case in values().second_kind {
        let found = bessel_jy(case.n, case.x).1[case.n];
        assert!((found - case.y).abs() < 1e-11 * case.y.abs().max(0.1), "Y{} at {}", case.n, case.x);
    }
}

#[test]
fn cylinder_efficiencies_match_40_digit_arithmetic() {
    for case in values().cylinder {
        let polarisation = if case.polarisation == "s" { Polarisation::S } else { Polarisation::P };
        let eps = Complex64::new(case.permittivity[0], case.permittivity[1]);
        let rod = Cylinder::new(2.0, 0.5 * case.size, eps, polarisation);
        let scale = case.scattering;
        assert!((rod.scattering_efficiency() - case.scattering).abs() < 1e-10 * scale);
        assert!((rod.absorption_efficiency() - case.absorption).abs() < 1e-10 * scale);
    }
}

#[test]
fn slanted_barriers_match_airy_functions() {
    for case in values().barrier {
        let Slope { height, mass, thickness, voltage, energy, crossing } = case;
        let found = Barrier { height, mass, thickness, voltage }.crossing(energy).0;
        assert!((found / crossing - 1.0).abs() < 2e-3, "{found:e} {crossing:e}");
    }
}
