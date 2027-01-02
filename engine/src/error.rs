use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum EngineError {
    #[error("{name} must lie between {low} and {high}")]
    OutOfRange { name: &'static str, low: f64, high: f64 },
    #[error("unknown {kind} '{value}'")]
    UnknownOption { kind: &'static str, value: String },
    #[error("the published data of {material} cover {low:.0} to {high:.0} nm, not {asked} nm")]
    NoData { material: &'static str, low: f64, high: f64, asked: f64 },
    #[error("{0} absorbs light, so it cannot be the medium the light comes from")]
    AbsorbingSource(&'static str),
    #[error("a pulse needs a transparent material with a dispersion formula, and {0} has none")]
    NoPulseModel(&'static str),
    #[error("the core needs a higher refractive index than the cladding")]
    NoGuiding,
    #[error("this guide has no mode of order {order}; the highest is {highest}")]
    NoMode { order: usize, highest: usize },
    #[error("a stack can hold at most {0} films")]
    TooManyFilms(usize),
    #[error("the bench can hold at most {0} pieces")]
    TooManyPieces(usize),
    #[error("a piece covers the lamp; move it to the right")]
    Blocked,
    #[error("this scene needs {millions} million cells, above the limit of {limit} million; use a coarser grid")]
    TooLarge { millions: f64, limit: f64 },
    #[error("the simulation was stopped")]
    Stopped,
    #[error("only the drawing of the scene was asked for")]
    OnlySketched,
}

pub fn check_range(name: &'static str, value: f64, low: f64, high: f64) -> Result<f64, EngineError> {
    if value.is_finite() && (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(EngineError::OutOfRange { name, low, high })
    }
}
