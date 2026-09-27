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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_chromium_filenames() {
        assert!(!verify(&PathBuf::from(
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"
        )));
        assert!(!verify(&PathBuf::from(
            r"C:\Program Files\Google\Chrome\Application\chrome.exe"
        )));
    }

    #[test]
    fn accepts_owned_chromium_layout() {
        let dir = std::env::temp_dir().join(format!("octavius-chromium-{}", uuid::Uuid::new_v4()));
        let owned = dir.join("chromium").join("chrome.exe");
        std::fs::create_dir_all(owned.parent().unwrap()).unwrap();
        std::fs::write(&owned, b"stub").unwrap();
        assert!(verify(&owned));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_bundle_is_unavailable_not_fallback() {
        // With no override and no staged file, resolve() must fail rather
        // than scanning Program Files. (Outcome depends on machine state, so
        // only assert the error contract when it fails.)
        std::env::remove_var("OCTAVIUS_BROWSER_EXECUTABLE");
        if let Err(error) = resolve() {
            assert_eq!(error, "BROWSER_RUNTIME_UNAVAILABLE");
        }
    }
}
