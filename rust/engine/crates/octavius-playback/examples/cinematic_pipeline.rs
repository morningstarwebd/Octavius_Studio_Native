//! Cinematic pipeline driver - processes an actual saved Octavius project
//! through the PRODUCTION render and audio paths with real decoders.
//!
//! Modes:
//!   - continuous frame processing: N consecutive frames starting at a given
//!     timeline position (the real `render_monitor_with_providers` renderer),
//!   - bounded audio mixing: a window of the project mixed by the production
//!     `render_project_audio` (the window is sliced first - the whole four-hour
//!     mix is never allocated),
//!   - spot rendering at timestamps spread over the timeline.
//!
//! Media providers are genuine `StreamingVideoProvider` instances (FFmpeg),
//! one per referenced asset id, bound to a real encoded fixture. Audio clips
//! are bound to a real WAV fixture through `details.nativePath`.
//!
//! Usage:
//!   cargo run -p octavius-playback --example cinematic_pipeline -- \
//!       --project <project.json> --media <fixture.mp4> [--assets 16] \
//!       [--frames N --start-ms T] [--times N] \
//!       [--audio-window-ms W --wav <fixture.wav>] \
//!       [--out DIR] [--run-id ID] [--commit SHA]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ner_decoder::{FrameProvider, StreamingVideoProvider};
use octavius_core::model::{Project, TimeRange};
use octavius_playback::audio_chain::{render_project_audio, write_wav};
use octavius_playback::scene::project_to_state;
use octavius_playback::scene::rendering::render_monitor_with_providers;

// ---------------------------------------------------------------------------
// Process / system counters
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Clone, Copy)]
struct Mem {
    ws: u64,
    private: u64,
    handles: u32,
    sys_total: u64,
    sys_avail: u64,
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
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut core::ffi::c_void,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
        fn GetProcessHandleCount(process: *mut core::ffi::c_void, count: *mut u32) -> i32;
    }
    let mut c = ProcessMemoryCounters {
        cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
        ..Default::default()
    };
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    let mut m = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        ..Default::default()
    };
    let sok = unsafe { GlobalMemoryStatusEx(&mut m) };
    let mut handles = 0u32;
    unsafe {
        GetProcessHandleCount(GetCurrentProcess(), &mut handles);
    }
    if ok == 0 {
        return Mem::default();
    }
    Mem {
        ws: c.working_set_size as u64,
        private: c.pagefile_usage as u64,
        handles,
        sys_total: if sok == 0 { 0 } else { m.ull_total_phys },
        sys_avail: if sok == 0 { 0 } else { m.ull_avail_phys },
    }
}

#[cfg(not(windows))]
fn read_mem() -> Mem {
    Mem::default()
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn percentile(sorted: &[u128], p: f64) -> u128 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[(((sorted.len() as f64 - 1.0) * p).round() as usize).min(sorted.len() - 1)]
}

/// Slice a project to a bounded window: keep clips intersecting
// [start, start+window), clamp them to the window and shift to 0.
/// Speed/reverse clips are shifted by their display delta only - exact for
/// 1x clips, an approximation for ramped clips (recorded, not hidden).
fn slice_project(project: &Project, start_ms: f64, window_ms: f64) -> Project {
    let end = start_ms + window_ms;
    let mut p = project.clone();
    p.clips.retain(|_, c| c.display.to > start_ms && c.display.from < end);
    for c in p.clips.values_mut() {
        let head_cut = (start_ms - c.display.from).max(0.0);
        let tail_cut = (c.display.to - end).max(0.0);
        c.display = TimeRange {
            from: (c.display.from - start_ms).max(0.0),
            to: (c.display.to.min(end)) - start_ms,
        };
        c.trim = TimeRange {
            from: c.trim.from + head_cut,
            to: c.trim.to - tail_cut,
        };
    }
    let kept: std::collections::HashSet<String> = p.clips.keys().cloned().collect();
    for t in p.tracks.values_mut() {
        t.clip_ids.retain(|id| kept.contains(id));
    }
    p
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let mut project_path: Option<PathBuf> = None;
    let mut media: Option<PathBuf> = None;
    let mut assets: usize = 16;
    let mut times: usize = 0;
    let mut frames: usize = 0;
    let mut start_ms: f64 = 0.0;
    let mut audio_window_ms: f64 = 0.0;
    let mut wav: Option<PathBuf> = None;
    let mut ablate: Option<String> = None;
    let mut profile_stages = false;
    let mut out: Option<PathBuf> = None;
    let mut run_id = String::from("CINEMATIC-PIPELINE-01");
    let mut commit = String::from("unknown");
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--project" => {
                i += 1;
                project_path = argv.get(i).map(PathBuf::from);
            }
            "--media" => {
                i += 1;
                media = argv.get(i).map(PathBuf::from);
            }
            "--assets" => {
                i += 1;
                assets = argv.get(i).and_then(|v| v.parse().ok()).unwrap_or(16);
            }
            "--times" => {
                i += 1;
                times = argv.get(i).and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            "--frames" => {
                i += 1;
                frames = argv.get(i).and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            "--start-ms" => {
                i += 1;
                start_ms = argv.get(i).and_then(|v| v.parse().ok()).unwrap_or(0.0);
            }
            "--audio-window-ms" => {
                i += 1;
                audio_window_ms = argv.get(i).and_then(|v| v.parse().ok()).unwrap_or(0.0);
            }
            "--wav" => {
                i += 1;
                wav = argv.get(i).map(PathBuf::from);
            }
            "--ablate" => {
                i += 1;
                ablate = argv.get(i).cloned();
            }
            "--profile-stages" => profile_stages = true,
            "--out" => {
                i += 1;
                out = argv.get(i).map(PathBuf::from);
            }
            "--run-id" => {
                i += 1;
                run_id = argv.get(i).cloned().unwrap_or_default();
            }
            "--commit" => {
                i += 1;
                commit = argv.get(i).cloned().unwrap_or_default();
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }
    let (Some(project_path), Some(media)) = (project_path, media) else {
        eprintln!("--project and --media are required");
        std::process::exit(2);
    };

    let raw = match std::fs::read(&project_path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("cannot read {}: {e}", project_path.display());
            std::process::exit(1);
        }
    };
    // Same production reader the application uses for Open.
    let project: Project = match octavius_format::decode(&raw) {
        Ok(loaded) => loaded.project,
        Err(e) => {
            eprintln!("project decode failed: {e}");
            std::process::exit(1);
        }
    };
    let end_ms = project
        .clips
        .values()
        .map(|c| c.display.to)
        .fold(0.0f64, f64::max);
    let fps = project_to_state(&project).fps;

    // Real decoders, one per referenced asset id.
    let open_t = Instant::now();
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    for a in 0..assets {
        match StreamingVideoProvider::open_blocking_with_timeout(&media, Duration::from_secs(30)) {
            Ok(p) => {
                providers.insert(format!("asset-{a}"), Arc::new(p));
            }
            Err(e) => {
                eprintln!("asset-{a}: open failed: {e}");
                std::process::exit(1);
            }
        }
    }
    let open_ms = open_t.elapsed().as_millis();

    let m0 = read_mem();
    println!("=== cinematic_pipeline (production render/audio path) ===");
    println!(
        "run_id={run_id} project={} clips={} tracks={} timeline_end={end_ms:.0}ms fps={fps:.3} providers={}",
        project_path.display(),
        project.clips.len(),
        project.tracks.len(),
        providers.len()
    );
    println!("provider open: {open_ms} ms");

    let mut render_us: Vec<u128> = Vec::new();
    let mut failures = 0usize;
    let mut empty_frames = 0usize;
    let mut duplicate_frames = 0usize;
    let mut records = Vec::new();
    let frame_ms = 1000.0 / fps.max(1.0);
    let mut first_t: Option<f64> = None;

    if frames > 0 {
        // Continuous processing: consecutive timeline frames, in order.
        let mut last_hash: u64 = 0;
        let mut last_t: f64 = -1.0;
        for k in 0..frames {
            let t_ms = start_ms + k as f64 * frame_ms;
            if t_ms >= end_ms {
                println!("stop: reached timeline end at frame {k}");
                break;
            }
            if first_t.is_none() {
                first_t = Some(t_ms);
            }
            let t0 = Instant::now();
            let result = render_monitor_with_providers(&project, t_ms, 0, 0, &providers);
            let us = t0.elapsed().as_micros();
            render_us.push(us);
            match result {
                Ok(frame) => {
                    let h = fnv1a(&frame.rgba);
                    let mut non_black = 0usize;
                    for px in frame.rgba.chunks_exact(4) {
                        if u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2]) > 24 {
                            non_black += 1;
                        }
                    }
                    if non_black == 0 {
                        empty_frames += 1;
                    }
                    if h == last_hash && last_hash != 0 {
                        duplicate_frames += 1;
                    }
                    if t_ms < last_t {
                        println!("ORDER VIOLATION at frame {k}");
                    }
                    last_hash = h;
                    last_t = t_ms;
                    if k < 6 || k % 10 == 0 {
                        println!("frame {k:>5} t={t_ms:>12.1}ms render {us:>9}us non_black_px={non_black}");
                    }
                    records.push(serde_json::json!({
                        "frame": k, "time_ms": t_ms, "us": us, "ok": true,
                        "non_black_px": non_black, "hash": format!("{h:016x}"),
                    }));
                }
                Err(e) => {
                    failures += 1;
                    println!("frame {k} t={t_ms:.1}ms render FAILED after {us}us: {e:#}");
                    records.push(serde_json::json!({
                        "frame": k, "time_ms": t_ms, "us": us, "ok": false, "error": format!("{e:#}"),
                    }));
                }
            }
        }
    } else if times > 0 {
        for k in 0..times {
            let t_ms = end_ms * (k as f64 + 0.5) / times as f64;
            if first_t.is_none() {
                first_t = Some(t_ms);
            }
            let t0 = Instant::now();
            let result = render_monitor_with_providers(&project, t_ms, 0, 0, &providers);
            let us = t0.elapsed().as_micros();
            render_us.push(us);
            match result {
                Ok(frame) => {
                    let mut non_black = 0usize;
                    for px in frame.rgba.chunks_exact(4) {
                        if u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2]) > 24 {
                            non_black += 1;
                        }
                    }
                    if non_black == 0 {
                        empty_frames += 1;
                    }
                    println!("t={t_ms:>10.0}ms render {us:>9}us bytes={} non_black_px={non_black}", frame.rgba.len());
                    records.push(serde_json::json!({
                        "time_ms": t_ms, "us": us, "ok": true,
                        "rgba_bytes": frame.rgba.len(), "non_black_px": non_black,
                    }));
                }
                Err(e) => {
                    failures += 1;
                    println!("t={t_ms:>10.0}ms render FAILED after {us}us: {e:#}");
                    records.push(serde_json::json!({
                        "time_ms": t_ms, "us": us, "ok": false, "error": format!("{e:#}"),
                    }));
                }
            }
        }
    }

    // Stage attribution without private APIs: the production conversion is
    // timed on its own, and the full render is compared with the same render
    // when no media provider is bound (media acquisition/decode is then
    // skipped by the runtime). The difference is the media share.
    if profile_stages {
        if let Some(t_ms) = first_t {
            let t0 = Instant::now();
            let _state = project_to_state(&project);
            let convert_us = t0.elapsed().as_micros();
            let empty: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
            let t0 = Instant::now();
            let no_media = render_monitor_with_providers(&project, t_ms, 0, 0, &empty);
            let no_media_us = t0.elapsed().as_micros();
            let t0 = Instant::now();
            let full = render_monitor_with_providers(&project, t_ms, 0, 0, &providers);
            let full_us = t0.elapsed().as_micros();
            println!(
                "stage-profile t={t_ms:.1}ms project_to_state={convert_us}us render_no_media={no_media_us}us (ok={}) render_full={full_us}us (ok={}) media_share={}us",
                no_media.is_ok(),
                full.is_ok(),
                full_us.saturating_sub(no_media_us)
            );
        }
    }

    // Ablation oracle: if removing effects (or masks) from the same project at
    // the same timestamp changes the rendered pixels, those features actually
    // executed. Identical pixels would mean they were inert.
    let mut ablation_json = serde_json::Value::Null;
    if let (Some(kind), Some(t_ms)) = (&ablate, first_t) {
        let active_fx = project
            .clips
            .values()
            .filter(|c| {
                c.display.from <= t_ms && t_ms < c.display.to && !c.applied_effects.is_empty()
            })
            .count();
        let active_masks = project
            .clips
            .values()
            .filter(|c| {
                c.display.from <= t_ms
                    && t_ms < c.display.to
                    && c.details.get("masks").is_some()
            })
            .count();
        println!(
            "ablation context: active clips with effects={active_fx}, with masks={active_masks} at t={t_ms:.1}ms"
        );
        let base = render_monitor_with_providers(&project, t_ms, 0, 0, &providers);
        let mut ablated = project.clone();
        let mut touched = 0usize;
        for c in ablated.clips.values_mut() {
            match kind.as_str() {
                "effects" => {
                    if !c.applied_effects.is_empty() {
                        touched += 1;
                        c.applied_effects.clear();
                    }
                }
                "masks" => {
                    if let Some(obj) = c.details.as_object_mut() {
                        if obj.remove("masks").is_some() {
                            touched += 1;
                        }
                    }
                }
                _ => {}
            }
        }
        let alt = render_monitor_with_providers(&ablated, t_ms, 0, 0, &providers);
        match (base, alt) {
            (Ok(a), Ok(b)) => {
                let n = a.rgba.len().min(b.rgba.len());
                let mut differing = 0usize;
                let mut abs_sum = 0u64;
                for (x, y) in a.rgba[..n].iter().zip(b.rgba[..n].iter()) {
                    if x != y {
                        differing += 1;
                        abs_sum += (*x as i32 - *y as i32).unsigned_abs() as u64;
                    }
                }
                println!(
                    "ablation {kind} at t={t_ms:.1}ms: {touched} clips touched, {differing} differing bytes, mean |diff| {:.4} -> features {}",
                    abs_sum as f64 / n.max(1) as f64,
                    if differing > 0 { "EXECUTED (pixels changed)" } else { "INERT (pixels identical)" }
                );
                ablation_json = serde_json::json!({
                    "kind": kind, "time_ms": t_ms, "clips_touched": touched,
                    "differing_bytes": differing,
                    "mean_abs_diff": abs_sum as f64 / n.max(1) as f64,
                    "executed": differing > 0,
                });
            }
            (a, b) => {
                let err = a.err().or(b.err()).map(|e| format!("{e:#}")).unwrap_or_default();
                println!("ablation {kind}: render failed: {err}");
                ablation_json = serde_json::json!({ "kind": kind, "error": err });
            }
        }
    }

    // Bounded audio mixing: slice the window first, then run the production
    // mixer. The whole four-hour mix is never allocated.
    let mut audio_json = serde_json::Value::Null;
    if audio_window_ms > 0.0 {
        if let Some(wav_path) = &wav {
            let assets_dir = wav_path.parent().map(PathBuf::from).unwrap_or_default();
            let start = start_ms.min((end_ms - audio_window_ms).max(0.0));
            let mut windowed = slice_project(&project, start, audio_window_ms);
            for c in windowed.clips.values_mut() {
                if matches!(c.clip_type, octavius_core::model::ClipType::Audio) {
                    // The generated project stamps video effects on every third
                    // clip regardless of kind; an audio clip carrying a video
                    // effect is a fixture artifact, and the production mixer
                    // correctly refuses it ("no native implementation"). Drop
                    // them for the audio window so the real audio graph runs.
                    c.applied_effects.clear();
                    if let Some(obj) = c.details.as_object_mut() {
                        obj.insert(
                            "nativePath".into(),
                            serde_json::json!(wav_path.to_string_lossy()),
                        );
                    }
                }
            }
            let audio_clips = windowed
                .clips
                .values()
                .filter(|c| matches!(c.clip_type, octavius_core::model::ClipType::Audio))
                .count();
            let t0 = Instant::now();
            match render_project_audio(&windowed, &assets_dir) {
                Ok(samples) => {
                    let us = t0.elapsed().as_micros();
                    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                    let rms = if samples.is_empty() {
                        0.0
                    } else {
                        (samples.iter().map(|s| (*s as f64) * (*s as f64)).sum::<f64>()
                            / samples.len() as f64)
                            .sqrt() as f32
                    };
                    let wav_out = out
                        .as_ref()
                        .map(|o| o.join(format!("{run_id}-mix.wav")))
                        .unwrap_or_else(|| assets_dir.join(format!("{run_id}-mix.wav")));
                    let wav_ok = write_wav(&wav_out, &samples, 48_000, 2).is_ok();
                    let sample_frames = samples.len() / 2;
                    println!(
                        "audio: window {start:.0}..{:.0}ms ({} audio clips) -> {sample_frames} stereo frames in {us}us ({}x real time), peak {peak:.4}, rms {rms:.4}, wav_written={wav_ok}",
                        start + audio_window_ms,
                        audio_clips,
                        (audio_window_ms * 1000.0 / us.max(1) as f64),
                    );
                    audio_json = serde_json::json!({
                        "window_start_ms": start,
                        "window_ms": audio_window_ms,
                        "audio_clips": audio_clips,
                        "sample_frames": sample_frames,
                        "elapsed_us": us,
                        "real_time_factor": audio_window_ms * 1000.0 / us.max(1) as f64,
                        "peak": peak,
                        "rms": rms,
                        "wav": wav_out.display().to_string(),
                        "wav_written": wav_ok,
                    });
                }
                Err(e) => {
                    failures += 1;
                    println!("audio: mix FAILED: {e:#}");
                    audio_json = serde_json::json!({ "ok": false, "error": format!("{e:#}") });
                }
            }
        } else {
            println!("audio: --audio-window-ms given without --wav; skipped");
        }
    }

    render_us.sort_unstable();
    let m1 = read_mem();
    let avg_us = if render_us.is_empty() {
        0
    } else {
        render_us.iter().sum::<u128>() / render_us.len() as u128
    };
    println!();
    println!(
        "frames={} ok={} failed={failures} empty={empty_frames} duplicate={duplicate_frames} avg={avg_us}us p50={}us p95={}us p99={}us max={}us",
        render_us.len(),
        render_us.len().saturating_sub(failures),
        percentile(&render_us, 0.50),
        percentile(&render_us, 0.95),
        percentile(&render_us, 0.99),
        render_us.last().copied().unwrap_or(0)
    );
    if avg_us > 0 {
        println!("processing rate: {:.2} frames/s", 1_000_000.0 / avg_us as f64);
    }
    println!(
        "memory: before {:.1} MB -> after {:.1} MB (ws), private {:.1} MB, handles {}, system avail {:.0} MB of {:.0} MB",
        mb(m0.ws),
        mb(m1.ws),
        mb(m1.private),
        m1.handles,
        mb(m1.sys_avail),
        mb(m1.sys_total)
    );
    println!("outcome: {}", if failures == 0 { "PASS" } else { "FAIL" });

    if let Some(out) = &out {
        let dir = out.join(&run_id);
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("cannot create evidence dir {}: {e}", dir.display());
            std::process::exit(1);
        }
        let summary = serde_json::json!({
            "run_id": run_id,
            "dimension": "cinematic-continuous",
            "project": project_path.display().to_string(),
            "clips": project.clips.len(),
            "tracks": project.tracks.len(),
            "timeline_end_ms": end_ms,
            "fps": fps,
            "providers": providers.len(),
            "provider_open_ms": open_ms,
            "commit": commit,
            "continuous": { "frames_requested": frames, "start_ms": start_ms },
            "frames_rendered": render_us.len(),
            "frames_failed": failures,
            "frames_empty": empty_frames,
            "frames_duplicate": duplicate_frames,
            "render_avg_us": avg_us,
            "render_p50_us": percentile(&render_us, 0.50),
            "render_p95_us": percentile(&render_us, 0.95),
            "render_p99_us": percentile(&render_us, 0.99),
            "render_max_us": render_us.last().copied().unwrap_or(0),
            "audio": audio_json,
            "ablation": ablation_json,
            "records": records,
            "memory": {
                "before_ws_bytes": m0.ws,
                "after_ws_bytes": m1.ws,
                "after_private_bytes": m1.private,
                "handles": m1.handles,
                "system_total_bytes": m1.sys_total,
                "system_available_bytes": m1.sys_avail,
            },
            "outcome": if failures == 0 { "PASS" } else { "FAIL" },
        });
        let path = dir.join("summary.json");
        if let Err(e) = std::fs::write(&path, serde_json::to_string_pretty(&summary).unwrap_or_default()) {
            eprintln!("cannot write {}: {e}", path.display());
            std::process::exit(1);
        }
        println!("evidence: {}", dir.display());
    }

    if failures == 0 {
        std::process::exit(0);
    } else {
        std::process::exit(1);
    }
}
