//! Bake-profile + consumption-gate unit tests.
//!
//! Only the PURE decision functions are testable without a live Tauri
//! `AppHandle` (the bake service's worker threads need a real app). These
//! pin the CONSUMPTION RULE the pipeline hangs on: the reader and the still
//! path serve a cached frame only when its pixels are exactly the preview
//! config's size, so the bake must derive its size from that config —
//! never from a clamp that the monitor cannot match.

use crate::models::PreviewConfig;
use crate::preview_render::service::monitor_bake_size;
use octavius_preview_cache::codec::PreviewCodecPolicy;

fn proxy() -> PreviewCodecPolicy {
    PreviewCodecPolicy::ProxyH264 { crf: 18 }
}

#[test]
fn an_active_codec_legal_monitor_owns_the_bake_size() {
    let cfg = PreviewConfig {
        enabled: true,
        width: 1920,
        height: 1080,
    };
    assert_eq!(monitor_bake_size(cfg, &proxy()), Some((1920, 1080)));
}

#[test]
fn a_disabled_monitor_falls_back_to_the_canvas_tiers() {
    let cfg = PreviewConfig {
        enabled: false,
        width: 1920,
        height: 1080,
    };
    assert_eq!(monitor_bake_size(cfg, &proxy()), None);
}

#[test]
fn an_odd_monitor_size_cannot_be_keyed_exactly_so_it_falls_back() {
    // yuv420p requires even dims: 1365 would constrain to 1364, and an
    // artifact at 1364 could then never pass the exact-size gates (the
    // config still asks for 1365). Refuse rather than bake an unusable
    // proxy.
    let cfg = PreviewConfig {
        enabled: true,
        width: 1365,
        height: 768,
    };
    assert_eq!(monitor_bake_size(cfg, &proxy()), None);
}
