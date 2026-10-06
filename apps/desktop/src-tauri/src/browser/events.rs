//! **Native browser events — the policy half.** (Phase 5.)
//!
//! WebView2 is a browser *engine*; it raises navigation, popup, download and
//! permission events, and until this module existed nothing subscribed to any of
//! them (verified by grep: no `add_NavigationStarting`, `add_DownloadStarting`,
//! `add_NewWindowRequested` or `add_PermissionRequested` anywhere in the tree).
//! That is why a `target="_blank"` link tried to open an external window, why a
//! download was emulated with a throwaway tab and a filesystem poll, and why
//! research had to poll the URL for up to fifteen seconds to learn a page had
//! committed.
//!
//! This module holds the parts of those events that are pure decisions: given
//! the raw WebView2 arguments, what should the browser *do*? They are separated
//! from the COM subscription in [`super::host`] so the rules are unit-tested
//! without launching a window — the same split [`super::region`] uses for
//! geometry.
//!
//! ```text
//!   ICoreWebView2 event
//!        │
//!        ▼
//!   events.rs  ── pure decision ──▶  host.rs applies it to the tab registry
//!        │                                   │
//!        └──────── raw arguments ────────────┘
//! ```
//!
//! ## What this module must never become
//!
//! It decides nothing about rendering, storage, cookies or sessions. Those are
//! the engine's. It only answers product questions the engine declines to:
//! "same browser or a popup?", "auto-allow this permission or ask the human?",
//! "where does this download land?".

use std::path::{Path, PathBuf};

/// Where a `NewWindowRequested` should open.
///
/// There is exactly one answer, and the enum exists to make that a decision
/// rather than an omission: `window.open()`, `target="_blank"` and a popup all
/// resolve to a new tab **in the same `BrowserHost`/session**. A second
/// top-level window is the second browser the architecture contract forbids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewWindowRoute {
    /// Create a tab on the same host and mark the request handled.
    SameBrowser,
}

/// The single routing rule. Kept a function — and not inlined at the callback —
/// so "a popup never escapes into a second browser" is pinned by a test.
pub fn route_new_window(uri: Option<&str>, _user_initiated: bool) -> NewWindowRoute {
    let _ = uri;
    NewWindowRoute::SameBrowser
}

/// How a permission request is treated.
///
/// The split is the product rule from the plan: *safe/non-sensitive →
/// policy-controlled; sensitive → user control*. Nothing sensitive is ever
/// silently allowed on the agent's behalf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionClass {
    /// Safe to grant without a human: autoplay and the like.
    Safe,
    /// Camera, microphone, clipboard, geolocation, sensors: the user decides.
    Sensitive,
}

/// What native should do with one request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision {
    /// Set the WebView2 state to `ALLOW` without asking.
    Allow,
    /// Set `DENY`. Reserved: no current rule denies unconditionally.
    Deny,
    /// Leave the state at `DEFAULT` (WebView2 prompts) **and** surface the tab
    /// to the human as `WAITING_FOR_USER`, because an owner who is not the human
    /// cannot answer a prompt the human never sees.
    AskUser,
}

/// The names WebView2 gives its permission kinds, as stable strings.
///
/// Numeric constants are an ABI; the string is what a policy, a log and a test
/// share. The mapping is total: an unknown kind is `"unknown"`, never a panic.
pub fn permission_kind_name(raw: i32) -> &'static str {
    match raw {
        1 => "microphone",
        2 => "camera",
        3 => "geolocation",
        4 => "notifications",
        5 => "other_sensors",
        6 => "clipboard_read",
        7 => "multiple_automatic_downloads",
        8 => "midi_system_exclusive_messages",
        9 => "file_read_write",
        10 => "autoplay",
        11 => "local_fonts",
        12 => "window_management",
        _ => "unknown",
    }
}

/// Classify a permission kind. Total over every string, including unknowns.
///
/// An unknown kind is treated as **sensitive**: the safe direction is to make a
/// human look, never to grant a capability nobody classified.
pub fn classify_permission(kind: &str) -> PermissionClass {
    match kind {
        // Non-sensitive: the browser may play media the page already contains.
        "autoplay" => PermissionClass::Safe,
        _ => PermissionClass::Sensitive,
    }
}

/// The permission policy. `user_initiated` is WebView2's own
/// `IsUserInitiated`, and it only ever *narrows* the answer: a request a person
/// triggered by clicking can be left to WebView2's own prompt, but it is never
/// auto-allowed just because a click preceded it.
pub fn decide_permission(kind: &str, _user_initiated: bool) -> PermissionDecision {
    match classify_permission(kind) {
        PermissionClass::Safe => PermissionDecision::Allow,
        PermissionClass::Sensitive => PermissionDecision::AskUser,
    }
}

/// The lifecycle of one browser download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadState {
    InProgress,
    Completed,
    Interrupted,
}

/// Map `COREWEBVIEW2_DOWNLOAD_STATE` onto the product's three states. Unknown
/// values read as in-progress: the download either still completes or times out,
/// and neither is "done".
pub fn download_state_of(raw: i32) -> DownloadState {
    match raw {
        2 => DownloadState::Completed,
        1 => DownloadState::Interrupted,
        _ => DownloadState::InProgress,
    }
}

/// The filename a download should land under.
///
/// Prefers the last path segment of the URI, falls back to a generic name, and
/// sanitises hard: no directory separators, no parent components, no control
/// characters. This is a security boundary — the value ends up in
/// `SetResultFilePath` — so it is a pure function with its own tests rather than
/// string surgery at the COM call site.
pub fn filename_from_uri(uri: &str) -> String {
    let without_query = uri.split(['?', '#']).next().unwrap_or("");
    let last = without_query
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim();
    let decoded = percent_decode(last);
    sanitize_filename(&decoded)
}

/// Strip a suggested filename down to a single safe path component.
pub fn sanitize_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let mut out = String::with_capacity(base.len());
    for ch in base.chars() {
        if ch.is_control() {
            continue;
        }
        match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => out.push('_'),
            _ => out.push(ch),
        }
    }
    let trimmed = out.trim_matches(['.', ' ']).to_string();
    if trimmed.is_empty() {
        "download".to_string()
    } else {
        trimmed
    }
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
            if let Some(byte) = hex.and_then(|text| u8::from_str_radix(text, 16).ok()) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// A destination inside `root` that does not clobber an existing file.
///
/// "No duplicate filename ambiguity": WebView2 sends `DownloadStarting` before
/// the file exists, so two downloads named `clip.mp4` would otherwise resolve to
/// the same path and the second would silently replace the first. This appends
/// ` (2)`, ` (3)`, … before the extension, bounded so a hostile directory cannot
/// spin forever.
pub fn unique_download_path(root: &Path, filename: &str, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let safe = sanitize_filename(filename);
    let candidate = root.join(&safe);
    if !exists(&candidate) {
        return candidate;
    }
    let path = Path::new(&safe);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("download");
    let extension = path.extension().and_then(|value| value.to_str());
    for counter in 2..10_000 {
        let name = match extension {
            Some(extension) => format!("{stem} ({counter}).{extension}"),
            None => format!("{stem} ({counter})"),
        };
        let candidate = root.join(name);
        if !exists(&candidate) {
            return candidate;
        }
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_new_window_request_stays_in_the_same_browser() {
        // `target="_blank"`, `window.open()` and a popup all resolve to a tab on
        // the same host; a second top-level window is a second browser.
        for uri in [
            Some("https://example.com/"),
            None,
        ] {
            assert_eq!(
                route_new_window(uri, true),
                NewWindowRoute::SameBrowser,
                "an external popup would be a second browser"
            );
            assert_eq!(route_new_window(uri, false), NewWindowRoute::SameBrowser);
        }
    }

    #[test]
    fn permission_kind_names_are_total() {
        assert_eq!(permission_kind_name(2), "camera");
        assert_eq!(permission_kind_name(1), "microphone");
        assert_eq!(permission_kind_name(3), "geolocation");
        assert_eq!(permission_kind_name(10), "autoplay");
        assert_eq!(permission_kind_name(0), "unknown");
        assert_eq!(permission_kind_name(-7), "unknown");
        assert_eq!(permission_kind_name(9999), "unknown");
    }

    #[test]
    fn sensitive_permissions_are_never_auto_allowed() {
        for kind in [
            "camera",
            "microphone",
            "geolocation",
            "clipboard_read",
            "other_sensors",
            "local_fonts",
            "unknown",
        ] {
            assert_eq!(classify_permission(kind), PermissionClass::Sensitive);
            assert_eq!(
                decide_permission(kind, true),
                PermissionDecision::AskUser,
                "{kind} must reach the human, even when user-initiated"
            );
        }
    }

    #[test]
    fn safe_permissions_are_policy_controlled() {
        assert_eq!(classify_permission("autoplay"), PermissionClass::Safe);
        assert_eq!(
            decide_permission("autoplay", false),
            PermissionDecision::Allow
        );
    }

    #[test]
    fn download_states_map_total_and_fail_safe() {
        assert_eq!(download_state_of(0), DownloadState::InProgress);
        assert_eq!(download_state_of(1), DownloadState::Interrupted);
        assert_eq!(download_state_of(2), DownloadState::Completed);
        // An unknown future state is not "done".
        assert_eq!(download_state_of(42), DownloadState::InProgress);
    }

    #[test]
    fn a_filename_is_taken_from_the_uri_and_sanitised() {
        assert_eq!(
            filename_from_uri("https://cdn.example.com/media/clip.mp4?token=abc"),
            "clip.mp4"
        );
        assert_eq!(
            filename_from_uri("https://example.com/a%20b/c%2Fd.mp4"),
            "d.mp4",
            "a percent-encoded separator must not survive as a path separator"
        );
        assert_eq!(filename_from_uri("https://example.com/"), "download");
        assert_eq!(filename_from_uri(""), "download");
    }

    #[test]
    fn a_filename_never_escapes_its_directory() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("..\\..\\windows\\system32"), "system32");
        assert_eq!(sanitize_filename("."), "download");
        assert_eq!(sanitize_filename("   "), "download");
        assert_eq!(sanitize_filename("a\u{0}b.mp4"), "ab.mp4");
    }

    #[test]
    fn a_duplicate_name_does_not_clobber_the_first_download() {
        let root = Path::new("/tmp/downloads");
        let taken = ["clip.mp4".to_string()];
        let picked = unique_download_path(root, "clip.mp4", |path| {
            path.file_name()
                .and_then(|value| value.to_str())
                .is_some_and(|name| taken.contains(&name.to_string()))
        });
        assert_eq!(picked.file_name().and_then(|v| v.to_str()), Some("clip (2).mp4"));

        let free = unique_download_path(root, "new.mp4", |_| false);
        assert_eq!(free.file_name().and_then(|v| v.to_str()), Some("new.mp4"));
    }
}
