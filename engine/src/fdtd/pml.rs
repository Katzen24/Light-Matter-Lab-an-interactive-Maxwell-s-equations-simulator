use super::{Grid, Real};

const ORDER: i32 = 3;

pub struct Factors<T> {
    pub keep: Vec<T>,
    pub feed: Vec<T>,
}

impl<T: Real> Factors<T> {
    fn new(pairs: impl Iterator<Item = (f64, f64)>) -> Self {
        let (keep, feed) = pairs.map(|(keep, feed)| (T::of(keep), T::of(feed))).unzip();
        Self { keep, feed }
    }
}

pub struct Absorber<T> {
    pub whole: Factors<T>,
    pub half: Factors<T>,
}

impl<T: Real> Absorber<T> {
    pub fn new(cells: usize, thickness: usize, grid: &Grid) -> Self {
        let strongest = 0.8 * f64::from(ORDER + 1) / (grid.dx * grid.background);
        let shift = 0.02 / grid.dx;
        let last = (cells - 1) as f64;
        let depth = thickness as f64;
        let pair = |place: f64| {
            let inward = place.min(last - place);
            let share = ((depth - inward) / depth).clamp(0.0, 1.0);
            if share == 0.0 {
                return (1.0, 0.0);
            }
            let sigma = strongest * share.powi(ORDER);
            let alpha = shift * (1.0 - share);
            let b = (-(sigma + alpha) * grid.dt).exp();
            (b, sigma / (sigma + alpha) * (b - 1.0))
        };
        Self {
            whole: Factors::new((0..cells).map(|i| pair(i as f64))),
            half: Factors::new((0..cells).map(|i| pair(i as f64 + 0.5))),
        }
    }
}
