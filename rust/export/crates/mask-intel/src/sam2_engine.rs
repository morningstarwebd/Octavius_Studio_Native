//! High-performance SAM 2.1 Tiny video neural inference engine.
//!
//! Orchestrates the verified 5-graph pipeline (vision_encoder, mask_decoder,
//! memory_encoder, memory_attention, pointer_tpos) with DirectML and CPU fallback.

use std::ffi::CString;
use std::path::Path;
use std::sync::Arc;

use crate::error::{MaskError, MaskResult};
use crate::ort_sys::{NativeOrtSession, OrtContext, OrtValue};

pub struct VisionFeatures {
    pub feats0: Vec<f32>,         // [1, 32, 256, 256] = 2,097,152 f32
    pub feats1: Vec<f32>,         // [1, 64, 128, 128] = 1,048,576 f32
    pub feats2: Vec<f32>,         // [1, 256, 64, 64] = 1,048,576 f32
    pub feats2_no_mem: Vec<f32>,  // [1, 256, 64, 64]
    pub vision_pos_embed: Vec<f32>, // [1, 256, 64, 64]
}

pub struct DecodedMask {
    pub high_res_mask: Vec<f32>,   // [1, 1, 1024, 1024] = 1,048,576 f32
    pub low_res_mask: Vec<f32>,    // [1, 1, 256, 256] = 65,536 f32
    pub iou: f32,
    pub object_score_logits: [f32; 1],
    pub object_pointer: Vec<f32>,  // [1, 1, 256]
}

pub struct Sam2Engine {
    vision_encoder: NativeOrtSession,
    mask_decoder: NativeOrtSession,
    memory_encoder: NativeOrtSession,
    memory_attention: NativeOrtSession,
    pointer_tpos: NativeOrtSession,
    ctx: Arc<OrtContext>,
    pub directml_active: bool,
}

impl Sam2Engine {
    pub fn load_from_dir(bundle_dir: &Path, prefer_gpu: bool) -> MaskResult<Self> {
        let ctx = OrtContext::load()?;
        let (vision_encoder, dml0) = ctx.create_session(&bundle_dir.join("vision_encoder.onnx"), prefer_gpu)?;
        let (mask_decoder, dml1) = ctx.create_session(&bundle_dir.join("mask_decoder.onnx"), prefer_gpu)?;
        let (memory_encoder, dml2) = ctx.create_session(&bundle_dir.join("memory_encoder.onnx"), prefer_gpu)?;
        let (memory_attention, dml3) = ctx.create_session(&bundle_dir.join("memory_attention.onnx"), prefer_gpu)?;
        let (pointer_tpos, dml4) = ctx.create_session(&bundle_dir.join("pointer_tpos.onnx"), prefer_gpu)?;

        let directml_active = dml0 && dml1 && dml2 && dml3 && dml4;

        Ok(Self {
            vision_encoder,
            mask_decoder,
            memory_encoder,
            memory_attention,
            pointer_tpos,
            ctx,
            directml_active,
        })
    }

    /// Encode normalized 1024x1024 image tensor [1, 3, 1024, 1024].
    pub fn encode_image(&self, mut pixel_values: Vec<f32>) -> MaskResult<VisionFeatures> {
        if pixel_values.len() != 3 * 1024 * 1024 {
            return Err(MaskError::InvalidMatte("pixel_values must be 3x1024x1024".into()));
        }

        unsafe {
            let api = self.ctx.api;
            let shape = [1, 3, 1024, 1024];
            let in_val = api.create_tensor_f32(self.ctx.mem_info, &mut pixel_values, &shape)?;

            let in_name = CString::new("pixel_values").unwrap();
            let out_names = [
                CString::new("feats0").unwrap(),
                CString::new("feats1").unwrap(),
                CString::new("feats2").unwrap(),
                CString::new("feats2_no_mem").unwrap(),
                CString::new("vision_pos_embed").unwrap(),
            ];

            let in_names_p = [in_name.as_ptr()];
            let in_vals_p = [in_val as *const OrtValue];
            let out_names_p = [
                out_names[0].as_ptr(),
                out_names[1].as_ptr(),
                out_names[2].as_ptr(),
                out_names[3].as_ptr(),
                out_names[4].as_ptr(),
            ];
            let mut out_vals = [std::ptr::null_mut(); 5];

            api.run(self.vision_encoder.session, &in_names_p, &in_vals_p, &out_names_p, &mut out_vals)?;
            api.release_value(in_val);

            // Read output buffers
            let mut feats0 = vec![0.0f32; 1 * 32 * 256 * 256];
            let ptr0 = api.get_tensor_mutable_data_f32(out_vals[0])?;
            std::ptr::copy_nonoverlapping(ptr0, feats0.as_mut_ptr(), feats0.len());
            api.release_value(out_vals[0]);

            let mut feats1 = vec![0.0f32; 1 * 64 * 128 * 128];
            let ptr1 = api.get_tensor_mutable_data_f32(out_vals[1])?;
            std::ptr::copy_nonoverlapping(ptr1, feats1.as_mut_ptr(), feats1.len());
            api.release_value(out_vals[1]);

            let mut feats2 = vec![0.0f32; 1 * 256 * 64 * 64];
            let ptr2 = api.get_tensor_mutable_data_f32(out_vals[2])?;
            std::ptr::copy_nonoverlapping(ptr2, feats2.as_mut_ptr(), feats2.len());
            api.release_value(out_vals[2]);

            let mut feats2_no_mem = vec![0.0f32; 1 * 256 * 64 * 64];
            let ptr3 = api.get_tensor_mutable_data_f32(out_vals[3])?;
            std::ptr::copy_nonoverlapping(ptr3, feats2_no_mem.as_mut_ptr(), feats2_no_mem.len());
            api.release_value(out_vals[3]);

            let mut vision_pos_embed = vec![0.0f32; 1 * 256 * 64 * 64];
            let ptr4 = api.get_tensor_mutable_data_f32(out_vals[4])?;
            std::ptr::copy_nonoverlapping(ptr4, vision_pos_embed.as_mut_ptr(), vision_pos_embed.len());
            api.release_value(out_vals[4]);

            Ok(VisionFeatures {
                feats0,
                feats1,
                feats2,
                feats2_no_mem,
                vision_pos_embed,
            })
        }
    }

    /// Decode mask from prompt points (positive = 1, negative = 0) and conditioning features.
    pub fn decode_mask(
        &self,
        feats0: &[f32],
        feats1: &[f32],
        feats2_cond: &[f32],
        points: &[[f32; 2]],
        labels: &[i32],
    ) -> MaskResult<DecodedMask> {
        let n = points.len();
        if n == 0 || n != labels.len() {
            return Err(MaskError::InvalidMatte("Points and labels count mismatch".into()));
        }

        unsafe {
            let api = self.ctx.api;
            let mut f0 = feats0.to_vec();
            let mut f1 = feats1.to_vec();
            let mut f2 = feats2_cond.to_vec();

            let mut pts_flat = Vec::with_capacity(n * 2);
            for p in points {
                pts_flat.push(p[0]);
                pts_flat.push(p[1]);
            }
            let mut lbls = labels.to_vec();

            let val_f0 = api.create_tensor_f32(self.ctx.mem_info, &mut f0, &[1, 32, 256, 256])?;
            let val_f1 = api.create_tensor_f32(self.ctx.mem_info, &mut f1, &[1, 64, 128, 128])?;
            let val_f2 = api.create_tensor_f32(self.ctx.mem_info, &mut f2, &[1, 256, 64, 64])?;
            let val_pts = api.create_tensor_f32(self.ctx.mem_info, &mut pts_flat, &[1, 1, n as i64, 2])?;
            let val_lbls = api.create_tensor_i32(self.ctx.mem_info, &mut lbls, &[1, 1, n as i64])?;

            let in_names = [
                CString::new("feats0").unwrap(),
                CString::new("feats1").unwrap(),
                CString::new("feats2_cond").unwrap(),
                CString::new("input_points").unwrap(),
                CString::new("input_labels").unwrap(),
            ];
            let in_names_p = [in_names[0].as_ptr(), in_names[1].as_ptr(), in_names[2].as_ptr(), in_names[3].as_ptr(), in_names[4].as_ptr()];
            let in_vals_p = [val_f0 as *const OrtValue, val_f1 as *const OrtValue, val_f2 as *const OrtValue, val_pts as *const OrtValue, val_lbls as *const OrtValue];

            let out_names = [
                CString::new("low_res_mask").unwrap(),
                CString::new("high_res_mask").unwrap(),
                CString::new("iou").unwrap(),
                CString::new("object_score_logits").unwrap(),
                CString::new("object_pointer").unwrap(),
            ];
            let out_names_p = [out_names[0].as_ptr(), out_names[1].as_ptr(), out_names[2].as_ptr(), out_names[3].as_ptr(), out_names[4].as_ptr()];
            let mut out_vals = [std::ptr::null_mut(); 5];

            api.run(self.mask_decoder.session, &in_names_p, &in_vals_p, &out_names_p, &mut out_vals)?;

            api.release_value(val_f0);
            api.release_value(val_f1);
            api.release_value(val_f2);
            api.release_value(val_pts);
            api.release_value(val_lbls);

            let mut low_res = vec![0.0f32; 256 * 256];
            let p_low = api.get_tensor_mutable_data_f32(out_vals[0])?;
            std::ptr::copy_nonoverlapping(p_low, low_res.as_mut_ptr(), low_res.len());
            api.release_value(out_vals[0]);

            let mut high_res = vec![0.0f32; 1024 * 1024];
            let p_high = api.get_tensor_mutable_data_f32(out_vals[1])?;
            std::ptr::copy_nonoverlapping(p_high, high_res.as_mut_ptr(), high_res.len());
            api.release_value(out_vals[1]);

            let p_iou = api.get_tensor_mutable_data_f32(out_vals[2])?;
            let iou = *p_iou;
            api.release_value(out_vals[2]);

            let p_score = api.get_tensor_mutable_data_f32(out_vals[3])?;
            let object_score_logits = [*p_score];
            api.release_value(out_vals[3]);

            let mut ptr_buf = vec![0.0f32; 256];
            let p_ptr = api.get_tensor_mutable_data_f32(out_vals[4])?;
            std::ptr::copy_nonoverlapping(p_ptr, ptr_buf.as_mut_ptr(), ptr_buf.len());
            api.release_value(out_vals[4]);

            Ok(DecodedMask {
                high_res_mask: high_res,
                low_res_mask: low_res,
                iou,
                object_score_logits,
                object_pointer: ptr_buf,
            })
        }
    }

    /// Encode temporal memory features from reference high-res mask.
    pub fn encode_memory(
        &self,
        feats2: &[f32],
        high_res_mask: &[f32],
        score_logits: f32,
    ) -> MaskResult<(Vec<f32>, Vec<f32>)> {
        unsafe {
            let api = self.ctx.api;
            let mut f2 = feats2.to_vec();
            let mut h_mask = high_res_mask.to_vec();
            let mut score = [score_logits];
            let mut binarize = [1.0f32];

            let val_f2 = api.create_tensor_f32(self.ctx.mem_info, &mut f2, &[1, 256, 64, 64])?;
            let val_mask = api.create_tensor_f32(self.ctx.mem_info, &mut h_mask, &[1, 1, 1024, 1024])?;
            let val_score = api.create_tensor_f32(self.ctx.mem_info, &mut score, &[1, 1])?;
            let val_bin = api.create_tensor_f32(self.ctx.mem_info, &mut binarize, &[])?;

            let in_names = [
                CString::new("feats2").unwrap(),
                CString::new("high_res_mask").unwrap(),
                CString::new("object_score_logits").unwrap(),
                CString::new("binarize").unwrap(),
            ];
            let in_names_p = [in_names[0].as_ptr(), in_names[1].as_ptr(), in_names[2].as_ptr(), in_names[3].as_ptr()];
            let in_vals_p = [val_f2 as *const OrtValue, val_mask as *const OrtValue, val_score as *const OrtValue, val_bin as *const OrtValue];

            let out_names = [CString::new("memory_tokens").unwrap(), CString::new("memory_pos").unwrap()];
            let out_names_p = [out_names[0].as_ptr(), out_names[1].as_ptr()];
            let mut out_vals = [std::ptr::null_mut(); 2];

            api.run(self.memory_encoder.session, &in_names_p, &in_vals_p, &out_names_p, &mut out_vals)?;

            api.release_value(val_f2);
            api.release_value(val_mask);
            api.release_value(val_score);
            api.release_value(val_bin);

            let mut mem_tokens = vec![0.0f32; 4096 * 64];
            let p_tok = api.get_tensor_mutable_data_f32(out_vals[0])?;
            std::ptr::copy_nonoverlapping(p_tok, mem_tokens.as_mut_ptr(), mem_tokens.len());
            api.release_value(out_vals[0]);

            let mut mem_pos = vec![0.0f32; 4096 * 64];
            let p_pos = api.get_tensor_mutable_data_f32(out_vals[1])?;
            std::ptr::copy_nonoverlapping(p_pos, mem_pos.as_mut_ptr(), mem_pos.len());
            api.release_value(out_vals[1]);

            Ok((mem_tokens, mem_pos))
        }
    }

    /// Cross-attend current frame features against recurrent memory bank.
    pub fn memory_attention(
        &self,
        curr_feats_no_mem: &[f32],
        curr_pos_embed: &[f32],
        bank_memory: &[f32],
        bank_pos: &[f32],
    ) -> MaskResult<Vec<f32>> {
        let mem_len = bank_memory.len() / 64;
        unsafe {
            let api = self.ctx.api;
            // Transpose [1, 256, 64, 64] (C=256, T=4096) -> [4096, 1, 256] (T=4096, C=256)
            let mut f_curr = vec![0.0f32; 4096 * 256];
            for t in 0..4096 {
                for c in 0..256 {
                    f_curr[t * 256 + c] = curr_feats_no_mem[c * 4096 + t];
                }
            }
            let mut pos_curr = curr_pos_embed.to_vec();
            let mut b_mem = bank_memory.to_vec();
            let mut b_pos = bank_pos.to_vec();

            let val_f = api.create_tensor_f32(self.ctx.mem_info, &mut f_curr, &[4096, 1, 256])?;
            let val_p = api.create_tensor_f32(self.ctx.mem_info, &mut pos_curr, &[4096, 1, 256])?;
            let val_mem = api.create_tensor_f32(self.ctx.mem_info, &mut b_mem, &[mem_len as i64, 1, 64])?;
            let val_mpos = api.create_tensor_f32(self.ctx.mem_info, &mut b_pos, &[mem_len as i64, 1, 64])?;

            let in_names = [
                CString::new("current_vision_features").unwrap(),
                CString::new("current_vision_position_embeddings").unwrap(),
                CString::new("memory").unwrap(),
                CString::new("memory_pos").unwrap(),
            ];
            let in_names_p = [in_names[0].as_ptr(), in_names[1].as_ptr(), in_names[2].as_ptr(), in_names[3].as_ptr()];
            let in_vals_p = [val_f as *const OrtValue, val_p as *const OrtValue, val_mem as *const OrtValue, val_mpos as *const OrtValue];

            let out_names = [CString::new("conditioned_feats").unwrap()];
            let out_names_p = [out_names[0].as_ptr()];
            let mut out_vals = [std::ptr::null_mut(); 1];

            api.run(self.memory_attention.session, &in_names_p, &in_vals_p, &out_names_p, &mut out_vals)?;

            api.release_value(val_f);
            api.release_value(val_p);
            api.release_value(val_mem);
            api.release_value(val_mpos);

            let p_cond = api.get_tensor_mutable_data_f32(out_vals[0])?;
            // Transpose output from [4096, 1, 256] -> [1, 256, 64, 64]
            let mut cond_ch_first = vec![0.0f32; 1 * 256 * 64 * 64];
            for c in 0..256 {
                for t in 0..4096 {
                    cond_ch_first[c * 4096 + t] = *p_cond.add(t * 256 + c);
                }
            }
            api.release_value(out_vals[0]);

            Ok(cond_ch_first)
        }
    }

    /// Generate temporal positional encodings for object pointers.
    pub fn encode_pointer_tpos(&self, normalized_diffs: &[f32]) -> MaskResult<Vec<f32>> {
        let n = normalized_diffs.len();
        unsafe {
            let api = self.ctx.api;
            let mut diffs = normalized_diffs.to_vec();
            let val_in = api.create_tensor_f32(self.ctx.mem_info, &mut diffs, &[n as i64])?;

            let in_name = CString::new("normalized_diffs").unwrap();
            let in_names_p = [in_name.as_ptr()];
            let in_vals_p = [val_in as *const OrtValue];

            let out_name = CString::new("pointer_pos").unwrap();
            let out_names_p = [out_name.as_ptr()];
            let mut out_vals = [std::ptr::null_mut(); 1];

            api.run(self.pointer_tpos.session, &in_names_p, &in_vals_p, &out_names_p, &mut out_vals)?;
            api.release_value(val_in);

            let mut out = vec![0.0f32; n * 64];
            let p_out = api.get_tensor_mutable_data_f32(out_vals[0])?;
            std::ptr::copy_nonoverlapping(p_out, out.as_mut_ptr(), out.len());
            api.release_value(out_vals[0]);

            Ok(out)
        }
    }
}
