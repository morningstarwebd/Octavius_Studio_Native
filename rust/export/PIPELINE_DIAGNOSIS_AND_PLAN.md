# Pipeline Diagnosis & Implementation Plan

---

## Native Renderer Contract

Every node must satisfy:

```
Input Texture
        │
        ▼
GPU Operation
        │
        ▼
Output Texture
```

Every node must guarantee:

- output texture exists
- output dimensions are correct
- output color space is known
- output alpha is valid
- output can be sampled by the next node

No exceptions. This is the foundation of the entire renderer.

---

## Architecture

```
                Browser
           (Single Editor)

Timeline
Effects
Transitions
Captions
Animations

        │
        ▼

 Immutable Scene Snapshot

        │
        ▼

 Native Render Graph

Media
  │
Transform
  │
Effects
  │
Composite
  │
Output

        │
        ▼

 Hardware Encoder

        │
        ▼

 MP4
```

The browser is the **only editing engine**. The native runtime is the **only rendering engine**. No editor logic, no timeline state, no animation logic in the native runtime. The renderer contract is pure: Texture + Parameters → Texture.

---

## Track A — Engine (Rendering Correctness)

One goal: **produce correct pixels.**

```
Scene → RenderGraph → Media → Transform → Effects → Composite → Output
```

Nothing else matters until this track is green.

---

## Track B — Infrastructure

```
Protocol, WebSocket, Diagnostics, Logging, Tests, Performance,
Capability Registry, Color metadata
```

Important but must never block Track A.

---

## Today's Target — One Line Only

```
Media Texture → Transform → Correct Texture
```

If this doesn't work, nothing above it matters. Everything else is frozen.

---

## Frozen Until Milestone 1 Is Green

Do not touch until plain video exports correctly:

- HSL blend modes
- Captions / text rendering
- Protocol cleanup
- Parity metrics
- SSIM / PSNR
- Timing / A-V sync
- Diagnostics JSON
- Performance optimization

These are quality work. You have a rendering correctness issue first.

---

## Milestones

### Milestone 1 — Renderer Correctness (CURRENT FOCUS)

```
Media → Transform → Effects → Composite → Output
```

**Goal:** Plain video exports correctly.

### Milestone 2 — Visual Parity

```
Brightness → Contrast → Saturation → Opacity → Blur → Masks → Transitions
```

**Goal:** Matches preview.

### Milestone 3 — Advanced Rendering

```
Captions → Typography → Blend Modes → Nested Compositions → Masks
```

### Milestone 4 — Quality

```
Color → HDR → Color Space → Audio Sync → Frame Timing
```

### Milestone 5 — Optimization

```
Pooling → Caching → Parallel Recording → GPU Scheduling → Encoder Performance
```

---

## Phase 1: Diagnose Current Pipeline (CPU RGBA → GPU Texture → Transform)

### 1.1 Identify the upload path
- File: `native-export-runtime/crates/gpu/src/executor.rs` — `execute()` method
- Trace: How RGBA pixels from frame providers enter the GPU pipeline
- Key functions: `decode_and_upload`, `create_render_target`, `queue.write_texture`

### 1.2 Identify the transform pipeline entry
- File: `native-export-runtime/crates/gpu/src/executor.rs` — transform pipeline initialization
- Trace: How the Transform RenderNode feeds into the compositing pipeline
- Key shader: `TRANSFORM_FRAGMENT` in `shaders.rs` — affine transform with UV mapping

### 1.3 Diagnostic findings to document
- Whether `frame.data.len() == w * h * 4` is validated before `write_texture`
- Whether the texture format (`Rgba8Unorm` vs `Rgba8UnormSrgb`) matches the shader expectations
- Whether the `ImageDataLayout` rows_per_image parameter is correct
- Whether the transform shader correctly maps output pixels back to source UVs

### 1.4 Files to verify
- `native-export-runtime/crates/render-graph/src/render_pass.rs` — likely empty placeholder
- `video-editor/src/features/editor/render/shared/snapshot.ts` — likely empty placeholder
- `video-editor/src/features/editor/render/export-v2/progress.ts` — likely empty placeholder

---

## Phase 2: Media Upload Hardening (P0 — Track A)

### 2.1 Add dimension assertion in decode_and_upload
- File: `native-export-runtime/crates/gpu/src/executor.rs`
- Add: `assert_eq!(frame.data.len(), w * h * 4)` before `write_texture` in Path B (normal size match)
- Path A (dimension mismatch fallback) already has validation; ensure Path B does too

### 2.2 Add GPU readback verification
- Use existing EXPORT_DIAG infrastructure
- After `write_texture`, read back a small region and verify RGBA values match input
- Log mismatch details (node name, frame index, pixel coordinates, expected vs actual)

### 2.3 Validate texture format alignment
- Confirm `Rgba8UnormSrgb` format in `create_render_target()` matches what the transform shader expects
- If shader operates in linear space, consider whether `Rgba8Unorm` is more appropriate to avoid implicit sRGB-to-linear conversion on texture sample

---

## Phase 3: Transform Pipeline Verification (P0 — Track A)

### 3.1 Verify uniform buffer layout
- File: `native-export-runtime/crates/gpu/src/executor.rs` — `render_transform()`
- The `[f32; 22]` uniform buffer has explicit padding zeros for 16-byte vec4 alignment
- Verify the shader reads match the buffer layout exactly (offset by 16-byte boundaries)

### 3.2 Add diagnostic readbacks for transform
- After transform pass, read back the output texture and log:
  - Min/max pixel values
  - Average RGBA
  - Non-finite pixel count (NaN/Inf from rotation or scale edge cases)

### 3.3 Shader edge cases
- Test transform with: scale=0, rotation=0, flip_x/flip_y, anchor at corners
- Verify no texture sampling outside bounds (UV clamping behavior)
- Verify `source_size` uniform correctly handles the aspect ratio

---

## Phase 4: Effect & Composite Pipeline (Track A — Milestone 1 Completion)

### 4.1 Verify effect stack pipeline
- File: `native-export-runtime/crates/gpu/src/executor.rs` — `render_effect_stack()`
- Confirm each effect produces valid RGBA output before passing to next node
- Add per-effect diagnostic readbacks

### 4.2 Verify composite pipeline
- File: `native-export-runtime/crates/gpu/src/shaders.rs` — `COMPOSITE_FRAGMENT`
- Confirm double-buffering (accum/accum2 swap) works correctly
- Verify alpha blending: `ALPHA_BLENDING` on render pipeline may double-apply alpha for Normal blend mode (src-alpha already encodes premultiplied alpha)
- Test each of the 16 blend modes with known inputs

### 4.3 Verify output node
- Confirm `Output` node correctly resolves the final texture for encoding
- Verify dimensions match the export settings (width/height from ExportSettings)

---

## Phase 5: Protocol Alignment (Track B — Do Not Block Track A)

### 5.1 Fix message type mismatch
- File: `native-export-runtime/adapter-example.ts` — uses `type: "handshake.response"` but Rust protocol sends `type: "hello_ok"` (ServerMessage::HelloOk is tagged with `"hello_ok"` via `#[serde(tag = "type", rename_all = "snake_case")]`)
- File: `video-editor/src/features/editor/render/native-export-adapter.ts` — same bug
- Fix: Change `"handshake.response"` → `"hello_ok"` in both files

### 5.2 Fix export_settings field placement
- File: `native-export-runtime/adapter-example.ts` — places `output_path` inside `export_settings` but Rust `ExportSettings` struct has no `output_path` field; it belongs at the top level of `ExportSubmit`
- File: `video-editor/src/features/editor/render/shared/protocol.ts` — `ExportSubmit` interface has no `output_path` field
- Fix: Move `output_path` to top level of the submitted message, add it to `ExportSubmit` interface in protocol.ts

### 5.3 Fix RuntimeStatus type mismatch
- File: `video-editor/src/features/editor/render/shared/protocol.ts` — TS type `{ degraded: { reason: string } }` doesn't match Rust serialized form `{"state": "degraded", "reason": "..."}` (tagged enum)
- Fix: Update TS `RuntimeStatus` type to use tagged union matching Rust's serde output: `{ state: "degraded"; reason: string }` | `{ state: "unavailable"; reason: string }`

### 5.4 Add ColorRange to protocol.ts
- File: `video-editor/src/features/editor/render/shared/protocol.ts` — missing `ColorRange` type and `color_range` in `ExportSettings`
- Fix: Add `ColorRange` type (`"full" | "limited"`), add `color_range: ColorRange` to `ExportSettings` interface

---

## Phase 6: Color Space & Advanced Rendering (Track A — Milestones 2–3)

### 6.1 Wire ColorSpace through the pipeline
- File: `native-export-runtime/crates/render-graph/src/types.rs` — `ColorSpace` enum (Srgb/Linear) exists but is not fully wired
- File: `native-export-runtime/crates/gpu/src/executor.rs` — ensure `color_space` from RenderGraph is passed to shader uniform/constants
- File: `video-editor/src/features/editor/render/shared/protocol.ts` — add color space field to export settings

### 6.2 GPU text rendering
- File: `native-export-runtime/crates/render-graph/src/types.rs` — `RenderNode::Text` variant exists with `WordLayout` and `TypographyStyle`
- Implement GPU text rendering (ab_glyph or similar) so text nodes produce RGBA textures like all other nodes
- Ensure text nodes flow through the same pipeline (produce RGBA → composite → output)

### 6.3 HSL blend mode GPU support
- File: `native-export-runtime/crates/gpu/src/shaders.rs` — `COMPOSITE_FRAGMENT` has 11 blend modes but HSL modes (hue, saturation, color, luminosity) fall back to CPU
- Port HSL blend modes to WGSL in the composite fragment shader
- Update capability registry to allow HSL modes on GPU

---

## Phase 7: Quality Infrastructure (Track B — Milestone 4)

### 7.1 Enhance EXPORT_DIAG framework
- File: `native-export-runtime/crates/gpu/src/executor.rs` — existing diagnostic logging
- Add per-node readback probes with checksums (SHA-256 of RGBA buffer)
- Add min/max pixel value logging per node output
- Add frame-by-frame timing per pipeline stage

### 7.2 Export diagnostics JSON output
- Add a diagnostics JSON blob to each export session containing: per-node checksums, per-stage timing, color space metadata, frame dimensions, blend modes used, effect parameters

### 7.3 Render graph validation
- File: `native-export-runtime/crates/render-graph/src/builder.rs` — add pre-execution validation
- Validate: no cycles, no missing inputs, no invalid node references, no dangling textures, all dimensions > 0, all blend modes supported

---

## Phase 8: Parity Testing & Optimization (Track B — Milestones 4–5)

### 8.1 Parity test harness
- File: `native-export-runtime/tests/` — extend existing test infrastructure
- Add per-effect comparison tests (apply same effect in preview + export, compare pixel output)
- Add per-blend-mode comparison tests
- Add per-transform comparison tests
- Add text/caption rendering comparison tests

### 8.2 A/V sync validation
- Extend E2E export tests with per-frame audio timestamp validation
- Measure A/V sync drift over 60+ second exports
- Target: drift < 1ms

### 8.3 Color accuracy comparison
- Add SNR, MSE, PSNR metrics in linear color space
- Target: MSE = 0, SSIM >= 0.999, PSNR >= 60dB for all parity comparisons

### 8.4 Asset determinism
- Export same project twice, verify identical SHA-256 output
- Test with various asset types (video, image, audio, fonts)

### 8.5 Performance optimization
- Texture pooling and caching
- Parallel render pass recording
- GPU scheduling optimizations
- Encoder performance tuning

---

## Key Files Reference

### Rust Native Runtime
| File | Purpose |
|------|---------|
| `native-export-runtime/crates/gpu/src/executor.rs` | Main render graph executor — pipeline stages, GPU upload, transform, composite, effects |
| `native-export-runtime/crates/gpu/src/shaders.rs` | All WGSL shader strings (copy, transform, dissolve, composite, effects) |
| `native-export-runtime/crates/render-graph/src/types.rs` | RenderGraph struct, RenderNode enum (12 variants), ColorSpace, AlphaMode |
| `native-export-runtime/crates/render-graph/src/builder.rs` | RenderGraphBuilder — constructs DAG from EvaluatedFrame |
| `native-export-runtime/crates/protocol/src/messages.rs` | Protocol types — ClientMessage, ServerMessage, ExportSettings, ColorRange, ExportError |
| `native-export-runtime/crates/protocol/src/snapshot.rs` | ExportSnapshot struct with version, tracks, clips, transitions, keyframes |
| `native-export-runtime/crates/protocol/src/lib.rs` | Protocol crate module declarations |
| `native-export-runtime/crates/gpu/src/device.rs` | GPU device initialization |
| `native-export-runtime/crates/gpu/src/texture.rs` | Texture management |
| `native-export-runtime/crates/gpu/src/shader_cache.rs` | Shader compilation and caching |
| `native-export-runtime/crates/evaluation/src/types.rs` | EvaluatedFrame and related evaluation types |

### TypeScript Browser Side
| File | Purpose |
|------|---------|
| `video-editor/src/features/editor/render/shared/protocol.ts` | TS protocol constants mirroring Rust — has bugs (message type, RuntimeStatus, missing ColorRange) |
| `video-editor/src/features/editor/render/shared/renderer-contract.ts` | Renderer contract interface |
| `video-editor/src/features/editor/render/shared/renderer-interface.ts` | Renderer interface definition |
| `video-editor/src/features/editor/render/shared/preview-evaluation.ts` | Preview evaluation logic |
| `video-editor/src/features/editor/render/shared/render-context.ts` | Render context types |
| `video-editor/src/features/editor/render/shared/evaluated-scene.ts` | Evaluated scene types |
| `video-editor/src/features/editor/render/native-export-adapter.ts` | Native export adapter — has message type bug |
| `video-editor/src/features/editor/render/export-v2/render-session.tsx` | New v2 render session |
| `video-editor/src/features/editor/render/export-v2/frame-renderer.ts` | New v2 frame renderer |
| `video-editor/src/features/editor/render/export-v2/export-session.ts` | New v2 export session |
| `video-editor/src/features/editor/render/export-v2/render-target.ts` | Render target abstraction |
| `video-editor/src/features/editor/render/export-v2/render-target-pool.ts` | Render target pooling |
| `video-editor/src/features/editor/hooks/use-native-runtime.ts` | Hook for native runtime communication |
| `native-export-runtime/adapter-example.ts` | Example integration — has message type and field placement bugs |

## Verification

1. Run `cargo test` in `native-export-runtime/` to verify Rust changes
2. Run TypeScript type-check: `npx tsc --noEmit` in `video-editor/`
3. Run existing E2E export tests
4. For parity tests: render a known test pattern (solid colors + effects) in both preview and export, compare pixel output with SSIM/MSE/PSNR metrics
5. Verify protocol alignment by running a test export and checking WebSocket message types match between TS client and Rust server
