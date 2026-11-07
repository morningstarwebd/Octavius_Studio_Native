//! Schema definition module for Octavius VCS.

pub mod clip_schema;
pub mod core_schema;
pub mod manifest;
pub mod project_schema;
pub mod property;
pub mod validation;

pub use manifest::{all_properties, lookup_property};
pub use property::*;
pub use validation::*;
