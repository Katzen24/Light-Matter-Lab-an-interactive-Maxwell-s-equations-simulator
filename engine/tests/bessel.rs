use light_engine::bessel::{bessel_j, bessel_jy};
use light_engine::Complex64;

#[test]
fn wronskian_holds_for_every_order() {
    for x in [0.05, 0.7, 2.404_825_557_695_773, 9.3, 31.0, 80.0] {
        let highest = x as usize + 12;
        let (j, y) = bessel_jy(highest, x);
        for n in 0..highest {
            let value = j[n + 1] * y[n] - j[n] * y[n + 1];
            let expected = 2.0 / (std::f64::consts::PI * x);
            assert!((value / expected - 1.0).abs() < 1e-10, "x {x} n {n}: {value} {expected}");
        }
    }
}

#[test]
fn complex_arguments_follow_the_recurrence_and_known_values() {
    let j = bessel_j(12, Complex64::new(2.0, 3.0));
    for n in 1..12 {
        let left = j[n - 1] + j[n + 1];
        let right = j[n] * 2.0 * n as f64 / Complex64::new(2.0, 3.0);
        assert!((left - right).norm() < 1e-13 * left.norm());
    }
    let imaginary = bessel_j(0, Complex64::new(0.0, 1.0))[0];
    assert!((imaginary.re - 1.266_065_877_752_008_4).abs() < 1e-14);
    let real = bessel_j(1, Complex64::new(1.0, 0.0));
    assert!((real[0].re - 0.765_197_686_557_966_6).abs() < 1e-14);
    assert!((real[1].re - 0.440_050_585_744_933_5).abs() < 1e-14);
}
