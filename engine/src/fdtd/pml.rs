use super::Grid;

const ORDER: i32 = 3;

pub struct Absorber {
    pub whole: Vec<(f64, f64)>,
    pub half: Vec<(f64, f64)>,
}

impl Absorber {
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
            whole: (0..cells).map(|i| pair(i as f64)).collect(),
            half: (0..cells).map(|i| pair(i as f64 + 0.5)).collect(),
        }
    }
}
