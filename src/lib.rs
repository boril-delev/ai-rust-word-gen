pub mod cli;
pub mod config;
pub mod error;
pub mod format;
pub mod generation;
pub mod model;
pub mod sampling;
pub mod storage;
pub mod symbol;
pub mod training;

pub use cli::run;
pub use error::{Error, FormatError};
pub use generation::generate;
pub use model::{Model, Table};
pub use symbol::{Letter, State, Symbol};
pub use training::{Trainer, train};
