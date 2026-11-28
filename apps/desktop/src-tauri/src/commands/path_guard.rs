//! Small, pure filesystem validators for renderer-supplied IPC values.
//!
//! These functions never trust the caller's string to define its own root.
//! The root always comes from `AppState`; the caller only supplies a name or a
//! directory beneath that root.

use std::path::{Path, PathBuf};

/// Returns a conservative file-name stem that cannot contain separators,
/// `..`, or absolute-path syntax.
pub(crate) fn safe_stem(raw: &str) -> String {
    const FALLBACK: &str = "octavius-report";
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return FALLBACK.to_string();
    }
    let core = if trimmed.to_ascii_lowercase().ends_with(".json") {
        &trimmed[..trimmed.len() - 5]
    } else {
        trimmed
    };
    let stem: String = core
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let stem = stem.trim_matches('-').trim_start_matches('.');
    if stem.is_empty() {
        return FALLBACK.to_string();
    }
    stem.chars().take(120).collect()
}

/// Returns a report file name with a guaranteed `.json` suffix.
pub(crate) fn safe_report_name(raw: &str) -> String {
    format!("{}.json", safe_stem(raw))
}

/// Canonicalizes a caller-supplied directory and proves it is inside a
/// server-owned root. Returns the canonical directory on success.
pub(crate) fn contained_existing_dir(root: &Path, dir: &Path) -> Result<PathBuf, String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("Containment root is unavailable: {e:#}"))?;
    let dir = dir
        .canonicalize()
        .map_err(|e| format!("Output directory does not exist: {e:#}"))?;
    if !dir.starts_with(&root) {
        return Err("Output directory is outside the application-owned root.".to_string());
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn report_names_are_sanitised() {
        assert_eq!(safe_report_name("run 1"), "run-1.json");
        assert_eq!(safe_report_name("run-1.json"), "run-1.json");
        assert_eq!(safe_report_name("../escape"), "escape.json");
        assert_eq!(safe_report_name(""), "octavius-report.json");
        assert!(safe_report_name(&"a".repeat(400)).len() <= 125);
        assert!(!safe_report_name("C:\\Windows\\system").contains('\\'));
        assert!(!safe_report_name("\\\\server\\share\\file").contains('\\'));
    }

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("octavius-path-guard-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("root");
        dir
    }

    #[test]
    fn accepts_a_directory_inside_the_root() {
        let root = temp_root("valid");
        let child = root.join("thumbnails");
        fs::create_dir_all(&child).expect("child");
        assert_eq!(contained_existing_dir(&root, &child).unwrap(), child.canonicalize().unwrap());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_an_absolute_directory_outside_the_root() {
        let root = temp_root("outside");
        let outside = std::env::temp_dir().join(format!("octavius-path-guard-victim-{}", std::process::id()));
        fs::create_dir_all(&outside).expect("outside");
        let err = contained_existing_dir(&root, &outside).unwrap_err();
        assert!(err.contains("outside"), "{err}");
        let _ = fs::remove_dir_all(&outside);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_traversal_that_resolves_outside_the_root() {
        let root = temp_root("traversal");
        let nested = root.join("a").join("b");
        fs::create_dir_all(&nested).expect("nested");
        let traversal = nested.join("..").join("..").join("..");
        let err = contained_existing_dir(&root, &traversal).unwrap_err();
        assert!(err.contains("outside"), "{err}");
        let _ = fs::remove_dir_all(&root);
    }
}
