# 4. Native video surface integration design

**[P]** Design proposal. Every referenced existing type is **[V]** in the repo;
the integration itself is not implemented.

## 4.1 Why a separate surface is required

**[V]** Published `gpui 0.2.2` exposes no public GPU texture presentation API,
no `wgpu` dependency, and `SurfaceSource` is an empty public enum (see `03_...`).
**[V]** The repo already has a measured, working native presentation path:
`ner_gpu::SurfacePresenter` over a Win32 child HWND with a wgpu swapchain.

**[D]** The Program Monitor therefore uses a **native child surface** positioned
by GPUI layout. GPUI renders all UI chrome and overlays; the child surface
renders only video pixels. This is the "clearly defined integration boundary"
required by the directive.

## 4.2 Reused components (unchanged)

| Existing item | Path | Role |
|---|---|---|
| `SurfacePresenter` | `rust/export/crates/gpu/src/surface.rs` | `new(hwnd, device, w, h)`, `resize`, `present(&Texture, generation)`, `is_lost`, `generation` |
| `GpuDevice` / shared device | `rust/export/crates/gpu/src/` | one warm process device, reused |
| `create_child` / `set_bounds` / `set_visible` / `destroy` | `apps/desktop/src-tauri/src/preview_surface/win32.rs` | child HWND lifecycle |
| `region::plan(CssRect, scale, viewport, offset)` | `apps/desktop/src-tauri/src/browser/region.rs` | CSS → physical pixel mapping (DPI) |
| fail-closed state + generation guard | `apps/desktop/src-tauri/src/preview_surface/mod.rs` | sticky failure, device mismatch handling |

**[V]** Existing error model: `SurfacePresentError::{InvalidHandle, UnsupportedSurface,
NoConfig, NoTexture, DeviceMismatch, DeviceLost, SurfaceLost, Gpu}` and
`PresentResult::{Presented, Skipped}`.

## 4.3 Integration boundary (new code in `apps/native-gpui/src/video_surface/`)

```
GPUI ProgramMonitor view
  -> measures its content rectangle in logical px (GPUI layout)
  -> VideoSurfaceHost::set_bounds(rect, scale_factor)
       -> child HWND: CreateWindowExW / MoveWindow / ShowWindow
       -> SurfacePresenter::resize(physical_w, physical_h)
  -> engine frame callback supplies (wgpu::Texture, device_generation)
       -> presenter.present(texture, Some(generation))
       -> any error => sticky deactivate; GPUI draws placeholder instead
  -> overlays (safe margins, grid, timecode, transform handles) remain GPUI
     elements drawn above the child surface
```

**[U] R1:** How to obtain the GPUI top-level window HWND from gpui 0.2.2 is not
yet verified. Phase 2 must inspect published gpui's `Window`/`WindowHandle` for a
raw handle; if none is public, use Win32 window enumeration keyed by the title
set in `TitlebarOptions` (verified field) and parent the child HWND with
`SetParent`. This is an investigation gate, not an assumption.

## 4.4 Frame pipeline and lifetime

1. Decode/evaluate on engine threads via `ner-decoder` + `ner-evaluation` +
   `ner-renderer` into a wgpu texture on the shared device (existing path).
2. Transfer ownership as `(Texture, device_generation)`; no RGBA readback.
3. Present on the UI thread inside the child surface with `SurfacePresenter`.
4. Validate `device_generation` before present; skip on mismatch; never panic.
5. On any present error: set sticky `failed`, hide child surface, notify GPUI,
   fall back to the GPUI placeholder until an explicit re-attach succeeds.

**[D]** No CPU copies in the normal path. No video decode or texture creation
on the UI thread.

## 4.5 Presentation modes

| Mode | Rule |
|---|---|
| Fit | `scale = min(surface_w/tex_w, surface_h/tex_h)`, centered |
| Fill | `scale = max(...)`, centered, crop outside the surface |
| Native | 1 texture px = 1 logical px, centered, scrollbars when larger |
| Zoom / pan | applied as an offset+scale transform to the dest rectangle; clamped |
| Safe margins | GPUI overlay rects computed from the same dest rectangle |
| Aspect ratio | always derived from texture dimensions, never from the window |

**[P]** All mode math lives in a pure Rust module with unit tests; it is shared
by the overlay renderer and the surface placement so they cannot drift.

## 4.6 Frame synchronization and scrubbing

- **[V]** The engine already owns the playback clock (`octavius-playback`
  `Engine`, `pcm_ring`, `frame_cache`) and transport commands.
- **[P]** UI sends typed seek/step commands; the engine returns the frame whose
  presentation timestamp covers the requested time. No UI-side frame guessing.
- **[P]** Frame-accurate scrubbing uses step-frame commands plus a render
  generation counter; a superseded frame is discarded without present.
- **[D]** Do not drive presentation from GPUI's frame cadence. GPUI draws UI at
  its own rate; video presents from the engine's frame ready signal.

## 4.7 Separation of pipelines

```
UI        : GPUI Render tree -> DirectWrite/D3D11 (GPUI's own renderer)
Video     : decoder -> evaluator -> renderer -> wgpu texture -> SurfacePresenter
Export    : ner-runtime -> ner-encoder -> ner-muxer (file output)
```

**[D]** No code path may substitute one for another to simplify integration.
