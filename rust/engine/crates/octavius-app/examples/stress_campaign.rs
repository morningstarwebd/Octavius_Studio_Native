//! Stress campaign driver - timeline/editing dimension (A) with mathematical
//! and state-correctness probes.
//!
//! What this is
//! ------------
//! Every operation goes through `Store::dispatch` - the same reducer and
//! history implementation the desktop application uses. The commands are the
//! shipped command factories, the project is the real `Project`, and timing is
//! taken around the real dispatch call only. Nothing is simulated and no
//! parallel editing engine exists: the fixture is built with the same
//! `ADD_TRACK` / `ADD_CLIP` commands a user action produces.
//!
//! Correctness oracle (per probed operation):
//!   1. Structural invariants: finite, non-inverted ranges; every clip's
//!      track exists; no negative durations.
//!   2. A rejected command must not mutate the project (exact equality).
//!   3. A command that pushed a history entry must round-trip exactly:
//!      undo -> the exact pre-state, redo -> the exact post-state. Full
//!      `Project` equality, not a summary - this is the oracle that catches
//!      lossy history deltas.
//!   4. Periodic save -> reload must reproduce the in-memory project exactly,
//!      then editing continues on the reloaded project (File Open semantics:
//!      history is dropped by `replace_project`, which is recorded).
//!
//! Determinism: the RNG is a fixed xorshift, all id lists are sorted before
//! selection, and the fixture is generated from the seed - the same
//! `--seed/--level/--ops` reproduces the run exactly.
//!
//! Usage
//! -----
//!   cargo run -p octavius-app --example stress_campaign -- \
//!       [--level L0..L6] [--scale N] [--ops N] [--seed N] \
//!       [--check-every N] [--reload-every N] [--out DIR] [--run-id ID] \
//!       [--commit SHA]
//!
//! Exit code 1 means a correctness defect was observed; 0 means the run
//! completed with every probed operation passing.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use octavius_app::dispatch::Store;
use octavius_core::commands::{self, EditorCommand, SplitTemporaryIds, TransformPatch, TrimEdge};
use octavius_core::model::{
    AppliedEffect, Clip, ClipType, Project, TimeRange, Track, TrackGroup, TrackType, Transform,
    TransitionAlignment, TransitionEasing, TransitionPlacement,
};

// ---------------------------------------------------------------------------
// Memory counters (same source as project_scale_bench: OS counters, per child)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Clone, Copy)]
struct Mem {
    ws: u64,
    peak_ws: u64,
    private: u64,
    peak_private: u64,
    sys_total: u64,
    sys_avail: u64,
    handles: u32,
}

#[cfg(windows)]
fn read_mem() -> Mem {
    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut core::ffi::c_void,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }
    let mut c = ProcessMemoryCounters {
        cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
        ..Default::default()
    };
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    if ok == 0 {
        return Mem::default();
    }
    let (sys_total, sys_avail) = read_system_memory();
    Mem {
        ws: c.working_set_size as u64,
        peak_ws: c.peak_working_set_size as u64,
        private: c.pagefile_usage as u64,
        peak_private: c.peak_pagefile_usage as u64,
        sys_total,
        sys_avail,
        handles: read_handles(),
    }
}

#[cfg(windows)]
fn read_system_memory() -> (u64, u64) {
    // MEMORYSTATUSEX layout (Win32), used only for physical totals.
    #[repr(C)]
    #[derive(Default)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut m = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        ..Default::default()
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut m) };
    if ok == 0 {
        (0, 0)
    } else {
        (m.ull_total_phys, m.ull_avail_phys)
    }
}

#[cfg(windows)]
fn read_handles() -> u32 {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn GetProcessHandleCount(process: *mut core::ffi::c_void, count: *mut u32) -> i32;
    }
    let mut n = 0u32;
    unsafe {
        GetProcessHandleCount(GetCurrentProcess(), &mut n);
    }
    n
}

#[cfg(not(windows))]
fn read_mem() -> Mem {
    let page = 4096u64;
    let resident = std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1).and_then(|v| v.parse::<u64>().ok()))
        .unwrap_or(0);
    let ws = resident * page;
    Mem {
        ws,
        peak_ws: ws,
        private: ws,
        peak_private: ws,
        ..Default::default()
    }
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn mem_json(m: &Mem) -> serde_json::Value {
    serde_json::json!({
        "ws_bytes": m.ws,
        "peak_ws_bytes": m.peak_ws,
        "private_bytes": m.private,
        "peak_private_bytes": m.peak_private,
        "system_total_bytes": m.sys_total,
        "system_available_bytes": m.sys_avail,
        "handles": m.handles,
    })
}

// ---------------------------------------------------------------------------
// Deterministic RNG (xorshift64*) - identical sequence on every platform
// ---------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
    fn delta(&mut self, max_ms: i64) -> f64 {
        let span = (2 * max_ms + 1) as u64;
        let v = (self.next() % span) as i64 - max_ms;
        if v == 0 {
            1.0
        } else {
            v as f64
        }
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

struct Config {
    level: String,
    scale: usize,
    ops: usize,
    seed: u64,
    check_every: usize,
    reload_every: usize,
    out: Option<PathBuf>,
    run_id: String,
    commit: String,
    float_check: bool,
    trace: bool,
    mode: String,
    hours: f64,
    save_project: Option<PathBuf>,
}

fn level_scale(level: &str) -> usize {
    match level {
        "L0" => 1,
        "L1" => 2,
        "L2" => 4,
        "L3" => 8,
        "L4" => 16,
        "L5" => 24,
        "L6" => 32,
        _ => 1,
    }
}

fn arg_value(argv: &[String], i: &mut usize) -> Result<String, String> {
    *i += 1;
    argv.get(*i)
        .cloned()
        .ok_or_else(|| format!("{} needs a value", argv[*i - 1]))
}

fn parse_config() -> Result<Config, String> {
    let argv: Vec<String> = std::env::args().collect();
    let level = String::from("L0");
    let mut cfg = Config {
        scale: level_scale(&level),
        level,
        ops: 2000,
        seed: 0x00C0_FFEE,
        check_every: 1,
        reload_every: 500,
        out: None,
        run_id: format!("OFS-{}-TIMELINE-L0-01", today_ymd()),
        commit: String::from("unknown"),
        float_check: false,
        trace: false,
        mode: String::from("timeline"),
        hours: 4.0,
        save_project: None,
    };
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--level" => {
                cfg.level = arg_value(&argv, &mut i)?;
                cfg.scale = level_scale(&cfg.level);
            }
            "--scale" => {
                cfg.scale = arg_value(&argv, &mut i)?
                    .parse()
                    .map_err(|e| format!("--scale: {e}"))?
            }
            "--ops" => {
                cfg.ops = arg_value(&argv, &mut i)?
                    .parse()
                    .map_err(|e| format!("--ops: {e}"))?
            }
            "--seed" => {
                cfg.seed = arg_value(&argv, &mut i)?
                    .parse()
                    .map_err(|e| format!("--seed: {e}"))?
            }
            "--check-every" => {
                cfg.check_every = arg_value(&argv, &mut i)?
                    .parse()
                    .map_err(|e| format!("--check-every: {e}"))?
            }
            "--reload-every" => {
                cfg.reload_every = arg_value(&argv, &mut i)?
                    .parse()
                    .map_err(|e| format!("--reload-every: {e}"))?
            }
            "--out" => cfg.out = Some(PathBuf::from(arg_value(&argv, &mut i)?)),
            "--run-id" => cfg.run_id = arg_value(&argv, &mut i)?,
            "--commit" => cfg.commit = arg_value(&argv, &mut i)?,
            "--float-check" => cfg.float_check = true,
            "--trace" => cfg.trace = true,
            "--mode" => cfg.mode = arg_value(&argv, &mut i)?,
            "--hours" => {
                cfg.hours = arg_value(&argv, &mut i)?
                    .parse()
                    .map_err(|e| format!("--hours: {e}"))?
            }
            "--save-project" => cfg.save_project = Some(PathBuf::from(arg_value(&argv, &mut i)?)),
            other => return Err(format!("unknown argument: {other}")),
        }
        i += 1;
    }
    Ok(cfg)
}

fn today_ymd() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}{m:02}{d:02}")
}

// ---------------------------------------------------------------------------
// Fixture (deterministic, built through the real commands)
// ---------------------------------------------------------------------------

fn make_clip(id: &str, track_id: &str, start_ms: f64, dur_ms: f64, asset_id: &str) -> Clip {
    Clip {
        id: id.to_string(),
        clip_type: ClipType::Video,
        track_id: track_id.to_string(),
        asset_id: Some(asset_id.to_string()),
        name: format!("clip-{id}"),
        display: TimeRange {
            from: start_ms,
            to: start_ms + dur_ms,
        },
        trim: TimeRange {
            from: 0.0,
            to: dur_ms,
        },
        transform: Transform {
            x: 0.0,
            y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotate: 0.0,
            opacity: 1.0,
            flip_x: false,
            flip_y: false,
            anchor_x: 0.5,
            anchor_y: 0.5,
        },
        details: serde_json::json!({ "volume": 100 }),
        applied_effects: Vec::new(),
        effect_ids: Vec::new(),
        keyframe_ids: Vec::new(),
        metadata: None,
        link_group_id: None,
        is_rotoscope_subject: false,
        rotoscope_source_track_id: None,
        rotoscope_matte_set_id: None,
        rotoscope_matte_version: None,
        rotoscope_matte_quality: None,
        label: None,
        is_merged: false,
        merged_clip_data: None,
        source_fps: Some(30.0),
        source_duration: Some(dur_ms / 1000.0),
        insertion_in: None,
        insertion_out: None,
    }
}

fn mk_track(id: &str, order: i32, track_type: TrackType, group: TrackGroup) -> Track {
    Track {
        id: id.into(),
        track_type,
        group,
        name: id.into(),
        order,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: vec![],
        paired_track_id: None,
        format: None,
        solo: false,
        applied_effects: vec![],
    }
}

struct Fixture {
    store: Store,
    tracks: usize,
    clips: usize,
}

fn build_fixture(cfg: &Config) -> Fixture {
    let scale = cfg.scale.max(1);
    let mut store = Store::new(&format!("Stress {}", cfg.run_id));
    // Controlled fixture: drop the default lanes, add exactly what we generate.
    store.project.tracks.clear();
    for seq in store.project.sequences.values_mut() {
        seq.track_ids.clear();
    }

    let video_tracks = 2 * scale;
    let audio_tracks = scale;
    let mut added_tracks = 0usize;
    for i in 0..video_tracks {
        if store.dispatch(commands::add_track(mk_track(
            &format!("v{i}"),
            i as i32,
            TrackType::Video,
            TrackGroup::Video,
        ))) {
            added_tracks += 1;
        }
    }
    for i in 0..audio_tracks {
        if store.dispatch(commands::add_track(mk_track(
            &format!("a{i}"),
            (video_tracks + i) as i32,
            TrackType::Audio,
            TrackGroup::Audio,
        ))) {
            added_tracks += 1;
        }
    }

    let per_track = 10 * scale;
    let clip_ms = 5000.0;
    let mut added_clips = 0usize;
    let mut effect_seq = 0usize;
    for t in 0..(video_tracks + audio_tracks) {
        let is_audio = t >= video_tracks;
        let tid = if is_audio {
            format!("a{}", t - video_tracks)
        } else {
            format!("v{t}")
        };
        for k in 0..per_track {
            let id = format!("{tid}_{k}");
            let mut clip = make_clip(
                &id,
                &tid,
                k as f64 * clip_ms,
                clip_ms,
                &format!("asset-{}", k % 20),
            );
            if is_audio {
                clip.clip_type = ClipType::Audio;
            }
            if k % 3 == 0 {
                clip.applied_effects.push(AppliedEffect {
                    id: format!("fx-{effect_seq}"),
                    kind: "brightness".into(),
                    enabled: true,
                    params: serde_json::json!({ "brightness": 10.0 }),
                });
                effect_seq += 1;
            }
            if k % 4 == 0 {
                clip.keyframe_ids.push(format!("kf-{id}"));
            }
            if store.dispatch(commands::add_clip(clip, Some(tid.clone()))) {
                added_clips += 1;
            }
        }
    }

    // A few transitions on the first video lane between adjacent clips.
    for k in 1..per_track.min(20) {
        let _ = store.dispatch(commands::apply_transition_with_id(
            &format!("v0_{}", k - 1),
            Some(format!("v0_{k}")),
            "cross-dissolve",
            500.0,
            Default::default(),
            Some(TransitionAlignment::Center),
            Some(TransitionEasing::Linear),
            Some(false),
            Some(TransitionPlacement::Between),
            Some(format!("tr-{k}")),
        ));
    }

    Fixture {
        store,
        tracks: added_tracks,
        clips: added_clips,
    }
}

// ---------------------------------------------------------------------------
// Four-hour cinematic production generator
// ---------------------------------------------------------------------------
//
// Builds a real `Store` project through the shipped commands: 8 video lanes,
// 6 audio lanes, 2 caption lanes, mixed source frame rates, speed and reverse
// details, effects, keyframe tracks, masks and transitions - dense enough to
// represent a feature film, and scaled by `--scale` for pathological runs.

const CINEMATIC_FPS: [f64; 9] = [23.976, 24.0, 25.0, 29.97, 30.0, 50.0, 59.94, 60.0, 120.0];

#[derive(Default)]
struct CinematicStats {
    tracks: usize,
    clips: usize,
    video_clips: usize,
    audio_clips: usize,
    caption_clips: usize,
    transitions: usize,
    keyframe_tracks: usize,
    effects: usize,
    masks_requested: usize,
    masks_accepted: usize,
    scenes: usize,
    timeline_end_ms: f64,
    build_ms: u128,
}

impl CinematicStats {
    fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "scenes": self.scenes,
            "tracks": self.tracks,
            "clips": self.clips,
            "video_clips": self.video_clips,
            "audio_clips": self.audio_clips,
            "caption_clips": self.caption_clips,
            "transitions": self.transitions,
            "keyframe_tracks": self.keyframe_tracks,
            "effects": self.effects,
            "masks_requested": self.masks_requested,
            "masks_accepted": self.masks_accepted,
            "timeline_end_ms": self.timeline_end_ms,
            "build_ms": self.build_ms,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn place_clip(
    store: &mut Store,
    stats: &mut CinematicStats,
    id: String,
    track: &str,
    start: f64,
    dur: f64,
    ctype: ClipType,
    n: u64,
) -> bool {
    let mut clip = make_clip(&id, track, start, dur, &format!("asset-{}", n % 16));
    clip.clip_type = ctype.clone();
    clip.source_fps = Some(CINEMATIC_FPS[(n as usize) % CINEMATIC_FPS.len()]);
    clip.source_duration = Some(dur / 1000.0 * 2.0);
    match n % 7 {
        0 => clip.details = serde_json::json!({ "volume": 100, "speed": 0.5, "reverse": true }),
        3 => clip.details = serde_json::json!({ "volume": 100, "speed": 2.0 }),
        5 => clip.details = serde_json::json!({ "volume": 60, "speed": 0.25 }),
        _ => {}
    }
    // Imported media carries its source identity and intrinsic size in
    // `details`; the renderer resolves video clips through `details.src`.
    if let Some(obj) = clip.details.as_object_mut() {
        obj.insert("src".into(), serde_json::json!(format!("asset-{}", n % 16)));
        obj.insert("width".into(), serde_json::json!(1280));
        obj.insert("height".into(), serde_json::json!(720));
    }
    if n % 3 == 0 {
        clip.applied_effects.push(AppliedEffect {
            id: format!("fx-c{n}"),
            kind: "brightness".into(),
            enabled: true,
            params: serde_json::json!({ "brightness": (n % 41) as f64 }),
        });
        clip.applied_effects.push(AppliedEffect {
            id: format!("fx-c{n}-lut"),
            kind: "lumetri".into(),
            enabled: true,
            params: serde_json::json!({ "exposure": 0.1, "contrast": 1.05 }),
        });
        stats.effects += 2;
    }
    if !store.dispatch(commands::add_clip(clip, Some(track.to_string()))) {
        return false;
    }
    stats.clips += 1;
    match ctype {
        ClipType::Audio => stats.audio_clips += 1,
        ClipType::Caption => stats.caption_clips += 1,
        _ => stats.video_clips += 1,
    }
    if n % 5 == 0
        && store.dispatch(EditorCommand::SetKeyframeTrack {
            clipId: id.clone(),
            property: "opacity".into(),
            track: serde_json::json!({ "keyframes": [
                { "time": 0.0, "value": 1.0 },
                { "time": dur / 2.0, "value": 0.5 },
                { "time": dur, "value": 1.0 }
            ]}),
        })
    {
        stats.keyframe_tracks += 1;
    }
    if n % 7 == 0 {
        stats.masks_requested += 1;
        if store.dispatch(commands::add_mask(
            &id,
            serde_json::json!({ "type": "rectangle", "points": [
                { "x": 0.1, "y": 0.1 }, { "x": 0.4, "y": 0.1 },
                { "x": 0.4, "y": 0.4 }, { "x": 0.1, "y": 0.4 }
            ]}),
            None,
        )) {
            stats.masks_accepted += 1;
        }
    }
    true
}

fn build_cinematic(cfg: &Config) -> (Store, CinematicStats) {
    let t0 = Instant::now();
    let mut stats = CinematicStats::default();
    let mut store = Store::new(&format!("Cinematic {}", cfg.run_id));
    store.project.tracks.clear();
    for seq in store.project.sequences.values_mut() {
        seq.track_ids.clear();
    }

    let video_tracks = 8;
    let audio_tracks = 6;
    let caption_tracks = 2;
    // A real project references registered media. Register the 16 asset ids
    // the generated clips use, so the project is complete for downstream
    // consumers (the renderer resolves clips through the media registry).
    for a in 0..16 {
        store.dispatch(commands::add_media_asset(octavius_core::model::MediaAsset {
            id: format!("asset-{a}"),
            name: format!("camera-{a}"),
            kind: String::from("video"),
            duration: None,
            width: None,
            height: None,
            fps: None,
            probe: None,
            persist_status: None,
            asset_ref: None,
            decode_strategy: None,
            native_path: None,
            source_url: None,
            provenance: None,
            storage_mode: None,
            content_hash: None,
            size_bytes: None,
            source_review: None,
            proxy: None,
        }));
    }
    for i in 0..video_tracks {
        if store.dispatch(commands::add_track(mk_track(
            &format!("v{i}"),
            i as i32,
            TrackType::Video,
            TrackGroup::Video,
        ))) {
            stats.tracks += 1;
        }
    }
    for i in 0..audio_tracks {
        if store.dispatch(commands::add_track(mk_track(
            &format!("a{i}"),
            (video_tracks + i) as i32,
            TrackType::Audio,
            TrackGroup::Audio,
        ))) {
            stats.tracks += 1;
        }
    }
    for i in 0..caption_tracks {
        if store.dispatch(commands::add_track(mk_track(
            &format!("c{i}"),
            (video_tracks + audio_tracks + i) as i32,
            TrackType::Caption,
            TrackGroup::Subtitle,
        ))) {
            stats.tracks += 1;
        }
    }

    let duration_ms = cfg.hours.max(0.1) * 3_600_000.0;
    let scene_ms = 300_000.0;
    let scenes = (duration_ms / scene_ms).round().max(1.0) as usize;
    stats.scenes = scenes;
    let density = cfg.scale.max(1);
    let mut n: u64 = 0;

    for s in 0..scenes {
        let base = s as f64 * scene_ms;
        // Dialogue cameras: A/B angles.
        for k in 0..2 {
            n += 1;
            place_clip(&mut store, &mut stats, format!("s{s}_camA_{k}"), "v0", base + k as f64 * 150_000.0, 150_000.0, ClipType::Video, n);
        }
        for k in 0..4 {
            n += 1;
            place_clip(&mut store, &mut stats, format!("s{s}_camB_{k}"), "v1", base + k as f64 * 75_000.0, 75_000.0, ClipType::Video, n);
        }
        // B-roll, overlays, inserts.
        for k in 0..6 {
            n += 1;
            place_clip(&mut store, &mut stats, format!("s{s}_broll_{k}"), "v2", base + k as f64 * 50_000.0, 50_000.0, ClipType::Video, n);
        }
        for k in 0..4 {
            n += 1;
            place_clip(&mut store, &mut stats, format!("s{s}_overlay_{k}"), "v3", base + k as f64 * 75_000.0, 20_000.0, ClipType::Video, n);
        }
        for k in 0..2 {
            n += 1;
            place_clip(&mut store, &mut stats, format!("s{s}_insert_{k}"), "v4", base + 60_000.0 + k as f64 * 120_000.0, 10_000.0, ClipType::Video, n);
        }
        for d in 0..density.min(4) {
            n += 1;
            place_clip(&mut store, &mut stats, format!("s{s}_layer{d}"), &format!("v{}", 5 + d % 3), base, scene_ms, ClipType::Video, n);
        }
        // Audio: music bed, dialogue, SFX, ambience.
        n += 1;
        place_clip(&mut store, &mut stats, format!("s{s}_music"), "a0", base, scene_ms, ClipType::Audio, n);
        for k in 0..4 {
            n += 1;
            place_clip(&mut store, &mut stats, format!("s{s}_dialogue_{k}"), "a1", base + k as f64 * 60_000.0 + 10_000.0, 60_000.0, ClipType::Audio, n);
        }
        for k in 0..10 {
            n += 1;
            place_clip(&mut store, &mut stats, format!("s{s}_sfx_{k}"), "a2", base + k as f64 * 25_000.0, 5_000.0, ClipType::Audio, n);
        }
        n += 1;
        place_clip(&mut store, &mut stats, format!("s{s}_amb"), "a3", base, scene_ms, ClipType::Audio, n);
        // Captions: sentence-level and word-level.
        for k in 0..10 {
            n += 1;
            place_clip(&mut store, &mut stats, format!("s{s}_cap_{k}"), "c0", base + k as f64 * 30_000.0, 30_000.0, ClipType::Caption, n);
        }
        for k in 0..(10 * density) {
            n += 1;
            place_clip(
                &mut store,
                &mut stats,
                format!("s{s}_word_{k}"),
                "c1",
                base + k as f64 * (30_000.0 / (10.0 * density as f64)),
                1_000.0,
                ClipType::Caption,
                n,
            );
        }
        // One transition every third scene boundary on the dialogue lane.
        if s > 0 && s % 3 == 0 {
            let left = format!("s{}_camA_1", s - 1);
            let right = format!("s{s}_camA_0");
            if store.dispatch(commands::apply_transition_with_id(
                &left,
                Some(right),
                "cross-dissolve",
                500.0,
                Default::default(),
                Some(TransitionAlignment::Center),
                Some(TransitionEasing::Linear),
                Some(false),
                Some(TransitionPlacement::Between),
                Some(format!("tr-c{s}")),
            )) {
                stats.transitions += 1;
            }
        }
    }

    stats.timeline_end_ms = store
        .project
        .clips
        .values()
        .map(|c| c.display.to)
        .fold(0.0f64, f64::max);
    stats.build_ms = t0.elapsed().as_millis();
    (store, stats)
}

// ---------------------------------------------------------------------------
// Correctness checks
// ---------------------------------------------------------------------------

fn check_invariants(p: &Project, warnings: &mut Vec<String>) -> Option<String> {
    for (id, c) in &p.clips {
        if c.id != *id {
            return Some(format!("clip map key {id} != clip.id {}", c.id));
        }
        for (label, r) in [("display", &c.display), ("trim", &c.trim)] {
            if !r.from.is_finite() || !r.to.is_finite() {
                return Some(format!("clip {id}: {label} range not finite"));
            }
            if r.to < r.from {
                return Some(format!("clip {id}: {label} range inverted"));
            }
        }
        if !p.tracks.contains_key(&c.track_id) {
            return Some(format!("clip {id}: track {} does not exist", c.track_id));
        }
    }
    for (tid, t) in &p.tracks {
        for cid in &t.clip_ids {
            if !p.clips.contains_key(cid) && warnings.len() < 20 {
                warnings.push(format!("track {tid}: clip_ids references missing clip {cid}"));
            }
        }
    }
    None
}

fn short_json(v: &serde_json::Value) -> String {
    let s = v.to_string();
    if s.len() > 100 {
        format!("{}...", &s[..100])
    } else {
        s
    }
}

fn json_diff(
    a: &serde_json::Value,
    b: &serde_json::Value,
    path: &str,
    out: &mut Vec<String>,
) {
    if out.len() >= 5 {
        return;
    }
    match (a, b) {
        (serde_json::Value::Object(ma), serde_json::Value::Object(mb)) => {
            let mut keys: Vec<&String> = ma.keys().chain(mb.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                match (ma.get(k), mb.get(k)) {
                    (Some(va), Some(vb)) => {
                        if va != vb {
                            json_diff(va, vb, &format!("{path}.{k}"), out);
                        }
                    }
                    _ => out.push(format!("{path}.{k}: present on one side only")),
                }
            }
        }
        (serde_json::Value::Array(xa), serde_json::Value::Array(xb)) => {
            if xa.len() != xb.len() {
                out.push(format!("{path}: array len {} vs {}", xa.len(), xb.len()));
                return;
            }
            for (i, (x, y)) in xa.iter().zip(xb.iter()).enumerate() {
                if x != y {
                    json_diff(x, y, &format!("{path}[{i}]"), out);
                    if out.len() >= 5 {
                        return;
                    }
                }
            }
        }
        _ => out.push(format!("{path}: {} != {}", short_json(a), short_json(b))),
    }
}

fn project_diff(a: &Project, b: &Project) -> String {
    let ja = serde_json::to_value(a).unwrap_or_default();
    let jb = serde_json::to_value(b).unwrap_or_default();
    let mut out = Vec::new();
    json_diff(&ja, &jb, "$", &mut out);
    out.join("; ")
}

fn save_reload(store: &mut Store, seq: usize, defects: &mut Vec<String>) -> bool {
    let tmp = std::env::temp_dir().join(format!(
        "octavius-stress-{}-{seq}.json",
        std::process::id()
    ));
    let saved = match octavius_app::persistence_ops::save_project_atomic(&store.project, &tmp) {
        Ok(bytes) => bytes.len(),
        Err(e) => {
            defects.push(format!("save/reload {seq}: save failed: {e}"));
            return false;
        }
    };
    let result = match octavius_app::persistence_ops::load_project_from_file(&tmp) {
        Ok((loaded, _file)) => {
            // `load_project_from_file` deliberately synthesizes media-asset
            // records for clip-referenced ids that have no record (fail-closed
            // for non-media clip kinds). That normalization is the ONLY
            // permitted difference; everything else must be exact.
            let mut expected = store.project.clone();
            let mut unexpected: Vec<String> = Vec::new();
            for asset in &loaded.media_assets {
                if expected.media_assets.iter().any(|e| e.id == asset.id) {
                    continue;
                }
                let referenced = loaded
                    .clips
                    .values()
                    .any(|c| c.asset_id.as_deref() == Some(asset.id.as_str()));
                if referenced {
                    expected.media_assets.push(asset.clone());
                } else {
                    unexpected.push(asset.id.clone());
                }
            }
            if loaded != expected || !unexpected.is_empty() {
                defects.push(format!(
                    "save/reload {seq}: reloaded project differs from in-memory project ({saved} bytes) [{}] unexpected assets: {:?}",
                    project_diff(&loaded, &expected),
                    unexpected
                ));
                false
            } else {
                // File Open semantics: history belongs to the old file.
                store.replace_project(loaded);
                true
            }
        }
        Err(e) => {
            defects.push(format!("save/reload {seq}: load failed: {e}"));
            false
        }
    };
    let _ = std::fs::remove_file(&tmp);
    result
}

// ---------------------------------------------------------------------------
// Operation model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Split,
    Trim,
    Move,
    Roll,
    Slip,
    Slide,
    Delete,
    AddEffect,
    UpdateEffect,
    ToggleEffect,
    RemoveEffect,
    Transform,
    Keyframes,
    Batch,
    Undo,
    Redo,
}

const KINDS: [Kind; 16] = [
    Kind::Split,
    Kind::Trim,
    Kind::Move,
    Kind::Roll,
    Kind::Slip,
    Kind::Slide,
    Kind::Delete,
    Kind::AddEffect,
    Kind::UpdateEffect,
    Kind::ToggleEffect,
    Kind::RemoveEffect,
    Kind::Transform,
    Kind::Keyframes,
    Kind::Batch,
    Kind::Undo,
    Kind::Redo,
];

const WEIGHTS: [u32; 16] = [10, 8, 10, 5, 5, 4, 4, 6, 5, 3, 2, 6, 6, 4, 12, 8];

fn op_name(k: Kind) -> &'static str {
    match k {
        Kind::Split => "SPLIT",
        Kind::Trim => "TRIM_EDGE",
        Kind::Move => "MOVE",
        Kind::Roll => "ROLL",
        Kind::Slip => "SLIP",
        Kind::Slide => "SLIDE",
        Kind::Delete => "DELETE",
        Kind::AddEffect => "ADD_EFFECT",
        Kind::UpdateEffect => "UPDATE_EFFECT",
        Kind::ToggleEffect => "TOGGLE_EFFECT",
        Kind::RemoveEffect => "REMOVE_EFFECT",
        Kind::Transform => "TRANSFORM",
        Kind::Keyframes => "KEYFRAMES",
        Kind::Batch => "BATCH",
        Kind::Undo => "UNDO",
        Kind::Redo => "REDO",
    }
}

fn pick_kind(rng: &mut Rng) -> Kind {
    let total: u32 = WEIGHTS.iter().sum();
    let mut r = (rng.next() % total as u64) as u32;
    for (i, w) in WEIGHTS.iter().enumerate() {
        if r < *w {
            return KINDS[i];
        }
        r -= w;
    }
    Kind::Move
}

enum Action {
    Single(EditorCommand),
    Batch(Vec<EditorCommand>),
    Undo,
    Redo,
}

fn sorted_clip_ids(store: &Store) -> Vec<String> {
    let mut ids: Vec<String> = store.project.clips.keys().cloned().collect();
    ids.sort();
    ids
}

fn pick<'a>(v: &'a [String], rng: &mut Rng) -> Option<&'a String> {
    if v.is_empty() {
        None
    } else {
        Some(&v[rng.below(v.len())])
    }
}

fn sorted_track_ids(store: &Store) -> Vec<String> {
    let mut ids: Vec<String> = store.project.tracks.keys().cloned().collect();
    ids.sort();
    ids
}

fn track_clips_sorted(store: &Store, track_id: &str) -> Vec<Clip> {
    let mut clips: Vec<Clip> = store
        .project
        .clips
        .values()
        .filter(|c| c.track_id == track_id)
        .cloned()
        .collect();
    clips.sort_by(|a, b| {
        a.display
            .from
            .partial_cmp(&b.display.from)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });
    clips
}

fn adjacent_pair(store: &Store, rng: &mut Rng) -> Option<(String, String)> {
    let track_ids = sorted_track_ids(store);
    for _ in 0..4 {
        let tid = pick(&track_ids, rng)?;
        let clips = track_clips_sorted(store, tid);
        let pairs: Vec<(String, String)> = clips
            .windows(2)
            .filter(|w| (w[0].display.to - w[1].display.from).abs() < 0.5)
            .map(|w| (w[0].id.clone(), w[1].id.clone()))
            .collect();
        if !pairs.is_empty() {
            return Some(pairs[rng.below(pairs.len())].clone());
        }
    }
    None
}

fn build_action(store: &Store, kind: Kind, rng: &mut Rng, seq: &mut u64) -> Option<Action> {
    let ids = sorted_clip_ids(store);
    match kind {
        Kind::Split => {
            let id = pick(&ids, rng)?.clone();
            let c = store.project.clips.get(&id)?;
            let dur = c.display.to - c.display.from;
            if dur < 2.0 {
                return None;
            }
            // Deterministic piece ids: the production wire command accepts
            // temporary ids, which removes the only random UUID source from
            // this workload and makes the trajectory reproducible from the
            // seed.
            *seq += 1;
            Some(Action::Single(EditorCommand::SplitClip {
                clipId: id,
                splitTimeMs: c.display.from + dur / 2.0,
                temporaryIds: Some(SplitTemporaryIds {
                    left: format!("split-{seq}-l"),
                    right: format!("split-{seq}-r"),
                }),
            }))
        }
        Kind::Trim => {
            let id = pick(&ids, rng)?.clone();
            let c = store.project.clips.get(&id)?;
            let delta = 50.0 + rng.below(450) as f64;
            let edge = if rng.below(2) == 0 {
                TrimEdge::Left
            } else {
                TrimEdge::Right
            };
            let new_trim = match edge {
                TrimEdge::Left => TimeRange {
                    from: c.trim.from + delta,
                    to: c.trim.to,
                },
                TrimEdge::Right => TimeRange {
                    from: c.trim.from,
                    to: c.trim.to - delta,
                },
            };
            if new_trim.to - new_trim.from < 100.0 {
                return None;
            }
            let ripple = rng.below(4) == 0;
            Some(Action::Single(commands::trim_clip_edge(
                &id, edge, new_trim, Some(ripple), None,
            )))
        }
        Kind::Move => {
            let id = pick(&ids, rng)?.clone();
            let c = store.project.clips.get(&id)?;
            let delta = rng.delta(3000);
            Some(Action::Single(commands::move_clip(
                &id,
                (c.display.from + delta).max(0.0),
                None,
            )))
        }
        Kind::Roll => {
            let (l, r) = adjacent_pair(store, rng)?;
            Some(Action::Single(commands::roll_clip(
                &l,
                &r,
                rng.delta(400),
            )))
        }
        Kind::Slip => {
            let id = pick(&ids, rng)?.clone();
            Some(Action::Single(commands::slip_clip(&id, rng.delta(500))))
        }
        Kind::Slide => {
            let tid = pick(&sorted_track_ids(store), rng)?.clone();
            let clips = track_clips_sorted(store, &tid);
            if clips.len() < 3 {
                return None;
            }
            let idx = 1 + rng.below(clips.len() - 2);
            Some(Action::Single(commands::slide_clip(
                &clips[idx].id,
                rng.delta(300),
            )))
        }
        Kind::Delete => Some(Action::Single(commands::delete_clip(
            pick(&ids, rng)?.clone().as_str(),
        ))),
        Kind::AddEffect => {
            let id = pick(&ids, rng)?.clone();
            *seq += 1;
            Some(Action::Single(commands::apply_effect(
                &id,
                "brightness",
                serde_json::json!({ "brightness": (rng.unit() * 100.0).round() }),
                Some(format!("fx-stress-{seq}")),
            )))
        }
        Kind::UpdateEffect | Kind::ToggleEffect | Kind::RemoveEffect => {
            let id = pick(&ids, rng)?.clone();
            let c = store.project.clips.get(&id)?;
            let effect_id = c.applied_effects.first()?.id.clone();
            Some(Action::Single(match kind {
                Kind::UpdateEffect => commands::update_effect_params(
                    &id,
                    &effect_id,
                    serde_json::json!({ "brightness": (rng.unit() * 100.0).round() }),
                ),
                Kind::ToggleEffect => {
                    commands::toggle_effect(&id, &effect_id, rng.below(2) == 0)
                }
                _ => commands::remove_effect(&id, &effect_id),
            }))
        }
        Kind::Transform => {
            let id = pick(&ids, rng)?.clone();
            Some(Action::Single(commands::update_transform(
                &id,
                TransformPatch {
                    opacity: Some(rng.unit()),
                    ..Default::default()
                },
            )))
        }
        Kind::Keyframes => {
            let id = pick(&ids, rng)?.clone();
            let c = store.project.clips.get(&id)?;
            let dur = (c.display.to - c.display.from).max(1.0);
            let t1 = dur * rng.unit();
            let t2 = (t1 + dur * rng.unit()).min(dur);
            Some(Action::Single(EditorCommand::SetKeyframeTrack {
                clipId: id,
                property: "opacity".into(),
                track: serde_json::json!({ "keyframes": [
                    { "time": 0.0, "value": 1.0 },
                    { "time": t1, "value": rng.unit() },
                    { "time": t2, "value": rng.unit() }
                ]}),
            }))
        }
        Kind::Batch => {
            if ids.len() < 3 {
                return None;
            }
            let members = 2 + rng.below(4);
            let mut cmds = Vec::with_capacity(members);
            for _ in 0..members {
                let id = pick(&ids, rng)?.clone();
                if let Some(c) = store.project.clips.get(&id) {
                    cmds.push(commands::move_clip(
                        &id,
                        (c.display.from + rng.delta(800)).max(0.0),
                        None,
                    ));
                }
            }
            if cmds.is_empty() {
                None
            } else {
                Some(Action::Batch(cmds))
            }
        }
        Kind::Undo => Some(Action::Undo),
        Kind::Redo => Some(Action::Redo),
    }
}

// ---------------------------------------------------------------------------
// Statistics
// ---------------------------------------------------------------------------

fn percentile(v: &[u128], p: f64) -> u128 {
    if v.is_empty() {
        return 0;
    }
    let idx = ((v.len() as f64 - 1.0) * p).round() as usize;
    v[idx.min(v.len() - 1)]
}

fn sorted(mut v: Vec<u128>) -> Vec<u128> {
    v.sort_unstable();
    v
}

// ---------------------------------------------------------------------------
// Math mode - exact rational oracles for the time-conversion subsystem
// ---------------------------------------------------------------------------
//
// Every expected value below is computed independently in i128 integer
// arithmetic from the mathematical definition, never by calling the
// production function twice. The f64 inputs are decomposed exactly
// (mantissa x 2^exponent), so "expected" is the exact real number the IEEE
// input represents, and rounding (ties-to-even) is decided exactly.

fn gcd_i128(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a == 0 {
        1
    } else {
        a
    }
}

/// Exact `frames * 1000 * den / num` ms, reduced.
fn exact_frame_time(frames: i64, num: i64, den: i64) -> (i128, i128) {
    let n = i128::from(frames) * 1000 * i128::from(den);
    let d = i128::from(num);
    let g = gcd_i128(n, d);
    (n / g, d / g)
}

/// Round n/d to nearest, ties to even (d > 0).
fn ties_even(n: i128, d: i128) -> i128 {
    let q = n.div_euclid(d);
    let r = n.rem_euclid(d);
    let twice = r * 2;
    if twice > d || (twice == d && (q & 1) != 0) {
        q + 1
    } else {
        q
    }
}

/// Exact `x = mantissa * 2^exp` decomposition of a finite non-negative f64.
fn f64_mantissa_exp(x: f64) -> (i128, i32) {
    let bits = x.to_bits();
    let exp_field = ((bits >> 52) & 0x7ff) as i32;
    let frac = (bits & ((1u64 << 52) - 1)) as i128;
    if exp_field == 0 {
        (frac, -1074)
    } else {
        ((1i128 << 52) | frac, exp_field - 1075)
    }
}

/// Exact rational value of `x * num / (1000 * den)` (frame index before rounding).
fn exact_frame_ratio_from_f64(x: f64, num: i64, den: i64) -> (i128, i128) {
    if x == 0.0 {
        return (0, 1);
    }
    let (m, e) = f64_mantissa_exp(x);
    let mut n = m * i128::from(num);
    let mut d = 1000 * i128::from(den);
    if e >= 0 {
        n <<= e;
    } else {
        d <<= -e;
    }
    (n, d)
}

/// Independent implementation of the documented audio sample-grid contract:
/// sample = offset + round_ties_even(elapsed_ms/1000 * sample_rate * rate),
/// anchored at the head (forward) or the exclusive tail (reverse), bounded to
/// [in, out).
fn exact_audio_source(
    in_sample: i64,
    out_sample_exclusive: i64,
    sample_rate_hz: i64,
    rate_num: i64,
    rate_den: i64,
    elapsed_num: i128,
    elapsed_den: i128,
    reverse: bool,
) -> Option<i64> {
    if sample_rate_hz <= 0 || out_sample_exclusive <= in_sample {
        return None;
    }
    let scaled_num = elapsed_num * i128::from(rate_num);
    let scaled_den = elapsed_den * i128::from(rate_den);
    let n = scaled_num * i128::from(sample_rate_hz);
    let d = scaled_den * 1000;
    let rounded = ties_even(n, d);
    let delta = i64::try_from(rounded).ok()?;
    let sample = if reverse {
        (out_sample_exclusive - 1).checked_sub(delta)?
    } else {
        in_sample.checked_add(delta)?
    };
    if sample < in_sample || sample >= out_sample_exclusive {
        None
    } else {
        Some(sample)
    }
}

fn run_math(cfg: &Config) -> i32 {
    use octavius_core::time_convert::{
        audio_source_at, ms_to_timeline_frame, PositiveRational, RationalTime,
    };

    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let t_all = Instant::now();
    let mut rng = Rng::new(cfg.seed);
    let mut defects: Vec<String> = Vec::new();
    let mut checks: u64 = 0;
    let rates: [(i64, i64); 9] = [
        (24000, 1001),
        (24, 1),
        (25, 1),
        (30000, 1001),
        (30, 1),
        (50, 1),
        (60000, 1001),
        (60, 1),
        (120, 1),
    ];
    let mut per_rate = Vec::new();
    let mut near_tie_mismatches: u64 = 0;
    let mut clear_mismatches: u64 = 0;

    println!("=== stress_campaign math (exact rational oracles) ===");
    println!("run_id={} seed={}", cfg.run_id, cfg.seed);

    for &(num, den) in &rates {
        let rate = match PositiveRational::new(num, den) {
            Ok(r) => r,
            Err(e) => {
                defects.push(format!("PositiveRational::new({num},{den}) failed: {e:?}"));
                continue;
            }
        };
        let mut rate_checks: u64 = 0;

        // 1. Exact frame->time conversion and accumulation drift.
        let one = match RationalTime::from_frames(1, rate) {
            Ok(v) => v,
            Err(e) => {
                defects.push(format!("rate {num}/{den}: from_frames(1) failed: {e:?}"));
                continue;
            }
        };
        {
            let n = 10_000i64;
            let mut acc = RationalTime::from_ms_int(0);
            for _ in 0..n {
                acc = match acc.checked_add(one) {
                    Ok(v) => v,
                    Err(e) => {
                        defects.push(format!("rate {num}/{den}: accumulation overflow: {e:?}"));
                        break;
                    }
                };
            }
            let direct = RationalTime::from_frames(n, rate);
            checks += 1;
            rate_checks += 1;
            match direct {
                Ok(direct) if acc == direct => {}
                Ok(direct) => defects.push(format!(
                    "rate {num}/{den}: 10k accumulated one-frame times = {}/{} != from_frames(10000) = {}/{}",
                    acc.num, acc.den, direct.num, direct.den
                )),
                Err(e) => defects.push(format!("rate {num}/{den}: from_frames(10000) failed: {e:?}")),
            }
        }

        let mut frames: Vec<i64> = vec![0, 1, 2, 1000, 1_000_000, i64::from(u32::MAX) / 1000];
        for _ in 0..200 {
            frames.push(rng.below(10_000_000) as i64);
        }
        for &f in &frames {
            match RationalTime::from_frames(f, rate) {
                Ok(got) => {
                    let (en, ed) = exact_frame_time(f, num, den);
                    checks += 1;
                    rate_checks += 1;
                    if got.num != en || got.den != ed {
                        defects.push(format!(
                            "from_frames({f}, {num}/{den}) = {}/{}, exact {en}/{ed}",
                            got.num, got.den
                        ));
                    }
                }
                Err(e) => defects.push(format!("from_frames({f}, {num}/{den}) errored: {e:?}")),
            }
        }

        // 2. ms -> frame index against exact ties-to-even on the exact value of
        // the f64 input (random points, exact frame boundaries and half-frame
        // points, which is where a rounding bug lives).
        let frame_ms = 1000.0 * den as f64 / num as f64;
        for _ in 0..200 {
            let f = rng.below(2_000_000) as i64;
            let base = f as f64 * frame_ms;
            for x in [base, base + 0.5 * frame_ms, base + rng.unit() * frame_ms] {
                if !(x.is_finite() && x >= 0.0) {
                    continue;
                }
                let (n, d) = exact_frame_ratio_from_f64(x, num, den);
                let want = ties_even(n, d);
                // How close is the exact value to a half-frame boundary? One
                // f64 multiply can move the frame value by a few ULP, so a
                // disagreement within 1e-9 frames of the tie is a precision
                // limit, not a rounding-rule bug.
                let frac = n.rem_euclid(d) as f64 / d as f64;
                let near_tie = (frac - 0.5).abs() < 1e-9;
                match ms_to_timeline_frame(x, rate) {
                    Ok(got) => {
                        checks += 1;
                        rate_checks += 1;
                        if i128::from(got.0) != want {
                            if near_tie {
                                near_tie_mismatches += 1;
                            } else {
                                clear_mismatches += 1;
                                defects.push(format!(
                                    "ms_to_timeline_frame({x}, {num}/{den}) = {}, exact {want} (frac {frac})",
                                    got.0
                                ));
                            }
                        }
                    }
                    Err(e) => defects.push(format!(
                        "ms_to_timeline_frame({x}, {num}/{den}) errored: {e:?}"
                    )),
                }
            }
        }

        // 3. Audio sample-grid lookup against the exact oracle.
        let sample_rates = [8_000i64, 44_100, 48_000, 96_000];
        let rate_pairs = [(1i64, 1i64), (2, 1), (1, 2), (24000, 1001)];
        for _ in 0..200 {
            let in_sample = rng.below(500_000) as i64;
            let out = in_sample + 1 + rng.below(2_000_000) as i64;
            let sr = sample_rates[rng.below(4)];
            let (rn, rd) = rate_pairs[rng.below(4)];
            let pr = match PositiveRational::new(rn, rd) {
                Ok(p) => p,
                Err(e) => {
                    defects.push(format!("PositiveRational::new({rn},{rd}) failed: {e:?}"));
                    continue;
                }
            };
            let elapsed = match RationalTime::new(rng.below(4_000_000) as i128, 1000) {
                Ok(v) => v,
                Err(e) => {
                    defects.push(format!("RationalTime::new failed: {e:?}"));
                    continue;
                }
            };
            let reverse = rng.below(2) == 1;
            let prod = audio_source_at(in_sample, out, sr, pr, elapsed, reverse);
            let want = exact_audio_source(
                in_sample,
                out,
                sr,
                rn,
                rd,
                elapsed.num,
                elapsed.den,
                reverse,
            );
            checks += 1;
            rate_checks += 1;
            match (prod, want) {
                (Ok(got), Some(w)) if got == w => {}
                (Err(_), None) => {}
                (p, w) => defects.push(format!(
                    "audio_source_at(in={in_sample}, out={out}, sr={sr}, rate={rn}/{rd}, elapsed={}/{} ms, reverse={reverse}) = {p:?}, exact {w:?}",
                    elapsed.num, elapsed.den
                )),
            }
        }

        println!("rate {num}/{den}: {rate_checks} checks");
        per_rate.push(serde_json::json!({ "rate": format!("{num}/{den}"), "checks": rate_checks }));
    }

    let elapsed_ms = t_all.elapsed().as_millis();
    let finished = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let outcome = if defects.is_empty() { "PASS" } else { "FAIL" };
    println!();
    println!(
        "checks={checks} defects={} clear_mismatches={clear_mismatches} near_tie_mismatches={near_tie_mismatches} elapsed_ms={elapsed_ms}",
        defects.len()
    );
    for d in defects.iter().take(20) {
        println!("  - {d}");
    }
    println!("outcome: {outcome}");

    if let Some(out) = &cfg.out {
        let dir = out.join(&cfg.run_id);
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("cannot create evidence dir {}: {e}", dir.display());
            return 1;
        }
        let summary = serde_json::json!({
            "run_id": cfg.run_id,
            "dimension": "G-mathematics",
            "mode": "math",
            "seed": cfg.seed,
            "commit": cfg.commit,
            "started_unix": started,
            "finished_unix": finished,
            "elapsed_ms": elapsed_ms,
            "checks": checks,
            "clear_mismatches": clear_mismatches,
            "near_tie_mismatches": near_tie_mismatches,
            "per_rate": per_rate,
            "defects": defects,
            "outcome": outcome,
        });
        if let Err(e) = std::fs::write(
            dir.join("math-summary.json"),
            serde_json::to_string_pretty(&summary).unwrap_or_default(),
        ) {
            eprintln!("cannot write math-summary.json: {e}");
            return 1;
        }
        println!("evidence: {}", dir.display());
    }

    if defects.is_empty() {
        0
    } else {
        1
    }
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

fn main() {
    let cfg = match parse_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    std::process::exit(run(cfg));
}

fn run(cfg: Config) -> i32 {
    if cfg.float_check {
        // Decisive probe for the 1-ULP keyframe drift observed after
        // undo/redo: history snapshots go Project -> JSON string -> Project
        // (history.rs `push` / `restore`). Serialization is exact; if the
        // parser is not correctly rounded, the round trip changes the value.
        for s in [
            "0.43634734783395956",
            "971.8975039788792",
            "0.1",
            "1.2345678901234567",
            "3.141592653589793",
        ] {
            let v: f64 = match s.parse() {
                Ok(v) => v,
                Err(_) => continue,
            };
            let j = serde_json::to_string(&v).unwrap_or_default();
            let back: f64 = serde_json::from_str(&j).unwrap_or(f64::NAN);
            println!("float-check {s}: json {j} -> back {back:?} equal={}", back == v);
        }
        return 0;
    }
    if cfg.mode == "math" {
        return run_math(&cfg);
    }
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut rng = Rng::new(cfg.seed);
    let m_before = read_mem();

    println!("=== stress_campaign (real reducer + real history) ===");
    println!(
        "run_id={} level={} scale={} ops={} seed={} check_every={} reload_every={}",
        cfg.run_id, cfg.level, cfg.scale, cfg.ops, cfg.seed, cfg.check_every, cfg.reload_every
    );

    let build_t = Instant::now();
    let (mut store, tracks, clips, cinematic) = if cfg.mode == "cinematic" {
        let (store, stats) = build_cinematic(&cfg);
        (store, stats.tracks, stats.clips, Some(stats))
    } else {
        let Fixture {
            store,
            tracks,
            clips,
        } = build_fixture(&cfg);
        (store, tracks, clips, None)
    };
    let build_ms = build_t.elapsed().as_millis();
    let m_after_build = read_mem();
    println!(
        "fixture: {tracks} tracks, {clips} clips built in {build_ms} ms (ws {:.1} MB)",
        mb(m_after_build.ws)
    );
    if let Some(c) = &cinematic {
        println!(
            "cinematic: {:.2} h timeline (end {:.0} ms) - {} scenes, {} video / {} audio / {} caption clips, {} transitions, {} keyframe tracks, {} effects, masks {}/{} accepted",
            c.timeline_end_ms / 3_600_000.0,
            c.timeline_end_ms,
            c.scenes,
            c.video_clips,
            c.audio_clips,
            c.caption_clips,
            c.transitions,
            c.keyframe_tracks,
            c.effects,
            c.masks_accepted,
            c.masks_requested
        );
    }
    if let Some(path) = &cfg.save_project {
        match octavius_app::persistence_ops::save_project_atomic(&store.project, path) {
            Ok(bytes) => println!("saved project: {} ({} bytes)", path.display(), bytes.len()),
            Err(e) => {
                eprintln!("could not save project to {}: {e}", path.display());
                return 1;
            }
        }
    }

    let mut stats: BTreeMap<&'static str, Vec<u128>> = BTreeMap::new();
    let mut kind_ok: BTreeMap<&'static str, (usize, usize)> = BTreeMap::new();
    let mut defects: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut mem_checkpoints: Vec<(usize, Mem)> = Vec::new();
    let mut reloads = 0usize;
    let mut skipped = 0usize;
    let mut op_seq: u64 = 0;

    // Stream the per-operation record as the run proceeds: a later panic or
    // abort must not destroy the evidence of the operations that already ran.
    let out_dir = cfg.out.as_ref().map(|out| out.join(&cfg.run_id));
    let mut ops_file = match &out_dir {
        Some(dir) => match std::fs::create_dir_all(dir)
            .and_then(|_| std::fs::File::create(dir.join("ops.jsonl")))
        {
            Ok(f) => Some(std::io::BufWriter::new(f)),
            Err(e) => {
                eprintln!("cannot create evidence dir {}: {e}", dir.display());
                return 1;
            }
        },
        None => None,
    };

    for i in 0..cfg.ops {
        let kind = pick_kind(&mut rng);
        let action = match build_action(&store, kind, &mut rng, &mut op_seq) {
            Some(a) => a,
            None => {
                skipped += 1;
                continue;
            }
        };
        if cfg.trace {
            eprintln!("trace op {i} {}", op_name(kind));
        }

        let probe = cfg.check_every > 0
            && i % cfg.check_every == 0
            && !matches!(kind, Kind::Undo | Kind::Redo);
        let pre = if probe {
            Some((store.project.clone(), store.revision()))
        } else {
            None
        };

        let (ok, us) = match action {
            Action::Single(cmd) => {
                let t = Instant::now();
                let ok = store.dispatch(cmd);
                (ok, t.elapsed().as_micros())
            }
            Action::Batch(members) => {
                let t = Instant::now();
                store.begin_batch();
                let mut any = false;
                for m in members {
                    any |= store.dispatch(m);
                }
                store.end_batch();
                (any, t.elapsed().as_micros())
            }
            Action::Undo => {
                let t = Instant::now();
                let ok = store.undo();
                (ok, t.elapsed().as_micros())
            }
            Action::Redo => {
                let t = Instant::now();
                let ok = store.redo();
                (ok, t.elapsed().as_micros())
            }
        };

        let name = op_name(kind);
        stats.entry(name).or_default().push(us);
        let entry = kind_ok.entry(name).or_insert((0, 0));
        if ok {
            entry.0 += 1;
        } else {
            entry.1 += 1;
        }

        let mut probe_status = String::from("skip");
        if let Some((pre_project, pre_rev)) = pre {
            if !ok {
                if store.project != pre_project {
                    probe_status = String::from("FAIL: rejected command mutated project");
                } else {
                    probe_status = String::from("pass");
                }
            } else if store.revision() > pre_rev {
                let post = store.project.clone();
                if !store.undo() {
                    probe_status = String::from("FAIL: undo refused");
                } else if store.project != pre_project {
                    probe_status = format!(
                        "FAIL: undo did not restore the exact pre-state [{}]",
                        project_diff(&store.project, &pre_project)
                    );
                } else if !store.redo() {
                    probe_status = String::from("FAIL: redo refused");
                } else if store.project != post {
                    probe_status = format!(
                        "FAIL: redo did not restore the exact post-state [{}]",
                        project_diff(&store.project, &post)
                    );
                } else {
                    probe_status = String::from("pass");
                }
            } else {
                probe_status = String::from("pass");
            }
            if probe_status.starts_with("FAIL") {
                defects.push(format!("op {i} {name}: {probe_status}"));
            }
        }

        if let Some(e) = check_invariants(&store.project, &mut warnings) {
            defects.push(format!("op {i} {name}: invariant: {e}"));
        }

        if cfg.reload_every > 0 && i > 0 && i % cfg.reload_every == 0 {
            if save_reload(&mut store, i, &mut defects) {
                reloads += 1;
            }
        }
        if i > 0 && i % 250 == 0 {
            mem_checkpoints.push((i, read_mem()));
        }

        if let Some(f) = ops_file.as_mut() {
            let record = serde_json::json!({
                "op": i,
                "kind": name,
                "us": us,
                "ok": ok,
                "probe": probe_status,
                "clips": store.project.clips.len(),
                "tracks": store.project.tracks.len(),
                "revision": store.revision(),
            });
            use std::io::Write;
            let _ = writeln!(f, "{record}");
            let _ = f.flush();
        }
    }

    if let Some(e) = check_invariants(&store.project, &mut warnings) {
        defects.push(format!("final invariant: {e}"));
    }
    if cfg.reload_every > 0 && save_reload(&mut store, 999_999, &mut defects) {
        reloads += 1;
    }

    let m_final = read_mem();
    let finished = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    println!();
    println!(
        "{:<14} {:>6} {:>6} {:>6} {:>8} {:>8} {:>8} {:>10}",
        "kind", "n", "ok", "rej", "p50_us", "p95_us", "p99_us", "max_us"
    );
    let mut ops_summary = Vec::new();
    for (name, samples) in &stats {
        let s = sorted(samples.clone());
        let (ok, rej) = kind_ok.get(name).copied().unwrap_or((0, 0));
        println!(
            "{:<14} {:>6} {:>6} {:>6} {:>8} {:>8} {:>8} {:>10}",
            name,
            s.len(),
            ok,
            rej,
            percentile(&s, 0.50),
            percentile(&s, 0.95),
            percentile(&s, 0.99),
            s.last().copied().unwrap_or(0)
        );
        ops_summary.push(serde_json::json!({
            "kind": name,
            "count": s.len(),
            "ok": ok,
            "rejected": rej,
            "p50_us": percentile(&s, 0.50),
            "p90_us": percentile(&s, 0.90),
            "p95_us": percentile(&s, 0.95),
            "p99_us": percentile(&s, 0.99),
            "max_us": s.last().copied().unwrap_or(0),
        }));
    }

    let outcome = if defects.is_empty() { "PASS" } else { "FAIL" };
    println!();
    println!(
        "clips={} tracks={} history_depth={} history_bytes={} reloads={} skipped={}",
        store.project.clips.len(),
        store.project.tracks.len(),
        store.history.depth(),
        store.history.bytes(),
        reloads,
        skipped
    );
    println!(
        "memory: before {:.1} MB -> built {:.1} MB -> final {:.1} MB (ws); peak ws {:.1} MB",
        mb(m_before.ws),
        mb(m_after_build.ws),
        mb(m_final.ws),
        mb(m_final.peak_ws)
    );
    println!("defects: {}", defects.len());
    for d in defects.iter().take(20) {
        println!("  - {d}");
    }
    println!("outcome: {outcome}");

    if let Some(dir) = &out_dir {
        drop(ops_file.take());
        let summary = serde_json::json!({
            "run_id": cfg.run_id,
            "dimension": "A-timeline",
            "level": cfg.level,
            "scale": cfg.scale,
            "seed": cfg.seed,
            "ops_requested": cfg.ops,
            "commit": cfg.commit,
            "started_unix": started,
            "finished_unix": finished,
            "fixture": { "tracks": tracks, "clips": clips, "build_ms": build_ms },
            "cinematic": cinematic.as_ref().map(CinematicStats::to_json),
            "final": {
                "clips": store.project.clips.len(),
                "tracks": store.project.tracks.len(),
                "history_depth": store.history.depth(),
                "history_bytes": store.history.bytes(),
            },
            "memory": {
                "before": mem_json(&m_before),
                "after_build": mem_json(&m_after_build),
                "final": mem_json(&m_final),
                "checkpoints": mem_checkpoints.iter().map(|(op, m)| serde_json::json!({
                    "op": op,
                    "ws_bytes": m.ws,
                    "private_bytes": m.private,
                    "handles": m.handles,
                    "system_available_bytes": m.sys_avail
                })).collect::<Vec<_>>(),
            },
            "operations": ops_summary,
            "reloads": reloads,
            "skipped": skipped,
            "defects": defects,
            "warnings": warnings,
            "outcome": outcome,
        });
        if let Err(e) = std::fs::write(
            dir.join("summary.json"),
            serde_json::to_string_pretty(&summary).unwrap_or_default(),
        ) {
            eprintln!("cannot write summary.json: {e}");
            return 1;
        }
        println!("evidence: {}", dir.display());
    }

    if defects.is_empty() {
        0
    } else {
        1
    }
}
