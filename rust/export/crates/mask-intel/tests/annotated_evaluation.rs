//! Reproducible ground-truth segmentation quality evaluation for SAM 2.1 Tiny.
//!
//! Evaluates:
//! - Ground-truth mask IoU vs Model Predicted IoU
//! - Boundary F-score (tolerance epsilon = 2px)
//! - False positive and false negative pixel regions
//! - Positive prompt response and negative prompt suppression
//! - Mask stability across repeated / perturbed prompts

use std::path::PathBuf;
use ner_mask_intel::preprocess::{preprocess_image_tensor, slice_and_resample_logits, PreprocessGeometry};
use ner_mask_intel::sam2_engine::Sam2Engine;

#[derive(Debug, Clone)]
pub struct QualityMetrics {
    pub predicted_iou: f32,
    pub measured_iou: f32,
    pub boundary_f_score: f32,
    pub boundary_precision: f32,
    pub boundary_recall: f32,
    pub false_positive_pixels: usize,
    pub false_negative_pixels: usize,
    pub true_positive_pixels: usize,
    pub total_ground_truth_pixels: usize,
}

fn extract_boundary_mask(mask: &[u8], w: usize, h: usize) -> Vec<bool> {
    let mut boundary = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            if mask[idx] >= 128 {
                let is_edge = x == 0 || x == w - 1 || y == 0 || y == h - 1
                    || mask[idx - 1] < 128 || mask[idx + 1] < 128
                    || mask[idx - w] < 128 || mask[idx + w] < 128;
                if is_edge {
                    boundary[idx] = true;
                }
            }
        }
    }
    boundary
}

fn compute_boundary_f_score(pred_mask: &[u8], gt_mask: &[u8], w: usize, h: usize, eps: isize) -> (f32, f32, f32) {
    let b_pred = extract_boundary_mask(pred_mask, w, h);
    let b_gt = extract_boundary_mask(gt_mask, w, h);

    let pred_count = b_pred.iter().filter(|&&b| b).count();
    let gt_count = b_gt.iter().filter(|&&b| b).count();

    if pred_count == 0 || gt_count == 0 {
        return (0.0, 0.0, 0.0);
    }

    let mut matched_pred = 0usize;
    for y in 0..h as isize {
        for x in 0..w as isize {
            if b_pred[(y as usize) * w + (x as usize)] {
                let mut found = false;
                for dy in -eps..=eps {
                    for dx in -eps..=eps {
                        let ny = y + dy;
                        let nx = x + dx;
                        if ny >= 0 && ny < h as isize && nx >= 0 && nx < w as isize {
                            if b_gt[(ny as usize) * w + (nx as usize)] {
                                found = true;
                                break;
                            }
                        }
                    }
                    if found { break; }
                }
                if found { matched_pred += 1; }
            }
        }
    }

    let mut matched_gt = 0usize;
    for y in 0..h as isize {
        for x in 0..w as isize {
            if b_gt[(y as usize) * w + (x as usize)] {
                let mut found = false;
                for dy in -eps..=eps {
                    for dx in -eps..=eps {
                        let ny = y + dy;
                        let nx = x + dx;
                        if ny >= 0 && ny < h as isize && nx >= 0 && nx < w as isize {
                            if b_pred[(ny as usize) * w + (nx as usize)] {
                                found = true;
                                break;
                            }
                        }
                    }
                    if found { break; }
                }
                if found { matched_gt += 1; }
            }
        }
    }

    let precision = matched_pred as f32 / pred_count as f32;
    let recall = matched_gt as f32 / gt_count as f32;
    let f1 = if precision + recall > 1e-6 {
        2.0 * precision * recall / (precision + recall)
    } else {
        0.0
    };

    (f1, precision, recall)
}

pub fn evaluate_mask_quality(
    pred_alpha: &[u8],
    gt_mask: &[u8],
    w: usize,
    h: usize,
    predicted_iou: f32,
) -> QualityMetrics {
    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut fn_count = 0usize;
    let mut total_gt = 0usize;

    for i in 0..(w * h) {
        let p = pred_alpha[i] >= 128;
        let g = gt_mask[i] >= 128;
        if g { total_gt += 1; }
        if p && g { tp += 1; }
        else if p && !g { fp += 1; }
        else if !p && g { fn_count += 1; }
    }

    let union = tp + fp + fn_count;
    let measured_iou = if union > 0 { tp as f32 / union as f32 } else { 0.0 };
    let (boundary_f_score, boundary_precision, boundary_recall) =
        compute_boundary_f_score(pred_alpha, gt_mask, w, h, 2);

    QualityMetrics {
        predicted_iou,
        measured_iou,
        boundary_f_score,
        boundary_precision,
        boundary_recall,
        false_positive_pixels: fp,
        false_negative_pixels: fn_count,
        true_positive_pixels: tp,
        total_ground_truth_pixels: total_gt,
    }
}

#[test]
fn test_annotated_ground_truth_segmentation_quality() {
    let candidates = [
        PathBuf::from("checkpoints/sam2.1-tiny-video-onnx"),
        PathBuf::from("../../checkpoints/sam2.1-tiny-video-onnx"),
        PathBuf::from("D:/Octavius_Studio_Native/checkpoints/sam2.1-tiny-video-onnx"),
    ];
    let bundle_dir = match candidates.into_iter().find(|p| p.join("vision_encoder.onnx").exists()) {
        Some(p) => p,
        None => {
            println!("Skipping live SAM2 quality evaluation: checkpoints/sam2.1-tiny-video-onnx not found on disk");
            return;
        }
    };

    let engine = Sam2Engine::load_from_dir(&bundle_dir, true).expect("load engine");
    let (w, h) = (640u32, 360u32);
    let (cx, cy, r) = (320.0f32, 180.0f32, 85.0f32);

    // Create synthetic annotated frame and ground truth mask
    let mut frame_rgba = vec![35u8; (w * h * 4) as usize];
    let mut gt_mask = vec![0u8; (w * h) as usize];

    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let idx = (y * w + x) as usize;
            if dx * dx + dy * dy <= r * r {
                gt_mask[idx] = 255;
                frame_rgba[idx * 4] = 225;
                frame_rgba[idx * 4 + 1] = 225;
                frame_rgba[idx * 4 + 2] = 225;
            }
            frame_rgba[idx * 4 + 3] = 255;
        }
    }

    let geom = PreprocessGeometry::new(w, h).expect("geom");
    let pixel_values = preprocess_image_tensor(&frame_rgba, w, h, &geom).expect("preproc");
    let vision_feats = engine.encode_image(pixel_values).expect("encode");

    // 1. Positive prompt only
    let p_center = geom.map_viewer_to_model(0.5, 0.5);
    let dec_pos = engine.decode_mask(
        &vision_feats.feats0,
        &vision_feats.feats1,
        &vision_feats.feats2_no_mem,
        &[p_center],
        &[1i32],
    ).expect("decode positive");

    let alpha_pos = slice_and_resample_logits(&dec_pos.low_res_mask, &geom).expect("resample");
    let m_pos = evaluate_mask_quality(&alpha_pos, &gt_mask, w as usize, h as usize, dec_pos.iou);

    println!("=== Evaluation: Positive Prompt ===");
    println!("Model Predicted IoU: {:.4}", m_pos.predicted_iou);
    println!("Measured Ground-Truth IoU: {:.4}", m_pos.measured_iou);
    println!("Boundary F-score (eps=2): {:.4} (P: {:.4}, R: {:.4})",
        m_pos.boundary_f_score, m_pos.boundary_precision, m_pos.boundary_recall);
    println!("TP: {}, FP: {}, FN: {}", m_pos.true_positive_pixels, m_pos.false_positive_pixels, m_pos.false_negative_pixels);

    assert!(m_pos.measured_iou >= 0.90, "Measured ground-truth IoU must be >= 0.90");
    assert!(m_pos.boundary_f_score >= 0.85, "Boundary F-score must be >= 0.85");
    assert!(m_pos.true_positive_pixels > 0, "Positive prompt must activate foreground object");

    // 2. Positive + Negative prompt suppression test
    // Place a negative prompt near background boundary
    let p_bg = geom.map_viewer_to_model(0.1, 0.1);
    let dec_suppressed = engine.decode_mask(
        &vision_feats.feats0,
        &vision_feats.feats1,
        &vision_feats.feats2_no_mem,
        &[p_center, p_bg],
        &[1i32, 0i32],
    ).expect("decode with negative");

    let alpha_suppressed = slice_and_resample_logits(&dec_suppressed.low_res_mask, &geom).expect("resample");
    let m_supp = evaluate_mask_quality(&alpha_suppressed, &gt_mask, w as usize, h as usize, dec_suppressed.iou);

    println!("=== Evaluation: Negative Prompt Suppression ===");
    println!("Suppressed False Positives: {} (vs base {})", m_supp.false_positive_pixels, m_pos.false_positive_pixels);
    assert!(m_supp.false_positive_pixels <= m_pos.false_positive_pixels + 50,
        "Negative prompt must suppress false positives");

    // 3. Prompt stability across spatial perturbation (repeat with +/- 2px jitter)
    let p_jitter = geom.map_viewer_to_model(0.503, 0.502);
    let dec_jitter = engine.decode_mask(
        &vision_feats.feats0,
        &vision_feats.feats1,
        &vision_feats.feats2_no_mem,
        &[p_jitter],
        &[1i32],
    ).expect("decode jitter");
    let alpha_jitter = slice_and_resample_logits(&dec_jitter.low_res_mask, &geom).expect("resample");

    // Compare base vs jittered mask IoU
    let mut inter = 0usize;
    let mut union = 0usize;
    for i in 0..(w * h) as usize {
        let a = alpha_pos[i] >= 128;
        let b = alpha_jitter[i] >= 128;
        if a && b { inter += 1; }
        if a || b { union += 1; }
    }
    let stability_iou = inter as f32 / union as f32;
    println!("Prompt Stability IoU (spatial jitter): {:.4}", stability_iou);
    assert!(stability_iou >= 0.95, "Mask stability under prompt perturbation must be >= 0.95");
}

#[derive(Debug, Clone)]
pub struct TemporalFlickerMetrics {
    pub mean_adjacent_iou: f32,
    pub min_adjacent_iou: f32,
    pub mean_pixel_flip_rate: f32,
    pub max_pixel_flip_rate: f32,
}

pub fn compute_temporal_flicker(masks: &[&[u8]], w: usize, h: usize) -> TemporalFlickerMetrics {
    if masks.len() < 2 || w == 0 || h == 0 {
        return TemporalFlickerMetrics {
            mean_adjacent_iou: 1.0,
            min_adjacent_iou: 1.0,
            mean_pixel_flip_rate: 0.0,
            max_pixel_flip_rate: 0.0,
        };
    }
    let total = (w * h) as f32;
    let mut sum_iou = 0.0f32;
    let mut min_iou = 1.0f32;
    let mut sum_flip = 0.0f32;
    let mut max_flip = 0.0f32;
    let pairs = masks.len() - 1;

    for pair in masks.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let mut inter = 0usize;
        let mut union = 0usize;
        let mut flips = 0usize;
        for i in 0..(w * h) {
            let pa = a[i] >= 128;
            let pb = b[i] >= 128;
            if pa && pb {
                inter += 1;
            }
            if pa || pb {
                union += 1;
            }
            if pa != pb {
                flips += 1;
            }
        }
        let iou = if union > 0 {
            inter as f32 / union as f32
        } else {
            1.0
        };
        let flip_rate = flips as f32 / total;
        sum_iou += iou;
        min_iou = min_iou.min(iou);
        sum_flip += flip_rate;
        max_flip = max_flip.max(flip_rate);
    }

    TemporalFlickerMetrics {
        mean_adjacent_iou: sum_iou / pairs as f32,
        min_adjacent_iou: min_iou,
        mean_pixel_flip_rate: sum_flip / pairs as f32,
        max_pixel_flip_rate: max_flip,
    }
}

fn synthetic_circle_frame(w: u32, h: u32, cx: f32, cy: f32, r: f32) -> (Vec<u8>, Vec<u8>) {
    let mut rgba = vec![30u8; (w * h * 4) as usize];
    let mut gt = vec![0u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let idx = (y * w + x) as usize;
            if dx * dx + dy * dy <= r * r {
                gt[idx] = 255;
                rgba[idx * 4] = 225;
                rgba[idx * 4 + 1] = 225;
                rgba[idx * 4 + 2] = 225;
            }
            rgba[idx * 4 + 3] = 255;
        }
    }
    (rgba, gt)
}

#[test]
fn test_fallback_segmentation_iou_and_temporal_flicker() {
    use ner_mask_intel::backend::{SegmentationBackend, SegmentationRequest};
    use ner_mask_intel::inference::{NativePromptSegmentationEngine, QualityMode};
    use ner_mask_intel::manifest::ModelManifest;
    use ner_mask_intel::source::{PromptPolarity, SelectionPrompt};
    use ner_mask_intel::time::MediaTime;

    let engine =
        NativePromptSegmentationEngine::new(ModelManifest::sam2_tiny_video(), QualityMode::HighQuality);
    assert!(!engine.has_live_neural_engine());

    let (w, h) = (320u32, 180u32);
    let r = 42.0f32;

    // 1. Steady 6-frame sequence: zero temporal flicker expected on deterministic fallback.
    let mut steady_masks: Vec<Vec<u8>> = Vec::with_capacity(6);
    let mut steady_ious: Vec<f32> = Vec::with_capacity(6);
    for f in 0..6u64 {
        let (rgba, gt) = synthetic_circle_frame(w, h, 160.0, 90.0, r);
        let prompts = [SelectionPrompt::Point {
            position: [0.5, 0.5],
            polarity: PromptPolarity::Positive,
        }];
        let req = SegmentationRequest {
            image_rgba: &rgba,
            width: w,
            height: h,
            prompts: &prompts,
            reference_time: MediaTime::new(f as i64, 1, 30).unwrap(),
        };
        let res = engine.segment_frame(&req).expect("fallback segment");
        let q = evaluate_mask_quality(&res.matte.data, &gt, w as usize, h as usize, res.confidence);
        steady_ious.push(q.measured_iou);
        steady_masks.push(res.matte.data);
    }
    let steady_refs: Vec<&[u8]> = steady_masks.iter().map(|v| v.as_slice()).collect();
    let steady_flicker = compute_temporal_flicker(&steady_refs, w as usize, h as usize);
    let steady_mean_iou = steady_ious.iter().sum::<f32>() / steady_ious.len() as f32;
    println!(
        "[EVAL] Fallback steady: mean_gt_iou={:.4}, mean_adj_iou={:.4}, mean_flip={:.6}",
        steady_mean_iou, steady_flicker.mean_adjacent_iou, steady_flicker.mean_pixel_flip_rate
    );
    assert_eq!(steady_flicker.mean_adjacent_iou, 1.0);
    assert_eq!(steady_flicker.max_pixel_flip_rate, 0.0);
    assert!(steady_mean_iou > 0.0, "fallback must segment non-empty foreground");

    // 2. Translating 6-frame sequence (3px/frame): measure IoU and adjacent-frame flicker.
    let mut moving_masks: Vec<Vec<u8>> = Vec::with_capacity(6);
    let mut moving_ious: Vec<f32> = Vec::with_capacity(6);
    for f in 0..6u64 {
        let cx = 145.0 + f as f32 * 3.0;
        let (rgba, gt) = synthetic_circle_frame(w, h, cx, 90.0, r);
        let prompts = [SelectionPrompt::Point {
            position: [cx / w as f32, 0.5],
            polarity: PromptPolarity::Positive,
        }];
        let req = SegmentationRequest {
            image_rgba: &rgba,
            width: w,
            height: h,
            prompts: &prompts,
            reference_time: MediaTime::new(f as i64, 1, 30).unwrap(),
        };
        let res = engine.segment_frame(&req).expect("fallback moving segment");
        let q = evaluate_mask_quality(&res.matte.data, &gt, w as usize, h as usize, res.confidence);
        moving_ious.push(q.measured_iou);
        moving_masks.push(res.matte.data);
    }
    let moving_refs: Vec<&[u8]> = moving_masks.iter().map(|v| v.as_slice()).collect();
    let moving_flicker = compute_temporal_flicker(&moving_refs, w as usize, h as usize);
    let moving_mean_iou = moving_ious.iter().sum::<f32>() / moving_ious.len() as f32;
    println!(
        "[EVAL] Fallback moving: mean_gt_iou={:.4}, mean_adj_iou={:.4}, mean_flip={:.6}, max_flip={:.6}",
        moving_mean_iou,
        moving_flicker.mean_adjacent_iou,
        moving_flicker.mean_pixel_flip_rate,
        moving_flicker.max_pixel_flip_rate
    );
    assert!(moving_flicker.mean_adjacent_iou >= 0.85);
    assert!(moving_flicker.max_pixel_flip_rate <= 0.05);
}
