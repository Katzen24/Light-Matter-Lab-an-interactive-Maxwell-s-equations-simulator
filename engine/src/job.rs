use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use crate::error::EngineError;
use crate::fdtd::{Run, Settled};
use crate::scenes::Picture;

const PREPARED: f64 = 0.04;
const SOLVED: f64 = 0.95;

#[derive(Debug, Default)]
pub struct Monitor {
    share: AtomicU64,
    step: AtomicU64,
    expected: AtomicU64,
    stopped: AtomicBool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    pub share: f64,
    pub step: u64,
    pub expected: u64,
}

impl Monitor {
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    pub fn check(&self) -> Result<(), EngineError> {
        if self.stopped.load(Ordering::Relaxed) {
            Err(EngineError::Stopped)
        } else {
            Ok(())
        }
    }

    pub fn progress(&self) -> Progress {
        Progress {
            share: f64::from_bits(self.share.load(Ordering::Relaxed)),
            step: self.step.load(Ordering::Relaxed),
            expected: self.expected.load(Ordering::Relaxed),
        }
    }

    fn reach(&self, share: f64) {
        let share = share.max(self.progress().share).min(1.0);
        self.share.store(share.to_bits(), Ordering::Relaxed);
    }

    pub fn prepared(&self) {
        self.reach(PREPARED);
    }

    pub fn solved(&self) {
        self.reach(SOLVED);
    }

    pub fn finished(&self) {
        self.reach(1.0);
    }

    pub fn advance(&self, step: usize, expected: usize) -> Result<(), EngineError> {
        let expected = expected.max(step).max(1);
        self.step.store(step as u64, Ordering::Relaxed);
        self.expected.store(expected as u64, Ordering::Relaxed);
        self.reach(PREPARED + (SOLVED - PREPARED) * step as f64 / expected as f64);
        self.check()
    }
}

#[derive(Debug)]
pub struct Forecast {
    run: Run,
    seen: Vec<(usize, f64)>,
}

impl Forecast {
    pub fn new(run: Run) -> Self {
        Self { run, seen: Vec::new() }
    }

    pub fn steps(&mut self, settled: &Settled) -> usize {
        if settled.periods > 0 && self.seen.last().is_none_or(|last| last.0 < settled.periods) {
            self.seen.push((settled.periods, settled.change.max(1e-12).ln()));
        }
        (self.periods() * self.run.period as f64) as usize + self.run.period
    }

    fn periods(&self) -> f64 {
        let least = self.run.least as f64;
        let Some(&(now, level)) = self.seen.last() else { return least };
        let first = self.seen.len().saturating_sub(1 + (self.seen.len() / 4).max(4));
        let (before, higher) = self.seen[first];
        let left = level - self.run.tolerance.ln();
        if now < self.run.least || left <= 0.0 || before == now {
            return least.max(now as f64);
        }
        let fall = (higher - level) / (now - before) as f64;
        let more = if fall > 1e-6 { left / fall } else { now as f64 };
        (now as f64 + more).min(self.run.most as f64)
    }
}

#[derive(Debug, Default)]
pub struct Job {
    pub shape: Option<f64>,
    pub sketch: bool,
    pub monitor: Monitor,
    pub drawing: Mutex<Option<Picture>>,
}

impl Job {
    pub fn keep(&self, picture: Picture) -> EngineError {
        if let Ok(mut drawing) = self.drawing.lock() {
            *drawing = Some(picture);
        }
        EngineError::OnlySketched
    }

    pub fn drawn(&self) -> Option<Picture> {
        self.drawing.lock().ok()?.take()
    }
}
