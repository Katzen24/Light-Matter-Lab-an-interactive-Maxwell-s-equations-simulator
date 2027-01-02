use light_engine::barrier::*;
use light_engine::packet::Electron;

fn silica(thickness: f64, voltage: f64) -> Barrier {
    Barrier::new(&INSULATORS[0], thickness, voltage).unwrap()
}

#[test]
fn a_flat_barrier_matches_the_closed_formula() {
    for thickness in [0.4, 1.2, 3.0, 6.0] {
        for energy in [0.05, 0.8, 2.9] {
            let found = silica(thickness, 0.0).crossing(energy).0;
            let exact = rectangular(3.2, 0.5, thickness, energy);
            assert!((found / exact - 1.0).abs() < 1e-8, "{found:e} {exact:e}");
        }
    }
}

#[test]
fn what_does_not_cross_bounces() {
    for energy in [0.1, 1.0, 3.0, 4.5] {
        let (crosses, bounces) = silica(0.7, 1.3).crossing(energy);
        assert!((crosses + bounces - 1.0).abs() < 1e-10);
    }
}

#[test]
fn leakage_grows_ten_times_every_fifth_of_a_nanometre() {
    let decade = 0.5 / (silica(1.3, 1.5).current() / silica(1.8, 1.5).current()).log10();
    println!("{decade}");
    assert!((decade - 0.2).abs() < 0.02, "{decade}");
}

#[test]
fn leakage_is_close_to_published_measurements() {
    for point in MEASURED {
        let found = silica(point.thickness, point.voltage).current();
        println!("{} nm {} V: {found} against {}", point.thickness, point.voltage, point.current);
        assert!((found / point.current).log10().abs() < 0.5);
    }
}

#[test]
fn hafnium_oxide_leaks_less_at_the_same_capacitance() {
    let hafnium = Insulator::find("hfo2").unwrap();
    let thick = Barrier::new(hafnium, 20.0 / 3.9, 1.1).unwrap().current();
    println!("{thick} {}", silica(1.0, 1.1).current());
    assert!(thick < 0.04 * silica(1.0, 1.1).current());
}

#[test]
fn a_moving_electron_crosses_as_often_as_the_exact_sum_says() {
    for (thickness, voltage, energy) in [(0.6, 0.0, 1.0), (1.2, 1.0, 0.3), (2.0, 0.5, 0.5), (1.0, 0.5, 4.0)] {
        let flight = Electron { energy, width: 3.0 }.fly(&silica(thickness, voltage)).unwrap();
        println!("{:e} {:e} {:e} {} {}", flight.crossed, flight.expected, flight.wkb, flight.cells, flight.steps);
        assert!((flight.total - 1.0).abs() < 1e-9);
        assert!((flight.crossed / flight.expected - 1.0).abs() < 0.02);
    }
}
