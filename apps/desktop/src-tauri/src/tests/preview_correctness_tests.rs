//! Regression tests for the smooth-preview correctness fixes.
//!
//! Each test pins a specific failure mode named in the implementation plan and
//! asserts the invariant that the fix restored — not just that the code runs.

use std::sync::atomic::Ordering;

use crate::commands::preview::RENDER_SUPERSEDED_MESSAGE;
use crate::tests::helpers::seeded_app;

/// T1: the identity for a still request is allocated BEFORE the scheduler
/// admits it, so the worker must not advance the generation again.
///
/// The old order was submit-under-N, then bump N -> N+1 in the worker, whose
/// `cancel_obsolete(N+1)` cancelled the very job that had just bumped. That was
/// a deterministic self-cancel, visible as "superseded" stills on pause/scrub.
#[test]
fn begin_still_request_does_not_cancel_its_own_job() {
    let app = seeded_app();
    let before = app.preview_generation.load(Ordering::Acquire);

    let epoch = app
        .begin_still_request(0.0, false)
        .expect("a non-transport still is always admitted");

    assert_eq!(
        epoch.generation,
        before + 1,
        "the request advances exactly one generation"
    );
    assert!(
        !epoch.cancel.load(Ordering::Acquire),
        "the job's own cancel token is fresh and unset"
    );
    assert!(
        app.render_output_is_current(epoch.generation, epoch.revision),
        "the generation/revision the job is admitted under is still current"
    );
}

/// T1: a transport still must be rejected unless it targets the paused
/// playhead AND no preroll is armed. This validation now happens before the
/// bump, and a rejected request must leave the generation untouched so it
/// cannot invalidate a still that is already in flight.
#[test]
fn begin_still_request_rejects_a_mismatched_transport_position() {
    let app = seeded_app();
    let before = app.preview_generation.load(Ordering::Acquire);

    let err = match app.begin_still_request(1.0e9, true) {
        Ok(_) => panic!("a far-off transport still must be superseded"),
        Err(err) => err,
    };

    assert_eq!(err, RENDER_SUPERSEDED_MESSAGE);
    assert_eq!(
        app.preview_generation.load(Ordering::Acquire),
        before,
        "a rejected request must not advance the generation"
    );
}

/// R12: detaching a specific context must not tear down a different one.
///
/// A canvas unmounting calls detach with its own context id; if that id is not
/// the live attachment the call is a no-op. Without this guard a remount or a
/// comparison view could detach another canvas's stream and freeze its monitor.
#[test]
fn detach_if_context_only_matches_the_requested_context() {
    let app = seeded_app();

    // No stream is attached, so no context id can match.
    assert!(!app.frame_stream.detach_if_context(0));
    assert!(!app.frame_stream.detach_if_context(12_345));
}