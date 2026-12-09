use std::io;
use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("failed to read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },

    #[error("failed to write {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },

    #[error("invalid model file {}: {source}", path.display())]
    Model { path: PathBuf, source: FormatError },

    #[error("could not find the data directory; pass --model <path>")]
    NoDataDirectory,

    #[error("failed to write the output: {0}")]
    Output(#[source] io::Error),
}

#[derive(Debug, Error)]
pub enum FormatError {
    #[error(transparent)]
    Json(#[from] serde_json::Error),

    #[error("unsupported version {found} (expected {expected})")]
    UnsupportedVersion { found: u32, expected: u32 },

    #[error("unknown state {0:?}")]
    UnknownState(String),

    #[error("unknown symbol {symbol:?} in the table of {state:?}")]
    UnknownSymbol { state: String, symbol: String },
}
