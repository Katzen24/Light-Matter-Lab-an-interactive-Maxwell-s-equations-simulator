use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use light_engine::fdtd::{growth_rate, Medium};
use light_engine::films::{Polarisation, Stack};
use light_engine::geometry::{Axis, Geometry, Shape};
use light_engine::materials::Material;
use light_engine::validation::{flat_wave, fresnel_error, measured_growth, run};
use light_engine::Complex64;

#[test]
fn every_check_of_the_accuracy_report_passes() {
    let checks = run().unwrap();
    assert!(checks.len() >= 25);
    for check in &checks {
        println!("{:<72} {:.1e} {:.1e}", check.name, check.error, check.limit);
    }
    let failed: Vec<_> = checks.iter().filter(|check| !check.passes()).collect();
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn the_time_step_limit_is_where_theory_puts_it() {
    assert!(measured_growth(0.999) < 1.001);
    let above = measured_growth(1.02);
    assert!((above / growth_rate(1.02 * FRAC_1_SQRT_2) - 1.0).abs() < 0.02, "{above}");
    assert!(above > 1.3);
}

#[test]
fn the_error_falls_with_the_square_of_the_cell() {
    for polarisation in [Polarisation::S, Polarisation::P] {
        let errors = [0.02, 0.01, 0.005].map(|dx| fresnel_error(dx, polarisation));
        assert!((errors[0] / errors[1] - 4.0).abs() < 0.4, "{errors:?}");
        assert!((errors[1] / errors[2] - 4.0).abs() < 0.4, "{errors:?}");
    }
}

#[test]
fn the_discrete_medium_has_exactly_the_published_permittivity() {
    let omega = TAU / 0.633;
    for key in ["gold", "silver", "aluminium", "silicon", "bk7"] {
        let wanted = Material::find(key).unwrap().permittivity(0.633).unwrap();
        for dt in [0.02, 0.005] {
            let found = Medium::at_frequency(wanted, omega, dt).permittivity(omega, dt);
            assert!((found - wanted).norm() < 1e-10 * wanted.norm(), "{key}");
        }
    }
}

#[test]
fn pulse_media_follow_the_dispersion_formula() {
    let glass = Material::find("sf11").unwrap();
    let medium = Medium::for_pulse(glass).unwrap();
    for wavelength in [0.45, 0.6, 1.0] {
        let found = medium.permittivity(TAU / wavelength, 1e-5);
        assert!((found - glass.permittivity(wavelength).unwrap()).norm() < 1e-5);
    }
    assert!(Medium::for_pulse(Material::find("gold").unwrap()).is_err());
}

#[test]
fn an_absorbing_film_loses_what_the_films_method_says() {
    let films = vec![(Complex64::new(15.0, 0.6), 0.1)];
    let stack = Stack { incident: 1.0, films, exit: Complex64::new(1.0, 0.0) };
    for polarisation in [Polarisation::S, Polarisation::P] {
        let exact = stack.respond(TAU / 0.6, 0.0, polarisation);
        let seen = flat_wave(&stack, 0.6, 0.004, polarisation);
        let absorbed = 1.0 - seen.reflectance - seen.transmittance;
        assert!(exact.absorptance() > 0.05);
        assert!((absorbed - exact.absorptance()).abs() < 5e-3);
    }
}

#[test]
fn cells_cut_by_a_face_keep_the_right_shares() {
    let layers = Geometry::Layers { axis: Axis::X, faces: vec![0.0, 0.3], materials: vec![0, 1, 0] };
    let blend = layers.blend(0.02, 0.0, 0.1, |_| 1.0);
    let glass = blend.parts.iter().find(|part| part.0 == 1).unwrap().1;
    assert!((glass - 0.7).abs() < 1e-12);
    let disc = Geometry::Shapes { background: 0, shapes: vec![(Shape::Disc { x: 0.0, y: 0.0, radius: 1.0 }, 1)] };
    let edge = disc.blend(0.8, 0.6, 0.05, |material| if material == 1 { 2.0 } else { 1.0 });
    assert!((edge.normal.0.abs() - 0.8).abs() < 0.05 && (edge.normal.1.abs() - 0.6).abs() < 0.05);
    assert!((edge.parts.iter().map(|part| part.1).sum::<f64>() - 1.0).abs() < 1e-12);
}
