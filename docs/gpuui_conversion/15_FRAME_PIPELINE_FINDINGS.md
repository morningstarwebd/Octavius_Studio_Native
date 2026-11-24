# 15. Real frame pipeline findings

Date: 2026-11-23. Read-only research; no product frame source is wired yet.

## What actually exists

The desktop/Tauri process already has a complete, working GPU frame chain:

```
PreviewRing::take_latest*()                (preview_pipeline/ring.rs:478-541)
  → RenderedFrame { texture, device_generation }
  → preview_surface::present(&state, &frame) (preview_surface/mod.rs:246-281)
  → SurfacePresenter::present(&wgpu::Texture, Option<u64>)
                                             (gpu/surface.rs:149-167)
```

`RenderedFrame` (`renderer/src/types.rs:4-18`) already carries
`texture: Option<Arc<wgpu::Texture>>`, `before_texture`, and
`device_generation: Option<u64>`. The generation is a mandatory guard: the
presenter refuses a texture whose generation differs from its own device
(`gpu/surface.rs:35-37, 102, 115-118`). `GpuDevice` is a cloneable `Arc` over
one device, so the Tauri surface and the live render context share it via
`SharedGpuDevice` (`renderer/pipeline.rs:41-76, 204-247`) and
`AppState::shared_gpu_device` (`state/core.rs:229`).

The delivery worker already dispatches to the native surface at
`apps/desktop/src-tauri/src/preview_loop/delivery.rs:229-275`. There is **no**
frame-callback registration API and **no** texture-export command — a wgpu
texture cannot cross IPC. The live WebView path ships raw RGBA8 with a 72-byte
ORPV v2 header (`preview_identity.rs`), and on-demand stills use base64 PNG
(`commands/preview.rs:537-564`).

Caveat: cache-hit frames (`preview_loop/render.rs:516-526`) and the fast path
(`preview_pipeline/render.rs:397-411`) set `texture: None`. Only the generic GPU
path (`renderer/pipeline.rs:1127-1202`) produces a presentable texture.

## Why the GPUI app cannot simply reuse it

`apps/native-gpui` is a **separate process** with its own `GpuDevice`
(`video_surface.rs:217-228`). A texture created by the Tauri process cannot be
sampled by the GPUI presenter; the generation guard correctly rejects it. No
existing API transports a live wgpu texture across processes.

## Correct path when real frames are needed

Inside the desktop process, add the GPUI surface as a second sink at the
existing `delivery.rs:229-275` seam and call
`VideoSurfaceHost::present(frame.texture.as_deref().unwrap(), frame.device_generation)`.
No engine API needs to be invented or duplicated.

For the standalone GPUI process, the only in-process equivalent is to give the
GPUI app its own render worker: construct
`PreviewRenderContext::new_live_preview_shared(...)` (`scene/context.rs:250-258`),
render via `RenderPipeline::render_frame*` (`pipeline.rs:789-837`), then present
the resulting `(texture, device_generation)` on the surface's own device. This
requires adding `octavius-playback` + renderer dependencies and a real project
to render; with an empty project there is no frame to produce. It is deferred
until the UI behaviour cutover, not faked.

## Placement correction made this round

- GPUI `Window::window_bounds()` returns its origin in **logical** pixels
  (`platform/windows/window.rs:1276-1293`, `logical_point(...)`). It was
  incorrectly treated as device pixels, shifting the popup surface.
- Reverted to Win32 `ClientToScreen(parent_hwnd)` as the authoritative
  device-pixel origin. The debug frame is now aligned exactly over the
  Program Monitor: `verify/gpui-phase3-frame-aligned2.png`.
- `verify/capture-native.ps1` no longer calls `MoveTopLeftWithoutResize`;
  moving the parent HWND left the owned popup behind, which made captures show
  a false misalignment.
- Real limitation: the owned popup does not yet follow the parent when the
  user moves or resizes the GPUI window. Fix with a move/resize sync before
  production.

## Eight states

- Implemented: researched pipeline; corrected origin source; capture fixed.
- Unit-tested: 25/25.
- Contract-tested: not applicable to research.
- Integration-tested: real frame not wired.
- E2E-tested: not implemented.
- Independently audited: not implemented.
- Deferred: real frame sink, window-move sync, Fill compose pass.
- Not implemented: Phases 4-6.
