# 12. Phase 2 progress — engine bridge and Program Monitor transport

Date: 2026-11-23. No commit made (explicit user instruction).

## Implemented

- `apps/native-gpui/src/bridge.rs` — `EngineBridge` entity holding an
  `Arc<parking_lot::Mutex<octavius_app::dispatch::Store>>`. Typed commands use
  `octavius_core::commands::EditorCommand`; dispatch captures
  `(revision, changed)` inside one critical section. No lock is held during
  render. Pure `dispatch_to_store` and `timecode(ms, fps)` helpers are tested.
- `apps/native-gpui/src/transport.rs` — Program Monitor transport strip.
  It reads playhead/playing **only** from `EngineBridge` (which reads the
  Store) and sends `SetPlayhead` / `SetPlaying` through the same boundary.
  It owns no playback state.
- `AppShell` now owns the bridge + transport entities; the transport is mounted
  under the Program Monitor placeholder.

## Why

Phase 2 requires a typed presentation↔engine boundary before the native video
surface can be driven by real frames. State ownership stays with the existing
`octavius_app::Store`; no domain logic was reimplemented in the UI.

## Files

`apps/native-gpui/Cargo.toml` (path deps to `octavius-app`, `octavius-core`,
`parking_lot`), `src/bridge.rs`, `src/transport.rs`, `src/shell.rs`, `src/main.rs`.

## Architecture rules affected

- §14 UI ↔ native engine separation: preserved; DTO dispatch is typed.
- §12 performance: short-lived lock; cached transport fields avoid re-locking
  on every render.
- §3 line limits: all new files ≤ 320 lines.

## Tests executed — exact results

```
cargo test --manifest-path apps/native-gpui/Cargo.toml
running 10 tests
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
TEST_EXIT=0

cargo build --manifest-path apps/native-gpui/Cargo.toml
Finished `dev` profile [unoptimized + debuginfo] target(s)
BUILD_EXIT=0
```

Captured: `verify/gpui-phase2-transport.png` (client 1539×844). The transport
strip is visible under the Program Monitor with step/play/step controls and
`00:00:00:00` timecode sourced from the engine Store.

## Real defects found and fixed

- `Store` is exported from `octavius_app::dispatch`, not the crate root.
- Borrow conflict caching transport state while holding the Store guard —
  fixed by copying values out of the guard before mutating the entity.
- Timecode expectation error at 25fps: 1234ms → `00:00:01:05`, not `:08`
  (test corrected to match the verified arithmetic).

## Eight states

- Implemented: bridge, transport UI, engine-backed timecode, typed commands.
- Unit-tested: 10/10.
- Contract-tested: dispatch/revision/change capture and timecode tests pass.
- Integration-tested: Not implemented (no fresh-process command round-trip yet).
- E2E-tested: Not implemented.
- Independently audited: Not implemented.
- Deferred: native video surface, frame presentation, fit/fill/native, zoom/pan,
  safe margins, frame-accurate scrubbing, real project loading.
- Not implemented: Phases 3–6.

## Native video surface — implemented and structurally verified

- Added `src/video_surface.rs`: `VideoSurfaceHost` + opt-in `VideoSurface`
  entity. It finds the GPUI top-level HWND with `EnumWindows` (title + pid),
  creates a Win32 child HWND, places it with `MoveWindow` from a
  scale-corrected logical rectangle, and lazily creates
  `ner_gpu::SurfacePresenter` on the shared `GpuDevice`. Every present failure
  is sticky-fail-closed (`failed` flag, presenter dropped, GPUI placeholder
  remains). `Drop` destroys the presenter before the HWND.
- Activated only with `OCTAVIUS_GPUI_VIDEO_SURFACE=1`, so the default UI is
  unaffected until frames exist. No engine frame is supplied yet, therefore no
  visual change is expected in the default screenshot.

**Verified with real Win32 enumeration** while the opt-in env var was set:

```
PARENT 1049156 Octavius Studio Native (GPUI)
  CHILD 1574964 class=OCTAVIUS_GPUI_VIDEO_SURFACE vis=True rect=389,102,471x334
```

No error was emitted during attach/place, so HWND discovery, child creation,
placement and presenter creation all succeeded. This is **structural**, not a
frame-presentation proof: no engine texture has been presented yet.

## Next

Feed a real engine frame (`wgpu::Texture` + `device_generation`) into
`VideoSurfaceHost::present`, then implement fit/fill/native, zoom/pan, safe
margins and frame-accurate scrubbing. Add `present` integration tests and a
fresh-process parity check before claiming Phase 2 complete.
