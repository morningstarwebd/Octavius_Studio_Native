//! High-precision performance benchmarking suite for SAM 2.1 ONNX pipeline.
//!
//! Measures cold/warm init, component latency (vision encoder, mask decoder,
//! memory encoder, memory attention, pointer tpos), end-to-end segmentation,
//! recurrent tracking loop (median, P95, max) for DirectML vs CPU, plus RAM & VRAM.

use std::path::{Path, PathBuf};
use std::time::Instant;

use ner_mask_intel::preprocess::{preprocess_image_tensor, PreprocessGeometry};
use ner_mask_intel::sam2_engine::Sam2Engine;

#[repr(C)]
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

extern "system" {
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn K32GetProcessMemoryInfo(
        process: *mut std::ffi::c_void,
        counters: *mut ProcessMemoryCounters,
        cb: u32,
    ) -> i32;
}

fn get_process_ram_mb() -> (f64, f64) {
    unsafe {
        let mut counters: ProcessMemoryCounters = std::mem::zeroed();
        counters.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
        let ok = K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb);
        if ok != 0 {
            (
                counters.working_set_size as f64 / (1024.0 * 1024.0),
                counters.peak_working_set_size as f64 / (1024.0 * 1024.0),
            )
        } else {
            (0.0, 0.0)
        }
    }
}

fn query_dxgi_vram_mb() -> f64 {
    #[repr(C)]
    struct DxgiAdapterDesc {
        description: [u16; 128],
        vendor_id: u32,
        device_id: u32,
        sub_sys_id: u32,
        revision: u32,
        dedicated_video_memory: usize,
        dedicated_system_memory: usize,
        shared_system_memory: usize,
        adapter_luid: [u32; 2],
    }

    type CreateDxgiFactoryFn = unsafe extern "system" fn(
        riid: *const [u8; 16],
        pp_factory: *mut *mut std::ffi::c_void,
    ) -> i32;

    let lib = match unsafe { libloading::Library::new("dxgi.dll") } {
        Ok(l) => l,
        Err(_) => return 0.0,
    };

    let factory_fn: libloading::Symbol<CreateDxgiFactoryFn> = match unsafe {
        lib.get(b"CreateDXGIFactory1\0")
    } {
        Ok(f) => f,
        Err(_) => return 0.0,
    };

    let iid_dxgi_factory1: [u8; 16] = [
        0x78, 0xae, 0x0a, 0x77, 0x6f, 0xf2, 0xba, 0x4d, 0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87,
    ];

    let mut factory: *mut std::ffi::c_void = std::ptr::null_mut();
    let hr = unsafe { factory_fn(&iid_dxgi_factory1, &mut factory) };
    if hr != 0 || factory.is_null() {
        return 0.0;
    }

    unsafe {
        let vtable = *(factory as *mut *mut usize);
        let enum_adapters_fn: extern "system" fn(*mut std::ffi::c_void, u32, *mut *mut std::ffi::c_void) -> i32 =
            std::mem::transmute(*vtable.add(7));

        let mut adapter: *mut std::ffi::c_void = std::ptr::null_mut();
        if enum_adapters_fn(factory, 0, &mut adapter) == 0 && !adapter.is_null() {
            let adapter_vtable = *(adapter as *mut *mut usize);
            let get_desc_fn: extern "system" fn(*mut std::ffi::c_void, *mut DxgiAdapterDesc) -> i32 =
                std::mem::transmute(*adapter_vtable.add(8));

            let mut desc: DxgiAdapterDesc = std::mem::zeroed();
            if get_desc_fn(adapter, &mut desc) == 0 {
                return desc.dedicated_video_memory as f64 / (1024.0 * 1024.0);
            }
        }
    }
    0.0
}

struct LatencyStats {
    median_ms: f64,
    p95_ms: f64,
    max_ms: f64,
}

fn compute_stats(mut times: Vec<f64>) -> LatencyStats {
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = times.len();
    assert!(n > 0);
    let median_ms = times[n / 2];
    let p95_idx = ((n as f64 * 0.95).floor() as usize).min(n - 1);
    let p95_ms = times[p95_idx];
    let max_ms = *times.last().unwrap();
    LatencyStats { median_ms, p95_ms, max_ms }
}

fn find_bundle() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("checkpoints/sam2.1-tiny-video-onnx"),
        PathBuf::from("../../checkpoints/sam2.1-tiny-video-onnx"),
        PathBuf::from("D:/Octavius_Studio_Native/checkpoints/sam2.1-tiny-video-onnx"),
    ];
    candidates.into_iter().find(|p| p.join("vision_encoder.onnx").exists())
}

fn run_engine_benchmarks(bundle: &Path, prefer_gpu: bool, label: &str) {
    println!("\n=======================================================");
    println!("  BENCHMARK SUITE: {} (prefer_gpu={})", label, prefer_gpu);
    println!("=======================================================");

    let (ram_before, peak_before) = get_process_ram_mb();
    let vram_mb = query_dxgi_vram_mb();
    println!("Process RAM Before Load: WorkingSet={:.1} MB, Peak={:.1} MB (Dedicated VRAM: {:.1} MB)",
             ram_before, peak_before, vram_mb);

    // 1. Cold Init
    let t0 = Instant::now();
    let engine = Sam2Engine::load_from_dir(bundle, prefer_gpu)
        .expect("Load engine cold");
    let cold_init_ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!("Cold Init Latency: {:.2} ms (DirectML Active: {})", cold_init_ms, engine.directml_active);

    // 2. Warm Init (drop immediately so GPU memory is not held concurrently)
    let t1 = Instant::now();
    let engine2 = Sam2Engine::load_from_dir(bundle, prefer_gpu)
        .expect("Load engine warm");
    let warm_init_ms = t1.elapsed().as_secs_f64() * 1000.0;
    drop(engine2);
    println!("Warm Init Latency: {:.2} ms", warm_init_ms);

    let (ram_after, peak_after) = get_process_ram_mb();
    println!("Process RAM After Load: WorkingSet={:.1} MB (+{:.1} MB), Peak={:.1} MB",
             ram_after, ram_after - ram_before, peak_after);

    // Prepare synthetic frame
    let (w, h) = (640u32, 360u32);
    let mut image_rgba = vec![40u8; (w * h * 4) as usize];
    let (cx, cy, r) = (w as f32 * 0.5, h as f32 * 0.5, 70.0f32);
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            if dx * dx + dy * dy <= r * r {
                let idx = ((y * w + x) * 4) as usize;
                image_rgba[idx] = 230;
                image_rgba[idx + 1] = 230;
                image_rgba[idx + 2] = 230;
                image_rgba[idx + 3] = 255;
            }
        }
    }
    let geom = PreprocessGeometry::new(w, h).unwrap();
    let pixel_values = preprocess_image_tensor(&image_rgba, w, h, &geom).unwrap();

    let iterations = 3;

    // Bench Vision Encoder
    let mut enc_times = Vec::with_capacity(iterations);
    let mut last_vision = None;
    for _ in 0..iterations {
        let t = Instant::now();
        let feats = engine.encode_image(pixel_values.clone()).unwrap();
        enc_times.push(t.elapsed().as_secs_f64() * 1000.0);
        last_vision = Some(feats);
    }
    let enc_stats = compute_stats(enc_times);
    println!("Vision Encoder Latency:     Median={:6.2} ms | P95={:6.2} ms | Max={:6.2} ms",
             enc_stats.median_ms, enc_stats.p95_ms, enc_stats.max_ms);

    let vision = last_vision.unwrap();

    // Bench Mask Decoder
    let pt = geom.map_viewer_to_model(0.5, 0.5);
    let mut dec_times = Vec::with_capacity(iterations);
    let mut last_decoded = None;
    for _ in 0..iterations {
        let t = Instant::now();
        let dec = engine.decode_mask(
            &vision.feats0,
            &vision.feats1,
            &vision.feats2_no_mem,
            &[pt],
            &[1i32],
        ).unwrap();
        dec_times.push(t.elapsed().as_secs_f64() * 1000.0);
        last_decoded = Some(dec);
    }
    let dec_stats = compute_stats(dec_times);
    println!("Mask Decoder Latency:       Median={:6.2} ms | P95={:6.2} ms | Max={:6.2} ms (IoU: {:.3})",
             dec_stats.median_ms, dec_stats.p95_ms, dec_stats.max_ms, last_decoded.as_ref().unwrap().iou);

    let decoded = last_decoded.unwrap();

    // Bench Memory Encoder
    let mut mem_times = Vec::with_capacity(iterations);
    let mut last_mem = None;
    for _ in 0..iterations {
        let t = Instant::now();
        let (tokens, pos) = engine.encode_memory(
            &vision.feats2,
            &decoded.high_res_mask,
            decoded.object_score_logits[0],
        ).unwrap();
        mem_times.push(t.elapsed().as_secs_f64() * 1000.0);
        last_mem = Some((tokens, pos));
    }
    let mem_stats = compute_stats(mem_times);
    println!("Memory Encoder Latency:     Median={:6.2} ms | P95={:6.2} ms | Max={:6.2} ms",
             mem_stats.median_ms, mem_stats.p95_ms, mem_stats.max_ms);

    let (mem_tokens, mem_pos) = last_mem.unwrap();

    // Bench Memory Attention (7-slot recurrent bank)
    let mut bank_memory = vec![0.0f32; 28736 * 64];
    let mut bank_pos = vec![0.0f32; 28736 * 64];
    bank_memory[..4096 * 64].copy_from_slice(&mem_tokens);
    bank_pos[..4096 * 64].copy_from_slice(&mem_pos);

    let mut attn_times = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let t = Instant::now();
        let _cond = engine.memory_attention(
            &vision.feats2_no_mem,
            &vision.vision_pos_embed,
            &bank_memory,
            &bank_pos,
        ).unwrap();
        attn_times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let attn_stats = compute_stats(attn_times);
    println!("Memory Attention Latency:   Median={:6.2} ms | P95={:6.2} ms | Max={:6.2} ms",
             attn_stats.median_ms, attn_stats.p95_ms, attn_stats.max_ms);

    // Bench Pointer TPos
    let diffs = [0.0f32; 16];
    let mut tpos_times = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let t = Instant::now();
        let _ptr = engine.encode_pointer_tpos(&diffs).unwrap();
        tpos_times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let tpos_stats = compute_stats(tpos_times);
    println!("Pointer TPos Latency:       Median={:6.2} ms | P95={:6.2} ms | Max={:6.2} ms",
             tpos_stats.median_ms, tpos_stats.p95_ms, tpos_stats.max_ms);

    // Bench End-to-End Single-Frame Segmentation
    let mut seg_times = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let t = Instant::now();
        let pv = preprocess_image_tensor(&image_rgba, w, h, &geom).unwrap();
        let f = engine.encode_image(pv).unwrap();
        let d = engine.decode_mask(&f.feats0, &f.feats1, &f.feats2_no_mem, &[pt], &[1i32]).unwrap();
        let _alpha = ner_mask_intel::preprocess::slice_and_resample_logits(&d.low_res_mask, &geom).unwrap();
        seg_times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let seg_stats = compute_stats(seg_times);
    println!("Single-Frame Seg Latency:   Median={:6.2} ms | P95={:6.2} ms | Max={:6.2} ms",
             seg_stats.median_ms, seg_stats.p95_ms, seg_stats.max_ms);

    // Bench Recurrent Tracking Loop Step
    let mut track_times = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let t = Instant::now();
        // Memory Attention conditioned on bank -> Mask Decoder -> Memory Encoder
        let cond = engine.memory_attention(
            &vision.feats2_no_mem,
            &vision.vision_pos_embed,
            &bank_memory,
            &bank_pos,
        ).unwrap();
        let d = engine.decode_mask(&vision.feats0, &vision.feats1, &cond, &[pt], &[1i32]).unwrap();
        let _alpha = ner_mask_intel::preprocess::slice_and_resample_logits(&d.low_res_mask, &geom).unwrap();
        let _m = engine.encode_memory(&vision.feats2, &d.high_res_mask, d.object_score_logits[0]).unwrap();
        track_times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let track_stats = compute_stats(track_times);
    println!("Recurrent Tracking Step:    Median={:6.2} ms | P95={:6.2} ms | Max={:6.2} ms",
             track_stats.median_ms, track_stats.p95_ms, track_stats.max_ms);
}

#[test]
fn test_sam2_performance_benchmark_directml_vs_cpu() {
    let bundle = match find_bundle() {
        Some(b) => b,
        None => {
            println!("Skipping benchmark: bundle not found");
            return;
        }
    };

    // Run DirectML GPU Benchmark
    run_engine_benchmarks(&bundle, true, "DirectML Hardware GPU");

    // Run CPU Fallback Benchmark
    run_engine_benchmarks(&bundle, false, "CPU Reference Fallback");

    println!("\n=== Performance Benchmarking Suite Complete ===");
}
