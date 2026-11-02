//! Tests revision consistency and race condition handling during in-flight project saves.
//!
//! Specifically validates:
//! 1. A user edits the project while a background save is running.
//! 2. The system saves the exact captured revision without tearing or mutation.
//! 3. HEAD is updated to that exact captured revision.
//! 4. Subsequent in-flight edits are correctly left marked unsaved (`is_dirty == true`).
//! 5. A follow-up save captures the second revision and cleanly establishes `is_dirty == false`.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::VcsEngine;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tempfile::tempdir;

#[test]
fn test_revision_consistency_race_condition() {
    let temp_dir = tempdir().expect("Failed to create tempdir");
    let engine = VcsEngine::open_or_init(temp_dir.path(), "proj-revision-race")
        .expect("Failed to init repo");

    // Simulated application state matching AppState
    let initial_project = create_test_project("Race Test");
    let store_project = Arc::new(Mutex::new(initial_project.clone()));
    let store_revision = Arc::new(AtomicU64::new(10));
    let saved_revision = Arc::new(AtomicU64::new(0));

    // Initial check: current is 10, saved is 0 -> dirty
    assert_ne!(
        store_revision.load(Ordering::SeqCst),
        saved_revision.load(Ordering::SeqCst)
    );

    // Step 1: Save begins (captures snapshot & revision under lock)
    let (captured_project, captured_rev) = {
        let proj = store_project.lock().unwrap().clone();
        let rev = store_revision.load(Ordering::SeqCst);
        (proj, rev)
    };
    assert_eq!(captured_rev, 10);

    // Step 2: Spawn background save thread with simulated delay
    let engine_clone = engine.clone();
    let saved_revision_clone = saved_revision.clone();
    let save_handle = thread::spawn(move || {
        // Simulate IO delay
        thread::sleep(Duration::from_millis(60));

        let res = engine_clone
            .save_version(&captured_project, Some("Version at rev 10".into()), None, None)
            .expect("Failed to save rev 10");

        // Synchronize saved revision to the exact captured revision
        saved_revision_clone.store(captured_rev, Ordering::SeqCst);
        res
    });

    // Step 3: Concurrently while save is in-flight, user edits project (Revision 11)
    thread::sleep(Duration::from_millis(20));
    {
        let mut proj = store_project.lock().unwrap();
        // Edit clip display timing
        if let Some(clip) = proj.clips.get_mut("clip-video-interview-1") {
            clip.display.from += 2500.0;
        }
        store_revision.fetch_add(1, Ordering::SeqCst); // Revision becomes 11
    }

    // Step 4: Wait for save thread to finish
    let save_v1_res = save_handle.join().expect("Save thread panicked");
    assert!(save_v1_res.is_new);
    assert_eq!(save_v1_res.summary.sequence_number, 1);

    // Step 5: Verify race condition invariants
    let current_rev = store_revision.load(Ordering::SeqCst);
    let saved_rev = saved_revision.load(Ordering::SeqCst);
    let is_dirty = current_rev != saved_rev;

    assert_eq!(current_rev, 11, "Current revision should be 11");
    assert_eq!(saved_rev, 10, "Saved revision should reflect the captured revision 10");
    assert!(is_dirty, "Project must remain marked dirty because revision 11 was not yet saved");

    // Verify HEAD commit contains exactly revision 10's content, NOT revision 11
    let head_branch = engine.repo.get_head_branch().unwrap();
    let head_commit_id = head_branch.head_commit_id.unwrap();
    let head_commit = engine.repo.read_commit(&head_commit_id).unwrap();
    let saved_snapshot = engine.repo.read_snapshot(&head_commit.snapshot_id).unwrap();
    let decoded_proj = saved_snapshot.decode_project().unwrap();

    assert_eq!(
        decoded_proj.clips.get("clip-video-interview-1").unwrap().display.from,
        initial_project.clips.get("clip-video-interview-1").unwrap().display.from,
        "Snapshot at HEAD must contain revision 10's unchanged timing"
    );

    // Step 6: Follow-up save captures revision 11
    let (p11, r11) = {
        let proj = store_project.lock().unwrap().clone();
        let rev = store_revision.load(Ordering::SeqCst);
        (proj, rev)
    };
    let save_v2_res = engine
        .save_version(&p11, Some("Version at rev 11".into()), None, None)
        .expect("Failed to save rev 11");
    saved_revision.store(r11, Ordering::SeqCst);

    assert!(save_v2_res.is_new);
    assert_eq!(save_v2_res.summary.sequence_number, 2);

    // Now current == saved == 11, dirty is false
    assert_eq!(store_revision.load(Ordering::SeqCst), 11);
    assert_eq!(saved_revision.load(Ordering::SeqCst), 11);
    assert!(! (store_revision.load(Ordering::SeqCst) != saved_revision.load(Ordering::SeqCst)));
}
