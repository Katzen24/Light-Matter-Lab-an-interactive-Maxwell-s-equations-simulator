use light_engine::error::EngineError;
use light_engine::films::Polarisation;
use light_engine::job::Job;
use light_engine::materials::Material;
use light_engine::modes::Slab;
use light_engine::scenes::*;

fn find(key: &str) -> &'static Material {
    Material::find(key).unwrap()
}

fn light(points: f64) -> Light {
    Light { wavelength_nm: 633.0, polarisation: Polarisation::S, points }
}

fn value(rows: &[Row], key: &str, order: Option<i32>) -> Row {
    rows.iter().find(|row| row.key == key && row.order == order).unwrap_or_else(|| panic!("{key} {order:?}")).clone()
}

#[test]
fn two_slits_send_light_where_the_formula_says() {
    let shown = slits(&Slits { count: 2, width_nm: 300.0, spacing_nm: 2500.0 }, &light(16.0), &Job::default()).unwrap();
    assert!(value(&shown.rows, "bright", Some(0)).simulated.unwrap().abs() < 0.2);
    for order in 1..=2 {
        let row = value(&shown.rows, "bright", Some(order));
        assert!((row.simulated.unwrap() - row.ideal.unwrap()).abs() < 1.5, "{row:?}");
    }
}

#[test]
fn a_grating_keeps_the_energy_and_the_angles() {
    let ridges = Ridges { material: find("silica"), period_nm: 1500.0, depth_nm: 600.0 };
    let shown = grating(&ridges, &light(16.0), &Job::default()).unwrap();
    let through = value(&shown.rows, "through", None).simulated.unwrap();
    let reflected = value(&shown.rows, "reflected", None).simulated.unwrap();
    assert!((through + reflected - 1.0).abs() < 5e-3);
    for order in 1..=2 {
        let row = value(&shown.rows, "bright", Some(order));
        assert!((row.simulated.unwrap() - row.ideal.unwrap()).abs() < 0.3, "{row:?}");
    }
}

#[test]
fn a_gentle_lens_focuses_between_the_edge_ray_and_the_simple_formula() {
    let glass = Glass { material: find("sf11"), radius_um: 9.0, height_um: 8.0 };
    let shown = lens(&glass, &light(14.0), &Job::default()).unwrap();
    let focus = value(&shown.rows, "focus", None);
    assert!(focus.simulated.unwrap() < focus.ideal.unwrap());
    assert!(focus.simulated.unwrap() > 0.6 * focus.ideal.unwrap(), "{focus:?}");
    assert!(value(&shown.rows, "gain", None).simulated.unwrap() > 4.0);
}

#[test]
fn a_thin_lens_ray_agrees_with_the_paraxial_formula() {
    let (index, radius, thickness): (f64, f64, f64) = (1.5, 100.0, 0.5);
    let focal = 1.0 / ((index - 1.0) * (2.0 / radius - (index - 1.0) * thickness / (index * radius * radius)));
    let back = focal * (1.0 - (index - 1.0) * thickness / (index * radius));
    let ray = edge_ray(index, radius, thickness, 0.05).unwrap();
    assert!((ray / back - 1.0).abs() < 1e-5, "{ray} {back}");
}

#[test]
fn guides_that_do_not_exist_are_refused() {
    let nitride = Guide { core: find("nitride"), cladding: find("silica"), width_nm: 300.0, order: 0, gap_nm: None };
    let swapped = Guide { core: find("silica"), cladding: find("nitride"), ..nitride };
    assert_eq!(guide(&swapped, &light(12.0), &Job::default()).unwrap_err(), EngineError::NoGuiding);
    let high = Guide { order: 6, ..nitride };
    assert!(matches!(guide(&high, &light(12.0), &Job::default()).unwrap_err(), EngineError::NoMode { order: 6, .. }));
}

#[test]
fn modes_solve_their_own_equation_and_supermodes_surround_them() {
    for polarisation in [Polarisation::S, Polarisation::P] {
        let slab = Slab { core: 2.0, cladding: 1.45, width: 0.4, k0: 10.0, polarisation };
        let mode = slab.mode(0).unwrap();
        let face = 0.2;
        let step = 1e-6;
        let inner = (mode.profile(face) - mode.profile(face - step)) / step;
        let outer = (mode.profile(face + step) - mode.profile(face)) / step;
        let ratio = if polarisation == Polarisation::S { 1.0 } else { (2.0f64 / 1.45).powi(2) };
        assert!((inner / (outer * ratio) - 1.0).abs() < 1e-4, "{inner} {outer}");
        let (even, odd) = slab.pair(0.2).unwrap();
        assert!(even > mode.index && odd.unwrap() < mode.index);
        let far = slab.pair(8.0).unwrap();
        assert!((far.0 - mode.index).abs() < 1e-9);
    }
}

#[test]
fn impossible_requests_get_a_reason() {
    let far = Light { wavelength_nm: 1500.0, ..light(12.0) };
    let water = StackPlan { incident: find("air"), films: vec![], exit: find("water") };
    assert!(matches!(
        layers(&water, &far, 0.0, &Job::default()).unwrap_err(),
        EngineError::NoData { material: "Water", .. }
    ));
    let metal = StackPlan { incident: find("gold"), films: vec![], exit: find("air") };
    assert_eq!(layers(&metal, &light(12.0), 0.0, &Job::default()).unwrap_err(), EngineError::AbsorbingSource("Gold"));
    let steep = StackPlan { incident: find("air"), films: vec![], exit: find("bk7") };
    assert!(matches!(layers(&steep, &light(12.0), 80.0, &Job::default()).unwrap_err(), EngineError::OutOfRange { .. }));
}

#[test]
fn pictures_and_movies_have_the_size_they_announce() {
    let plan = StackPlan { incident: find("air"), films: vec![(find("mgf2"), 115.0)], exit: find("bk7") };
    let shown = layers(&plan, &light(12.0), 30.0, &Job::default()).unwrap();
    let picture = &shown.picture;
    assert_eq!(picture.re.len(), picture.width * picture.height);
    assert_eq!(picture.material.len(), picture.im.len());
    assert_eq!(shown.movie.frames.len(), shown.movie.width * shown.movie.height * shown.movie.times_fs.len());
    assert!(shown.report.converged);
}
