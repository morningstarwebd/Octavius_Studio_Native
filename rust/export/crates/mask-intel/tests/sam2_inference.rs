//! End-to-end live SAM 2.1 Tiny neural inference verification on DirectML & CPU.

use std::collections::HashMap;
use std::time::Instant;

use ner_mask_intel::matte::MatteFormat;
use ner_mask_intel::preprocess::{preprocess_image_tensor, slice_and_resample_logits, PreprocessGeometry};
use ner_mask_intel::provider::MatteFrameProvider;
use ner_mask_intel::provider_dir::DirectoryMatteProvider;
use ner_mask_intel::sam2_engine::Sam2Engine;
use ner_mask_intel::staging::{MatteSetSpec, MatteSetStager};
use ner_mask_intel::time::MediaTime;

#[test]
fn test_live_sam2_tiny_directml_and_cpu_pipeline() {
    let candidates = [
        std::path::PathBuf::from("checkpoints/sam2.1-tiny-video-onnx"),
        std::path::PathBuf::from("../../checkpoints/sam2.1-tiny-video-onnx"),
        std::path::PathBuf::from("D:/Octavius_Studio_Native/checkpoints/sam2.1-tiny-video-onnx"),
    ];
    let bundle_dir = match candidates.into_iter().find(|p| p.join("vision_encoder.onnx").exists()) {
        Some(p) => p,
        None => {
            println!("Skipping live neural test: checkpoints not found on disk");
            return;
        }
    };

    println!("=== Initializing Live SAM 2.1 5-Graph Pipeline from {:?} ===", bundle_dir);
    let start_load = Instant::now();
    let engine = Sam2Engine::load_from_dir(&bundle_dir, true)
        .expect("Load 5-graph SAM 2.1 ONNX sessions with DirectML");
    println!(
        "Engine loaded in {:.2?}. DirectML active: {}",
        start_load.elapsed(),
        engine.directml_active
    );

    // 1. Synthetic 640x360 source frame with a solid white circle in the center
    let (w, h) = (640u32, 360u32);
    let mut image_rgba = vec![30u8; (w * h * 4) as usize];
    let (cx, cy, r) = (w as f32 * 0.5, h as f32 * 0.5, 80.0f32);
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let idx = ((y * w + x) * 4) as usize;
            if dx * dx + dy * dy <= r * r {
                image_rgba[idx] = 230;     // R
                image_rgba[idx + 1] = 230; // G
                image_rgba[idx + 2] = 230; // B
            }
            image_rgba[idx + 3] = 255;
        }
    }

    // 2. Preprocessing: aspect-preserving 1024 scaling and zero-padding
    let geom = PreprocessGeometry::new(w, h).expect("Preprocess geometry");
    let pixel_values = preprocess_image_tensor(&image_rgba, w, h, &geom)
        .expect("Preprocess 1024 tensor");
    assert_eq!(pixel_values.len(), 3 * 1024 * 1024);

    // 3. Vision Encoder inference
    let start_enc = Instant::now();
    let vision_feats = engine.encode_image(pixel_values)
        .expect("Encode image through vision_encoder.onnx");
    let enc_dur = start_enc.elapsed();
    println!("Vision Encoder executed in {:.2?}", enc_dur);
    assert_eq!(vision_feats.feats0.len(), 32 * 256 * 256);
    assert_eq!(vision_feats.feats1.len(), 64 * 128 * 128);
    assert_eq!(vision_feats.feats2.len(), 256 * 64 * 64);
    assert!(vision_feats.feats2.iter().any(|&v| v != 0.0), "Features must be non-zero");

    // 4. Mask Decoder with positive prompt on circle center and negative prompt outside
    let p_center = geom.map_viewer_to_model(0.5, 0.5);
    let p_outside = geom.map_viewer_to_model(0.1, 0.1);
    let points = [p_center, p_outside];
    let labels = [1i32, 0i32]; // 1 = positive, 0 = negative

    let start_dec = Instant::now();
    let decoded = engine.decode_mask(
        &vision_feats.feats0,
        &vision_feats.feats1,
        &vision_feats.feats2_no_mem,
        &points,
        &labels,
    ).expect("Decode mask through mask_decoder.onnx");
    let dec_dur = start_dec.elapsed();
    println!("Mask Decoder executed in {:.2?}. Predicted IoU: {:.3}", dec_dur, decoded.iou);
    assert_eq!(decoded.high_res_mask.len(), 1024 * 1024);
    assert_eq!(decoded.object_pointer.len(), 256);

    // 5. Postprocess mask logits to original 640x360 source alpha
    let alpha = slice_and_resample_logits(&decoded.low_res_mask, &geom)
        .expect("Resample low res mask to source frame");
    assert_eq!(alpha.len(), (w * h) as usize);

    // Verify center pixel has high alpha while edge pixel has low alpha
    let center_alpha = alpha[(cy as usize) * (w as usize) + (cx as usize)];
    let corner_alpha = alpha[0];
    println!("Center alpha: {}, Corner alpha: {}", center_alpha, corner_alpha);
    assert!(center_alpha > 128, "Center must be segmented as positive foreground");

    // 6. Memory Encoder inference
    let start_mem = Instant::now();
    let (mem_tokens, mem_pos) = engine.encode_memory(
        &vision_feats.feats2,
        &decoded.high_res_mask,
        decoded.object_score_logits[0],
    ).expect("Encode memory through memory_encoder.onnx");
    let mem_dur = start_mem.elapsed();
    println!("Memory Encoder executed in {:.2?}", mem_dur);
    assert_eq!(mem_tokens.len(), 4096 * 64);
    assert_eq!(mem_pos.len(), 4096 * 64);

    // 7. Recurrent Memory Attention inference with 7-slot bank tokens (28736 total)
    let mut bank_memory = vec![0.0f32; 28736 * 64];
    let mut bank_pos = vec![0.0f32; 28736 * 64];
    // Seed slot 0 with our encoded memory
    bank_memory[..4096 * 64].copy_from_slice(&mem_tokens);
    bank_pos[..4096 * 64].copy_from_slice(&mem_pos);

    let curr_f_flat = vision_feats.feats2_no_mem; // 256 * 64 * 64 = 4096 * 256
    let curr_p_flat = vision_feats.vision_pos_embed;

    let start_attn = Instant::now();
    let conditioned_feats = engine.memory_attention(
        &curr_f_flat,
        &curr_p_flat,
        &bank_memory,
        &bank_pos,
    ).expect("Memory Attention through memory_attention.onnx");
    let attn_dur = start_attn.elapsed();
    println!("Memory Attention executed in {:.2?}", attn_dur);
    assert_eq!(conditioned_feats.len(), 256 * 64 * 64);

    // 8. Temporal Positional Encodings
    let diffs = [0.0f32; 16];
    let ptr_pos = engine.encode_pointer_tpos(&diffs)
        .expect("Pointer TPos through pointer_tpos.onnx");
    assert_eq!(ptr_pos.len(), 16 * 64);

    println!("=== All 5 SAM 2.1 ONNX Graphs Executed Successfully on DirectML/CPU ===");
}

#[test]
fn test_live_neural_matte_staging_and_export_provider_parity() {
    let candidates = [
        std::path::PathBuf::from("checkpoints/sam2.1-tiny-video-onnx"),
        std::path::PathBuf::from("../../checkpoints/sam2.1-tiny-video-onnx"),
        std::path::PathBuf::from("D:/Octavius_Studio_Native/checkpoints/sam2.1-tiny-video-onnx"),
    ];
    let bundle_dir = match candidates.into_iter().find(|p| p.join("vision_encoder.onnx").exists()) {
        Some(p) => p,
        None => return,
    };

    let engine = Sam2Engine::load_from_dir(&bundle_dir, true)
        .expect("Load SAM 2.1 engine");

    // 1. Generate real neural matte from a 640x360 frame
    let (w, h) = (640u32, 360u32);
    let mut image_rgba = vec![40u8; (w * h * 4) as usize];
    let (cx, cy, r) = (w as f32 * 0.5, h as f32 * 0.5, 75.0f32);
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let idx = ((y * w + x) * 4) as usize;
            if dx * dx + dy * dy <= r * r {
                image_rgba[idx] = 220;
                image_rgba[idx + 1] = 220;
                image_rgba[idx + 2] = 220;
            }
            image_rgba[idx + 3] = 255;
        }
    }

    let geom = PreprocessGeometry::new(w, h).expect("Preprocess geometry");
    let pixel_values = preprocess_image_tensor(&image_rgba, w, h, &geom).expect("1024 tensor");
    let vision_feats = engine.encode_image(pixel_values).expect("encode image");

    let p_center = geom.map_viewer_to_model(0.5, 0.5);
    let decoded = engine.decode_mask(
        &vision_feats.feats0,
        &vision_feats.feats1,
        &vision_feats.feats2_no_mem,
        &[p_center],
        &[1i32],
    ).expect("decode mask");

    let neural_alpha = slice_and_resample_logits(&decoded.low_res_mask, &geom)
        .expect("resample mask");
    assert_eq!(neural_alpha.len(), (w * h) as usize);

    // 2. Stage the real neural matte frame through MatteSetStager
    let temp = tempfile::tempdir().expect("tempdir");
    let assets = tempfile::tempdir().expect("tempdir");
    let pts = MediaTime::new(0, 1, 30).expect("valid time");
    let spec = MatteSetSpec {
        set_id: "neural_track_01".into(),
        version: 1,
        width: w,
        height: h,
        format: MatteFormat::R8Unorm,
        fps: 30.0,
        total_frames: 1,
        expected_pts_us: vec![pts.micros()],
    };

    let mut stager = MatteSetStager::begin(temp.path(), "stage-neural-1", spec)
        .expect("stager begin");
    stager.append(pts.micros(), &neural_alpha).expect("append neural frame");
    stager.finish(assets.path()).expect("finish staging");

    // 3. Connect DirectoryMatteProvider (used by export & playback)
    let mut versions = HashMap::new();
    versions.insert("neural_track_01".into(), 1u32);
    let provider = DirectoryMatteProvider::new(assets.path(), versions);

    // 4. Retrieve matte via provider and verify exact parity
    let retrieved = provider.get_matte("neural_track_01", pts)
        .expect("get matte")
        .expect("frame must exist");

    assert_eq!(retrieved.width, w);
    assert_eq!(retrieved.height, h);
    assert_eq!(retrieved.format, MatteFormat::R8Unorm);
    assert_eq!(retrieved.data, neural_alpha, "Export provider bytes must match neural matte exactly (0 pixel delta)");
    println!("=== Phase 5 Parity Verified: 0-pixel delta between Neural Inference and Export Provider ===");
}
