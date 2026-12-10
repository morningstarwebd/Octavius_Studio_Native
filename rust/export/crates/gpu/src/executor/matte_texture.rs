//! Resolve mask matte inputs and upload their frames as GPU textures.
//!
//! Resolution happens once per mask stack, before any bind group or pass is
//! created, so a missing/invalid frame fails the execute call instead of
//! degrading into a different mask mid-frame.

use std::sync::Arc;

use anyhow::{Context, Result};
use ner_mask_intel::{MatteFormat, MatteFrame};
use ner_render_graph::types::MaskParams;

use super::*;

/// GPU-side matte selection for one mask entry.
pub(crate) struct MatteBinding {
    /// 0 = geometry SDF, 1 = sampled texture, 2 = constant 0, 3 = constant 1.
    pub mode: f32,
    /// `MatteAlpha::index()` (1 = coverage, 2 = inverted).
    pub alpha: f32,
    pub texture: Option<Arc<wgpu::Texture>>,
}

impl RenderGraphExecutor {
    pub(crate) fn resolve_matte_bindings(
        &mut self,
        masks: &[MaskParams],
    ) -> Result<Vec<MatteBinding>> {
        let mut bindings = Vec::with_capacity(masks.len());
        for mask in masks {
            let binding = match &mask.matte {
                Some(input) => {
                    let refine = ner_mask_intel::MatteRefine::from_norms(
                        mask.feather_norm,
                        mask.expansion_norm,
                    );
                    let resolved = input
                        .resolve(self.matte_provider.as_deref(), refine)
                        .with_context(|| format!("mask matte set '{}'", input.set_id))?;
                    let alpha = input.alpha.index() as f32;
                    match resolved.frame() {
                        Some(frame) => {
                            let key = MatteTextureKey {
                                set_id: input.set_id.clone(),
                                pts_us: input.pts.micros(),
                                format: match frame.format {
                                    MatteFormat::R8Unorm => 1,
                                    MatteFormat::R16Float => 2,
                                },
                                width: frame.width,
                                height: frame.height,
                                // Two entries can sample one frame differently.
                                refine: refine.cache_key(),
                            };
                            let texture = match self.matte_textures.get(&key) {
                                Some(existing) => Arc::clone(existing),
                                None => {
                                    let uploaded = Arc::new(self.upload_matte(frame)?);
                                    self.matte_textures.insert(key, Arc::clone(&uploaded));
                                    uploaded
                                }
                            };
                            MatteBinding {
                                mode: 1.0,
                                alpha,
                                texture: Some(texture),
                            }
                        }
                        None => {
                            let value = resolved.sample(0.0, 0.0);
                            MatteBinding {
                                mode: if value < 0.5 { 2.0 } else { 3.0 },
                                alpha,
                                texture: None,
                            }
                        }
                    }
                }
                None => MatteBinding {
                    mode: 0.0,
                    alpha: 1.0,
                    texture: None,
                },
            };
            bindings.push(binding);
        }
        Ok(bindings)
    }

    fn upload_matte(&self, frame: &MatteFrame) -> Result<wgpu::Texture> {
        let format = match frame.format {
            MatteFormat::R8Unorm => wgpu::TextureFormat::R8Unorm,
            MatteFormat::R16Float => wgpu::TextureFormat::R16Float,
        };
        let texture = self.device.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("matte_frame"),
            size: wgpu::Extent3d {
                width: frame.width,
                height: frame.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let row_bytes = frame.width as usize * frame.format.bytes_per_px();
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
        let padded_row = row_bytes.div_ceil(align) * align;
        let (data, bytes_per_row) = if padded_row == row_bytes {
            (std::borrow::Cow::Borrowed(frame.data.as_slice()), row_bytes)
        } else {
            // Fallible allocation: an infallible `vec!` here aborts the
            // process under commit exhaustion. Failing the upload fails the
            // frame (Err) instead — never a silently wrong matte.
            let needed = padded_row.checked_mul(frame.height as usize).ok_or_else(|| {
                ner_protocol::resource_pressure::record_allocation_pressure(
                    ner_protocol::resource_pressure::AllocationPressure {
                        tag: "gpu_matte_upload",
                        requested_bytes: usize::MAX,
                    },
                );
                anyhow::anyhow!("checked size overflow in matte upload padding")
            })?;
            let mut padded =
                ner_protocol::resource_pressure::try_zeroed_bytes("gpu_matte_upload", needed)
                    .map_err(|p| {
                        anyhow::anyhow!(
                            "allocation pressure allocating matte padding ({} bytes)",
                            p.requested_bytes
                        )
                    })?;
            for (row, dst) in padded.chunks_mut(padded_row).enumerate() {
                let start = row * row_bytes;
                dst[..row_bytes].copy_from_slice(&frame.data[start..start + row_bytes]);
            }
            (std::borrow::Cow::Owned(padded), padded_row)
        };

        self.device.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &data,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row as u32),
                rows_per_image: Some(frame.height),
            },
            wgpu::Extent3d {
                width: frame.width,
                height: frame.height,
                depth_or_array_layers: 1,
            },
        );
        Ok(texture)
    }
}
