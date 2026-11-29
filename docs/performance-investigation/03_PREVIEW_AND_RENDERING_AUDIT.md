# 03 — Preview and Rendering Audit

## Findings

### PREV-001 — Double GPU-CPU-GPU Roundtrip by Default (`preview_surface` Disabled)
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: Critical | **Classification**: CPU/GPU synchronization / IPC overhead / Memory bandwidth
- **Source**:
  - `apps/desktop/src-tauri/src/preview_surface/mod.rs:25-36` (`SURFACE_ENV` opt-in, `ACTIVE = false` by default)
  - `apps/desktop/src-tauri/src/preview_loop/render.rs:88, 139-142` (`set_readback_enabled(!crate::preview_surface::active())`)
  - `apps/desktop/src-tauri/src/frame_stream.rs:209-222` (`Vec<u8>` alloc + `memcpy` + `Channel::send`)
  - `apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx:289` (`r.upload(...)`)
- **Technical Cause**: Because `OCTAVIUS_NATIVE_PREVIEW_SURFACE` is opt-in, every live frame is: (1) rendered on wgpu GPU, (2) read back synchronously via `ReadbackRing` + `map_async` + `Maintain::Poll` spin-sleep to CPU `Vec<u8>`, (3) copied into a new `Vec<u8>` with 72-byte ORPV v2 header, (4) sent over Tauri IPC `Channel` to WebView2, (5) uploaded back to GPU via `device.queue.writeTexture` (or WebGL2 `texSubImage2D`) in `WebGPUPreviewCanvas`.
- **Impact**: High CPU/memory-bandwidth overhead and pipeline latency even on clean 1080p/4K playback.
- **Correction**: Stabilize and graduate `preview_surface` (direct wgpu swapchain / DXGI zero-copy presentation) or shared-memory/DMA-BUF/DXGI handle presentation.

### PREV-002 — Per-Frame `octavius_preview_ack` IPC Round-Trip on Every Admitted Live Frame
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: Medium | **Classification**: IPC overhead
- **Source**: `apps/editor-ui/src/features/editor/player/webgpu-preview-canvas.tsx:299-314`
- **Technical Cause**: Every admitted frame on the canvas fires an `internals.invoke("octavius_preview_ack", { contextId, sequence })` IPC call back to Rust (30-60 IPC invocations/sec during playback).
- **Correction**: Batch or throttle acks, or only ack on state transitions / first-frame / still-presentation boundaries.

### PREV-003 — `paused_preview_context` Mutex Serializes Scrub/Still Renders & Forces CPU Readback
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: Medium | **Classification**: Lock contention / CPU-GPU sync
- **Source**: `apps/desktop/src-tauri/src/state/render.rs:317, 481`
- **Technical Cause**: `render_frame_with_app` locks `self.paused_preview_context.lock()` across the entire `render_frame_cancellable` call and forces `wants_cpu_pixels = true`, falling back to `encode_rgba_to_png` + `base64` if `frame_stream` is detached/dead.

### PREV-004 — `scale_rgba_to` Uses Scalar Nearest-Neighbor Loop on CPU
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: Medium | **Classification**: CPU bottleneck
- **Source**: `rust/engine/crates/octavius-playback/src/scene/rendering.rs:347-379`
- **Technical Cause**: `fast_path.rs` and `scale_rgba_cancellable` scale decoded frames on CPU pixel-by-pixel with a scalar nested `for y / for x` loop (`copy_from_slice` per pixel). For 4K->1080p at 60fps, this burns significant single-thread CPU time.
- **Correction**: Perform scaling on the GPU (bilinear/lanczos shader) or via SIMD/libyuv.
