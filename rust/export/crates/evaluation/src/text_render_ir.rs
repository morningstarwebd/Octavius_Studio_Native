//! TextRenderIR — the single canonical text/caption visual contract.
//!
//! Re-exports all domain submodules: types, validation, builder, typography,
//! parity, and consumption matrices.

pub mod builder;
pub mod consumption;
pub mod parity;
pub mod typography;
pub mod types;
pub mod validation;

#[cfg(test)]
mod tests;

pub use builder::*;
pub use consumption::*;
pub use parity::*;
pub use typography::*;
pub use types::*;
pub use validation::*;
