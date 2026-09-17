//! octavius-tauri-shell — additive bridge only.
//!
//! RULE: the React UI in `../editor-ui` is loaded EXACTLY as-is
//! (devUrl → Next dev server). Nothing here changes visuals or behavior.
//! These `octavius_*` commands delegate to the EXISTING engine crates
//! (`../../rust/engine/crates/*` + `native-export-runtime/crates/*`).
//! The web UI does NOT call them yet — that wiring happens only after the
//! side-by-side diff report (playback / timeline / transitions).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Types (JSON over the Tauri IPC boundary)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Versions {
    pub shell: String,
    pub protocol: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeResult {
    pub path: String,
    pub kind: String,
    pub duration_ms: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub hash: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeStatus {
    pub connection: String,
    pub compatibility: String,
    pub runtime_version: String,
    pub protocol_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectIo {
    pub path: String,
    pub bytes: usize,
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Liveness check. No engine involvement.
#[tauri::command]
fn octavius_ping() -> String {
    "octavius-ok".to_string()
}

/// Versions so the manual test can confirm which engine is wired.
#[tauri::command]
fn octavius_versions() -> Versions {
    Versions {
        shell: env!("CARGO_PKG_VERSION").to_string(),
        protocol: ner_protocol::PROTOCOL_VERSION.to_string(),
    }
}

/// Empty project straight from the EXISTING engine
/// (`octavius-core::create_empty_project` — same constructor the
/// Slint shell uses). Proves the Tauri process shares the real store
/// model without touching the web UI.
#[tauri::command]
fn octavius_new_project() -> Result<serde_json::Value, String> {
    let project = octavius_core::create_empty_project("Untitled video");
    serde_json::to_value(&project).map_err(|e| format!("{e:#}"))
}

/// Native file probe via the EXISTING `octavius-media` pipeline
/// (ffprobe resolver + SHA-256 hashing). Browser `probeMetaData` equivalent.
#[tauri::command]
fn octavius_probe_media(path: String) -> ProbeResult {
    let p = PathBuf::from(&path);
    let hash = octavius_media::media_hash::sha256_of_file(&p).ok();
    match octavius_media::media_probe::probe_file(&p) {
        Ok(m) => {
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            ProbeResult {
                path,
                kind: format!("{:?}", octavius_media::AssetKind::from_extension(&ext)),
                duration_ms: m.duration_ms,
                width: m.width,
                height: m.height,
                hash,
                error: None,
            }
        }
        Err(e) => ProbeResult {
            path,
            kind: "Unknown".to_string(),
            duration_ms: None,
            width: None,
            height: None,
            hash,
            error: Some(format!("{e:#}")),
        },
    }
}

/// Native open-file dialog (replaces `<input type=file>` only when the UI
/// opts in — NOT wired yet, so current web behavior is unchanged).
#[tauri::command]
fn octavius_pick_media() -> Option<String> {
    rfd::FileDialog::new()
        .add_filter(
            "Media",
            &[
                "mp4", "webm", "mov", "mkv", "mp3", "wav", "ogg", "jpg", "jpeg", "png", "svg",
                "gif", "webp",
            ],
        )
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}

/// Save raw project JSON to native FS (mirrors the web autosave payload).
/// Validation stays in the engine (`Store`); this is transport only.
#[tauri::command]
fn octavius_project_save(path: String, contents: String) -> Result<ProjectIo, String> {
    std::fs::write(&path, contents.as_bytes()).map_err(|e| format!("{e:#}"))?;
    Ok(ProjectIo {
        path,
        bytes: contents.len(),
    })
}

/// Load raw project JSON from native FS.
#[tauri::command]
fn octavius_project_load(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("{e:#}"))
}

/// Runtime status shaped like `use-native-runtime.ts` `RuntimeState`
/// so a future one-line UI opt-in can reuse it. Currently informational:
/// connected + protocol "1.0" (same compat rule as the web detector).
#[tauri::command]
fn octavius_runtime_status() -> RuntimeStatus {
    RuntimeStatus {
        connection: "connected".to_string(),
        compatibility: if ner_protocol::PROTOCOL_VERSION == "1.0" {
            "compatible".to_string()
        } else {
            "incompatible".to_string()
        },
        runtime_version: env!("CARGO_PKG_VERSION").to_string(),
        protocol_version: ner_protocol::PROTOCOL_VERSION.to_string(),
    }
}

// Keep the export-manager + playback crates linked so the shell can grow
// into them after the diff report (bind-only, no second engine).
#[allow(dead_code)]
fn _link_engine_crates() {
    let _ = std::mem::size_of::<octavius_app::export_manager::ExportJob>();
    let _ = std::mem::size_of::<octavius_playback::PlaybackEngine>();
}

/// Tauri entry point shared with `main.rs`.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            octavius_ping,
            octavius_versions,
            octavius_new_project,
            octavius_probe_media,
            octavius_pick_media,
            octavius_project_save,
            octavius_project_load,
            octavius_runtime_status,
        ])
        .run(tauri::generate_context!())
        .expect("octavius tauri shell failed to run");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_is_stable() {
        assert_eq!(octavius_ping(), "octavius-ok");
    }

    #[test]
    fn versions_match_protocol_1_0() {
        assert_eq!(octavius_versions().protocol, "1.0");
    }

    #[test]
    fn new_project_serializes() {
        let v = octavius_new_project().expect("empty project serializes");
        assert!(v.get("clips").is_some());
    }

    #[test]
    fn probe_missing_file_reports_error_without_panic() {
        let r = octavius_probe_media("Z:/definitely/not/here/clip.mp4".to_string());
        assert!(r.error.is_some());
    }
}
