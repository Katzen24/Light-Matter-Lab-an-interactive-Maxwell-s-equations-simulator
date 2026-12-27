use std::f64::consts::TAU;

use light_engine::films::{brewster_angle, critical_angle, normal_wavenumber, quarter_wave, Polarisation, Stack, I};
use light_engine::materials::{Material, MATERIALS};
use light_engine::validation::tunnelling_formula;
use light_engine::Complex64;

const BOTH: [Polarisation; 2] = [Polarisation::S, Polarisation::P];

fn real(value: f64) -> Complex64 {
    Complex64::new(value, 0.0)
}

fn matrix_method(stack: &Stack, k0: f64, angle: f64, polarisation: Polarisation) -> (f64, f64) {
    let along = stack.incident * k0 * angle.sin();
    let tilt = |eps: Complex64| {
        let kx = normal_wavenumber(eps, k0, along);
        (kx, if polarisation == Polarisation::S { kx / k0 } else { kx / eps / k0 })
    };
    let mut m = [[real(1.0), real(0.0)], [real(0.0), real(1.0)]];
    for (eps, depth) in &stack.films {
        let (kx, eta) = tilt(*eps);
        let phase = kx * *depth;
        let film = [[phase.cos(), -I * phase.sin() / eta], [-I * phase.sin() * eta, phase.cos()]];
        let mut next = [[real(0.0); 2]; 2];
        for (row, line) in next.iter_mut().enumerate() {
            for (column, cell) in line.iter_mut().enumerate() {
                *cell = m[row][0] * film[0][column] + m[row][1] * film[1][column];
            }
        }
        m = next;
    }
    let first = tilt(real(stack.incident * stack.incident)).1;
    let last = tilt(stack.exit).1;
    let b = m[0][0] + m[0][1] * last;
    let c = m[1][0] + m[1][1] * last;
    let r = (first * b - c) / (first * b + c);
    let t = 2.0 * first / (first * b + c);
    (r.norm_sqr(), last.re / first.re * t.norm_sqr())
}

#[test]
fn the_recursion_matches_the_textbook_matrix_method() {
    let films = vec![
        (real(5.8), 0.07),
        (Complex64::new(-11.6, 1.2), 0.03),
        (real(1.9), 0.2),
        (Complex64::new(14.0, 0.4), 0.05),
    ];
    let stack = Stack { incident: 1.5, films, exit: real(2.1) };
    for polarisation in BOTH {
        for degrees in [0.0f64, 20.0, 41.0, 63.0, 80.0] {
            let angle = degrees.to_radians();
            let found = stack.at_angle(TAU / 0.6, angle, polarisation);
            let (r, t) = matrix_method(&stack, TAU / 0.6, angle, polarisation);
            assert!((found.reflectance - r).abs() < 1e-12, "{polarisation:?} {degrees}");
            assert!((found.transmittance - t).abs() < 1e-12, "{polarisation:?} {degrees}");
        }
    }
}

#[test]
fn fresnel_values_of_an_air_to_glass_face() {
    let glass = Stack::interface(1.0, real(2.25));
    let straight = glass.at_angle(TAU, 0.0, Polarisation::S);
    assert!((straight.reflectance - 0.04).abs() < 1e-15);
    let brewster = brewster_angle(1.0, 1.5);
    assert!(glass.at_angle(TAU, brewster, Polarisation::P).reflectance < 1e-30);
    assert!(glass.at_angle(TAU, brewster, Polarisation::S).reflectance > 0.1);
}

#[test]
fn everything_reflects_beyond_the_critical_angle() {
    let limit = critical_angle(1.5, 1.0).unwrap();
    assert!((limit.to_degrees() - 41.810_314_895_778_6).abs() < 1e-10);
    assert!(critical_angle(1.0, 1.5).is_none());
    let inside = Stack::interface(1.5, real(1.0));
    for polarisation in BOTH {
        let response = inside.at_angle(TAU, limit + 0.05, polarisation);
        assert!((response.reflectance - 1.0).abs() < 1e-14);
        assert!(response.transmittance.abs() < 1e-14);
    }
}

#[test]
fn the_field_is_continuous_across_every_face() {
    let films = vec![(real(5.8), 0.07), (Complex64::new(-11.6, 1.2), 0.03), (real(1.9), 0.2)];
    let stack = Stack { incident: 1.0, films, exit: real(2.1) };
    for polarisation in BOTH {
        let response = stack.at_angle(TAU / 0.6, 0.5, polarisation);
        for face in [0.0, 0.07, 0.10, 0.30] {
            let jump = response.field(face - 1e-10) - response.field(face + 1e-10);
            assert!(jump.norm() < 1e-7, "{polarisation:?} at {face}");
        }
    }
}

#[test]
fn a_very_thick_gap_or_metal_does_not_overflow() {
    let gap = Stack { incident: 1.5, films: vec![(real(1.0), 500.0)], exit: real(2.25) };
    let response = gap.at_angle(TAU / 0.5, 1.2, Polarisation::P);
    assert!((response.reflectance - 1.0).abs() < 1e-12 && response.transmittance == 0.0);
}

#[test]
fn tunnelling_decays_with_the_gap_and_matches_the_formula() {
    let k0 = TAU / 0.633;
    for polarisation in BOTH {
        let mut before = 1.0;
        for step in 1..40 {
            let gap = 0.025 * f64::from(step);
            let prisms = Stack { incident: 1.5, films: vec![(real(1.0), gap)], exit: real(2.25) };
            let seen = prisms.at_angle(k0, 0.8, polarisation).transmittance;
            let formula = tunnelling_formula(1.5, gap, 0.8, k0, polarisation);
            assert!((seen / formula - 1.0).abs() < 1e-10);
            assert!(seen < before);
            before = seen;
        }
    }
}

#[test]
fn a_quarter_wave_film_with_the_right_index_cancels_the_reflection() {
    let index = 1.5f64.sqrt();
    let film = (real(1.5), quarter_wave(index, 0.55));
    let coated = Stack { incident: 1.0, films: vec![film], exit: real(2.25) };
    assert!(coated.at_angle(TAU / 0.55, 0.0, Polarisation::S).reflectance < 1e-30);
}

#[test]
fn refractive_indices_match_published_values() {
    let cases =
        [("bk7", 0.5876, 1.5168), ("silica", 0.5893, 1.4584), ("water", 0.5893, 1.3334), ("titania", 0.589, 2.6131)];
    for (key, wavelength, index) in cases {
        let found = Material::find(key).unwrap().index(wavelength).unwrap().re;
        assert!((found - index).abs() < 2e-3, "{key} {found}");
    }
    let gold = Material::find("gold").unwrap().index(0.6168).unwrap();
    assert!((gold - Complex64::new(0.21, 3.272)).norm() < 1e-12);
    for material in MATERIALS.iter().filter(|material| material.key != "conductor") {
        let middle = material.range_um.0.max(0.45);
        assert!(material.permittivity(middle).unwrap().im >= 0.0);
        assert!(material.permittivity(material.range_um.1 + 0.1).is_err());
    }
}
