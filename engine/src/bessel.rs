use num_complex::Complex64;
use std::f64::consts::PI;

const EULER: f64 = 0.577_215_664_901_532_9;
const HUGE: f64 = 1e120;

pub fn bessel_j(highest: usize, z: Complex64) -> Vec<Complex64> {
    if z.norm() < 1e-14 {
        let mut values = vec![Complex64::new(0.0, 0.0); highest + 1];
        values[0] = Complex64::new(1.0, 0.0);
        return values;
    }
    let size = z.norm();
    let start = 2 * ((highest.max(size as usize) + 25 + (12.0 * size.max(highest as f64)).sqrt() as usize) / 2);
    let mut values = vec![Complex64::new(0.0, 0.0); highest + 1];
    let (mut above, mut here) = (Complex64::new(0.0, 0.0), Complex64::new(1e-120, 0.0));
    let turns =
        [Complex64::new(1.0, 0.0), Complex64::new(0.0, -1.0), Complex64::new(-1.0, 0.0), Complex64::new(0.0, 1.0)];
    let mut sum = Complex64::new(0.0, 0.0);
    for n in (0..=start).rev() {
        if n <= highest {
            values[n] = here;
        }
        sum += here * turns[n % 4] * if n == 0 { 1.0 } else { 2.0 };
        if n > 0 {
            let below = here * (2.0 * n as f64) / z - above;
            above = here;
            here = below;
        }
        if here.norm() > HUGE {
            here /= HUGE;
            above /= HUGE;
            sum /= HUGE;
            values.iter_mut().for_each(|value| *value /= HUGE);
        }
    }
    let scale = Complex64::new(0.0, -1.0) * z;
    let factor = scale.exp() / sum;
    values.into_iter().map(|value| value * factor).collect()
}

pub fn bessel_jy(highest: usize, x: f64) -> (Vec<f64>, Vec<f64>) {
    let reach = highest.max(x as usize) + 30 + (12.0 * x).sqrt() as usize;
    let j: Vec<f64> = bessel_j(reach, Complex64::new(x, 0.0)).into_iter().map(|value| value.re).collect();
    let logarithm = (x / 2.0).ln() + EULER;
    let (mut even, mut odd) = (0.0, 0.0);
    for k in 1..reach / 2 {
        let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
        let order = k as f64;
        even += sign * j[2 * k] / order;
        odd += sign * (2.0 * order + 1.0) / (order * (order + 1.0)) * j[2 * k + 1];
    }
    let mut y = vec![
        2.0 / PI * logarithm * j[0] - 4.0 / PI * even,
        -2.0 / (PI * x) * j[0] + 2.0 / PI * (logarithm - 1.0) * j[1] - 2.0 / PI * odd,
    ];
    for n in 1..highest.max(1) {
        y.push(2.0 * n as f64 / x * y[n] - y[n - 1]);
    }
    y.truncate(highest + 1);
    (j[..=highest].to_vec(), y)
}
