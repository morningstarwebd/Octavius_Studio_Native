//! Stage A instrumentation tests: hook existence, stage order, recording and
//! bounded memory. These prove the measurement hooks are real and correlated,
//! not merely that a function called `record_import` exists.

use std::sync::Mutex;

use ner_protocol::perf::{DedupeResult, ImportSample};

use crate::preview_perf::{perf, record_import};

// The perf registry is process-wide. Serialize stateful tests so counter
// deltas and ring contents are not raced by sibling tests.
static IMPORT_TEST_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn ingest_and_import_timing_hooks_exist_in_source_order() {
    // PRA-12: validate the CURRENT single-pass invariant (Item 4B), not the
    // retired two-pass hash-then-copy structure. The invariant: source bytes
    // are read exactly once by `copy_and_hash_staged` (hash folded into the
    // staged copy), so `timing.hash_us` stays 0 and there is no separate
    // source-hash pass in asset_store. A regression to two passes trips
    // these assertions; the behavioral half (hash correctness, dedupe,
    // timing fields) is covered in asset_store's own tests.
    let asset_store =
        include_str!("../../../../../rust/engine/crates/octavius-app/src/asset_store.rs");
    assert!(asset_store.contains("fn copy_and_hash_staged"), "single-pass staged copy+hash must exist");
    assert_eq!(
        asset_store.matches("copy_and_hash_staged(source").count(),
        2,
        "exactly one definition + one call site may exist (found a second staged pass?)"
    );
    assert!(
        !asset_store.contains("sha256_of_file("),
        "asset_store must not re-hash the source in a separate pass"
    );
    assert!(
        asset_store.contains("timing.hash_us = 0"),
        "single-pass timing contract: hash time folds into copy_us"
    );
    assert!(asset_store.contains("pub struct IngestTiming"));
    assert!(asset_store.contains("ingest_media_file_as_timed"));

    let media_ops =
        include_str!("../../../../../rust/engine/crates/octavius-app/src/media_ops.rs");
    assert!(media_ops.contains("pub struct ProbeTiming"));
    assert!(media_ops.contains("let probe_t0 = Instant::now()"));
    assert!(media_ops.contains("prepare_import_with_provenance_timed"));

    let media = include_str!("../commands/media.rs");
    let probe = media.find("prepare_import_with_provenance_timed").unwrap();
    let commit = media.find("let commit_t0 = std::time::Instant::now()").unwrap();
    let record = media.find("record_import(ImportSample").unwrap();
    assert!(probe < commit, "probe must be measured before commit");
    assert!(commit < record, "commit must be measured before recording");
    assert!(media.contains("let slot_wait_us = slot_t0.elapsed().as_micros()"));
    assert!(media.contains("under_contention"));
}

#[test]
fn recording_an_import_feeds_the_shared_registry() {
    let _guard = IMPORT_TEST_LOCK.lock().unwrap();
    let was_enabled = perf().is_enabled();
    perf().set_enabled(true);
    perf().clear_import_samples();
    let before = perf().import_counters();
    let id = perf().next_import_request_id();
    record_import(ImportSample {
        request_id: id,
        dedupe_result: DedupeResult::Miss,
        slot_wait_us: 12,
        hash_us: 300,
        copy_us: 900,
        probe_us: 450,
        commit_us: 80,
        total_us: 1_800,
        bytes: 1_024,
        under_contention: true,
        ..Default::default()
    });
    let after = perf().import_counters();
    assert_eq!(after.imports, before.imports + 1);
    assert_eq!(after.dedupe_misses, before.dedupe_misses + 1);
    assert_eq!(after.under_contention, before.under_contention + 1);
    assert_eq!(after.hash_total_us, before.hash_total_us + 300);

    let samples = perf().import_samples();
    let last = samples.last().expect("a sample must be retained");
    assert_eq!(last.request_id, id);
    assert_eq!(last.hash_us, 300);
    assert_eq!(last.copy_us, 900);
    assert_eq!(last.probe_us, 450);
    assert_eq!(last.slot_wait_us, 12);
    assert!(last.under_contention);
    perf().set_enabled(was_enabled);
}

#[test]
fn dedupe_outcomes_are_counted_separately() {
    let _guard = IMPORT_TEST_LOCK.lock().unwrap();
    let before = perf().import_counters();
    for result in [DedupeResult::Miss, DedupeResult::Hit, DedupeResult::Restaged] {
        record_import(ImportSample {
            dedupe_result: result,
            ..Default::default()
        });
    }
    let after = perf().import_counters();
    assert_eq!(after.dedupe_misses, before.dedupe_misses + 1);
    assert_eq!(after.dedupe_hits, before.dedupe_hits + 1);
    assert_eq!(after.dedupe_restages, before.dedupe_restages + 1);
}

#[test]
fn import_sample_ring_is_bounded_under_sustained_recording() {
    let _guard = IMPORT_TEST_LOCK.lock().unwrap();
    let was_enabled = perf().is_enabled();
    perf().set_enabled(true);
    perf().clear_import_samples();
    let cap = perf().import_ring_capacity();
    let start = perf().next_import_request_id();
    for i in 0..(cap as u64 + 50) {
        record_import(ImportSample {
            request_id: start + i + 1,
            ..Default::default()
        });
    }
    let samples = perf().import_samples();
    assert_eq!(samples.len(), cap, "import ring must never exceed capacity");
    // Oldest retained must be newer than the first recorded in this burst.
    assert!(samples[0].request_id > start);
    perf().set_enabled(was_enabled);
}
