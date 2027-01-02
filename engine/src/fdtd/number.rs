use std::ops::{Add, AddAssign, Mul, Sub, SubAssign};

pub trait Real:
    Copy
    + Default
    + PartialOrd
    + Send
    + Sync
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + AddAssign
    + SubAssign
    + 'static
{
    fn of(value: f64) -> Self;
    fn wide(self) -> f64;
    fn flushed(self) -> Self;
}

impl Real for f64 {
    #[inline(always)]
    fn of(value: f64) -> Self {
        value
    }

    #[inline(always)]
    fn wide(self) -> f64 {
        self
    }

    #[inline(always)]
    fn flushed(self) -> Self {
        self
    }
}

const TINY: f32 = 1e-20;

impl Real for f32 {
    #[inline(always)]
    fn of(value: f64) -> Self {
        value as f32
    }

    #[inline(always)]
    fn wide(self) -> f64 {
        f64::from(self)
    }

    #[inline(always)]
    fn flushed(self) -> Self {
        (self + TINY) - TINY
    }
}
