# 11 — Native Rust and GPU Resource Audit

## Findings

### GPU-001 — Per-Frame `wgpu::Texture` Allocation & Destruction (Zero Texture Pooling)
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: High | **Classification**: GPU / Memory allocation / Resource churn
- **Source**:
  - `rust/export/crates/gpu/src/executor/passes.rs:15-54` (`create_render_target`)
  - `rust/export/crates/gpu/src/executor/media.rs:477-486` (`decode_and_upload`)
  - `rust/export/crates/gpu/src/executor/core.rs:234-247` (`outputs: HashMap<String, Arc<wgpu::Texture>>`)
- **Technical Cause**: Every `Media` node, `Transform` node, `EffectStack` node, `Composite` node, and `Output` node in `RenderGraphExecutor::execute_to_textures` allocates fresh `wgpu::Texture` + `wgpu::TextureView` objects via `device.create_texture(...)` and drops them at the end of the frame. There is no transient render-target pool or media upload texture reuse.
- **Impact**: Driver-level VRAM allocation/deallocation churn on every frame, risking frame-time spikes and GPU memory fragmentation during 30-60fps playback.
- **Correction**: Implement a size/format-keyed transient `TexturePool` inside `RenderGraphExecutor` (reusing textures across nodes and frames).

### GPU-002 — Separate `CommandEncoder` and `queue.submit()` Per Render Pass
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: High | **Classification**: GPU submission-bound / CPU overhead
- **Source**: `rust/export/crates/gpu/src/executor/passes.rs:164-206` (`run_fullscreen_pass`), `560-588` (`create_blank_texture`)
- **Technical Cause**: `run_fullscreen_pass` creates a new `CommandEncoder`, encodes a single render pass, and immediately calls `self.device.queue.submit(Some(encoder.finish()))`. A multi-node graph (Media -> Transform -> EffectStack -> Composite -> Grading -> Output) performs 5-10+ separate `queue.submit()` calls per frame instead of batching all passes for a frame into one `CommandEncoder` and one `queue.submit()`.
- **Correction**: Thread a single frame-level `&mut wgpu::CommandEncoder` through `execute_node` and submit once per frame (before readback or present).

### GPU-003 — Synchronous `readback_texture` Poll-Sleep Loop
- **Status**: CONFIRMED BOTTLENECK (cross-ref `PREV-001`)
- **Source**: `rust/export/crates/gpu/src/executor/passes.rs:591-725`
- **Technical Cause**: `readback_texture` submits a `copy_texture_to_buffer`, calls `map_async`, and blocks the render thread in a `device.poll(Maintain::Poll)` + `thread::sleep(50us..5ms)` loop until the GPU finishes all work. (Note: `ReadbackRing` in `readback_ring.rs` properly pools the `wgpu::Buffer`s, which avoids buffer allocation churn, but the CPU/GPU sync stall remains whenever `preview_surface` is inactive.)

### GPU-004 — `write_texture_aligned` Allocates a Full Padded `Vec<u8>` When Width Is Not 64px-Aligned
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: Low-Medium | **Classification**: Memory allocation / Memory bandwidth
- **Source**: `rust/export/crates/gpu/src/executor/passes.rs:63-116`
- **Technical Cause**: When `width * 4` is not a multiple of 256 bytes (`COPY_BYTES_PER_ROW_ALIGNMENT`), `write_texture_aligned` allocates `vec![0u8; (padded_row_bytes * height) as usize]` and copies every row on CPU before `queue.write_texture`.
- **Correction**: Reuse a scratch staging buffer on `RenderGraphExecutor` instead of allocating a fresh `Vec<u8>` per upload.
