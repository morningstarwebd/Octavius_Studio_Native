# 1. Revised GPUI architecture

## 1.1 Verified starting point

- **[V]** No `gpui` or `rune` dependency exists in any `Cargo.toml`/`Cargo.lock`
  in this repository (full-tree search, branch `GPUI_conversion`).
- **[V]** The current native shell is `apps/desktop/src-tauri` (`octavius-tauri-shell`,
  Tauri 2.11.5 locked, its own `[workspace]`). Root `Cargo.toml` is empty.
- **[V]** The authoritative state is `octavius_app::Store` in
  `rust/engine/crates/octavius-app/src/dispatch.rs`, held as
  `AppState.store: Mutex<Store>` in `apps/desktop/src-tauri/src/state/core.rs`.
- **[V]** 249 `octavius_*` Tauri commands are registered in
  `apps/desktop/src-tauri/src/app.rs` (`tauri::generate_handler!`).
- **[V]** The proven video presentation path is a Win32 child window plus
  `ner_gpu::SurfacePresenter` (`rust/export/crates/gpu/src/surface.rs`), driven
  from `apps/desktop/src-tauri/src/preview_surface/`.
- **[V]** `gpui 0.2.2` has **no public GPU-texture presentation API** and **no
  public screenshot/offscreen API** (see `03_...`). Therefore a separate native
  surface is mandatory, not optional.

## 1.2 Target layering

```
apps/native-gpui/                      NEW — standalone GPUI workspace
  src/main.rs                          Application::new().run(...)
  src/app.rs                           window + workspace routing
  src/design_tokens.rs                 translated React tokens (single owner)
  src/shell/                           navbar, menu bar, rails, status
  src/workspaces/                      edit | color | audio | agenting
  src/panels/                          monitor, timeline, inspector, mixer, ...
  src/bridge/                          typed commands -> engine, observations
  src/video_surface/                   child-HWND host (integration boundary)
  src/input/                           actions, keybindings, focus
  tests/                               token + geometry + state invariants

rust/engine + rust/export              UNCHANGED — existing engines, reused
  octavius-core / octavius-app / octavius-playback / octavius-audio-*
  ner-decoder / ner-evaluation / ner-renderer / ner-gpu / ner-audio / ...

apps/desktop/src-tauri                 FROZEN during migration; fallback + reference

apps/editor-ui                         READ-ONLY reference until cutover
```

## 1.3 Responsibility boundaries

| Layer | Owns | Must not own |
|---|---|---|
| GPUI views (`shell`, `workspaces`, `panels`) | presentation, focus, layout, invalidation | domain validation, DSP, decode, file I/O |
| `bridge` | typed command dispatch, subscriptions, DTO conversion | authoritative state copies |
| `octavius_app::Store` | canonical project/history/clipboard state | rendering |
| `octavius-playback` | transport clock, audio/frame pumping | UI layout |
| `ner-*` engines | decode, evaluate, render, encode, DSP | UI events |
| `video_surface` | native HWND + wgpu swapchain presentation | UI widgets |

## 1.4 Three distinct rendering pipelines

1. **UI rendering** — GPUI `Render` trees (`div`, flex layout, `canvas`).
2. **Video frame rendering** — existing `ner-*` pipeline into a wgpu texture,
   presented by `SurfacePresenter` on a native child surface.
3. **Export rendering** — existing `ner-runtime`/`ner-encoder`/`ner-muxer`.

These stay separate. **[D]** Do not route video frames through GPUI's ordinary
image element, and do not use the export pipeline for preview.

## 1.5 Workspace model

**[V]** React switches `ui.workspace` among `edit`, `color`, `audio`,
`agenting` (navbar and menu bar dispatch `setWorkspace`). The GPUI shell keeps
the same four workspaces and the same panel ids
(`sourceMonitor`, `projectPanel`, `effectControls`, `preview`, `keyframePanel`,
`timeline`, `videoScopes`, `rotoscopePanel`, `aiChat`) with identical defaults.

**[V]** 1600×900 reference geometry: outer split 25/55/20/24, left 59/41,
center 60/40, top 70/30, navbar 48px, timeline ruler 28px, track-label column
140px, resize handle 8px. These constants are the Phase 1 parity target.

## 1.6 Dependency decision

**[D] D1 — pin `gpui = "=0.2.2"`** (crates.io, Zed Industries; published
2025-10-22, edition 2024). Rationale: it is the only official published GPUI
crate usable standalone (`Application::new()`; Windows platform built in).
`gpui-kit 0.10.0` does **not** depend on `gpui` at all — it pins
`gpui-pre =0.3.12`, a Longbridge snapshot. Adopting gpui-kit components would
replace the framework the directive selected, so Phase 1 uses plain GPUI.
The installed `gpui-kit-design-guides` skill is still used for design
discipline (tokens before values, visible states, Escape dismissal), not as a
component dependency. See `09_...` risk R2 for the revisit condition.
