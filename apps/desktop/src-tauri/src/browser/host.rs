//! **Native ownership of the embedded browser.**
//!
//! # UI Thread Invariants
//! Nothing that parses, scores, allocates a model, or performs heavy work
//! may run on the UI thread. All heavy perception and DOM analysis is offloaded.

pub mod types;
pub mod facade;
#[cfg(test)]
pub mod imp;
#[cfg(test)]
mod tests;

pub use types::*;
pub use facade::*;
