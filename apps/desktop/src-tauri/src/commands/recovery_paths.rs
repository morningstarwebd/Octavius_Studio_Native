//! Path containment for crash-recovery IPC.
//!
//! Recovery commands receive a candidate path from the renderer. Nothing in
//! that string is trusted: the only legal root is derived from server-side
//! `AppState::assets_base`. Canonicalization also resolves junctions/symlinks,
//! so a reparse point that escapes the root is rejected by the `starts_with`
//! check rather than being trusted by its textual path.

use std::path::{Path, PathBuf};

use octavius_format::{recovery_root, SNAPSHOT_FILE};

/// Validates a caller-supplied recovery candidate path.
///
/// Returns `(snapshot_path, session_dir)`, both canonical. The caller may only
/// ever delete `session_dir`, never its parent or any sibling directory.
pub(crate) fn validate_recovery_candidate(
    base_dir: &Path,
    candidate_path: &str,
) -> Result<(PathBuf, PathBuf), String> {
    if candidate_path.trim().is_empty() {
        return Err("Recovery candidate path is empty.".to_string());
    }

    let root = recovery_root(base_dir)
        .canonicalize()
        .map_err(|e| format!("Recovery root is unavailable: {e:#}"))?;
    let candidate = Path::new(candidate_path)
        .canonicalize()
        .map_err(|e| format!("Recovery candidate does not exist: {e:#}"))?;

    if !candidate.starts_with(&root) {
        return Err("Recovery candidate is outside the recovery root.".to_string());
    }
    if candidate.file_name().and_then(|n| n.to_str()) != Some(SNAPSHOT_FILE) {
        return Err("Recovery candidate must be a session snapshot file.".to_string());
    }

    let session_dir = candidate
        .parent()
        .ok_or_else(|| "Recovery candidate has no parent directory.".to_string())?
        .to_path_buf();
    if session_dir.parent() != Some(root.as_path()) {
        return Err("Recovery candidate must be a direct child of the recovery root.".to_string());
    }

    Ok((candidate, session_dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_base(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("octavius-recovery-paths-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(recovery_root(&dir)).expect("recovery root");
        dir
    }

    #[test]
    fn accepts_a_real_candidate_inside_the_recovery_root() {
        let base = temp_base("valid");
        let session = recovery_root(&base).join("12345-678");
        fs::create_dir_all(&session).expect("session");
        let snapshot = session.join(SNAPSHOT_FILE);
        fs::write(&snapshot, b"snapshot").expect("snapshot");

        let (candidate, dir) = validate_recovery_candidate(&base, snapshot.to_str().unwrap()).expect("valid");
        assert_eq!(candidate, snapshot.canonicalize().unwrap());
        assert_eq!(dir, session.canonicalize().unwrap());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_an_absolute_path_outside_the_recovery_root() {
        let base = temp_base("outside");
        let outside = std::env::temp_dir().join(format!("octavius-recovery-outside-{}", std::process::id()));
        fs::write(&outside, b"do not delete").expect("outside file");

        let err = validate_recovery_candidate(&base, outside.to_str().unwrap()).unwrap_err();
        assert!(err.contains("outside the recovery root"), "{err}");
        assert!(outside.is_file(), "validation must not delete the outside file");

        let _ = fs::remove_file(&outside);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_a_traversal_path_that_resolves_outside_the_root() {
        let base = temp_base("traversal");
        let session = recovery_root(&base).join("sess");
        fs::create_dir_all(&session).expect("session");
        let traversal = session.join("..").join("..").join("victim.txt");
        fs::write(base.join("victim.txt"), b"victim").expect("victim");

        let err = validate_recovery_candidate(&base, traversal.to_str().unwrap()).unwrap_err();
        assert!(err.contains("outside the recovery root"), "{err}");
        assert!(base.join("victim.txt").is_file(), "the victim file must survive");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_a_non_snapshot_file_inside_the_root() {
        let base = temp_base("wrong-name");
        let notes = recovery_root(&base).join("notes.txt");
        fs::write(&notes, b"notes").expect("notes");

        let err = validate_recovery_candidate(&base, notes.to_str().unwrap()).unwrap_err();
        assert!(err.contains("session snapshot file"), "{err}");
        assert!(notes.is_file());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_a_nested_snapshot_that_is_not_a_direct_child_of_root() {
        let base = temp_base("nested");
        let nested = recovery_root(&base).join("sess").join("nested");
        fs::create_dir_all(&nested).expect("nested");
        let snapshot = nested.join(SNAPSHOT_FILE);
        fs::write(&snapshot, b"snapshot").expect("snapshot");

        let err = validate_recovery_candidate(&base, snapshot.to_str().unwrap()).unwrap_err();
        assert!(err.contains("direct child"), "{err}");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_a_nonexistent_candidate() {
        let base = temp_base("missing");
        let missing = recovery_root(&base).join("gone").join(SNAPSHOT_FILE);
        let err = validate_recovery_candidate(&base, missing.to_str().unwrap()).unwrap_err();
        assert!(err.contains("does not exist"), "{err}");
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(windows)]
    #[test]
    fn rejects_a_junction_that_escapes_the_recovery_root() {
        let base = temp_base("junction");
        let outside = std::env::temp_dir().join(format!(
            "octavius-recovery-junction-victim-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&outside);
        fs::create_dir_all(&outside).expect("outside dir");
        let victim = outside.join(SNAPSHOT_FILE);
        fs::write(&victim, b"must survive").expect("victim snapshot");

        let link = recovery_root(&base).join("escape-session");
        fs::create_dir_all(&link).expect("link parent");
        let create = std::process::Command::new("cmd")
            .args([
                "/c",
                "mklink",
                "/J",
                link.to_str().unwrap(),
                outside.to_str().unwrap(),
            ])
            .output()
            .expect("mklink");
        if !create.status.success() {
            // Junction creation is not permitted in this environment; the
            // absolute-path and traversal tests still cover containment.
            let _ = fs::remove_dir_all(&base);
            let _ = fs::remove_dir_all(&outside);
            return;
        }

        let through_junction = link.join(SNAPSHOT_FILE);
        let err =
            validate_recovery_candidate(&base, through_junction.to_str().unwrap()).unwrap_err();
        assert!(err.contains("outside the recovery root"), "{err}");
        assert!(victim.is_file(), "the junction target must survive validation");

        let _ = fs::remove_dir_all(&link);
        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(&outside);
    }
}
