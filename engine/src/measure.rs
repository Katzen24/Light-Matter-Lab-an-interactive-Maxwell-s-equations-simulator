use std::f64::consts::{PI, TAU};

use num_complex::Complex64;
use rayon::prelude::*;

use crate::fdtd::Phasors;

pub fn far_field(phasors: &Phasors, column: usize, permittivity: f64, omega: f64, angles: &[f64]) -> Vec<f64> {
    let grid = phasors.grid;
    let k = omega * permittivity.sqrt();
    let weight = if phasors.sign > 0.0 { 1.0 } else { permittivity };
    let line = phasors.column(column);
    let rows = grid.inner_rows();
    angles
        .par_iter()
        .map(|angle| {
            let ky = k * angle.sin();
            let sum: Complex64 = rows.clone().map(|j| line[j] * Complex64::from_polar(grid.dx, -ky * grid.y(j))).sum();
            0.5 / TAU * (k * angle.cos()).powi(2) / (omega * weight) * sum.norm_sqr()
        })
        .collect()
}

pub fn phase_slope(values: &[Complex64], spacing: f64) -> f64 {
    let mut phase = Vec::with_capacity(values.len());
    let mut total = 0.0;
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            total += (value * values[index - 1].conj()).arg();
        }
        phase.push(total);
    }
    let middle = 0.5 * (values.len() - 1) as f64;
    let (mut top, mut bottom) = (0.0, 0.0);
    for (index, value) in phase.iter().enumerate() {
        let offset = index as f64 - middle;
        top += offset * value;
        bottom += offset * offset;
    }
    top / bottom / spacing
}

pub fn refined_peak(values: &[f64], index: usize) -> f64 {
    if index == 0 || index + 1 >= values.len() {
        return index as f64;
    }
    let (a, b, c) = (values[index - 1], values[index], values[index + 1]);
    let bend = a - 2.0 * b + c;
    if bend == 0.0 {
        index as f64
    } else {
        index as f64 + 0.5 * (a - c) / bend
    }
}

pub fn highest(values: &[f64]) -> usize {
    values.iter().enumerate().fold((0, f64::NEG_INFINITY), |best, (i, v)| if *v > best.1 { (i, *v) } else { best }).0
}

pub fn width_at_half(values: &[f64], peak: usize) -> Option<f64> {
    let half = 0.5 * values[peak];
    let cross = |low: usize, high: usize| low as f64 + (half - values[low]) / (values[high] - values[low]);
    let left = (1..=peak).rev().find(|i| values[i - 1] < half).map(|i| cross(i - 1, i))?;
    let right = (peak..values.len() - 1)
        .find(|i| values[i + 1] < half)
        .map(|i| i as f64 + (values[i] - half) / (values[i] - values[i + 1]))?;
    Some(right - left)
}

pub fn degrees(angle: f64) -> f64 {
    angle * 180.0 / PI
}
