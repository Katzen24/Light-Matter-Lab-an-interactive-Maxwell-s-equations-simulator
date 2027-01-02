use std::f64::consts::{PI, TAU};

use crate::error::{check_range, EngineError};
use crate::films::Polarisation;
use crate::geometry::{Geometry, Shape};
use crate::materials::{Material, LONGEST_NM, SHORTEST_NM};

pub const BENCH_LENGTH: f64 = 36.0;
pub const BENCH_HALF: f64 = 10.0;
pub const MOST_PIECES: usize = 8;
pub const CONCAVE_CENTRE: f64 = 0.5;
pub const POINT_WAIST: f64 = 0.35;
pub const WHITE_NM: [f64; 9] = [440.0, 470.0, 500.0, 530.0, 560.0, 590.0, 620.0, 650.0, 680.0];
const REACH: f64 = 1e-7;
const PROBE: f64 = 1e-6;
const MOST_HITS: usize = 60;
const FAINTEST: f64 = 4e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Convex,
    Concave,
    Half,
    Prism,
    Plate,
}

impl Kind {
    pub fn find(key: &str) -> Result<Self, EngineError> {
        match key {
            "convex" => Ok(Kind::Convex),
            "concave" => Ok(Kind::Concave),
            "half" => Ok(Kind::Half),
            "prism" => Ok(Kind::Prism),
            "plate" => Ok(Kind::Plate),
            _ => Err(EngineError::UnknownOption { kind: "piece", value: key.to_owned() }),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub kind: Kind,
    pub material: &'static Material,
    pub x: f64,
    pub y: f64,
    pub height: f64,
    pub form: f64,
    pub tilt: f64,
}

#[derive(Clone, Copy, Debug)]
pub enum Edge {
    Line { from: (f64, f64), to: (f64, f64) },
    Arc { centre: (f64, f64), radius: f64, middle: f64, half: f64 },
}

pub fn sag(radius: f64, height: f64) -> f64 {
    radius - (radius * radius - height * height).sqrt()
}

fn turned(point: (f64, f64), angle: f64) -> (f64, f64) {
    let (sine, cosine) = angle.sin_cos();
    (point.0 * cosine - point.1 * sine, point.0 * sine + point.1 * cosine)
}

impl Piece {
    pub fn check(&self) -> Result<(), EngineError> {
        check_range("the position of a piece along the bench in µm", self.x, 0.0, BENCH_LENGTH)?;
        check_range("the height of a piece on the bench in µm", self.y, -BENCH_HALF, BENCH_HALF)?;
        check_range("the size of a piece in µm", self.height, 2.0, 18.0)?;
        check_range("the turn of a piece in degrees", self.tilt.to_degrees(), -180.0, 180.0)?;
        if !self.material.is_transparent() {
            return Err(EngineError::AbsorbingSource(self.material.name));
        }
        match self.kind {
            Kind::Convex | Kind::Concave | Kind::Half => {
                check_range("the radius of a lens in µm", self.form, 0.52 * self.height, 80.0)?
            }
            Kind::Prism => check_range("the angle of a prism in degrees", self.form, 10.0, 90.0)?,
            Kind::Plate => check_range("the thickness of a plate in µm", self.form, 0.3, 10.0)?,
        };
        Ok(())
    }

    fn corners(&self) -> Vec<(f64, f64)> {
        let up = 0.5 * self.height;
        match self.kind {
            Kind::Prism => {
                let side = self.height * (0.5 * self.form.to_radians()).tan();
                vec![(-side, -up), (side, -up), (0.0, up)]
            }
            Kind::Plate => {
                let side = 0.5 * self.form;
                vec![(-side, -up), (side, -up), (side, up), (-side, up)]
            }
            _ => Vec::new(),
        }
    }

    pub fn contains(&self, px: f64, py: f64) -> bool {
        let (x, y) = turned((px - self.x, py - self.y), -self.tilt);
        let up = 0.5 * self.height;
        if y.abs() > up {
            return false;
        }
        match self.kind {
            Kind::Convex => x.abs() <= sag(self.form, up) - sag(self.form, y),
            Kind::Half => x <= 0.0 && -x <= sag(self.form, up) - sag(self.form, y),
            Kind::Concave => x.abs() <= 0.5 * CONCAVE_CENTRE + sag(self.form, y),
            Kind::Prism => x.abs() <= (up - y) * (0.5 * self.form.to_radians()).tan(),
            Kind::Plate => x.abs() <= 0.5 * self.form,
        }
    }

    pub fn edges(&self) -> Vec<Edge> {
        let up = 0.5 * self.height;
        let place = |point: (f64, f64)| {
            let (x, y) = turned(point, self.tilt);
            (x + self.x, y + self.y)
        };
        let line = |from, to| Edge::Line { from: place(from), to: place(to) };
        let arc = |centre: f64, middle: f64| Edge::Arc {
            centre: place((centre, 0.0)),
            radius: self.form,
            middle: middle + self.tilt,
            half: (up / self.form).asin(),
        };
        match self.kind {
            Kind::Convex => {
                let offset = self.form - sag(self.form, up);
                vec![arc(offset, PI), arc(-offset, 0.0)]
            }
            Kind::Half => {
                let offset = self.form - sag(self.form, up);
                vec![arc(offset, PI), line((0.0, -up), (0.0, up))]
            }
            Kind::Concave => {
                let middle = 0.5 * CONCAVE_CENTRE;
                let rim = middle + sag(self.form, up);
                vec![
                    arc(-self.form - middle, 0.0),
                    arc(self.form + middle, PI),
                    line((-rim, up), (rim, up)),
                    line((-rim, -up), (rim, -up)),
                ]
            }
            Kind::Prism | Kind::Plate => {
                let corners = self.corners();
                (0..corners.len()).map(|n| line(corners[n], corners[(n + 1) % corners.len()])).collect()
            }
        }
    }

    pub fn span(&self) -> (f64, f64) {
        let mut span = (f64::INFINITY, f64::NEG_INFINITY);
        for edge in self.edges() {
            for n in 0..=40 {
                let x = edge.point(f64::from(n) / 40.0).0;
                span = (span.0.min(x), span.1.max(x));
            }
        }
        span
    }

    pub fn outline(&self) -> Vec<(f64, f64)> {
        let mut edges = self.edges();
        let mut points: Vec<(f64, f64)> = Vec::new();
        while !edges.is_empty() {
            let last = points.last().copied();
            let far = |edge: &Edge| {
                last.map_or((0.0, false), |last| {
                    let gap = |share: f64| {
                        let point = edge.point(share);
                        (point.0 - last.0).hypot(point.1 - last.1)
                    };
                    (gap(0.0).min(gap(1.0)), gap(1.0) < gap(0.0))
                })
            };
            let next = (0..edges.len()).min_by(|a, b| far(&edges[*a]).0.total_cmp(&far(&edges[*b]).0)).unwrap_or(0);
            let back = far(&edges[next]).1;
            let edge = edges.swap_remove(next);
            let steps = if matches!(edge, Edge::Line { .. }) { 1 } else { 32 };
            points.extend((0..=steps).map(|n| {
                let share = f64::from(n) / f64::from(steps);
                edge.point(if back { 1.0 - share } else { share })
            }));
        }
        points
    }
}

impl Edge {
    fn point(&self, share: f64) -> (f64, f64) {
        match *self {
            Edge::Line { from, to } => (from.0 + share * (to.0 - from.0), from.1 + share * (to.1 - from.1)),
            Edge::Arc { centre, radius, middle, half } => {
                let angle = middle + (2.0 * share - 1.0) * half;
                (centre.0 + radius * angle.cos(), centre.1 + radius * angle.sin())
            }
        }
    }

    fn hit(&self, start: (f64, f64), way: (f64, f64)) -> Option<(f64, (f64, f64))> {
        match *self {
            Edge::Line { from, to } => {
                let along = (to.0 - from.0, to.1 - from.1);
                let across = way.0 * along.1 - way.1 * along.0;
                if across.abs() < 1e-14 {
                    return None;
                }
                let gap = (from.0 - start.0, from.1 - start.1);
                let distance = (gap.0 * along.1 - gap.1 * along.0) / across;
                let share = (gap.0 * way.1 - gap.1 * way.0) / across;
                let length = along.0.hypot(along.1);
                (distance > REACH && (0.0..=1.0).contains(&share))
                    .then_some((distance, (along.1 / length, -along.0 / length)))
            }
            Edge::Arc { centre, radius, middle, half } => {
                let gap = (start.0 - centre.0, start.1 - centre.1);
                let inward = gap.0 * way.0 + gap.1 * way.1;
                let rest = inward * inward - (gap.0 * gap.0 + gap.1 * gap.1 - radius * radius);
                if rest < 0.0 {
                    return None;
                }
                [-inward - rest.sqrt(), -inward + rest.sqrt()].into_iter().filter(|t| *t > REACH).find_map(|t| {
                    let normal = ((gap.0 + t * way.0) / radius, (gap.1 + t * way.1) / radius);
                    let turn = (normal.1.atan2(normal.0) - middle + PI).rem_euclid(TAU) - PI;
                    (turn.abs() <= half + 1e-12).then_some((t, normal))
                })
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lamp {
    Parallel,
    Point,
}

#[derive(Clone, Debug)]
pub struct Bench {
    pub pieces: Vec<Piece>,
    pub lamp: Lamp,
    pub width: f64,
    pub angle: f64,
}

#[derive(Clone, Debug)]
pub struct Path {
    pub wavelength_nm: f64,
    pub main: bool,
    pub start: f64,
    pub points: Vec<(f64, f64, f64)>,
    pub power: Vec<f64>,
    pub way: (f64, f64),
    pub leaves_right: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Reading {
    pub focus: Option<f64>,
    pub direction: Option<f64>,
    pub through: f64,
    pub aside: f64,
}

struct Walker {
    from: (f64, f64),
    way: (f64, f64),
    power: f64,
    travelled: f64,
    main: bool,
}

pub fn fresnel(from: f64, to: f64, cosine: f64, polarisation: Polarisation) -> Option<(f64, f64)> {
    let sine = from / to * (1.0 - cosine * cosine).max(0.0).sqrt();
    if sine >= 1.0 {
        return None;
    }
    let beyond = (1.0 - sine * sine).sqrt();
    let (a, b) = match polarisation {
        Polarisation::S => (from * cosine, to * beyond),
        Polarisation::P => (to * cosine, from * beyond),
    };
    Some((((a - b) / (a + b)).powi(2), beyond))
}

impl Bench {
    pub fn check(&self) -> Result<(), EngineError> {
        if self.pieces.len() > MOST_PIECES {
            return Err(EngineError::TooManyPieces(MOST_PIECES));
        }
        check_range("the width of the beam in µm", self.width, 1.0, 16.0)?;
        check_range("the angle of the beam in degrees", self.angle.to_degrees(), -30.0, 30.0)?;
        for piece in &self.pieces {
            piece.check()?;
            if piece.span().0 < 0.4 {
                return Err(EngineError::Blocked);
            }
        }
        Ok(())
    }

    pub fn waist(&self) -> f64 {
        if self.lamp == Lamp::Point {
            POINT_WAIST
        } else {
            0.5 * self.width
        }
    }

    pub fn end(&self) -> f64 {
        self.pieces.iter().map(|piece| piece.span().1).fold(0.0, f64::max)
    }

    pub fn geometry(&self) -> (Geometry, Vec<&'static Material>) {
        let mut materials = vec![&crate::materials::MATERIALS[0]];
        let mut shapes = Vec::new();
        for piece in &self.pieces {
            let slot = materials.iter().position(|material| material.key == piece.material.key).unwrap_or_else(|| {
                materials.push(piece.material);
                materials.len() - 1
            });
            shapes.push((Shape::Piece(*piece), slot));
        }
        (Geometry::Shapes { background: 0, shapes }, materials)
    }

    pub fn range_nm(&self) -> (f64, f64) {
        self.pieces.iter().fold((SHORTEST_NM, LONGEST_NM), |(low, high), piece| {
            (low.max(piece.material.range_um.0 * 1e3), high.min(piece.material.range_um.1 * 1e3))
        })
    }

    fn starts(&self, wavelength: f64, count: usize) -> Vec<Walker> {
        let reach = if self.lamp == Lamp::Point { (wavelength / (PI * POINT_WAIST)).min(0.9) } else { 1.0 };
        let places: Vec<f64> = match count {
            1 => vec![0.0],
            _ => (0..count).map(|n| 2.0 * n as f64 / (count - 1) as f64 - 1.0).collect(),
        };
        let total: f64 = places.iter().map(|place| (-2.0 * place * place).exp()).sum();
        places
            .iter()
            .map(|place| {
                let power = (-2.0 * place * place).exp() / total;
                let (from, angle) = match self.lamp {
                    Lamp::Point => ((0.0, 0.0), self.angle + (place * reach).asin()),
                    Lamp::Parallel => {
                        let height = place * 0.5 * self.width / self.angle.cos();
                        ((0.0, height), self.angle)
                    }
                };
                Walker { from, way: (angle.cos(), angle.sin()), power, travelled: 0.0, main: true }
            })
            .collect()
    }

    pub fn trace(
        &self,
        wavelength_nm: f64,
        polarisation: Polarisation,
        count: usize,
        reflections: bool,
    ) -> Result<Vec<Path>, EngineError> {
        self.check()?;
        let starts = self.starts(wavelength_nm * 1e-3, count);
        self.follow(starts, wavelength_nm, polarisation, reflections)
    }

    fn follow(
        &self,
        mut walkers: Vec<Walker>,
        wavelength_nm: f64,
        polarisation: Polarisation,
        reflections: bool,
    ) -> Result<Vec<Path>, EngineError> {
        check_range("the wavelength in nm", wavelength_nm, SHORTEST_NM, LONGEST_NM)?;
        let (geometry, materials) = self.geometry();
        let indices = materials
            .iter()
            .map(|material| Ok(material.index(wavelength_nm * 1e-3)?.re))
            .collect::<Result<Vec<_>, EngineError>>()?;
        let edges: Vec<Edge> = self.pieces.iter().flat_map(Piece::edges).collect();
        let faintest = FAINTEST / walkers.len() as f64;
        let mut paths = Vec::new();
        while let Some(mut walker) = walkers.pop() {
            let mut path = Path {
                wavelength_nm,
                main: walker.main,
                start: walker.travelled,
                points: vec![(walker.from.0, walker.from.1, walker.travelled)],
                power: Vec::new(),
                way: walker.way,
                leaves_right: false,
            };
            for hits in 0..=MOST_HITS {
                let (from, way) = (walker.from, walker.way);
                let next = edges.iter().filter_map(|edge| edge.hit(from, way)).min_by(|a, b| a.0.total_cmp(&b.0));
                let limit = leaving(from, way);
                let distance = next.map_or(limit, |(distance, _)| distance.min(limit));
                let point = (from.0 + distance * way.0, from.1 + distance * way.1);
                let near = (from.0 + 0.5 * distance * way.0, from.1 + 0.5 * distance * way.1);
                let inside = indices[geometry.material_at(near.0, near.1)];
                walker.travelled += inside * distance;
                path.points.push((point.0, point.1, walker.travelled));
                path.power.push(walker.power);
                walker.from = point;
                let Some((_, normal)) = next.filter(|(distance, _)| *distance < limit) else {
                    path.leaves_right = point.0 >= BENCH_LENGTH - 1e-6;
                    break;
                };
                if hits == MOST_HITS {
                    break;
                }
                let sample = |sign: f64| {
                    indices[geometry.material_at(point.0 + sign * PROBE * way.0, point.1 + sign * PROBE * way.1)]
                };
                let (before, after) = (sample(-1.0), sample(1.0));
                if (before - after).abs() < 1e-12 {
                    continue;
                }
                let facing = way.0 * normal.0 + way.1 * normal.1;
                let normal = if facing > 0.0 { (-normal.0, -normal.1) } else { normal };
                let cosine = facing.abs();
                let mirror = (way.0 + 2.0 * cosine * normal.0, way.1 + 2.0 * cosine * normal.1);
                match fresnel(before, after, cosine, polarisation) {
                    None => walker.way = mirror,
                    Some((returned, beyond)) => {
                        if reflections && walker.power * returned > faintest {
                            walkers.push(Walker {
                                from: point,
                                way: mirror,
                                power: walker.power * returned,
                                travelled: walker.travelled,
                                main: false,
                            });
                        }
                        let ratio = before / after;
                        let push = ratio * cosine - beyond;
                        walker.way = (ratio * way.0 + push * normal.0, ratio * way.1 + push * normal.1);
                        walker.power *= 1.0 - returned;
                    }
                }
            }
            path.way = walker.way;
            paths.push(path);
        }
        Ok(paths)
    }

    pub fn read(&self, paths: &[Path]) -> Reading {
        let end = self.end();
        let through = paths.iter().filter(|path| path.leaves_right).filter_map(|path| path.power.last()).sum();
        let lines: Vec<(f64, f64, f64)> = paths
            .iter()
            .filter(|path| path.main && path.way.0 > 1e-3)
            .filter_map(|path| {
                let slope = path.way.1 / path.way.0;
                let last = path.points.last()?;
                Some((*path.power.last()?, last.1 - slope * last.0, slope))
            })
            .collect();
        let total: f64 = lines.iter().map(|line| line.0).sum();
        if total <= 0.0 {
            return Reading { focus: None, direction: None, through, aside: 0.0 };
        }
        let mean =
            |pick: fn(&(f64, f64, f64)) -> f64| lines.iter().map(|line| line.0 * pick(line)).sum::<f64>() / total;
        let (start, slope) = (mean(|line| line.1), mean(|line| line.2));
        let (mut spread, mut shared) = (0.0, 0.0);
        for (power, a, b) in &lines {
            spread += power * (b - slope) * (b - slope) / total;
            shared += power * (a - start) * (b - slope) / total;
        }
        let right: f64 =
            paths.iter().filter(|path| path.main && path.leaves_right).filter_map(|path| path.power.last()).sum();
        let aside = 1.0 - right / total;
        let focus = (spread > 1e-9 && aside < 0.02)
            .then_some(-shared / spread)
            .filter(|x| *x > end && *x < 10.0 * BENCH_LENGTH);
        Reading { focus, direction: Some(slope.atan().to_degrees()), through, aside }
    }

    pub fn paraxial(&self, wavelength_nm: f64) -> Result<Option<f64>, EngineError> {
        let straight = self.pieces.iter().all(|piece| piece.tilt == 0.0 && piece.y == 0.0 && piece.kind != Kind::Prism);
        if !straight || self.angle != 0.0 || self.pieces.is_empty() {
            return Ok(None);
        }
        let mut order = self.pieces.clone();
        order.sort_by(|a, b| a.x.total_cmp(&b.x));
        let (mut height, mut slope, mut at) = match self.lamp {
            Lamp::Parallel => (1.0, 0.0, 0.0),
            Lamp::Point => (0.0, 1.0, 0.0),
        };
        for piece in &order {
            let index = piece.material.index(wavelength_nm * 1e-3)?.re;
            let depth = sag(piece.form.max(0.52 * piece.height), 0.5 * piece.height);
            let faces = match piece.kind {
                Kind::Convex => [(piece.x - depth, 1.0 / piece.form), (piece.x + depth, -1.0 / piece.form)],
                Kind::Half => [(piece.x - depth, 1.0 / piece.form), (piece.x, 0.0)],
                Kind::Concave => [
                    (piece.x - 0.5 * CONCAVE_CENTRE, -1.0 / piece.form),
                    (piece.x + 0.5 * CONCAVE_CENTRE, 1.0 / piece.form),
                ],
                _ => [(piece.x - 0.5 * piece.form, 0.0), (piece.x + 0.5 * piece.form, 0.0)],
            };
            if faces[0].0 < at {
                return Ok(None);
            }
            for ((place, bend), (before, after)) in faces.into_iter().zip([(1.0, index), (index, 1.0)]) {
                height += slope * (place - at);
                slope = (before * slope - (after - before) * bend * height) / after;
                at = place;
            }
        }
        let focus = at - height / slope;
        Ok((slope.abs() > 1e-9 && focus > at && focus < 10.0 * BENCH_LENGTH).then_some(focus))
    }
}

fn leaving(from: (f64, f64), way: (f64, f64)) -> f64 {
    let along = if way.0 > 0.0 { (BENCH_LENGTH - from.0) / way.0 } else { -from.0 / way.0.min(-1e-300) };
    let up = if way.1 > 0.0 { (BENCH_HALF - from.1) / way.1 } else { (-BENCH_HALF - from.1) / way.1.min(-1e-300) };
    along.min(up).max(0.0)
}
