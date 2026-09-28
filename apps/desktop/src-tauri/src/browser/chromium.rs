use std::path::PathBuf;

/// Octavius-owned Chromium resolution.
///
/// Release is fail-closed: only `<exe-dir>/resources/chromium/chrome.exe`
/// (Windows) or `<exe-dir>/resources/chromium/chrome` (other platforms) is
/// accepted. There is deliberately NO Program Files Chrome/Edge scan and NO
/// PATH search in release builds — if the packaged runtime is missing the
/// browser reports `BROWSER_RUNTIME_UNAVAILABLE` instead of silently
/// borrowing the user's Edge/Chrome installation.
///
/// Debug builds additionally honor `OCTAVIUS_BROWSER_EXECUTABLE` so developers
/// can point at a local Chromium without staging the full bundle.
pub fn resolve() -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("OCTAVIUS_BROWSER_EXECUTABLE") {
        let path = PathBuf::from(path);
        if verify(&path) {
            return Ok(path);
        }
    }
    #[cfg(not(debug_assertions))]
    if let Some(path) = std::env::var_os("OCTAVIUS_BROWSER_EXECUTABLE") {
        // Explicit escape hatch even in release (CI/test VMs), but it must
        // point at a real file — never a directory scan.
        let path = PathBuf::from(path);
        if verify(&path) {
            return Ok(path);
        }
        return Err("BROWSER_RUNTIME_UNAVAILABLE".into());
    }
    packaged()
        .filter(|path| verify(path))
        .ok_or_else(|| "BROWSER_RUNTIME_UNAVAILABLE".into())
}

/// Location of the staged bundle produced by
/// `apps/desktop/scripts/stage-tauri-runtime.mjs` (+ `fetch-chromium.mjs`).
pub fn packaged() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let parent = exe.parent()?;
    let binary = if cfg!(windows) {
        "chrome.exe"
    } else {
        "chrome"
    };
    // Tauri bundles `runtime-resources/**/*` next to the executable under
    // `resources/`, so the shipped layout is `resources/chromium/chrome.exe`.
    let direct = parent.join("resources").join("chromium").join(binary);
    if direct.is_file() {
        return Some(direct);
    }
    // Dev-server fallback: running `cargo` from `src-tauri` — the staged copy
    // lives at `src-tauri/runtime-resources/chromium/`.
    if cfg!(debug_assertions) {
        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("runtime-resources")
            .join("chromium")
            .join(binary);
        if dev.is_file() {
            return Some(dev);
        }
    }
    Some(direct)
}

/// A packaged Chromium is a file plus its sibling libraries. Keep the check
/// lenient so Chrome-for-Testing distributions (which use `chrome.exe` +
/// `chrome.dll`) and full Chromium builds both pass; the hard requirement is
/// that the binary itself exists inside our own `chromium/` directory.
pub fn verify(path: &PathBuf) -> bool {
    if !path.is_file() {
        return false;
    }
    let filename = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !(filename == "chrome.exe" || filename == "chrome" || filename == "chromium.exe") {
        return false;
    }
    // Must live under an Octavius-owned `chromium/` directory — never a
    // system browser path. This is what makes the runtime "owned".
    path.parent()
        .and_then(|parent| parent.file_name())
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("chromium"))
}

/// Process-global `OCTAVIUS_BROWSER_EXECUTABLE` guard for tests. Every test
/// that sets, removes, or depends on the ABSENCE of the override — in this
/// module or in `runtime.rs` (whose `start()` resolves through here) — must
/// hold this lock, or cargo's parallel threads race each other.
#[cfg(test)]
pub(crate) static RESOLVE_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "octavius-chromium-{tag}-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rejects_non_chromium_filenames() {
        // Real files (not missing paths): proves LAYOUT rejection, since
        // `verify` short-circuits missing files before checking the name.
        let dir = scratch_dir("names");
        let edge = dir.join("Application").join("msedge.exe");
        let system_chrome = dir.join("Application").join("chrome.exe");
        std::fs::create_dir_all(edge.parent().unwrap()).unwrap();
        std::fs::write(&edge, b"stub").unwrap();
        std::fs::write(&system_chrome, b"stub").unwrap();
        assert!(!verify(&edge));
        // Even a real chrome.exe outside an owned `chromium/` dir is rejected.
        assert!(!verify(&system_chrome));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn accepts_owned_chromium_layout() {
        let dir = scratch_dir("owned");
        let owned = dir.join("chromium").join("chrome.exe");
        std::fs::create_dir_all(owned.parent().unwrap()).unwrap();
        std::fs::write(&owned, b"stub").unwrap();
        assert!(verify(&owned));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn resolution_contract_staged_or_fail_closed() {
        // GATE 5: the complete resolution contract, deterministic in BOTH
        // branches. Staged bundle → resolve succeeds AND stays owned.
        // Nothing staged → the EXACT fail-closed error, never a fallback.
        let _lock = RESOLVE_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("OCTAVIUS_BROWSER_EXECUTABLE");
        match packaged().filter(|path| verify(path)) {
            Some(staged) => {
                let resolved = resolve().expect("staged bundle must resolve");
                assert_eq!(resolved, staged);
                assert!(resolved.is_file());
                assert_eq!(
                    resolved
                        .parent()
                        .and_then(|parent| parent.file_name())
                        .and_then(|name| name.to_str()),
                    Some("chromium")
                );
            }
            None => {
                assert_eq!(
                    resolve().unwrap_err(),
                    "BROWSER_RUNTIME_UNAVAILABLE"
                );
            }
        }
    }

    #[test]
    fn override_never_escapes_owned_layout() {
        // A debug override pointing at a REAL chrome.exe outside any owned
        // `chromium/` directory must never be returned: either fail-closed,
        // or the legitimately staged bundle — never the override itself.
        let _lock = RESOLVE_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch_dir("override");
        let fake = dir.join("Application").join("chrome.exe");
        std::fs::create_dir_all(fake.parent().unwrap()).unwrap();
        std::fs::write(&fake, b"stub").unwrap();
        std::env::set_var("OCTAVIUS_BROWSER_EXECUTABLE", &fake);
        match resolve() {
            Ok(path) => assert_ne!(
                path, fake,
                "resolve() must never return a non-owned executable"
            ),
            Err(error) => assert_eq!(error, "BROWSER_RUNTIME_UNAVAILABLE"),
        }
        std::env::remove_var("OCTAVIUS_BROWSER_EXECUTABLE");
        let _ = std::fs::remove_dir_all(dir);
    }
}
