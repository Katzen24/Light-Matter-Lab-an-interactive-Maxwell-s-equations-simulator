use crate::optics::Piece;

const SAMPLES: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis {
    X,
    Y,
}

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Box { x: (f64, f64), y: (f64, f64) },
    Disc { x: f64, y: f64, radius: f64 },
    Lens { x: f64, y: f64, radius: f64, thickness: f64, height: f64 },
    Piece(Piece),
}

impl Shape {
    fn contains(&self, px: f64, py: f64) -> bool {
        match *self {
            Shape::Box { x, y } => px >= x.0 && px < x.1 && py >= y.0 && py < y.1,
            Shape::Disc { x, y, radius } => (px - x).hypot(py - y) <= radius,
            Shape::Piece(piece) => piece.contains(px, py),
            Shape::Lens { x, y, radius, thickness, height } => {
                let offset = radius - 0.5 * thickness;
                (py - y).abs() <= 0.5 * height
                    && (px - x - offset).hypot(py - y) <= radius
                    && (px - x + offset).hypot(py - y) <= radius
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum Geometry {
    Layers { axis: Axis, faces: Vec<f64>, materials: Vec<usize> },
    Shapes { background: usize, shapes: Vec<(Shape, usize)> },
}

#[derive(Clone, Debug)]
pub struct Blend {
    pub parts: Vec<(usize, f64)>,
    pub normal: (f64, f64),
}

impl Blend {
    pub fn pure(material: usize) -> Self {
        Self { parts: vec![(material, 1.0)], normal: (0.0, 0.0) }
    }

    fn add(&mut self, material: usize, share: f64) {
        match self.parts.iter_mut().find(|part| part.0 == material) {
            Some(part) => part.1 += share,
            None => self.parts.push((material, share)),
        }
    }

    pub fn main(&self) -> usize {
        self.parts.iter().fold((0, -1.0), |best, part| if part.1 > best.1 + 1e-9 { *part } else { best }).0
    }
}

impl Geometry {
    pub fn material_at(&self, x: f64, y: f64) -> usize {
        match self {
            Geometry::Layers { axis, faces, materials } => {
                let at = if *axis == Axis::X { x } else { y };
                materials[faces.partition_point(|face| *face <= at)]
            }
            Geometry::Shapes { background, shapes } => shapes
                .iter()
                .rev()
                .find(|(shape, _)| shape.contains(x, y))
                .map_or(*background, |(_, material)| *material),
        }
    }

    pub fn blend(&self, x: f64, y: f64, size: f64, weight: impl Fn(usize) -> f64) -> Blend {
        let half = 0.5 * size;
        match self {
            Geometry::Layers { axis, faces, materials } => {
                let at = if *axis == Axis::X { x } else { y };
                let (low, high) = (at - half, at + half);
                let normal = if *axis == Axis::X { (1.0, 0.0) } else { (0.0, 1.0) };
                let mut blend = Blend { parts: Vec::new(), normal };
                for (index, material) in materials.iter().enumerate() {
                    let start = if index == 0 { f64::NEG_INFINITY } else { faces[index - 1] };
                    let end = faces.get(index).copied().unwrap_or(f64::INFINITY);
                    let share = (high.min(end) - low.max(start)) / size;
                    if share > 1e-9 {
                        blend.add(*material, share);
                    }
                }
                blend
            }
            Geometry::Shapes { .. } => {
                let centre = self.material_at(x, y);
                let ring = [-half, 0.0, half];
                let even = ring.iter().all(|dx| ring.iter().all(|dy| self.material_at(x + dx, y + dy) == centre));
                if even {
                    return Blend::pure(centre);
                }
                let share = 1.0 / (SAMPLES * SAMPLES) as f64;
                let mut blend = Blend { parts: Vec::new(), normal: (0.0, 0.0) };
                let mut slope = (0.0, 0.0);
                for a in 0..SAMPLES {
                    for b in 0..SAMPLES {
                        let dx = ((a as f64 + 0.5) / SAMPLES as f64 - 0.5) * size;
                        let dy = ((b as f64 + 0.5) / SAMPLES as f64 - 0.5) * size;
                        let material = self.material_at(x + dx, y + dy);
                        blend.add(material, share);
                        if dx.hypot(dy) <= half {
                            slope.0 += weight(material) * dx;
                            slope.1 += weight(material) * dy;
                        }
                    }
                }
                let length = slope.0.hypot(slope.1);
                if length > 0.0 {
                    blend.normal = (slope.0 / length, slope.1 / length);
                }
                blend
            }
        }
    }
}
