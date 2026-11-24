# 11. Phase 1 foundation — verification report

Date: 2026-11-23. Branch: `GPUI_conversion`.

## What changed

- Added standalone workspace `apps/native-gpui` with pinned `gpui = "=0.2.2"`,
  `embed-resource` (binary-level DPI manifest) and Windows `HiDpi` API call.
- Added `src/main.rs`, `src/design_tokens.rs`, `src/geometry.rs`, `src/shell.rs`,
  `src/ui/navbar.rs`, `src/ui/panels.rs` (all ≤ 320 lines).
- Added 6 unit tests covering token values and layout math.
- Captured a real GPUI window at 1600×900 requested size:
  `verify/gpui-phase1-final.png` (client 1539×844, OS capture).

## Why

Phase 1 gate of the directive: establish the GPUI app, verify the pinned
dependency and real APIs, centralise design tokens, and prove native rendering
and input before any engine work.

## Architecture rules affected

- New dependency explained in the manifest (repo rule: no unexplained deps).
- No engine crate, React source, or Tauri source was modified.
- Tokens have a single owner (`design_tokens.rs`); no raw hex in panel code.
- UI state is presentation-only; no engine state or DSP in the shell.

## Tests executed and exact results

```
cargo test --manifest-path apps/native-gpui/Cargo.toml
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
TEST_EXIT=0

cargo build --manifest-path apps/native-gpui/Cargo.toml
Finished `dev` profile [unoptimized + debuginfo] target(s)
BUILD_EXIT=0
```

## Real defects found and fixed during verification

1. `on_click` is on `StatefulInteractiveElement` in gpui 0.2.2; `Div` becomes
   stateful after `.id(...)`. Fixed by adding an id to the workspace pill.
2. `AppContext` trait must be in scope for `cx.new` inside a `Context`.
3. `rgb()` returns `Rgba`, not `Hsla` — tokens store `Rgba`.
4. Ruler playhead initially rendered one row too low because the ruler `div`
   lacked `.flex()`. Fixed; pixel scan now finds exactly one playhead (x=604).
5. **DPI geometry defect**: `Window::viewport_size()` returns device pixels,
   while layout `px()` values are logical and are multiplied by
   `scale_factor()` (1.25 on this machine). Without dividing by the scale
   factor the third column overflowed off-screen. Pixel measurement before:
   borders at x = 1/2, 476/487, 1532 (only 2 columns visible). After:
   x = 1/2, 380/391, 1225/1236 (three columns visible). This is risk R9,
   now mitigated in code, not assumed away.

## Visual comparison (measured, not claimed as parity)

| Feature | React golden (1600×900) | GPUI Phase 1 (client 1539×844) | Status |
|---|---|---|---|
| Dark background | `#101014` | `#101014` token | matched |
| Navbar | 48px, logo/history/menus/Edit/Agent X/Download | same labels and zones | Deferred: icon glyphs are text, not the SVG set |
| Left column | Source Monitor + Media, 59/41 | same, 59/41 | matched structurally |
| Center top | Preview + Transition | same, 70/30 | matched structurally |
| Right column | Effect Controls with tabs | same | matched structurally |
| Timeline | toolbar, 28px ruler, V1/A1, 140px headers, red playhead | toolbar, 28px ruler, V1/A1, 140px headers, single red playhead measured at x=604 | Deferred: playhead is visual-only, not transport-driven (Phase 3) |
| Typography | Inter 10–11px, tabular timecode | GPUI text at 10–13px; font family not yet pinned | Deferred (risk R6) |

**VERDICT: PASS for Phase 1 foundation gate; NOT PASS for full visual parity.**
The captured window is a structurally faithful shell, not a pixel match of the
editor. No pixel-perfect claim is made.

## Eight states

- Implemented: app shell, tokens, geometry, navbar, placeholder panels, DPI fix.
- Unit-tested: 6 tests pass.
- Contract-tested: Not implemented.
- Integration-tested: Not implemented (no engine bridge yet).
- E2E-tested: Not implemented.
- Independently audited: Not implemented.
- Deferred: playhead, waveforms, real panel content, icons, font pinning, engine bridge.
- Not implemented: Phases 2–6.

## Remaining work

Phase 2 (Program Monitor + typed engine bridge), then Phase 3 (timeline).
Temporary diagnostic screenshots were removed; `verify/gpui-phase1-final.png`
is retained as the Phase 1 evidence artifact.
