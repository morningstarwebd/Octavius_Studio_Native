//! Unified static `manifest-lite` property registry conforming to §14.0, §5.5, and §C3.
//!
//! **ADVISORY ONLY — NOT AUTHORITATIVE.** This registry exists for doc-level
//! coverage reporting (§14.0). The authoritative source of subsystem ownership
//! is the `SubsystemRegistry` built from adapter schemas
//! (`create_core_subsystem_registry`); `write_candidate` and the publication
//! gate resolve ownership through it, never through this file. Entries here
//! may drift from adapter schemas; on any disagreement, adapter schemas win.
//! Declared-unsupported values here are historical, not enforced. (F-10)

use super::clip_schema::CLIP_PROPERTIES;
use super::core_schema::CORE_PROPERTIES;
use super::project_schema::PROJECT_PROPERTIES;
use super::property::{PropertySchema, SupportLevel};

pub fn lookup_property(path: &str) -> Option<&'static PropertySchema> {
    all_properties().find(|p| p.path == path)
}

pub fn all_properties() -> impl Iterator<Item = &'static PropertySchema> {
    CORE_PROPERTIES
        .iter()
        .chain(CLIP_PROPERTIES.iter())
        .chain(PROJECT_PROPERTIES.iter())
}

/// Generates the mandatory 4-column Phase coverage report (§14.0, §20.7).
pub fn generate_coverage_report() -> String {
    let mut out = String::new();
    out.push_str("| Property / Collection Path | Support Level | Merge Policy | Temporal Kind / Notes |\n");
    out.push_str("| :--- | :--- | :--- | :--- |\n");

    for p in all_properties() {
        let level_str = match p.support_level {
            SupportLevel::FullySupported => "**Fully Supported**",
            SupportLevel::PartiallySupported => "Partially Supported",
            SupportLevel::Opaque => "Opaque",
            SupportLevel::Unsupported => "Unsupported (Transient)",
        };
        let policy_str = format!("{:?}", p.merge_policy);
        let notes_str = if let Some(ref sem) = p.temporal {
            format!("{:?} in {:?}", sem.kind, sem.domain)
        } else if p.transient {
            "Transient UI state (stripped during canonicalization)".to_string()
        } else {
            format!("ValueType::{:?}", p.value_type)
        };
        out.push_str(&format!("| `{}` | {} | `{}` | {} |\n", p.path, level_str, policy_str, notes_str));
    }
    out
}
