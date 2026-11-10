//! Snap session endpoint contract (`commands/snap.rs`).
//!
//! The magnetic-snap session is the per-drag state holder on the native
//! side: hysteresis lock state MUST persist across `evaluate` calls (a
//! fresh engine per call would jitter at the lock threshold), and an
//! unknown session id must fail loudly, never quietly return a raw pass
//! (that would silently corrupt the live drag).

use crate::*;
use octavius_core::model::Clip;

fn clip(id: &str, track: &str, from: f64, to: f64) -> Clip {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "type": "video",
        "trackId": track,
        "display": { "from": from, "to": to },
        "trim": { "from": from, "to": to },
        "details": {},
    }))
    .expect("clip fixture")
}

#[test]
fn snap_session_lifecycle_hysteresis_and_fail_closed() {
    let clips = vec![
        clip("a", "v1", 0.0, 1000.0),
        clip("b", "v1", 2000.0, 3000.0),
    ];
    let session = crate::commands::snap::octavius_snap_begin(clips, Some(0.0)).expect("begin");

    // End edge 2990 vs b.end=3000: within the 2px lock zone (ppm 0.1 → 20 ms).
    // The allow_overlap path (live drag) must hold position 2500 (locked,
    // passes through the neighbour) — the clamped path would be pushed to 3000.
    let r = crate::commands::snap::octavius_snap_evaluate(
        session,
        2490.0,
        500.0,
        0.1,
        "a".into(),
        "v1".into(),
        Some(true),
        Some(true),
    )
    .expect("evaluate");
    assert!(r.locked, "lock must engage within 2px");
    assert_eq!(r.position, 2500.0);
    assert_eq!(r.snap_edge, Some(3000.0));
    assert_eq!(r.snap_edge_type.as_deref(), Some("end"));
    assert_eq!(r.boundary_clip_id.as_deref(), Some("b"));

    // Hysteresis persists across evaluations in the SAME session — pointer
    // sits 20 ms inside the zone, still locked.
    let r = crate::commands::snap::octavius_snap_evaluate(
        session,
        2490.0,
        500.0,
        0.1,
        "a".into(),
        "v1".into(),
        Some(true),
        Some(true),
    )
    .expect("evaluate 2");
    assert!(r.locked);

    // snap_enabled = false → raw passthrough, never a guessed position.
    let r = crate::commands::snap::octavius_snap_evaluate(
        session,
        1234.5,
        500.0,
        0.1,
        "a".into(),
        "v1".into(),
        Some(false),
        Some(true),
    )
    .expect("disabled passthrough");
    assert_eq!(r.position, 1234.5);
    assert!(!r.locked && !r.in_magnetic_zone);

    // Stale/unknown session id must fail loudly — never a silent raw fallback.
    assert!(crate::commands::snap::octavius_snap_evaluate(
        999_999,
        0.0,
        100.0,
        1.0,
        "a".into(),
        "v1".into(),
        None,
        None,
    )
    .is_err());

    // End is idempotent — second end reports nothing lived.
    assert!(crate::commands::snap::octavius_snap_end(session));
    assert!(!crate::commands::snap::octavius_snap_end(session));
}
