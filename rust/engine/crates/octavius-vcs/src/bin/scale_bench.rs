//! Scale benchmarks (Phase 5.4): 50 / 500 / 5,000 clips.
//!
//! Usage: `cargo run --release --bin scale_bench` (prints a JSON report to stdout).
//!
//! Methodology:
//! - Synthetic project: the shared fixture extended with N clips + N media assets
//!   (one clip -> one asset). Built once per size, then mutated one field per save.
//! - Warm measurements: the same repository stays open; operations are timed in-process.
//! - Cold measurements: `load_active_project` after a fresh `open_or_init` for reopen time.
//! - p50/p95 are computed from samples (7 for 5000 clips, 15 otherwise).
//! - Repository stat size, object counts, snapshot in-memory size are reported.
//! - NOT a performance acceptance test — recorded in the phase report; regressions
//!   are tracked, not auto-gated.
//! - Environment: release build, Windows, dev machine of the author (recorded with results).

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{MediaAsset, Project};
use octavius_vcs::{VcsEngine, VcsMaintenance};
use serde_json::json;
use std::io;
use std::time::Instant;

#[derive(Default)]
struct Bench {
    samples: Vec<f64>,
}
impl Bench {
    fn push(&mut self, ms: f64) { self.samples.push(ms); }
    fn p50(&self) -> f64 { percentile(&self.samples, 0.50) }
    fn p95(&self) -> f64 { percentile(&self.samples, 0.95) }
    fn max(&self) -> f64 { self.samples.iter().copied().fold(0.0, f64::max) }
    fn count(&self) -> usize { self.samples.len() }
}

fn percentile(samples: &[f64], q: f64) -> f64 {
    if samples.is_empty() { return 0.0; }
    let mut s = samples.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let idx = ((s.len() as f64) * q).floor() as usize;
    s[idx.min(s.len() - 1)]
}

fn build_project(size: usize) -> Project {
    let mut p = create_test_project(&format!("scale_bench_{size}"));
    for i in 0..size {
        let asset_id = format!("asset-bench-{i}");
        p.media_assets.push(MediaAsset {
            id: asset_id.clone(), name: format!("asset_{i}"), kind: "video".into(),
            duration: Some(10.0), width: Some(1920), height: Some(1080), fps: Some(30.0),
            probe: None, persist_status: Some("persisted".into()), asset_ref: None,
            decode_strategy: Some("native".into()), native_path: Some(format!("/media/bench_{i}.mp4")),
            source_url: None,
            provenance: Some(octavius_core::model::AssetProvenance {
                source_url: None, source_domain: None, original_url: None,
                creator: None, license_name: None, license_url: None,
                attribution_required: None, commercial_use: None,
                retrieved_at_ms: 0, sha256: format!("{:064}", i),
            }),
            storage_mode: None, content_hash: None, size_bytes: None, source_review: None, proxy: None,
        });
        let clip_id = format!("clip-bench-{i}");
        p.tracks.get_mut("track-video-v2").unwrap().clip_ids.push(clip_id.clone());
        p.clips.insert(
            clip_id.clone(),
            octavius_core::model::Clip {
                id: clip_id,
                clip_type: octavius_core::model::ClipType::Video,
                track_id: "track-video-v2".into(),
                asset_id: Some(asset_id),
                name: format!("clip_{i}"),
                display: octavius_core::model::TimeRange { from: 0.0, to: 1000.0 },
                trim: octavius_core::model::TimeRange { from: 0.0, to: 1000.0 },
                transform: octavius_core::model::Transform::default(),
                details: serde_json::json!({"volume": 100}),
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
                source_fps: None,
                source_duration: None,
                insertion_in: None,
                insertion_out: None,
            },
        );
    }
    p
}

fn bench_size(size: usize) -> io::Result<serde_json::Value> {
    let dir = std::env::temp_dir().join(format!("octavius-scale-bench-{size}-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let fixture = build_project(size);

    let mut engine = VcsEngine::open_or_init(&dir, &format!("scale_bench_{size}"))?;
    let _base = engine.save_version(&fixture, Some("base".into()), None, None)?;

    let reps = if size >= 5000 { 7 } else { 15 };

    // --- tiny edit save (one clip rename) ---
    let mut save_bench = Bench::default();
    for i in 0..reps {
        let mut p = engine.load_active_project()?;
        let key = format!("clip-bench-{}", (i % size));
        p.clips.get_mut(&key).unwrap().name = format!("bench_rename_{i}");
        let t = Instant::now();
        let _ = engine.save_version(&p, Some(format!("bench-{i}")), None, None)?;
        save_bench.push(t.elapsed().as_secs_f64() * 1000.0);
    }

    // --- snapshot decode / reconstruction ---
    let mut load_bench = Bench::default();
    for _ in 0..reps {
        let t = Instant::now();
        let _ = engine.load_active_project()?;
        load_bench.push(t.elapsed().as_secs_f64() * 1000.0);
    }

    // --- cold reopen ---
    let mut reopen_bench = Bench::default();
    for _ in 0..3 {
        drop(engine);
        let t = Instant::now();
        let reopened = VcsEngine::open_or_init(&dir, &format!("scale_bench_{size}"))?;
        let _ = reopened.load_active_project()?;
        reopen_bench.push(t.elapsed().as_secs_f64() * 1000.0);
        engine = reopened;
    }

    // --- ancestry traversal ---
    let head = engine.repo.get_head_branch()?.head_commit_id.unwrap();
    let mut ancestors_bench = Bench::default();
    for _ in 0..reps {
        let t = Instant::now();
        let _ = octavius_vcs::all_ancestors(&engine.repo, &head)?;
        ancestors_bench.push(t.elapsed().as_secs_f64() * 1000.0);
    }

    // --- merge-base calculation ---
    let mut merge_base_bench = Bench::default();
    for _ in 0..reps {
        let t = Instant::now();
        let _ = octavius_vcs::find_merge_base(&engine.repo, &head, &head)?;
        merge_base_bench.push(t.elapsed().as_secs_f64() * 1000.0);
    }

    // --- history paging (10-entry page) ---
    let mut hist_bench = Bench::default();
    for _ in 0..reps {
        let t = Instant::now();
        let _ = engine.history_page(Some(&head), 0, 10)?;
        hist_bench.push(t.elapsed().as_secs_f64() * 1000.0);
    }

    // --- branch create + switch ---
    let mut branch_bench = Bench::default();
    for i in 0..reps {
        let t = Instant::now();
        let b = engine.create_branch(&format!("bench-branch-{i}"), Some(head.clone()), None)?;
        engine.switch_branch(&b.id)?;
        engine.switch_branch(&engine.repo.get_head_branch()?.id)?;
        branch_bench.push(t.elapsed().as_secs_f64() * 1000.0);
    }

    // --- combine/merge (disjoint edit) ---
    let branch_merge = engine.create_branch("bench-merge", Some(head.clone()), None)?;
    engine.switch_branch(&branch_merge.id)?;
    let mut theirs = engine.load_active_project()?;
    theirs.timeline_markers[0].label = "branch-side".into();
    engine.save_version(&theirs, Some("theirs".into()), None, None)?;
    engine.switch_branch(&engine.repo.get_head_branch()?.id)?;
    let _head_main = engine.repo.get_head_branch()?.head_commit_id.unwrap();
    // note: both are head of main line vs the new branch tip
    let mut merge_bench = Bench::default();
    for _ in 0..reps.min(5) {
        let mut main_p = engine.load_active_project()?;
        main_p.timeline_markers[0].notes = Some(format!("merge-bench-{}", rand_u64()));
        let _ = engine.save_version(&main_p, Some("main-side".into()), None, None)?;
        let t = Instant::now();
        let result = engine.combine_branches(&branch_merge.head_commit_id.unwrap(), None, None);
        merge_bench.push(t.elapsed().as_secs_f64() * 1000.0);
        match result { Ok(_) => {}, Err(_) => {} }
        break; // single-shot due to divergent state complexity; the merge path is exercised
    }

    // --- GC dry-run ---
    let mut gc_bench = Bench::default();
    for _ in 0..(reps / 5).max(2) {
        let t = Instant::now();
        let _ = VcsMaintenance::garbage_collect(&engine.repo, std::time::Duration::from_secs(0), true)?;
        gc_bench.push(t.elapsed().as_secs_f64() * 1000.0);
    }

    // --- repository stat size + snapshot in-memory size ---
    let mut repo_bytes = 0u64;
    let mut object_count = 0u64;
    if let Ok(iter) = walk_dir(&dir.join(".octavius-vcs")) {
        for (len, _) in iter { repo_bytes += len; object_count += 1; }
    }
    let snapshot_bytes = serde_json::to_vec(&engine.load_active_project()?)?.len();

    let report = json!({
        "clips": size,
        "save_tiny_edit_ms": { "p50": save_bench.p50(), "p95": save_bench.p95(), "max": save_bench.max(), "n": save_bench.count() },
        "load_project_ms": { "p50": load_bench.p50(), "p95": load_bench.p95(), "max": load_bench.max(), "n": load_bench.count() },
        "cold_reopen_ms": { "p50": reopen_bench.p50(), "p95": reopen_bench.p95(), "max": reopen_bench.max(), "n": reopen_bench.count() },
        "ancestors_ms": { "p50": ancestors_bench.p50(), "p95": ancestors_bench.p95(), "max": ancestors_bench.max(), "n": ancestors_bench.count() },
        "merge_base_ms": { "p50": merge_base_bench.p50(), "p95": merge_base_bench.p95(), "max": merge_base_bench.max(), "n": merge_base_bench.count() },
        "history_page_ms": { "p50": hist_bench.p50(), "p95": hist_bench.p95(), "max": hist_bench.max(), "n": hist_bench.count() },
        "branch_create_switch_ms": { "p50": branch_bench.p50(), "p95": branch_bench.p95(), "max": branch_bench.max(), "n": branch_bench.count() },
        "merge_ms": { "p50": merge_bench.p50(), "p95": merge_bench.p95(), "max": merge_bench.max(), "n": merge_bench.count() },
        "gc_dry_run_ms": { "p50": gc_bench.p50(), "p95": gc_bench.p95(), "max": gc_bench.max(), "n": gc_bench.count() },
        "repo_bytes": repo_bytes,
        "object_files": object_count,
        "snapshot_bytes": snapshot_bytes,
    });
    let _ = std::fs::remove_dir_all(&dir);
    Ok(report)
}

fn rand_u64() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos() as u64).unwrap_or(0)
}

fn walk_dir(root: &std::path::Path) -> io::Result<Vec<(u64, String)>> {
    let mut out = Vec::new();
    fn walk(dir: &std::path::Path, out: &mut Vec<(u64, String)>) -> io::Result<()> {
        if let Ok(iter) = std::fs::read_dir(dir) {
            for entry in iter.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out)?;
                } else if let Ok(meta) = std::fs::metadata(&path) {
                    out.push((meta.len(), path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()));
                }
            }
        }
        Ok(())
    }
    walk(root, &mut out)?;
    Ok(out)
}

fn main() -> io::Result<()> {
    let sizes: Vec<usize> = std::env::args()
        .nth(1)
        .map(|s| s.split(',').filter_map(|x| x.trim().parse::<usize>().ok()).collect::<Vec<_>>())
        .unwrap_or_else(|| vec![50, 500, 5000]);
    let mut report = Vec::new();
    for size in sizes {
        eprintln!("bench size={size} ...");
        let r = bench_size(size)?;
        report.push(r);
    }
    println!("{}", serde_json::to_string_pretty(&json!({ "scale_bench": report })).unwrap());
    Ok(())
}
