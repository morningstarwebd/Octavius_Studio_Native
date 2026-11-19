//! Domain module: scopes.rs
//!
//! Real-time video scopes computation over native preview frames.
//! Computes Waveform, RGB Parade, Histogram, and Vectorscope directly
//! in Rust using Rec.709 color science without IPC image transfer churn.

use crate::state::AppState;
use octavius_core::scopes::{compute_scopes, waveform_peak, ScopeData};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::State;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeScopeData {
    pub sequence: u64,
    pub revision: u64,
    pub waveform: Vec<u16>,
    pub rgb_parade: [Vec<u16>; 3],
    pub histogram: [Vec<u32>; 4],
    pub vectorscope_u: Vec<f32>,
    pub vectorscope_v: Vec<f32>,
    pub vectorscope_length: usize,
}

static LAST_COMPUTED_SCOPE: Mutex<Option<(u64, NativeScopeData)>> = Mutex::new(None);

#[tauri::command]
pub(crate) fn octavius_compute_scopes(
    state: State<'_, AppState>,
) -> Result<NativeScopeData, String> {
    let tapped_opt = state.preview_tap.snapshot();
    let mut cache = LAST_COMPUTED_SCOPE.lock().unwrap_or_else(|e| e.into_inner());

    let tapped = match tapped_opt {
        Some(t) => t,
        None => {
            if let Some((_, ref data)) = *cache {
                return Ok(data.clone());
            }
            return Err("NO_DELIVERED_FRAME: preview has not delivered a frame yet".to_string());
        }
    };

    // Cache hit on sequence
    if let Some((cached_seq, ref data)) = *cache {
        if cached_seq == tapped.sequence {
            return Ok(data.clone());
        }
    }

    let computed: ScopeData = compute_scopes(&tapped.rgba, tapped.width, tapped.height);

    // If frame is completely black / blank but we had a non-empty scope, keep previous
    let is_blank = waveform_peak(&computed) == 0;
    if is_blank {
        if let Some((_, ref data)) = *cache {
            return Ok(data.clone());
        }
    }

    let res = NativeScopeData {
        sequence: tapped.sequence,
        revision: tapped.revision,
        waveform: computed.waveform,
        rgb_parade: computed.rgb_parade,
        histogram: computed.histogram,
        vectorscope_u: computed.vectorscope_u,
        vectorscope_v: computed.vectorscope_v,
        vectorscope_length: computed.vectorscope_length,
    };

    *cache = Some((tapped.sequence, res.clone()));
    Ok(res)
}
