//! Octavius Studio Native — Project file and application data
//!
//! `.octproj` contract: versioned JSON (SNAPSHOT_VERSION = 2) that is the
//! single portable representation of editing semantics. Never contains UI
//! framework types.

pub mod app_data;
pub mod octproj;

pub use app_data::{AppData, AppDataPaths};
pub use octproj::{OctProj, OctProjError, OCTPROJ_VERSION};
