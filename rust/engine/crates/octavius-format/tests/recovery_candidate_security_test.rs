//! G1 / finding P6: `discard_candidate` must not delete outside the recovery root.
//!
//! The desktop caller validates the path today, but caller-side validation is
//! not a library security boundary. This exercises the public API directly.

use octavius_format::discard_candidate;
use std::fs;
use std::path::PathBuf;

fn unique_base(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "octavius-recovery-sec-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn discard_candidate_rejects_traversal_out_of_recovery_root() {
    let base = unique_base("traversal");
    fs::create_dir_all(base.join("Recovery")).unwrap();
    let sentinel = base.join("sentinel");
    fs::create_dir_all(&sentinel).unwrap();
    fs::write(sentinel.join("keep.txt"), b"keep").unwrap();

    let err =
        discard_candidate(&base, "../sentinel").expect_err("traversal session id must be rejected");
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    assert!(
        sentinel.join("keep.txt").is_file(),
        "sentinel outside the recovery root was deleted"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn discard_candidate_still_removes_a_real_candidate() {
    let base = unique_base("happy");
    let candidate = base.join("Recovery").join("session-1");
    fs::create_dir_all(&candidate).unwrap();
    fs::write(candidate.join("snapshot.octavius"), b"{}").unwrap();

    discard_candidate(&base, "session-1").unwrap();
    assert!(!candidate.exists());

    let _ = fs::remove_dir_all(&base);
}
