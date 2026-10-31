/// Interpolation helper for the Grow/Shrink scale ramp (donor
/// `from + (to - from) * eased`).
pub fn ease_pair(from: f64, to: f64, eased: f64) -> f64 {
    from + (to - from) * eased
}

thread_local! {
    static CLIP_MS: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
    static SEQUENCE_FPS: std::cell::Cell<f64> = const { std::cell::Cell::new(30.0) };
    static CLIP_NAME: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    static CLIP_MASK_ASSETS: std::cell::RefCell<Option<serde_json::Value>> = const { std::cell::RefCell::new(None) };
}

/// Set by the clip evaluator per frame: the owning clip's shared mask assets bag.
pub fn set_clip_mask_assets(assets: Option<serde_json::Value>) {
    CLIP_MASK_ASSETS.with(|c| *c.borrow_mut() = assets);
}

/// RAII guard providing evaluation-scoped mask asset resolution.
/// Restores the previous mask assets on drop, guaranteeing safety under
/// nested clip evaluations, error unwinding, and thread reuse.
pub struct MaskAssetScope {
    prev: Option<serde_json::Value>,
}

impl MaskAssetScope {
    pub fn enter(assets: Option<serde_json::Value>) -> Self {
        let prev = CLIP_MASK_ASSETS.with(|c| {
            let mut b = c.borrow_mut();
            let old = b.take();
            *b = assets;
            old
        });
        Self { prev }
    }
}

impl Drop for MaskAssetScope {
    fn drop(&mut self) {
        CLIP_MASK_ASSETS.with(|c| {
            *c.borrow_mut() = self.prev.take();
        });
    }
}

/// Get the active clip's shared mask assets.
pub fn clip_mask_assets() -> Option<serde_json::Value> {
    CLIP_MASK_ASSETS.with(|c| c.borrow().clone())
}

/// Set by the clip evaluator per frame: the owning clip's duration in ms.
/// Drives the donor clip-progress presets (grow/shrink/move/spin).
pub fn set_clip_duration_ms(duration_ms: f64) {
    CLIP_MS.with(|c| c.set(duration_ms));
}

/// Sequence fps for timecode formatting (donor `cx` sequence rate).

/// Sequence fps for timecode formatting (donor `cx` sequence rate).
/// Set per-clip by `clip_eval` alongside the duration override.
pub fn set_sequence_fps(fps: f64) {
    if fps.is_finite() && fps > 0.0 {
        SEQUENCE_FPS.with(|c| c.set(fps));
    }
}

/// Current sequence fps (default 30 when unset).
pub fn sequence_fps() -> f64 {
    SEQUENCE_FPS.with(|c| c.get())
}

/// Owning clip's display name for name burn-ins (donor `cx.clip_name`).
/// Set per-clip by `clip_eval` alongside the duration override.
pub fn set_clip_name(name: &str) {
    CLIP_NAME.with(|c| *c.borrow_mut() = name.to_string());
}

pub fn clip_name_override() -> String {
    CLIP_NAME.with(|c| c.borrow().clone())
}

/// Non-drop timecode `HH:MM:SS:FF` from clip-local ms (donor `cx.timecode`
/// display for the Timecode effect).
pub fn format_timecode(time_ms: f64, fps: f64) -> String {
    let fps = if fps.is_finite() && fps > 0.0 {
        fps
    } else {
        30.0
    };
    let fps_u = fps.round() as u64;
    let total_frames = (time_ms.max(0.0) / 1000.0 * fps).floor() as u64;
    let ff = total_frames % fps_u;
    let s = total_frames / fps_u;
    format!(
        "{:02}:{:02}:{:02}:{:02}",
        s / 3600,
        (s / 60) % 60,
        s % 60,
        ff
    )
}

/// Metadata burn-in body (donor `burnin_text`, `vfx/text.rs:57-71`): the
/// sources needing timeline env (media timecode, file/sequence names) are
/// NOT exposed — the panel offers only sequence timecode, clip name and
/// frame number, which need no env.
pub fn burnin_text(time_ms: f64, fps: f64, clip_name: &str, prefix: &str, source: &str) -> String {
    let body = match source {
        "clip-name" => clip_name.to_string(),
        "frame-number" => {
            let fps = if fps.is_finite() && fps > 0.0 {
                fps
            } else {
                30.0
            };
            format!("{}", (time_ms.max(0.0) / 1000.0 * fps).round() as i64)
        }
        _ => format_timecode(time_ms, fps),
    };
    if prefix.is_empty() {
        body
    } else {
        format!("{prefix} {body}")
    }
}

pub fn clip_duration_override() -> f64 {
    CLIP_MS.with(|c| c.get())
}

/// Clip progress 0..1 (donor `clip_progress`, `vfx/mod.rs:439-449`):
/// 0 when the clip duration is unknown.
pub fn clip_progress(clip_time_ms: f64) -> f64 {
    let dur = clip_duration_override();
    if dur <= 1e-9 {
        return 0.0;
    }
    (clip_time_ms / dur).clamp(0.0, 1.0)
}

/// Resolve a (possibly dotted) parameter path against an effect's NESTED
/// params bag.
///
/// The canonical property name is `effect.{effectId}.{paramPath}` where
/// `paramPath` may itself be dotted (`basicCorrection.whiteBalance.temperature`
/// — Lumetri stores nested objects). The path is resolved against the NESTED
/// params, NEVER against a flattened leaf name: `temperature` alone cannot
/// tell the white-balance temperature apart from another module's
/// temperature.
///

/// Donor easing curves (`vfx/mod.rs:429-437`): Linear, Ease In, Ease Out,
/// Ease In and Out. `clamp(0..1)` exactly like the donor.
pub fn ease_curve(kind: u32, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match kind {
        1 => t * t,
        2 => 1.0 - (1.0 - t) * (1.0 - t),
        3 => t * t * (3.0 - 2.0 * t),
        _ => t,
    }
}

/// Donor easing choice (EASINGS: Linear, Ease In, Ease Out, Ease In and
/// Out) mapped to the kernel's u32 index.
pub fn easing_index_opt(s: Option<&str>) -> u32 {
    match s {
        Some("ease-in") => 1,
        Some("ease-out") => 2,
        Some("ease-in-out") => 3,
        _ => 0,
    }
}
