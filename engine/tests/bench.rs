use light_engine::films::Polarisation;
use light_engine::job::Job;
use light_engine::materials::Material;
use light_engine::optics::*;
use light_engine::scenes::{self, Light};

fn piece(kind: Kind, material: &str, x: f64, height: f64, form: f64) -> Piece {
    Piece { kind, material: Material::find(material).unwrap(), x, y: 0.0, height, form, tilt: 0.0 }
}

fn bench(pieces: Vec<Piece>) -> Bench {
    Bench { pieces, lamp: Lamp::Parallel, width: 6.0, angle: 0.0 }
}

fn trace(bench: &Bench, nm: f64) -> Vec<Path> {
    bench.trace(nm, Polarisation::S, 21, false).unwrap()
}

#[test]
fn rays_near_the_axis_obey_the_lens_formulas() {
    let mut thin = bench(vec![
        piece(Kind::Convex, "bk7", 5.0, 9.0, 14.0),
        piece(Kind::Concave, "sf11", 12.0, 8.0, 30.0),
        piece(Kind::Half, "silica", 17.0, 8.0, 12.0),
        piece(Kind::Plate, "sapphire", 21.0, 8.0, 2.0),
    ]);
    thin.width = 1.0;
    let formula = thin.paraxial(550.0).unwrap().unwrap();
    let seen = thin.read(&trace(&thin, 550.0)).focus.unwrap();
    assert!((seen / formula - 1.0).abs() < 5e-3, "{seen} {formula}");
}

#[test]
fn a_prism_bends_light_by_snell_twice() {
    let (nm, apex) = (550.0, 40f64);
    let prism = bench(vec![piece(Kind::Prism, "sf11", 15.0, 12.0, apex)]);
    let index = prism.pieces[0].material.index(nm * 1e-3).unwrap().re;
    let half = 0.5 * apex.to_radians();
    let inside = half - (half.sin() / index).asin();
    let expected = -((index * (half + inside).sin()).asin() - half).to_degrees();
    let seen = prism.read(&trace(&prism, nm)).direction.unwrap();
    assert!((seen - expected).abs() < 1e-9, "{seen} {expected}");
}

#[test]
fn blue_bends_more_than_red() {
    let prism = bench(vec![piece(Kind::Prism, "sf11", 15.0, 12.0, 45.0)]);
    let way = |nm| prism.read(&trace(&prism, nm)).direction.unwrap();
    assert!(way(440.0) < way(550.0) - 0.5 && way(550.0) < way(680.0) - 0.5);
    let lens = bench(vec![piece(Kind::Convex, "sf11", 6.0, 10.0, 16.0)]);
    let focus = |nm| lens.read(&trace(&lens, nm)).focus.unwrap();
    assert!(focus(440.0) < focus(680.0));
}

#[test]
fn a_plate_returns_what_the_sum_of_its_echoes_says() {
    let mut plate = bench(vec![piece(Kind::Plate, "sf11", 15.0, 18.0, 3.0)]);
    plate.width = 2.0;
    let index = plate.pieces[0].material.index(0.6).unwrap().re;
    let single = ((index - 1.0) / (index + 1.0)).powi(2);
    let paths = plate.trace(600.0, Polarisation::P, 11, true).unwrap();
    let through = plate.read(&paths).through;
    assert!((through - (1.0 - single) / (1.0 + single)).abs() < 5e-3, "{through}");
}

#[test]
fn glass_past_the_limit_angle_keeps_all_the_light() {
    let prism = bench(vec![piece(Kind::Prism, "sf11", 15.0, 14.0, 90.0)]);
    let paths = trace(&prism, 550.0);
    assert!(paths.iter().all(|path| path.points.len() >= 4));
    assert!(paths.iter().filter(|path| path.points.len() > 4).all(|path| path.power[1] == path.power[2]));
}

#[test]
fn the_bench_refuses_what_it_cannot_solve() {
    assert!(bench(vec![piece(Kind::Plate, "bk7", 1.0, 8.0, 4.0)]).check().is_err());
    assert!(bench(vec![piece(Kind::Convex, "gold", 9.0, 8.0, 14.0)]).check().is_err());
    assert!(bench(vec![piece(Kind::Convex, "bk7", 9.0, 8.0, 2.0)]).check().is_err());
    assert!(bench(vec![piece(Kind::Convex, "bk7", 9.0, 8.0, 14.0); 9]).check().is_err());
}

#[test]
fn waves_and_rays_agree_on_a_doublet() {
    let pair = Bench {
        width: 9.0,
        ..bench(vec![piece(Kind::Convex, "bk7", 7.0, 12.0, 26.0), piece(Kind::Convex, "bk7", 14.0, 12.0, 26.0)])
    };
    let light = Light { wavelength_nm: 500.0, polarisation: Polarisation::S, points: 12.0 };
    let shown = scenes::bench(&pair, &light, &Job::default()).unwrap();
    for row in &shown.rows {
        println!("{row:?}");
    }
    println!("{:?}", shown.report);
    let focus = shown.rows.iter().find(|row| row.key == "bench_focus").unwrap();
    assert!((focus.simulated.unwrap() - focus.exact.unwrap()).abs() < 2.0);
    let leaves = shown.rows.iter().find(|row| row.key == "leaves").unwrap();
    assert!((leaves.simulated.unwrap() - leaves.exact.unwrap()).abs() < 0.12);
}
