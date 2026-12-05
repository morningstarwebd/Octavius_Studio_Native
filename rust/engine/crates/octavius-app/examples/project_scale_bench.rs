//! Project-scale benchmark: does project size dictate time and memory?
//!
//! Why this exists
//! ---------------
//! The media-lifecycle audit could only say "project loading and metadata are
//! sound but unverified at scale". This example makes that claim testable: it
//! builds timelines of increasing clip count through the REAL reducer, then
//! measures the operations a large project actually stresses — per-clip
//! dispatch, undo/redo, serialisation, project reopen, and resident memory.
//!
//! Measurement discipline
//! ----------------------
//! Windows' peak working set is a PROCESS-LIFETIME high-water mark. It does not
//! reset between iterations. Measuring 100, 500, 1_000 and 2_000 clips in one
//! process therefore attributes the 2_000-clip peak to every earlier row, and
//! the resulting "bytes per clip" is meaningless.
//!
//! So the default mode FORKS: one child process per clip count, each measuring
//! its own baseline. The parent only prints the merged table. `--one <n>` runs
//! a single count in-process and emits one machine-readable JSON line; that is
//! what the parent consumes, and it is also usable directly.
//!
//! Memory is reported as four independent numbers, never one:
//!   ws      current working set (what the process is touching now)
//!   peak    lifetime peak working set (only meaningful within one child)
//!   priv    private commit / pagefile usage (what the process has reserved)
//!   peak_p  lifetime peak private commit
//!
//! Timings are decomposed so no stage hides inside another:
//!   serialize  serde_json::to_vec (no I/O)
//!   save       shipped `save_project_atomic` (encode + temp write + rename)
//!   read       fs::read of the project file
//!   parse      serde_json::from_slice into Value
//!   reopen     shipped `load_project_from_file` (read + decode + migrate)
//!
//! It deliberately does NOT load media. A professional project is 100 GB of
//! media and a few MB of metadata; the question is whether the metadata half
//! stays bounded.
//!
//! Usage
//! -----
//!   cargo run --release -p octavius-app --example project_scale_bench -- \
//!       [--counts 100,500,1000,2000] [--fps 30] [--one N] [--json]
//!   cargo run --release -p octavius-app --example project_scale_bench -- \
//!       --mode history | multitrack | splitcompare [--counts N] [--reps N]
//!
//! `splitcompare` measures the same split gesture through the compact
//! `HistoryEntry::Split` delta and through the batched snapshot fallback, and
//! checks the full project after every undo and redo.
//!
//! Output is one row per clip count plus a summary, so it can be diffed across
//! builds.

use std::path::PathBuf;
use std::time::Instant;

use octavius_app::dispatch::Store;
use octavius_core::commands::{add_clip, EditorCommand};
use octavius_core::model::{Clip, ClipType, TimeRange, Track, TrackGroup, TrackType, Transform};

// ---------------------------------------------------------------------------
// Memory counters
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Clone, Copy)]
struct Mem {
    ws: u64,
    peak_ws: u64,
    private: u64,
    peak_private: u64,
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
    Mem {
        ws: c.working_set_size as u64,
        peak_ws: c.peak_working_set_size as u64,
        private: c.pagefile_usage as u64,
        peak_private: c.peak_pagefile_usage as u64,
    }
}

#[cfg(not(windows))]
fn read_mem() -> Mem {
    // /proc/self/statm: size, resident, shared, text, lib, data, dirty (pages)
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
    }
}

// ---------------------------------------------------------------------------
// Fixture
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

fn video_track_id(store: &Store) -> String {
    let project = &store.project;
    let seq = project
        .sequences
        .get(&project.root_sequence_id)
        .or_else(|| project.sequences.values().next())
        .expect("project has a root sequence");
    seq.track_ids
        .iter()
        .find(|id| {
            project
                .tracks
                .get(*id)
                .map(|t| matches!(t.track_type, octavius_core::model::TrackType::Video))
                .unwrap_or(false)
        })
        .cloned()
        .or_else(|| seq.track_ids.first().cloned())
        .expect("sequence has at least one track")
}

fn percentile(mut v: Vec<u128>, p: f64) -> u128 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    let idx = ((v.len() as f64 - 1.0) * p).round() as usize;
    v[idx]
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

// ---------------------------------------------------------------------------
// One measurement, in its own process
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Clone)]
struct Row {
    clips: usize,
    build_ms: u128,
    p50_us: u128,
    p95_us: u128,
    undo_p50_us: u128,
    redo_p50_us: u128,
    history_depth: usize,
    history_bytes: usize,
    ser_ms: u128,
    save_ms: u128,
    read_ms: u128,
    parse_ms: u128,
    reopen_ms: u128,
    json_bytes: u64,
    m_base: Mem,
    m_after_build: Mem,
    m_after_history_clear: Mem,
    m_after_load: Mem,
    m_final: Mem,
}

fn run_one(n: usize) -> Row {
    let mut row = Row {
        clips: n,
        ..Default::default()
    };

    // ---- baseline: empty store, before any clip exists ----
    let mut store = Store::new(&format!("Scale {n}"));
    let track_id = video_track_id(&store);
    let dur = 5_000.0_f64;
    row.m_base = read_mem();

    // ---- build the timeline through the real reducer ----
    let build_t0 = Instant::now();
    let mut per_op_us: Vec<u128> = Vec::with_capacity(n);
    for k in 0..n {
        let clip = make_clip(
            &format!("c{n}_{k}"),
            &track_id,
            (k as f64) * dur,
            dur,
            "asset-bench",
        );
        let t = Instant::now();
        let ok = store.dispatch(add_clip(clip, Some(track_id.clone())));
        per_op_us.push(t.elapsed().as_micros());
        assert!(ok, "ADD_CLIP rejected at {k}/{n}");
    }
    row.build_ms = build_t0.elapsed().as_millis();
    row.p50_us = percentile(per_op_us.clone(), 0.50);
    row.p95_us = percentile(per_op_us, 0.95);
    row.m_after_build = read_mem();
    row.history_depth = store.history.depth();
    row.history_bytes = store.history.bytes();

    // ---- undo / redo latency (structural edits, not param diffs) ----
    let k = n.min(32);
    let mut undo_us: Vec<u128> = Vec::with_capacity(k);
    for _ in 0..k {
        let t = Instant::now();
        if !store.undo() {
            break;
        }
        undo_us.push(t.elapsed().as_micros());
    }
    let mut redo_us: Vec<u128> = Vec::with_capacity(k);
    for _ in 0..k {
        let t = Instant::now();
        if !store.redo() {
            break;
        }
        redo_us.push(t.elapsed().as_micros());
    }
    row.undo_p50_us = percentile(undo_us, 0.50);
    row.redo_p50_us = percentile(redo_us, 0.50);

    // ---- history cost: clear it and observe the resident drop ----
    // A lower bound only: allocators do not always return pages to the OS.
    store.history = octavius_core::history::History::new();
    row.m_after_history_clear = read_mem();

    // ---- persistence decomposition ----
    let tmp: PathBuf = std::env::temp_dir().join(format!(
        "octavius-scale-{n}-{}.json",
        std::process::id()
    ));

    let t = Instant::now();
    let ser_bytes = serde_json::to_vec(&store.project).expect("serialize project");
    row.ser_ms = t.elapsed().as_millis();

    let t = Instant::now();
    let saved = octavius_app::persistence_ops::save_project_atomic(&store.project, &tmp)
        .expect("save project");
    row.save_ms = t.elapsed().as_millis();
    row.json_bytes = saved.len() as u64;
    drop(saved);
    drop(ser_bytes);

    let t = Instant::now();
    let raw = std::fs::read(&tmp).expect("read project file");
    row.read_ms = t.elapsed().as_millis();

    let t = Instant::now();
    let value: serde_json::Value = serde_json::from_slice(&raw).expect("json parse");
    row.parse_ms = t.elapsed().as_millis();

    let t = Instant::now();
    let (_project, _file) =
        octavius_app::persistence_ops::load_project_from_file(&tmp).expect("load project");
    row.reopen_ms = t.elapsed().as_millis();
    row.m_after_load = read_mem();

    drop(value);
    drop(raw);
    drop(_project);
    drop(_file);
    drop(store);
    row.m_final = read_mem();

    let _ = std::fs::remove_file(&tmp);
    row
}

fn row_json(r: &Row) -> String {
    format!(
        "{{\"clips\":{},\"build_ms\":{},\"p50_us\":{},\"p95_us\":{},\
         \"undo_p50_us\":{},\"redo_p50_us\":{},\"history_depth\":{},\"history_bytes\":{},\
         \"ser_ms\":{},\"save_ms\":{},\"read_ms\":{},\"parse_ms\":{},\"reopen_ms\":{},\
         \"json_bytes\":{},\
         \"ws_base\":{},\"ws_build\":{},\"ws_hist_clear\":{},\"ws_load\":{},\"ws_final\":{},\
         \"peak_ws\":{},\"priv_build\":{},\"peak_priv\":{}}}",
        r.clips,
        r.build_ms,
        r.p50_us,
        r.p95_us,
        r.undo_p50_us,
        r.redo_p50_us,
        r.history_depth,
        r.history_bytes,
        r.ser_ms,
        r.save_ms,
        r.read_ms,
        r.parse_ms,
        r.reopen_ms,
        r.json_bytes,
        r.m_base.ws,
        r.m_after_build.ws,
        r.m_after_history_clear.ws,
        r.m_after_load.ws,
        r.m_final.ws,
        r.m_after_build.peak_ws,
        r.m_after_build.private,
        r.m_after_build.peak_private,
    )
}

// ---------------------------------------------------------------------------
// Minimal JSON field reader (no serde_json in the parent path is overkill;
// the child emits a flat object of numbers, so a scan is sufficient)
// ---------------------------------------------------------------------------

fn field_u64(line: &str, key: &str) -> u64 {
    let pat = format!("\"{key}\":");
    let Some(pos) = line.find(&pat) else {
        return 0;
    };
    let rest = &line[pos + pat.len()..];
    let digits: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().unwrap_or(0)
}

fn row_from_json(line: &str) -> Row {
    Row {
        clips: field_u64(line, "clips") as usize,
        build_ms: field_u64(line, "build_ms") as u128,
        p50_us: field_u64(line, "p50_us") as u128,
        p95_us: field_u64(line, "p95_us") as u128,
        undo_p50_us: field_u64(line, "undo_p50_us") as u128,
        redo_p50_us: field_u64(line, "redo_p50_us") as u128,
        history_depth: field_u64(line, "history_depth") as usize,
        history_bytes: field_u64(line, "history_bytes") as usize,
        ser_ms: field_u64(line, "ser_ms") as u128,
        save_ms: field_u64(line, "save_ms") as u128,
        read_ms: field_u64(line, "read_ms") as u128,
        parse_ms: field_u64(line, "parse_ms") as u128,
        reopen_ms: field_u64(line, "reopen_ms") as u128,
        json_bytes: field_u64(line, "json_bytes"),
        m_base: Mem {
            ws: field_u64(line, "ws_base"),
            ..Default::default()
        },
        m_after_build: Mem {
            ws: field_u64(line, "ws_build"),
            peak_ws: field_u64(line, "peak_ws"),
            private: field_u64(line, "priv_build"),
            peak_private: field_u64(line, "peak_priv"),
        },
        m_after_history_clear: Mem {
            ws: field_u64(line, "ws_hist_clear"),
            ..Default::default()
        },
        m_after_load: Mem {
            ws: field_u64(line, "ws_load"),
            ..Default::default()
        },
        m_final: Mem {
            ws: field_u64(line, "ws_final"),
            ..Default::default()
        },
    }
}

fn print_header() {
    println!(
        "{:>7} {:>9} {:>9} {:>9} {:>9} {:>9} {:>8} {:>10} {:>8} {:>8} {:>8} {:>8} {:>9} {:>8} {:>9} {:>9}",
        "clips",
        "build_ms",
        "p50_us",
        "p95_us",
        "undo_us",
        "redo_us",
        "hist_MB",
        "json_B/clip",
        "ser_ms",
        "save_ms",
        "read_ms",
        "parse_ms",
        "reopen_ms",
        "ws_MB",
        "peakws_MB",
        "priv_MB",
    );
}

fn print_row(r: &Row) {
    println!(
        "{:>7} {:>9} {:>9} {:>9} {:>9} {:>9} {:>8.1} {:>10.0} {:>8} {:>8} {:>8} {:>8} {:>9} {:>8.1} {:>9.1} {:>9.1}",
        r.clips,
        r.build_ms,
        r.p50_us,
        r.p95_us,
        r.undo_p50_us,
        r.redo_p50_us,
        mb(r.history_bytes as u64),
        if r.clips == 0 {
            0.0
        } else {
            r.json_bytes as f64 / r.clips as f64
        },
        r.ser_ms,
        r.save_ms,
        r.read_ms,
        r.parse_ms,
        r.reopen_ms,
        mb(r.m_after_build.ws),
        mb(r.m_after_build.peak_ws),
        mb(r.m_after_build.private),
    );
}


// ---------------------------------------------------------------------------
// Workload B — history memory at three distinct shapes
// ---------------------------------------------------------------------------

fn empty_store(name: &str) -> Store {
    let mut s = Store::new(name);
    // Store::new_without_default_lanes is cfg(test), so examples clear the
    // default lanes locally before building a controlled workload.
    s.project.tracks.clear();
    for seq in s.project.sequences.values_mut() {
        seq.track_ids.clear();
    }
    s
}

fn build_store(n: usize, detail_pad: usize) -> Store {
    let mut s = empty_store("Hist");
    s.dispatch(EditorCommand::AddTrack {
        track: mk_video_track("v1", 0),
    });
    s.history = octavius_core::history::History::new();
    let pad = if detail_pad == 0 {
        String::new()
    } else {
        "x".repeat(detail_pad)
    };
    for k in 0..n {
        let mut c = make_clip(
            &format!("h{k}"),
            "v1",
            k as f64 * 10.0,
            k as f64 * 10.0 + 9.0,
            &format!("asset-{}", k % 50),
        );
        if !pad.is_empty() {
            c.details = serde_json::json!({ "volume": 100, "pad": pad });
        }
        s.dispatch(add_clip(c, Some("v1".to_string())));
    }
    s
}

fn mk_video_track(id: &str, order: i32) -> Track {
    Track {
        id: id.into(),
        track_type: TrackType::Video,
        group: TrackGroup::Video,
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


fn history_workload() {
    println!("=== history workload (three shapes, fresh process) ===");
    println!(
        "{:<26} {:>7} {:>7} {:>10} {:>8} {:>8} {:>10}",
        "case", "clips", "depth", "bytes", "snap", "delta", "ws_MB"
    );

    // A — 100 individual insertions (all retained: depth == 100).
    let a = build_store(100, 0);
    print_hist_line("100 individual inserts", &a);

    // B — 20,000 individual insertions. Depth is capped at 120 by policy, so
    // this measures retention, not "undo all 20,000".
    let b = build_store(20_000, 0);
    print_hist_line("20000 individual inserts", &b);

    // C — ONE grouped paste of 20,000 clips: a single history entry holding
    // every clip payload. This is the case the byte budget must survive.
    let mut c = empty_store("Paste");
    c.dispatch(EditorCommand::AddTrack {
        track: mk_video_track("v1", 0),
    });
    c.history = octavius_core::history::History::new();
    let t = Instant::now();
    c.begin_batch();
    for k in 0..20_000 {
        c.dispatch(add_clip(
            make_clip(
                &format!("p{k}"),
                "v1",
                k as f64 * 10.0,
                k as f64 * 10.0 + 9.0,
                &format!("asset-{}", k % 50),
            ),
            Some("v1".to_string()),
        ));
    }
    c.end_batch();
    let grouped_ms = t.elapsed().as_millis();
    print_hist_line("grouped paste 20000", &c);
    println!("  grouped build: {grouped_ms} ms, entries={}", c.history.depth());

    // D — ONE grouped operation whose single entry EXCEEDS the 64 MiB budget.
    // The policy must retain it (the user must be able to undo the action they
    // just performed) and must report it, never drop it silently.
    let mut d = build_store(0, 0);
    d.begin_batch();
    let big = "y".repeat(4_096);
    for k in 0..20_000 {
        let mut clip = make_clip(
            &format!("o{k}"),
            "v1",
            k as f64 * 10.0,
            k as f64 * 10.0 + 9.0,
            &format!("asset-{}", k % 50),
        );
        clip.details = serde_json::json!({ "volume": 100, "pad": big });
        d.dispatch(add_clip(clip, Some("v1".to_string())));
    }
    d.end_batch();
    print_hist_line("oversized single entry", &d);
    let budget = 64 * 1024 * 1024;
    println!(
        "  entry {} the 64 MiB budget; retained={} oversized={} undoable={}",
        if d.history.bytes() > budget { "EXCEEDS" } else { "fits" },
        d.history.depth(),
        d.history.oversized_entries(),
        d.can_undo(),
    );
    // Consistency check: the retained entry must actually reverse the gesture.
    let before = d.project.clips.len();
    let undone = d.undo();
    println!(
        "  undo after oversized: ok={undone} clips {} -> {}",
        before,
        d.project.clips.len()
    );
    println!();
    println!(
        "reading: depth is capped at 120 by policy, so case B retains the last 120 \
edits, not all 20,000. That is retention, not a memory leak."
    );
}

fn print_hist_line(label: &str, s: &Store) {
    println!(
        "{:<26} {:>7} {:>7} {:>10} {:>8} {:>8} {:>10.1}",
        label,
        s.project.clips.len(),
        s.history.depth(),
        s.history.bytes(),
        s.history.snapshot_entries(),
        s.history.delta_entries(),
        mb(read_mem().ws)
    );
}

// ---------------------------------------------------------------------------
// Workload C — realistic multi-track project
// ---------------------------------------------------------------------------

fn multitrack_workload(total_clips: usize) {
    const VIDEO_TRACKS: usize = 10;
    const AUDIO_TRACKS: usize = 10;
    const UNIQUE_ASSETS: usize = 50;
    let total_clips = total_clips.max(VIDEO_TRACKS * 2);

    println!("=== multi-track workload ===");
    println!(
        "shape: {VIDEO_TRACKS} video + {AUDIO_TRACKS} audio tracks, {total_clips} clips, \
{UNIQUE_ASSETS} unique assets, effects, keyframes, transitions, linked pairs"
    );

    let m0 = read_mem();
    let mut s = empty_store("Multi");
    let mut vids = Vec::new();
    let mut auds = Vec::new();
    for i in 0..VIDEO_TRACKS {
        let id = format!("v{i}");
        s.dispatch(EditorCommand::AddTrack {
            track: mk_video_track(&id, i as i32),
        });
        vids.push(id);
    }
    for i in 0..AUDIO_TRACKS {
        let id = format!("a{i}");
        let mut t = mk_video_track(&id, (VIDEO_TRACKS + i) as i32);
        t.track_type = TrackType::Audio;
        t.group = TrackGroup::Audio;
        s.dispatch(EditorCommand::AddTrack { track: t });
        auds.push(id);
    }
    s.history = octavius_core::history::History::new();

    // Distribute clips round-robin, pairing a video clip with an audio clip on
    // the same index so link groups have something real to bind.
    let per_track = total_clips / 2 / VIDEO_TRACKS;
    let build_t0 = Instant::now();
    let mut per_op_us: Vec<u128> = Vec::with_capacity(total_clips);
    let mut linked_pairs: Vec<(String, String)> = Vec::new();

    for k in 0..per_track {
        for (ti, vt) in vids.iter().enumerate() {
            let vid = format!("v{ti}_{k}");
            let mut vclip = make_clip(
                &vid,
                vt,
                k as f64 * 10_000.0,
                k as f64 * 10_000.0 + 9_000.0,
                &format!("asset-{}", (ti * 7 + k) % UNIQUE_ASSETS),
            );
            if k % 5 == 0 {
                vclip.applied_effects.push(octavius_core::model::AppliedEffect {
                    id: format!("fx-{vid}"),
                    kind: "lumetri".into(),
                    enabled: true,
                    params: serde_json::json!({ "exposure": 0.1 }),
                });
            }
            let t = Instant::now();
            s.dispatch(add_clip(vclip, Some(vt.clone())));
            per_op_us.push(t.elapsed().as_micros());

            let aid = format!("a{ti}_{k}");
            let aclip = make_clip(
                &aid,
                &auds[ti],
                k as f64 * 10_000.0,
                k as f64 * 10_000.0 + 9_000.0,
                &format!("asset-{}", (ti * 7 + k) % UNIQUE_ASSETS),
            );
            let t = Instant::now();
            s.dispatch(add_clip(aclip, Some(auds[ti].clone())));
            per_op_us.push(t.elapsed().as_micros());

            if k % 10 == 0 {
                linked_pairs.push((vid, aid));
            }
        }
    }
    let build_ms = build_t0.elapsed().as_millis();

    // Keyframes on a subset.
    for (i, (vid, _)) in linked_pairs.iter().enumerate().take(200) {
        s.dispatch(EditorCommand::SetKeyframeTrack {
            clipId: vid.clone(),
            property: "opacity".into(),
            track: serde_json::json!({ "keyframes": [
                { "time": 0.0, "value": 1.0 },
                { "time": 500.0, "value": 0.5 + (i as f64 % 5.0) / 10.0 }
            ]}),
        });
    }
    // Link the pairs.
    for (vid, aid) in linked_pairs.iter().take(200) {
        s.dispatch(EditorCommand::LinkClips {
            clipIds: vec![vid.clone(), aid.clone()],
        });
    }
    // Transitions between adjacent clips on the first video lane.
    let mut transition_count = 0usize;
    for k in 1..per_track.min(100) {
        let left = format!("v0_{}", k - 1);
        let right = format!("v0_{k}");
        if s.dispatch(octavius_core::commands::apply_transition_with_id(
            &left,
            Some(right),
            "cross-dissolve",
            500.0,
            Default::default(),
            Some(octavius_core::model::TransitionAlignment::Center),
            Some(octavius_core::model::TransitionEasing::Linear),
            Some(false),
            Some(octavius_core::model::TransitionPlacement::Between),
            Some(format!("tr{k}")),
        )) {
            transition_count += 1;
        }
    }

    let m_built = read_mem();

    // ---- repeated editing: move, trim, split, undo, redo ----
    let mut move_us = Vec::new();
    let mut trim_us = Vec::new();
    let mut split_us = Vec::new();
    let mut undo_us = Vec::new();
    let mut redo_us = Vec::new();
    let mut ops = 0usize;
    // Cumulative push counters are not subject to the 120-entry cap, so a
    // cheap-looking retained set cannot hide an expensive fallback. These are
    // real counts from `History`, not inferred from what survived eviction.
    let pushes_before = (s.history.snapshot_pushes(), s.history.delta_pushes());

    for k in 0..200 {
        let vid = format!("v{}_0", k % VIDEO_TRACKS);
        let t = Instant::now();
        s.dispatch(octavius_core::commands::move_clip(
            &vid,
            (k as f64) * 100.0,
            None,
        ));
        move_us.push(t.elapsed().as_micros());
        ops += 1;

        let t = Instant::now();
        s.dispatch(octavius_core::commands::trim_clip(
            &vid,
            TimeRange {
                from: (k as f64) * 100.0,
                to: (k as f64) * 100.0 + 8_000.0,
            },
            None,
        ));
        trim_us.push(t.elapsed().as_micros());
        ops += 1;
    }
    for k in 0..50 {
        // Distinct clips: splitting the same id repeatedly fails after the
        // first split and silently removes the fallback from the sample.
        let idx = 2 + k / VIDEO_TRACKS;
        let vid = format!("v{}_{}", k % VIDEO_TRACKS, idx);
        let split_at = idx as f64 * 10_000.0 + 4_500.0; // midpoint of that clip
        let t = Instant::now();
        s.dispatch(octavius_core::commands::split_clip(&vid, split_at));
        split_us.push(t.elapsed().as_micros());
        ops += 1;
    }
    for _ in 0..100 {
        let t = Instant::now();
        if !s.undo() {
            break;
        }
        undo_us.push(t.elapsed().as_micros());
    }
    for _ in 0..100 {
        let t = Instant::now();
        if !s.redo() {
            break;
        }
        redo_us.push(t.elapsed().as_micros());
    }

    let m_final = read_mem();
    let total_entries = s.history.depth() + s.history.redo_depth();
    let snap = s.history.snapshot_entries();
    let snap_pushes = s.history.snapshot_pushes() - pushes_before.0;
    let delta_pushes = s.history.delta_pushes() - pushes_before.1;
    let total_pushes = snap_pushes + delta_pushes;
    let evicted = total_pushes.saturating_sub(total_entries as u64);
    let pct = if total_entries == 0 {
        0.0
    } else {
        snap as f64 * 100.0 / total_entries as f64
    };

    println!();
    println!(
        "{:<22} {:>10} {:>12} {:>12}",
        "operation", "p50_us", "p95_us", "count"
    );
    let mut rows: Vec<(&str, Vec<u128>)> = vec![
        ("ADD_CLIP", per_op_us),
        ("MOVE_CLIP", move_us),
        ("TRIM_CLIP", trim_us),
        ("SPLIT_CLIP", split_us),
        ("undo", undo_us),
        ("redo", redo_us),
    ];
    for (name, v) in rows.iter_mut() {
        println!(
            "{:<22} {:>10} {:>12} {:>12}",
            name,
            percentile(v.clone(), 0.50),
            percentile(v.clone(), 0.95),
            v.len()
        );
    }
    println!();
    println!("build_ms            : {build_ms}");
    println!("clips               : {}", s.project.clips.len());
    println!("transitions         : {transition_count}");
    println!("linked pairs        : {}", linked_pairs.len().min(200));
    println!("edit ops attempted  : {ops}");
    println!(
        "history             : depth={} bytes={} entries={}",
        s.history.depth(),
        s.history.bytes(),
        total_entries
    );
    println!(
        "snapshot fallback   : retained {snap}/{total_entries} entries ({pct:.1}%); \
pushed {snap_pushes} snapshots + {delta_pushes} deltas, {evicted} entries evicted during the run"
    );
    println!(
        "retention note      : {ops} edits attempted, {total_pushes} produced a history entry, \
{total_entries} retained; byte+depth budgets evicted {evicted}"
    );
    println!(
        "memory              : baseline {:.1} MB -> built {:.1} MB -> after edits {:.1} MB (ws)",
        mb(m0.ws),
        mb(m_built.ws),
        mb(m_final.ws)
    );
    println!(
        "per-clip ws         : {:.0} B (above baseline)",
        (m_built.ws.saturating_sub(m0.ws)) as f64 / s.project.clips.len().max(1) as f64
    );
}

// ---------------------------------------------------------------------------
// Workload D — split history: compact delta vs snapshot fallback
// ---------------------------------------------------------------------------
//
// The delta path is a plain SPLIT_CLIP dispatch: one `HistoryEntry::Split`
// carrying only the two source clips, the two pieces, and the touched
// transition/selection/duration values.
//
// The snapshot path is the exact production trigger for the fallback: a split
// inside a multi-command batch. `merge_clip_edits` refuses to merge a split
// with any other member, so `end_batch` pushes the pre-gesture project
// snapshot. The extra move is deliberately tiny; a snapshot's cost is the whole
// project, so it does not tilt the memory comparison.
//
// Each trial builds a fresh fixture and serialises the full project after every
// undo and redo, so a cheap number is never accepted without an exact round trip.

#[derive(Debug, Default, Clone)]
struct SplitCase {
    label: &'static str,
    dispatch_us: u128,
    history_bytes: usize,
    snapshot_pushes: u64,
    delta_pushes: u64,
    entries: usize,
    undo_p50_us: u128,
    undo_p95_us: u128,
    redo_p50_us: u128,
    redo_p95_us: u128,
    undo_exact: bool,
    redo_exact: bool,
}

fn build_split_fixture(n: usize) -> Store {
    let mut s = empty_store("SplitCompare");
    s.dispatch(EditorCommand::AddTrack {
        track: mk_video_track("v1", 0),
    });
    for k in 0..n {
        s.dispatch(add_clip(
            make_clip(
                &format!("c{k}"),
                "v1",
                k as f64 * 1_000.0,
                1_000.0,
                "asset-split",
            ),
            Some("v1".to_string()),
        ));
    }
    // Keyframes on the split source exercise the partition capture.
    s.dispatch(EditorCommand::SetKeyframeTrack {
        clipId: "c0".into(),
        property: "opacity".into(),
        track: serde_json::json!({ "keyframes": [
            { "time": 0.0, "value": 1.0 },
            { "time": 500.0, "value": 0.5 },
            { "time": 900.0, "value": 1.0 }
        ]}),
    });
    // A transition referencing the source exercises retarget capture.
    let _ = s.dispatch(octavius_core::commands::apply_transition_with_id(
        "c0",
        Some("c1".to_string()),
        "cross-dissolve",
        100.0,
        Default::default(),
        Some(octavius_core::model::TransitionAlignment::Center),
        Some(octavius_core::model::TransitionEasing::Linear),
        Some(false),
        Some(octavius_core::model::TransitionPlacement::Between),
        Some("tr-split".to_string()),
    ));
    s.history = octavius_core::history::History::new();
    s
}

fn run_split_case(clips: usize, snapshot: bool) -> SplitCase {
    let mut s = build_split_fixture(clips);
    // Compare `Project` values, not JSON strings: undo of a snapshot
    // re-materialises the map fields, so byte order can change even when the
    // project is identical. `Project: PartialEq` is the semantic contract
    // `end_batch` itself relies on.
    let pre = s.project.clone();
    let before_bytes = s.history.bytes();

    let t = Instant::now();
    if snapshot {
        s.begin_batch();
        s.dispatch(octavius_core::commands::split_clip("c0", 500.0));
        s.dispatch(octavius_core::commands::move_clip("c2", 2_000.5, None));
        s.end_batch();
    } else {
        s.dispatch(octavius_core::commands::split_clip("c0", 500.0));
    }
    let dispatch_us = t.elapsed().as_micros();

    let post = s.project.clone();
    let mut case = SplitCase {
        label: if snapshot {
            "split+move -> snapshot"
        } else {
            "split -> compact delta"
        },
        dispatch_us,
        history_bytes: s.history.bytes().saturating_sub(before_bytes),
        snapshot_pushes: s.history.snapshot_pushes(),
        delta_pushes: s.history.delta_pushes(),
        entries: s.history.depth(),
        ..Default::default()
    };

    // Cycle the gesture so p50/p95 are not one-shot noise, checking the exact
    // project on every transition (a fast wrong undo is still wrong).
    let cycles = 20usize;
    let mut undo_us = Vec::with_capacity(cycles);
    let mut redo_us = Vec::with_capacity(cycles);
    let mut undo_exact = true;
    let mut redo_exact = true;
    for _ in 0..cycles {
        let t = Instant::now();
        if !s.undo() {
            undo_exact = false;
            break;
        }
        undo_us.push(t.elapsed().as_micros());
        if s.project != pre {
            undo_exact = false;
        }

        let t = Instant::now();
        if !s.redo() {
            redo_exact = false;
            break;
        }
        redo_us.push(t.elapsed().as_micros());
        if s.project != post {
            redo_exact = false;
        }
    }
    case.undo_p50_us = percentile(undo_us.clone(), 0.50);
    case.undo_p95_us = percentile(undo_us, 0.95);
    case.redo_p50_us = percentile(redo_us.clone(), 0.50);
    case.redo_p95_us = percentile(redo_us, 0.95);
    case.undo_exact = undo_exact;
    case.redo_exact = redo_exact;
    case
}

fn splitcompare_workload(clips: usize) {
    let clips = clips.max(4);
    println!("=== split history: compact delta vs snapshot fallback ===");
    println!("fixture: {clips} contiguous clips, keyframes + transition on the split source");
    println!();
    println!(
        "{:<25} {:>10} {:>10} {:>8} {:>8} {:>8} {:>9} {:>9} {:>9} {:>9} {:>7} {:>7}",
        "case",
        "dispatch",
        "hist_B",
        "snap#",
        "delta#",
        "ent#",
        "undo_p50",
        "undo_p95",
        "redo_p50",
        "redo_p95",
        "undoOK",
        "redoOK",
    );
    for &snapshot in &[false, true] {
        let c = run_split_case(clips, snapshot);
        println!(
            "{:<25} {:>10} {:>10} {:>8} {:>8} {:>8} {:>9} {:>9} {:>9} {:>9} {:>7} {:>7}",
            c.label,
            c.dispatch_us,
            c.history_bytes,
            c.snapshot_pushes,
            c.delta_pushes,
            c.entries,
            c.undo_p50_us,
            c.undo_p95_us,
            c.redo_p50_us,
            c.redo_p95_us,
            if c.undo_exact { "yes" } else { "NO" },
            if c.redo_exact { "yes" } else { "NO" },
        );
    }
    println!();
    println!(
        "reading: the compact delta retains only the split's source/piece clips; the snapshot \
retains the whole project. Both must round-trip the full project exactly."
    );
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let mut counts = vec![100usize, 500, 1_000, 2_000];
    let mut counts_given = false;
    let mut one: Option<usize> = None;
    let mut json_only = false;
    let mut mode = String::from("scale");
    let mut reps: usize = 1;

    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--counts" => {
                i += 1;
                counts_given = true;
                counts = argv
                    .get(i)
                    .map(|s| {
                        s.split(',')
                            .filter_map(|x| x.trim().parse().ok())
                            .collect::<Vec<usize>>()
                    })
                    .unwrap_or(counts);
            }
            "--one" => {
                i += 1;
                one = argv.get(i).and_then(|s| s.parse().ok());
            }
            "--json" => json_only = true,
            "--child" => {}
            "--mode" => {
                i += 1;
                mode = argv.get(i).cloned().unwrap_or_else(|| "scale".into());
            }
            "--reps" => {
                i += 1;
                reps = argv
                    .get(i)
                    .and_then(|v| v.parse().ok())
                    .filter(|v: &usize| *v > 0)
                    .unwrap_or(1);
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    // ---- child mode: measure exactly one count, emit one JSON line ----
    if let Some(n) = one {
        let row = run_one(n);
        if json_only {
            println!("{}", row_json(&row));
        } else {
            print_header();
            print_row(&row);
            println!("{}", row_json(&row));
        }
        return;
    }

    match mode.as_str() {
        "history" | "multitrack" | "splitcompare" => {
            let split_clips = if counts_given {
                counts.first().copied().unwrap_or(2_000)
            } else {
                2_000
            };
            let multitrack_clips = if counts_given {
                counts.first().copied().unwrap_or(20_000)
            } else {
                20_000
            };
            let child = argv.iter().any(|a| a == "--child");
            if child || reps == 1 {
                match mode.as_str() {
                    "history" => history_workload(),
                    "splitcompare" => splitcompare_workload(split_clips),
                    _ => multitrack_workload(multitrack_clips),
                }
                return;
            }
            // Each trial runs in its own process: Windows working-set peaks
            // are process-lifetime high-water marks and would otherwise
            // contaminate later trials.
            let exe = std::env::current_exe().expect("current_exe");
            for r in 1..=reps {
                println!("=== trial {r}/{reps} ({mode}, fresh process) ===");
                let mut cmd = std::process::Command::new(&exe);
                cmd.arg("--mode").arg(&mode).arg("--child");
                if mode == "splitcompare" {
                    cmd.arg("--counts").arg(split_clips.to_string());
                } else if mode == "multitrack" {
                    cmd.arg("--counts").arg(multitrack_clips.to_string());
                }
                match cmd.output() {
                    Ok(o) if o.status.success() => print!("{}", String::from_utf8_lossy(&o.stdout)),
                    Ok(o) => eprintln!(
                        "trial {r} failed ({}): {}",
                        o.status,
                        String::from_utf8_lossy(&o.stderr).trim()
                    ),
                    Err(e) => eprintln!("trial {r} spawn failed: {e}"),
                }
            }
            return;
        }
        _ => {}
    }

    // ---- parent mode: fork one child per count so peaks never accumulate ----
    let exe = std::env::current_exe().expect("current_exe");
    println!("=== project_scale_bench (shipped reducer + persistence) ===");
    println!(
        "mode         : one child process per clip count (peak working set is \
         process-lifetime, so it cannot be shared)"
    );
    println!("counts       : {counts:?}");
    println!();
    print_header();

    let mut rows: Vec<Row> = Vec::new();
    for n in counts {
        let out = std::process::Command::new(&exe)
            .arg("--one")
            .arg(n.to_string())
            .arg("--json")
            .output();
        match out {
            Ok(o) if o.status.success() => {
                let line = String::from_utf8_lossy(&o.stdout);
                let line = line.lines().last().unwrap_or("").trim().to_string();
                if line.starts_with('{') {
                    let row = row_from_json(&line);
                    print_row(&row);
                    rows.push(row);
                } else {
                    eprintln!("child {n}: unparseable output: {line}");
                }
            }
            Ok(o) => {
                eprintln!(
                    "child {n} failed ({}): {}",
                    o.status,
                    String::from_utf8_lossy(&o.stderr).trim()
                );
            }
            Err(e) => eprintln!("child {n} spawn failed: {e}"),
        }
    }

    println!();
    println!("interpretation:");
    println!("  json_B/clip  should stay FLAT as clip count grows.");
    println!("  p50_us/p95_us must not trend upward with clip count. An upward trend means");
    println!("               ordinary structural edits are paying whole-project work.");
    println!("  undo_us/redo_us must not trend upward either — an undo that costs O(n) is");
    println!("               restoring a snapshot, not applying an inverse.");
    println!("  hist_MB      is accounted history size (not RSS). It must be proportional to");
    println!("               the data actually retained, not to 120 x project size.");
    println!("  ws_MB / priv_MB are per-child, so they are comparable across rows.");
    println!("  peakws_MB    is only meaningful inside one child (it is a lifetime mark).");

    if rows.len() >= 2 {
        let first = &rows[0];
        let last = &rows[rows.len() - 1];
        if last.clips > first.clips {
            let clip_ratio = last.clips as f64 / first.clips.max(1) as f64;
            // Per-op p50 is the honest complexity signal. `build_ms` at small
            // counts is dominated by process warm-up and rounds to 0, so a
            // build-time ratio is noise; the median cost of one ADD_CLIP is
            // not. Under O(n) per op this ratio tracks the clip ratio; under
            // O(1) it stays near 1.
            let per_op_ratio = last.p50_us.max(1) as f64 / first.p50_us.max(1) as f64;
            println!();
            println!(
                "complexity   : {} -> {} clips ({:.0}x); per-op p50 {} -> {} us ({:.1}x)",
                first.clips, last.clips, clip_ratio, first.p50_us, last.p50_us, per_op_ratio
            );
            println!(
                "               O(1) per edit would be 1.0x; O(n) per edit would be {:.0}x",
                clip_ratio
            );
            println!(
                "               build: {} -> {} ms (includes fixture construction; noisy below ~1k)",
                first.build_ms, last.build_ms
            );
        }
        let per_clip_first = first.m_after_build.ws.saturating_sub(first.m_base.ws) as f64
            / first.clips.max(1) as f64;
        let per_clip_last =
            last.m_after_build.ws.saturating_sub(last.m_base.ws) as f64 / last.clips.max(1) as f64;
        println!(
            "per-clip ws  : {:.0} B at {} clips -> {:.0} B at {} clips \
             (above each child's own empty-store baseline)",
            per_clip_first, first.clips, per_clip_last, last.clips
        );
    }
}
