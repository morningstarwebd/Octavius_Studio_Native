//! Same-file media ingest benchmark that exercises the SHIPPED code path.
//!
//! Why this exists
//! ---------------
//! A shell script cannot reproduce `asset_store::copy_and_hash_staged`: any
//! `tee | sha256sum` pipeline adds a process and a pipe hop, and reports a
//! number the application never produces. This example calls the real
//! functions, so the measurement is the product's, not a lookalike's.
//!
//! What it measures (each stage is a real call, not a simulation)
//! -------------------------------------------------------------
//!   ingest_miss   `ingest_media_file_as_timed` into an empty project  (copy + hash)
//!   probe         `prepare_import_with_provenance_timed` on the STORED copy
//!                 (this is the application's ordering: probe after ingest)
//!   ingest_hit    `ingest_media_file_as_timed` again               (dedupe: read + hash, no copy)
//!
//! Bytes are reported from the filesystem after the fact, not assumed from the
//! input size, so a short or failed copy cannot inflate a throughput number.
//!
//! Scope: this measures the STORAGE functions, not the full UI import. The
//! application adds slot acquisition, asset registration, project sync and
//! persistence around these calls. Do not quote these numbers as user-visible
//! import latency.
//!
//! Scratch-directory safety
//! ------------------------
//! `--base` is a PARENT directory, never a working directory. The benchmark
//! creates one uniquely-named child (`octavius-ingest-bench-<pid>-<nonce>`),
//! writes everything inside it, and removes ONLY that child. The caller's
//! directory is never deleted, and cleanup only runs when this process
//! actually created the directory. This matters because `--base` is documented
//! as pointing at the same volume as project storage — i.e. a real user
//! directory.
//!
//! Usage
//! -----
//!   cargo run --release -p octavius-app --example media_ingest_bench -- \
//!       <media-file> [--base <parent-dir>] [--iters N] [--project <id>] [--keep]
//!
//! Every iteration creates a fresh project id, so `ingest_miss` is always a
//! genuine cold content-addressed write rather than a dedupe hit.

use std::path::{Path, PathBuf};
use std::time::Instant;

use octavius_app::asset_store::{ingest_media_file_as_timed, project_assets_dir};

fn human(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
}

fn mib_per_s(bytes: u64, us: u64) -> f64 {
    if us == 0 {
        return 0.0;
    }
    (bytes as f64 / (1024.0 * 1024.0)) / (us as f64 / 1_000_000.0)
}

fn median(mut v: Vec<u64>) -> u64 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    v[v.len() / 2]
}

/// A directory this process created and therefore may delete.
///
/// Deletion is tied to ownership: if the directory already existed we do not
/// adopt it, and we never remove anything we did not create. The parent is
/// never touched.
struct OwnedScratch {
    path: PathBuf,
    owned: bool,
}

impl OwnedScratch {
    /// Create a unique child of `parent`. `create_dir` (not `create_dir_all`)
    /// fails if the name already exists, so a collision can never cause us to
    /// adopt someone else's directory.
    fn create_in(parent: &Path) -> Result<Self, String> {
        if !parent.exists() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create base parent {}: {e}", parent.display()))?;
        }
        if !parent.is_dir() {
            return Err(format!("base is not a directory: {}", parent.display()));
        }
        let pid = std::process::id();
        for attempt in 0..16u32 {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0);
            let name = format!("octavius-ingest-bench-{pid}-{nonce:x}-{attempt}");
            let path = parent.join(name);
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path, owned: true }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => {
                    return Err(format!(
                        "cannot create scratch dir under {}: {e}",
                        parent.display()
                    ))
                }
            }
        }
        Err(format!(
            "could not create a unique scratch dir under {}",
            parent.display()
        ))
    }
}

impl Drop for OwnedScratch {
    fn drop(&mut self) {
        // Only ever the child we created. `--keep` is handled by the caller
        // clearing `owned` before drop.
        if self.owned {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

struct Args {
    source: PathBuf,
    base_parent: PathBuf,
    iters: usize,
    project_prefix: String,
    keep: bool,
}

fn parse_args() -> Result<Args, String> {
    let argv: Vec<String> = std::env::args().collect();
    if argv.len() < 2 {
        return Err(
            "usage: media_ingest_bench <media-file> [--base <parent-dir>] [--iters N] \
             [--project <id>] [--keep]"
                .to_string(),
        );
    }
    let source = PathBuf::from(&argv[1]);
    let mut base_parent = std::env::temp_dir();
    let mut iters: usize = 3;
    let mut project_prefix = String::from("bench");
    let mut keep = false;

    let mut i = 2;
    while i < argv.len() {
        match argv[i].as_str() {
            "--base" => {
                i += 1;
                base_parent = PathBuf::from(
                    argv.get(i)
                        .ok_or_else(|| "--base needs a value".to_string())?,
                );
            }
            "--iters" => {
                i += 1;
                iters = argv
                    .get(i)
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| "--iters needs a number".to_string())?;
            }
            "--project" => {
                i += 1;
                project_prefix = argv
                    .get(i)
                    .cloned()
                    .ok_or_else(|| "--project needs a value".to_string())?;
            }
            "--keep" => keep = true,
            other => return Err(format!("unknown argument: {other}")),
        }
        i += 1;
    }

    Ok(Args {
        source,
        base_parent,
        iters,
        project_prefix,
        keep,
    })
}

fn run(args: Args) -> Result<(), String> {
    if !args.source.is_file() {
        return Err(format!("not a file: {}", args.source.display()));
    }

    let source_bytes = std::fs::metadata(&args.source)
        .map(|m| m.len())
        .map_err(|e| format!("cannot stat source: {e}"))?;

    // `--base` is a parent. Everything we write lives in a child we own.
    let scratch = OwnedScratch::create_in(&args.base_parent)?;
    let base = scratch.path.clone();

    println!("=== media_ingest_bench (shipped code path) ===");
    println!("source      : {}", args.source.display());
    println!("source_bytes: {source_bytes} ({})", human(source_bytes));
    println!("base_parent : {}", args.base_parent.display());
    println!("scratch     : {} (owned)", base.display());
    println!("iters       : {}", args.iters);
    println!();

    let mut miss_us_all: Vec<u64> = Vec::new();
    let mut hit_us_all: Vec<u64> = Vec::new();
    let mut probe_us_all: Vec<u64> = Vec::new();
    let mut sync_us_all: Vec<u64> = Vec::new();
    let mut last_digest = String::new();
    let mut last_stored_bytes = 0u64;

    for n in 0..args.iters {
        let project_id = format!("{}-{}-{n}", args.project_prefix, std::process::id());
        let project_name = format!("Bench {n}");

        // ---- ingest miss: real copy + hash into content-addressed storage ----
        let t0 = Instant::now();
        let (stored, timing) = ingest_media_file_as_timed(
            &base,
            &project_id,
            &project_name,
            &args.source,
            args.source
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("asset"),
        )
        .map_err(|e| format!("ingest failed: {e}"))?;
        let miss_wall_us = t0.elapsed().as_micros() as u64;

        // Bytes actually on disk, not the number we hoped for.
        let stored_bytes = std::fs::metadata(&stored.path)
            .map(|m| m.len())
            .map_err(|e| format!("cannot stat stored asset: {e}"))?;
        let assets_dir = project_assets_dir(&base, &project_id, &project_name)
            .map_err(|e| format!("cannot resolve assets dir: {e}"))?;
        let dir_bytes = std::fs::read_dir(&assets_dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter_map(|e| e.metadata().ok())
                    .map(|m| m.len())
                    .sum::<u64>()
            })
            .unwrap_or(0);

        if stored_bytes != source_bytes {
            eprintln!(
                "  !! SIZE MISMATCH: stored {stored_bytes} != source {source_bytes} — \
                 throughput would be meaningless"
            );
        }

        // ---- probe the STORED copy (application ordering) ----
        let t1 = Instant::now();
        let probe = octavius_app::media_ops::prepare_import_with_provenance_timed(
            &stored.path,
            None,
            Some(stored.hash.clone()),
            None,
        );
        let probe_wall_us = t1.elapsed().as_micros() as u64;
        if let Err(e) = &probe {
            return Err(format!("probe failed: {e:#}"));
        }

        // ---- ingest hit: same bytes again (dedupe path) ----
        let t2 = Instant::now();
        let hit = ingest_media_file_as_timed(
            &base,
            &project_id,
            &project_name,
            &args.source,
            args.source
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("asset"),
        );
        let hit_wall_us = t2.elapsed().as_micros() as u64;
        if let Err(e) = &hit {
            return Err(format!("dedupe ingest failed: {e}"));
        }

        // ---- durability probe ----
        // `ingest` returns as soon as the bytes are in the page cache. Forcing
        // `sync_all` here measures how much writeback the import deferred, and
        // whether a later iteration inherits it. This is the difference between
        // "the write completed" and "the write is durable".
        let sync_t = Instant::now();
        let sync_result = std::fs::OpenOptions::new()
            .write(true)
            .open(&stored.path)
            .and_then(|f| f.sync_all());
        let sync_us = sync_t.elapsed().as_micros() as u64;
        let sync_ok = sync_result.is_ok();

        println!(
            "iter {n}: ingest_miss={:>7} ms (copy+hash {:>7} ms, {} at {:.1} MiB/s)  \
             probe={:>6} ms  ingest_hit={:>6} ms  sync={:>7} ms{}  dir_bytes={}",
            miss_wall_us / 1000,
            timing.copy_us / 1000,
            human(stored_bytes),
            mib_per_s(stored_bytes, timing.copy_us),
            probe_wall_us / 1000,
            hit_wall_us / 1000,
            sync_us / 1000,
            if sync_ok { "" } else { " (FAILED)" },
            human(dir_bytes),
        );

        miss_us_all.push(miss_wall_us);
        probe_us_all.push(probe_wall_us);
        hit_us_all.push(hit_wall_us);
        sync_us_all.push(sync_us);
        last_digest = stored.hash.clone();
        last_stored_bytes = stored_bytes;

        // Remove only this iteration's project, inside our own scratch dir.
        let _ = std::fs::remove_dir_all(&assets_dir);
        let _ = std::fs::remove_dir_all(base.join(format!("project-{project_id}")));
    }

    println!();
    println!(
        "digest       : {}",
        &last_digest[..last_digest.len().min(16)]
    );
    println!(
        "stored_bytes : {last_stored_bytes} ({})",
        human(last_stored_bytes)
    );
    println!(
        "median       : ingest_miss={} ms  probe={} ms  ingest_hit={} ms",
        median(miss_us_all.clone()) / 1000,
        median(probe_us_all.clone()) / 1000,
        median(hit_us_all.clone()) / 1000,
    );
    println!(
        "min          : ingest_miss={} ms  probe={} ms  ingest_hit={} ms",
        miss_us_all.iter().min().copied().unwrap_or(0) / 1000,
        probe_us_all.iter().min().copied().unwrap_or(0) / 1000,
        hit_us_all.iter().min().copied().unwrap_or(0) / 1000,
    );
    println!(
        "max          : ingest_miss={} ms  probe={} ms  ingest_hit={} ms",
        miss_us_all.iter().max().copied().unwrap_or(0) / 1000,
        probe_us_all.iter().max().copied().unwrap_or(0) / 1000,
        hit_us_all.iter().max().copied().unwrap_or(0) / 1000,
    );
    println!(
        "durability   : sync after ingest = {} ms (median), {} ms (max) — this is \
         writeback the import did NOT wait for",
        median(sync_us_all.clone()) / 1000,
        sync_us_all.iter().max().copied().unwrap_or(0) / 1000,
    );
    if sync_us_all.len() >= 2 {
        println!(
            "writeback    : iter0 ingest {} ms + sync {} ms = {} ms; \
             iter1 ingest {} ms (does not pay iter0's writeback)",
            miss_us_all[0] / 1000,
            sync_us_all[0] / 1000,
            (miss_us_all[0] + sync_us_all[0]) / 1000,
            miss_us_all[1] / 1000,
        );
    }
    println!(
        "NOTE         : iteration 0 is the closest to a cold cache; later iterations are warm. \
         Report them separately, never averaged."
    );
    println!(
        "NOTE         : this measures the storage functions. It excludes slot acquisition, \
         asset registration, project sync and persistence."
    );

    if args.keep {
        println!("kept         : {}", base.display());
        std::mem::forget(scratch);
    } else {
        println!("cleanup      : removing owned scratch {}", base.display());
    }
    Ok(())
}

fn main() {
    let code = match parse_args().and_then(run) {
        Ok(()) => 0,
        Err(msg) => {
            eprintln!("{msg}");
            2
        }
    };
    // Scratch removal happens in `OwnedScratch::drop` — including on error.
    std::process::exit(code);
}
