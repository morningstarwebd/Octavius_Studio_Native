//! The five Tauri commands for the unified preview-render pipeline.
//!
//! These are the ONLY bridge surface the UI is allowed to touch for the
//! cache: each one is registered in `generate_handler!` and each one has an
//! allowlist entry in `verify/bridge-wiring-allowlist.json` (reason +
//! ledger + contract test + wiredOn).

use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::Arc;

use tauri::State;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

use octavius_preview_cache::manifest::PreviewSegmentState;
use octavius_preview_cache::profile::PreviewQualityTier;
use octavius_preview_cache::table::ChunkStatusTable;

use crate::AppState;

/// The user toggled the pipeline on/off.
#[tauri::command]
pub async fn octavius_preview_render_set_enabled(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    let service = state.preview_render.service()?;
    service.set_enabled(enabled);
    if enabled {
        // The status context needs the current profile + table up front so
        // the first bar paint is geometrically correct (the reader worker
        // would also build it, but not faster than the first UI beat).
        super::service::rebuild_table(&service.shared, &*state);
    }
    Ok(())
}

/// "Render In-to-Out": enqueue a job over the marked range, or the full
/// sequence when the marks are absent.
#[tauri::command]
pub async fn octavius_preview_render_generate(
    state: State<'_, AppState>,
    from_ms: Option<f64>,
    to_ms: Option<f64>,
    tier: Option<String>,
) -> Result<String, String> {
    let service = state.preview_render.service()?;
    if !service.enabled() {
        service.set_enabled(true);
        super::service::rebuild_table(&service.shared, &*state);
    }
    if let Some(ref tier_label) = tier {
        let parsed = match tier_label.as_str() {
            "quarter" => Some(PreviewQualityTier::Quarter),
            "half" => Some(PreviewQualityTier::Half),
            "full" => Some(PreviewQualityTier::Full),
            _ => None,
        };
        if let Some(tier) = parsed {
            service.set_tier(tier);
        } else {
            return Err(format!("unknown_preview_render_tier:{tier_label}"));
        }
    }
    service.enqueue_render(&*state, from_ms, to_ms)
}

/// Cancel one job, or every job when `job_id` is absent.
#[tauri::command]
pub async fn octavius_preview_render_cancel(
    state: State<'_, AppState>,
    job_id: Option<String>,
) -> Result<(), String> {
    let service = state.preview_render.service()?;
    service.cancel(job_id.as_deref());
    Ok(())
}

/// The current status table (a cmdline pull for tests and for first paint;
/// the ongoing stream arrives through `octavius://preview-render-status`).
#[tauri::command]
pub async fn octavius_preview_render_status(
    state: State<'_, AppState>,
) -> Result<PreviewRenderStatusWire, String> {
    let service = state.preview_render.service()?;
    super::service::rebuild_table(&service.shared, &*state);
    let table: Arc<ChunkStatusTable> = service.status_snapshot();
    let context = service.shared.render_context();
    let segments = table
        .chunks
        .iter()
        .map(|(range, status)| {
            // The table only knows durable states (ready/missing/failed
            // artifact). Live worker states (queued/rendering/stale/
            // cancelled/failed for THIS key) exist only in the broadcaster
            // map, so a pull must overlay them — otherwise every live bake
            // reads as permanently "missing" here. A ready artifact always
            // wins: committed work is the truth.
            let wire_state = if status.state == PreviewSegmentState::Ready {
                super::status::state_to_wire(status.state).to_string()
            } else {
                match service.shared.status.current_status(range) {
                    Some(live) if live.expected_key_hash == status.key.short_hash() => live.state,
                    _ => super::status::state_to_wire(status.state).to_string(),
                }
            };
            SegmentStatusWire {
                start_frame: range.start_inclusive,
                end_frame_exclusive: range.end_exclusive,
                state: wire_state,
                expected_key_hash: status.key.short_hash().to_string(),
                total_frames: range.len().max(0) as u64,
            }
        })
        .collect();
    Ok(PreviewRenderStatusWire {
        enabled: service.enabled(),
        snapshot_revision: table.snapshot_revision,
        profile_hash: table.profile_hash.clone(),
        width: context.as_ref().map(|c| c.profile.width).unwrap_or(0),
        height: context.as_ref().map(|c| c.profile.height).unwrap_or(0),
        segments,
    })
}

/// Clear the whole cache (the Render panel's "Clear preview cache").
#[tauri::command]
pub async fn octavius_preview_render_clear(
    state: State<'_, AppState>,
) -> Result<(), String> {
    let service = state.preview_render.service()?;
    service.clear_cache()
}

// ------------------------------------------------------------------------
// wire shapes (camelCase scalars only; the UI derives colors from state)
// ------------------------------------------------------------------------

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentStatusWire {
    pub start_frame: i64,
    pub end_frame_exclusive: i64,
    pub state: String,
    pub expected_key_hash: String,
    pub total_frames: u64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRenderStatusWire {
    pub enabled: bool,
    pub snapshot_revision: u64,
    pub profile_hash: String,
    pub width: u32,
    pub height: u32,
    pub segments: Vec<SegmentStatusWire>,
}

/// The cache root, exports the helper the lib.rs setup constructs the
/// service with (LOCALAPPDATA).
pub fn default_cache_root() -> Option<PathBuf> {
    std::env::var("LOCALAPPDATA")
        .ok()
        .map(|base| {
            PathBuf::from(base)
                .join("OctaviusStudio")
                .join("cache")
                .join("preview-render")
                .join("v1")
        })
}

/// The Windows free-space probe: `GetDiskFreeSpaceExW` on the cache root.
pub fn windows_free_space_probe() -> octavius_preview_cache::store::FreeSpaceProbe {
    use std::sync::Arc as StdArc;
    let root = default_cache_root().unwrap_or_else(|| PathBuf::from("."));
    StdArc::new(move || {
        let wide = root
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>();
        let mut free: u64 = 0;
        let mut total: u64 = 0;
        let mut avail: u64 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut avail),
                Some(&mut total),
                Some(&mut free),
            )
        };
        if ok.is_ok() {
            Some(free)
        } else {
            None
        }
    })
}
