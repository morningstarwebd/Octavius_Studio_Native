//! Temporal kind validation tests conforming to §5.4, §15.10.1, and Invariant I14.

use octavius_vcs::merge::conflict::ConflictKind;
use octavius_vcs::schema::manifest::{all_properties, generate_coverage_report, lookup_property};
use octavius_vcs::schema::property::{TemporalKind, TimeDomain};
use octavius_vcs::schema::validation::{
    check_temporal_merge_conflict, validate_temporal_assignment, TemporalValidationError,
};

#[test]
fn test_temporal_kind_mismatch_duration_for_position() {
    let schema = lookup_property("clip.display.from").expect("clip.display.from must be registered");
    assert_eq!(schema.temporal.unwrap().kind, TemporalKind::Position);

    let err = validate_temporal_assignment(
        schema,
        TemporalKind::Duration, // Illegal mismatch
        TimeDomain::CommonTimeline,
    );
    assert_eq!(
        err,
        Err(TemporalValidationError::KindMismatch {
            path: "clip.display.from".to_string(),
            expected: TemporalKind::Position,
            actual: TemporalKind::Duration,
        })
    );
}

#[test]
fn test_temporal_domain_mismatch() {
    let schema = lookup_property("clip.trim.from").expect("clip.trim.from must be registered");
    assert_eq!(schema.temporal.unwrap().domain, TimeDomain::SourceMedia);

    let err = validate_temporal_assignment(
        schema,
        TemporalKind::Position,
        TimeDomain::CommonTimeline, // Illegal domain mismatch
    );
    assert_eq!(
        err,
        Err(TemporalValidationError::DomainMismatch {
            path: "clip.trim.from".to_string(),
            expected: TimeDomain::SourceMedia,
            actual: TimeDomain::CommonTimeline,
        })
    );
}

#[test]
fn test_check_temporal_merge_conflict_emits_conflict_object() {
    let schema = lookup_property("sequence.duration").expect("sequence.duration must be registered");
    let conflict = check_temporal_merge_conflict(
        schema,
        "sequence",
        "seq-1",
        TemporalKind::Position, // Duration expected
    );
    assert!(conflict.is_some());
    let c = conflict.unwrap();
    assert_eq!(c.kind, ConflictKind::TemporalKindMismatch);
    assert_eq!(c.entity_type, "sequence");
    assert_eq!(c.entity_id, "seq-1");
}

#[test]
fn test_manifest_lite_full_coverage_and_report_generation() {
    let count = all_properties().count();
    assert!(count >= 24, "Expected >= 24 registered fields, got {count}");

    let report = generate_coverage_report();
    println!("\n=== MANIFEST-LITE COVERAGE REPORT ===\n{}\n======================================", report);
    assert!(report.contains("| Property / Collection Path | Support Level |"));
    assert!(report.contains("| `project.id` | **Fully Supported** |"));
    assert!(report.contains("| `project.sequences` | **Fully Supported** |"));
    assert!(report.contains("| `project.media_assets` | **Fully Supported** |"));
    assert!(report.contains("| `project.timeline_markers` | **Fully Supported** |"));
    assert!(report.contains("| `ui.markIn` | **Fully Supported** |"));
    assert!(report.contains("| `ui.markOut` | **Fully Supported** |"));
    assert!(report.contains("| `project.transitions` | Partially Supported |"));
    assert!(report.contains("| `project.keyframes` | Opaque |"));
    assert!(report.contains("| `project.ui` | Unsupported (Transient) |"));
}
