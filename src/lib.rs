#![allow(clippy::needless_borrows_for_generic_args)]
pub use msbt::Endianness;
pub mod botw;
#[cfg(feature = "cli")]
pub mod cli;
pub mod model;
#[cfg(feature = "cli")]
pub mod subcommand;
mod util;

pub use crate::model::Msyt;
pub type Result<T> = std::result::Result<T, anyhow::Error>;
