//! Decoder stress driver - exercises the REAL `StreamingVideoProvider`
//! (FFmpeg) that the export and preview stacks both decode video with.
//!
//! Nothing here is a mock: each provider is a genuine decoder process pair
//! (ffprobe at open, ffmpeg child on the first frame), and every measurement
//! wraps a real `FrameProvider::get_frame` call.
//!
//! Measured per stream: open latency, time to first frame, sequential decode
//! latency per frame, random seek-to-frame latency (with the timestamp delta
//! between what was requested and what was returned), PTS regressions,
//! synthetic frames, decode errors, wall time, throughput and the provider's
//! own stall summary (respawns, timeouts, stall cut-offs, wait/spawn/kill
//! time).
//!
//! Measured for the whole process tree while the workload runs (100 ms
//! sampler): per-process CPU time, thread counts, working set and private
//! bytes, decoder child process count, and system available memory.
//!
//! Two workloads:
//!   A. continuous concurrent decoding, no seeks (`--seeks 0`)
//!   B. concurrent decoding with seeks, released simultaneously through a
//!      gate (`--seek-mode simultaneous`) or naturally staggered by each
//!      stream's own progress (`--seek-mode staggered`)
//!
//! Usage:
//!   cargo run -p ner-decoder --example decode_stress -- \
//!       --media <file> [--streams N] [--frames N] [--seeks N] [--seed N] \
//!       [--seek-mode simultaneous|staggered] [--out DIR] [--run-id ID] \
//!       [--commit SHA]
//!
//! Exit code 1 means a correctness failure (decode error, synthetic frame or
//! non-monotonic PTS in sequential mode) was observed; 0 means none.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ner_decoder::{FrameProvider, StreamingVideoProvider};

// ---------------------------------------------------------------------------
// Win32 declarations (one block, module level)
// ---------------------------------------------------------------------------

#[cfg(windows)]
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

#[cfg(windows)]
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

#[cfg(windows)]
#[repr(C)]
struct ProcessEntry32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

#[cfg(windows)]
#[repr(C)]
struct ThreadEntry32 {
    dw_size: u32,
    cnt_usage: u32,
    th32_thread_id: u32,
    th32_owner_process_id: u32,
    tp_base_pri: i32,
    tp_delta_pri: i32,
    dw_flags: u32,
}

#[cfg(windows)]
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
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut core::ffi::c_void;
    fn Process32FirstW(snapshot: *mut core::ffi::c_void, entry: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(snapshot: *mut core::ffi::c_void, entry: *mut ProcessEntry32W) -> i32;
    fn Thread32First(snapshot: *mut core::ffi::c_void, entry: *mut ThreadEntry32) -> i32;
    fn Thread32Next(snapshot: *mut core::ffi::c_void, entry: *mut ThreadEntry32) -> i32;
    fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
    fn GetProcessTimes(
        process: *mut core::ffi::c_void,
        creation: *mut u64,
        exit: *mut u64,
        kernel: *mut u64,
        user: *mut u64,
    ) -> i32;
    fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
}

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

/// One snapshot of a process in the tree.
#[derive(Clone, Default)]
struct ProcRow {
    pid: u32,
    name: String,
    threads: u32,
    ws: u64,
    private: u64,
    cpu_100ns: u64,
}

/// Running aggregate for one PID across samples.
#[derive(Clone, Default)]
struct ProcAgg {
    pid: u32,
    name: String,
    samples: u32,
    max_threads: u32,
    max_ws: u64,
    max_private: u64,
    cpu_100ns: u64,
}

#[derive(Default)]
struct MonitorAgg {
    samples: u32,
    max_procs: usize,
    max_threads: u32,
    min_avail: u64,
    procs: BTreeMap<u32, ProcAgg>,
}

#[cfg(windows)]
fn process_tree() -> Vec<ProcRow> {
    unsafe {
        let me = std::process::id();
        // 1. process list
        let mut entries: Vec<(u32, u32, String)> = Vec::new();
        let snap = CreateToolhelp32Snapshot(0x2, 0); // TH32CS_SNAPPROCESS
        if !snap.is_null() && snap as isize != -1 {
            let mut e: ProcessEntry32W = std::mem::zeroed();
            e.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
            if Process32FirstW(snap, &mut e) != 0 {
                loop {
                    let name = String::from_utf16_lossy(&e.sz_exe_file)
                        .trim_end_matches('\0')
                        .to_string();
                    entries.push((e.th32_process_id, e.th32_parent_process_id, name));
                    if Process32NextW(snap, &mut e) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }
        // 2. keep self + descendants
        let mut keep: Vec<(u32, u32, String)> = vec![(me, 0, String::from("self"))];
        let mut changed = true;
        while changed {
            changed = false;
            for (pid, ppid, name) in &entries {
                if keep.iter().any(|(k, _, _)| *k == *pid) {
                    continue;
                }
                if keep.iter().any(|(k, _, _)| k == ppid) {
                    keep.push((*pid, *ppid, name.clone()));
                    changed = true;
                }
            }
        }
        // 3. thread counts per owner pid
        let mut thread_counts: HashMap<u32, u32> = HashMap::new();
        let tsnap = CreateToolhelp32Snapshot(0x4, 0); // TH32CS_SNAPTHREAD
        if !tsnap.is_null() && tsnap as isize != -1 {
            let mut te: ThreadEntry32 = std::mem::zeroed();
            te.dw_size = std::mem::size_of::<ThreadEntry32>() as u32;
            if Thread32First(tsnap, &mut te) != 0 {
                loop {
                    *thread_counts.entry(te.th32_owner_process_id).or_insert(0) += 1;
                    if Thread32Next(tsnap, &mut te) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(tsnap);
        }
        // 4. per-process counters
        let mut rows = Vec::new();
        for (pid, _ppid, name) in keep {
            let mut row = ProcRow {
                pid,
                name,
                threads: *thread_counts.get(&pid).unwrap_or(&0),
                ..Default::default()
            };
            // PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_QUERY_INFORMATION | PROCESS_VM_READ
            let h = OpenProcess(0x1000 | 0x0400 | 0x0010, 0, pid);
            if !h.is_null() {
                let mut c = ProcessMemoryCounters {
                    cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
                    ..Default::default()
                };
                if K32GetProcessMemoryInfo(h, &mut c, c.cb) != 0 {
                    row.ws = c.working_set_size as u64;
                    row.private = c.pagefile_usage as u64;
                }
                let (mut creation, mut exit, mut kernel, mut user) = (0u64, 0u64, 0u64, 0u64);
                if GetProcessTimes(h, &mut creation, &mut exit, &mut kernel, &mut user) != 0 {
                    row.cpu_100ns = kernel + user;
                }
                CloseHandle(h);
            }
            rows.push(row);
        }
        rows
    }
}

#[cfg(not(windows))]
fn process_tree() -> Vec<ProcRow> {
    Vec::new()
}

fn start_monitor(stop: Arc<AtomicBool>) -> std::thread::JoinHandle<MonitorAgg> {
    std::thread::spawn(move || {
        let mut agg = MonitorAgg {
            min_avail: u64::MAX,
            ..Default::default()
        };
        while !stop.load(Ordering::Relaxed) {
            let rows = process_tree();
            let m = read_mem();
            agg.samples += 1;
            agg.max_procs = agg.max_procs.max(rows.len());
            agg.max_threads = agg.max_threads.max(rows.iter().map(|r| r.threads).sum());
            if m.sys_avail > 0 {
                agg.min_avail = agg.min_avail.min(m.sys_avail);
            }
            for r in rows {
                let e = agg.procs.entry(r.pid).or_insert_with(|| ProcAgg {
                    pid: r.pid,
                    name: r.name.clone(),
                    ..Default::default()
                });
                e.samples += 1;
                e.max_threads = e.max_threads.max(r.threads);
                e.max_ws = e.max_ws.max(r.ws);
                e.max_private = e.max_private.max(r.private);
                e.cpu_100ns = e.cpu_100ns.max(r.cpu_100ns);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        agg
    })
}

#[cfg(windows)]
fn system_cpu_times() -> (u64, u64, u64) {
    let (mut idle, mut kernel, mut user) = (0u64, 0u64, 0u64);
    unsafe {
        GetSystemTimes(&mut idle, &mut kernel, &mut user);
    }
    (idle, kernel, user)
}

#[cfg(not(windows))]
fn system_cpu_times() -> (u64, u64, u64) {
    (0, 0, 0)
}

fn cpu_busy_percent(t0: (u64, u64, u64), t1: (u64, u64, u64)) -> f64 {
    let idle = t1.0.saturating_sub(t0.0) as f64;
    let kernel = t1.1.saturating_sub(t0.1) as f64; // includes idle on Windows
    let user = t1.2.saturating_sub(t0.2) as f64;
    let total = kernel + user;
    if total <= 0.0 {
        return 0.0;
    }
    (((kernel - idle).max(0.0)) + user) / total * 100.0
}

// ---------------------------------------------------------------------------
// Deterministic RNG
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
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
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

fn stats_json(samples: &[u128]) -> serde_json::Value {
    let mut s = samples.to_vec();
    s.sort_unstable();
    serde_json::json!({
        "count": s.len(),
        "p50_us": percentile(&s, 0.50),
        "p90_us": percentile(&s, 0.90),
        "p95_us": percentile(&s, 0.95),
        "p99_us": percentile(&s, 0.99),
        "max_us": s.last().copied().unwrap_or(0),
        "sum_us": s.iter().sum::<u128>(),
    })
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

struct Config {
    media: PathBuf,
    streams: usize,
    frames: usize,
    seeks: usize,
    seed: u64,
    seek_mode: String,
    out: Option<PathBuf>,
    run_id: String,
    commit: String,
}

fn arg_value(argv: &[String], i: &mut usize) -> Result<String, String> {
    *i += 1;
    argv.get(*i)
        .cloned()
        .ok_or_else(|| format!("{} needs a value", argv[*i - 1]))
}

fn parse_config() -> Result<Config, String> {
    let argv: Vec<String> = std::env::args().collect();
    let mut cfg = Config {
        media: PathBuf::new(),
        streams: 1,
        frames: 120,
        seeks: 30,
        seed: 0x00C0_FFEE,
        seek_mode: String::from("simultaneous"),
        out: None,
        run_id: String::from("DECODE-L0-01"),
        commit: String::from("unknown"),
    };
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--media" => cfg.media = PathBuf::from(arg_value(&argv, &mut i)?),
            "--streams" => {
                cfg.streams = arg_value(&argv, &mut i)?
                    .parse()
                    .map_err(|e| format!("--streams: {e}"))?
            }
            "--frames" => {
                cfg.frames = arg_value(&argv, &mut i)?
                    .parse()
                    .map_err(|e| format!("--frames: {e}"))?
            }
            "--seeks" => {
                cfg.seeks = arg_value(&argv, &mut i)?
                    .parse()
                    .map_err(|e| format!("--seeks: {e}"))?
            }
            "--seed" => {
                cfg.seed = arg_value(&argv, &mut i)?
                    .parse()
                    .map_err(|e| format!("--seed: {e}"))?
            }
            "--seek-mode" => cfg.seek_mode = arg_value(&argv, &mut i)?,
            "--out" => cfg.out = Some(PathBuf::from(arg_value(&argv, &mut i)?)),
            "--run-id" => cfg.run_id = arg_value(&argv, &mut i)?,
            "--commit" => cfg.commit = arg_value(&argv, &mut i)?,
            other => return Err(format!("unknown argument: {other}")),
        }
        i += 1;
    }
    if cfg.media.as_os_str().is_empty() {
        return Err("--media is required".into());
    }
    if !cfg.media.is_file() {
        return Err(format!("not a file: {}", cfg.media.display()));
    }
    if cfg.seek_mode != "simultaneous" && cfg.seek_mode != "staggered" {
        return Err(format!("--seek-mode must be simultaneous|staggered, got {}", cfg.seek_mode));
    }
    Ok(cfg)
}

// ---------------------------------------------------------------------------
// Seek gate - releases all streams into the seek phase together, but never
// deadlocks: a stream that failed to open simply never arrives and the others
// proceed after the timeout.
// ---------------------------------------------------------------------------

struct GateState {
    arrived: usize,
    total: usize,
    open: bool,
}

struct Gate {
    state: Mutex<GateState>,
    cv: Condvar,
}

impl Gate {
    fn new(total: usize) -> Self {
        Self {
            state: Mutex::new(GateState {
                arrived: 0,
                total,
                open: false,
            }),
            cv: Condvar::new(),
        }
    }
    fn arrive_and_wait(&self, timeout: Duration) {
        let mut g = match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.arrived += 1;
        if g.arrived >= g.total {
            g.open = true;
            self.cv.notify_all();
            return;
        }
        let deadline = Instant::now() + timeout;
        while !g.open {
            let now = Instant::now();
            if now >= deadline {
                return;
            }
            match self.cv.wait_timeout(g, deadline - now) {
                Ok((guard, _)) => g = guard,
                Err(p) => {
                    g = p.into_inner().0;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// One stream
// ---------------------------------------------------------------------------

#[derive(Default)]
struct StreamResult {
    stream: usize,
    open_us: u128,
    first_frame_us: u128,
    seq_us: Vec<u128>,
    seek_us: Vec<u128>,
    seek_delta_ms: Vec<f64>,
    pts_regressions: usize,
    synthetic: usize,
    errors: Vec<String>,
    wall_ms: u128,
    restarts: u64,
    hw_demotions: u64,
    last_miss: String,
    duration_ms: f64,
    fps: f64,
    dims: (u32, u32),
    stall: ner_decoder::DecodeStallSummary,
}

fn run_stream(cfg: &Config, stream: usize, gate: Option<&Gate>) -> StreamResult {
    let mut r = StreamResult {
        stream,
        ..Default::default()
    };
    let t = Instant::now();
    let provider = match StreamingVideoProvider::open_blocking_with_timeout(
        &cfg.media,
        Duration::from_secs(30),
    ) {
        Ok(p) => p,
        Err(e) => {
            r.errors.push(format!("open failed: {e}"));
            return r;
        }
    };
    r.open_us = t.elapsed().as_micros();
    r.duration_ms = provider.duration_ms();
    r.fps = provider.fps();
    r.dims = provider.dimensions();
    let frame_ms = if r.fps > 0.0 { 1000.0 / r.fps } else { 1000.0 / 30.0 };
    let span = (r.duration_ms - frame_ms).max(0.0);
    let stream_t0 = Instant::now();

    // Sequential decode: request consecutive frame times.
    let mut last_pts = f64::NEG_INFINITY;
    for i in 0..cfg.frames {
        let req = ((i as f64) * frame_ms).min(span);
        let t = Instant::now();
        match provider.get_frame(req) {
            Ok(f) => {
                let us = t.elapsed().as_micros();
                if i == 0 {
                    r.first_frame_us = us;
                }
                r.seq_us.push(us);
                if f.synthetic {
                    r.synthetic += 1;
                }
                if f.pts_ms + 1e-6 < last_pts {
                    r.pts_regressions += 1;
                }
                last_pts = f.pts_ms;
            }
            Err(e) => r.errors.push(format!("seq {i} @{req:.1}ms: {e}")),
        }
    }

    // Random seeks: each one repositions the real decoder.
    if let Some(g) = gate {
        g.arrive_and_wait(Duration::from_secs(5));
    } else if cfg.seek_mode == "staggered" && cfg.seeks > 0 {
        std::thread::sleep(Duration::from_millis(15 * stream as u64));
    }
    let mut rng = Rng::new(cfg.seed ^ (stream as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    for _ in 0..cfg.seeks {
        let target = rng.unit() * span;
        let t = Instant::now();
        match provider.get_frame(target) {
            Ok(f) => {
                r.seek_us.push(t.elapsed().as_micros());
                r.seek_delta_ms.push(f.pts_ms - target);
                if f.synthetic {
                    r.synthetic += 1;
                }
            }
            Err(e) => r.errors.push(format!("seek @{target:.1}ms: {e}")),
        }
    }
    r.wall_ms = stream_t0.elapsed().as_millis();
    r.restarts = provider.stream_restarts();
    r.hw_demotions = provider.hw_demotions();
    r.last_miss = provider.last_miss_reason();
    r.stall = provider.stall_summary();
    r
}

fn stream_json(r: &StreamResult) -> serde_json::Value {
    serde_json::json!({
        "stream": r.stream,
        "dimensions": [r.dims.0, r.dims.1],
        "fps": r.fps,
        "duration_ms": r.duration_ms,
        "open_us": r.open_us,
        "first_frame_us": r.first_frame_us,
        "wall_ms": r.wall_ms,
        "fps_out": if r.wall_ms == 0 { 0.0 } else { (r.seq_us.len() + r.seek_us.len()) as f64 * 1000.0 / r.wall_ms as f64 },
        "seq": stats_json(&r.seq_us),
        "seek": stats_json(&r.seek_us),
        "restarts": r.restarts,
        "hw_demotions": r.hw_demotions,
        "last_miss": r.last_miss,
        "stalls": {
            "calls": r.stall.calls,
            "cache_hits": r.stall.cache_hits,
            "covered": r.stall.covered,
            "respawns": r.stall.respawns,
            "timeouts": r.stall.timeouts,
            "stall_cutoffs": r.stall.stall_cutoffs,
            "fallbacks": r.stall.fallbacks,
            "wait_us": r.stall.wait_us,
            "spawn_us": r.stall.spawn_us,
            "kill_us": r.stall.kill_us,
            "max_total_us": r.stall.max_total_us,
        },
        "errors": r.errors,
        "synthetic": r.synthetic,
        "pts_regressions": r.pts_regressions,
    })
}

fn proc_json(p: &ProcAgg, wall_s: f64) -> serde_json::Value {
    serde_json::json!({
        "pid": p.pid,
        "name": p.name,
        "samples": p.samples,
        "max_threads": p.max_threads,
        "cpu_seconds": p.cpu_100ns as f64 / 1e7,
        "cpu_percent_of_wall": (p.cpu_100ns as f64 / 1e7) / wall_s * 100.0,
        "max_ws_bytes": p.max_ws,
        "max_private_bytes": p.max_private,
    })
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
    let m_before = read_mem();
    let sys0 = system_cpu_times();
    let wall = Instant::now();

    // Process-tree monitor runs alongside the workload.
    let stop = Arc::new(AtomicBool::new(false));
    let monitor = start_monitor(stop.clone());

    let gate = if cfg.seeks > 0 && cfg.seek_mode == "simultaneous" {
        Some(Gate::new(cfg.streams))
    } else {
        None
    };

    let results: Vec<StreamResult> = std::thread::scope(|scope| {
        let cfg_ref = &cfg;
        let gate_ref = gate.as_ref();
        let handles: Vec<_> = (0..cfg.streams)
            .map(|i| scope.spawn(move || run_stream(cfg_ref, i, gate_ref)))
            .collect();
        handles
            .into_iter()
            .enumerate()
            .map(|(i, h)| {
                h.join().unwrap_or_else(|_| StreamResult {
                    stream: i,
                    errors: vec![String::from("stream thread panicked")],
                    ..Default::default()
                })
            })
            .collect()
    });

    stop.store(true, Ordering::Relaxed);
    let monitor_agg = monitor.join().unwrap_or_default();
    let sys1 = system_cpu_times();
    let cpu_percent = cpu_busy_percent(sys0, sys1);
    let wall_ms = wall.elapsed().as_millis();
    let m_after = read_mem();

    let mut all_seq: Vec<u128> = Vec::new();
    let mut all_seek: Vec<u128> = Vec::new();
    let mut all_delta: Vec<f64> = Vec::new();
    let mut errors = 0usize;
    let mut synthetic = 0usize;
    let mut pts_regressions = 0usize;
    let mut stall_respawns = 0u64;
    let mut stall_timeouts = 0u64;
    let mut stall_cutoffs = 0u64;
    let mut stall_fallbacks = 0u64;
    let mut stall_wait_us = 0u64;
    let mut stall_max_us = 0u64;
    for r in &results {
        all_seq.extend_from_slice(&r.seq_us);
        all_seek.extend_from_slice(&r.seek_us);
        all_delta.extend_from_slice(&r.seek_delta_ms);
        errors += r.errors.len();
        synthetic += r.synthetic;
        pts_regressions += r.pts_regressions;
        stall_respawns += r.stall.respawns;
        stall_timeouts += r.stall.timeouts;
        stall_cutoffs += r.stall.stall_cutoffs;
        stall_fallbacks += r.stall.fallbacks;
        stall_wait_us += r.stall.wait_us;
        stall_max_us = stall_max_us.max(r.stall.max_total_us);
    }
    let mut delta_sorted = all_delta.clone();
    delta_sorted.sort_by(|a, b| a.abs().partial_cmp(&b.abs()).unwrap_or(std::cmp::Ordering::Equal));
    let max_abs_delta = delta_sorted.last().map(|v| v.abs()).unwrap_or(0.0);
    let requests = all_seq.len() + all_seek.len();
    let agg_fps = if wall_ms == 0 {
        0.0
    } else {
        requests as f64 * 1000.0 / wall_ms as f64
    };

    println!("=== decode_stress (real StreamingVideoProvider) ===");
    println!(
        "run_id={} media={} streams={} frames/stream={} seeks/stream={} seek_mode={} seed={}",
        cfg.run_id,
        cfg.media.display(),
        cfg.streams,
        cfg.frames,
        cfg.seeks,
        cfg.seek_mode,
        cfg.seed
    );
    for r in &results {
        let mut seq = r.seq_us.clone();
        seq.sort_unstable();
        let mut seek = r.seek_us.clone();
        seek.sort_unstable();
        let stream_fps = if r.wall_ms == 0 {
            0.0
        } else {
            (r.seq_us.len() + r.seek_us.len()) as f64 * 1000.0 / r.wall_ms as f64
        };
        println!(
            "stream {}: {}x{} fps={:.3} dur={:.0}ms open={}us first_frame={}us seq_n={} seq_p95={}us seek_n={} seek_p95={}us wall={}ms fps_out={:.2} restarts={} hw_demotions={} respawns={} timeouts={} cutoffs={} miss=\"{}\" errors={} synthetic={} pts_regressions={}",
            r.stream,
            r.dims.0,
            r.dims.1,
            r.fps,
            r.duration_ms,
            r.open_us,
            r.first_frame_us,
            r.seq_us.len(),
            percentile(&seq, 0.95),
            r.seek_us.len(),
            percentile(&seek, 0.95),
            r.wall_ms,
            stream_fps,
            r.restarts,
            r.hw_demotions,
            r.stall.respawns,
            r.stall.timeouts,
            r.stall.stall_cutoffs,
            r.last_miss,
            r.errors.len(),
            r.synthetic,
            r.pts_regressions,
        );
        for e in r.errors.iter().take(5) {
            println!("  error: {e}");
        }
    }
    println!();
    println!("sequential decode: {}", stats_json(&all_seq));
    println!("random seek:       {}", stats_json(&all_seek));
    println!(
        "wall_ms={wall_ms} requests={requests} aggregate_fps={agg_fps:.2} max_abs_seek_delta_ms={max_abs_delta:.2}"
    );
    println!(
        "stalls: respawns={stall_respawns} timeouts={stall_timeouts} cutoffs={stall_cutoffs} fallbacks={stall_fallbacks} wait_ms={} max_call_ms={}",
        stall_wait_us / 1000,
        stall_max_us / 1000
    );
    println!(
        "cpu: system busy {cpu_percent:.1}% over the run; processes max {} threads max {}; system avail min {:.0} MB of {:.0} MB",
        monitor_agg.max_procs,
        monitor_agg.max_threads,
        mb(if monitor_agg.min_avail == u64::MAX { 0 } else { monitor_agg.min_avail }),
        mb(m_after.sys_total)
    );
    println!(
        "memory: before {:.1} MB -> after {:.1} MB (ws), private {:.1} MB, handles {}, system avail {:.0} MB",
        mb(m_before.ws),
        mb(m_after.ws),
        mb(m_after.private),
        m_after.handles,
        mb(m_after.sys_avail)
    );
    println!(
        "{:<8} {:<20} {:>8} {:>7} {:>10} {:>12} {:>10}",
        "pid", "name", "samples", "threads", "cpu_s", "cpu%_of_wall1c", "max_ws_MB"
    );
    let wall_s = (wall_ms as f64 / 1000.0).max(0.001);
    for p in monitor_agg.procs.values() {
        println!(
            "{:<8} {:<20} {:>8} {:>7} {:>10.2} {:>12.1} {:>10.1}",
            p.pid,
            p.name,
            p.samples,
            p.max_threads,
            p.cpu_100ns as f64 / 1e7,
            (p.cpu_100ns as f64 / 1e7) / wall_s * 100.0,
            mb(p.max_ws)
        );
    }
    let outcome = if errors == 0 && synthetic == 0 && pts_regressions == 0 {
        "PASS"
    } else {
        "FAIL"
    };
    println!("outcome: {outcome}");

    if let Some(out) = &cfg.out {
        let dir = out.join(&cfg.run_id);
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("cannot create evidence dir {}: {e}", dir.display());
            std::process::exit(1);
        }
        let summary = serde_json::json!({
            "run_id": cfg.run_id,
            "dimension": "C-decoder",
            "media": cfg.media.display().to_string(),
            "media_bytes": std::fs::metadata(&cfg.media).map(|m| m.len()).unwrap_or(0),
            "streams": cfg.streams,
            "frames_per_stream": cfg.frames,
            "seeks_per_stream": cfg.seeks,
            "seek_mode": cfg.seek_mode,
            "seed": cfg.seed,
            "commit": cfg.commit,
            "wall_ms": wall_ms,
            "aggregate_fps": agg_fps,
            "cpu_busy_percent": cpu_percent,
            "sequential": stats_json(&all_seq),
            "seek": stats_json(&all_seek),
            "max_abs_seek_delta_ms": max_abs_delta,
            "stalls": {
                "respawns": stall_respawns,
                "timeouts": stall_timeouts,
                "stall_cutoffs": stall_cutoffs,
                "fallbacks": stall_fallbacks,
                "wait_us": stall_wait_us,
                "max_total_us": stall_max_us,
            },
            "errors": errors,
            "synthetic": synthetic,
            "pts_regressions": pts_regressions,
            "processes": monitor_agg.procs.values().map(|p| proc_json(p, wall_s)).collect::<Vec<_>>(),
            "monitor": {
                "samples": monitor_agg.samples,
                "max_processes": monitor_agg.max_procs,
                "max_threads": monitor_agg.max_threads,
                "min_available_bytes": if monitor_agg.min_avail == u64::MAX { 0 } else { monitor_agg.min_avail },
            },
            "per_stream": results.iter().map(stream_json).collect::<Vec<_>>(),
            "memory": {
                "before_ws_bytes": m_before.ws,
                "after_ws_bytes": m_after.ws,
                "after_private_bytes": m_after.private,
                "handles": m_after.handles,
                "system_total_bytes": m_after.sys_total,
                "system_available_bytes": m_after.sys_avail,
            },
            "outcome": outcome,
        });
        let path = dir.join("summary.json");
        if let Err(e) = std::fs::write(&path, serde_json::to_string_pretty(&summary).unwrap_or_default()) {
            eprintln!("cannot write {}: {e}", path.display());
            std::process::exit(1);
        }
        println!("evidence: {}", dir.display());
    }

    if outcome == "PASS" {
        std::process::exit(0);
    } else {
        std::process::exit(1);
    }
}
