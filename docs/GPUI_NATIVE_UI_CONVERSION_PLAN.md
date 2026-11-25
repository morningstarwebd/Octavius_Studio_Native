# GPUI Native UI Conversion — Master Plan

> **Status: PLAN ONLY — no implementation has started.**
> Companion to `docs/REACT_CODEBASE_ANALYSIS.md` and
> `docs/30_PREVIEW_PERFORMANCE/preview-performance/NATIVE_PREVIEW_SURFACE_AB_REPORT.md`.
> This document is the working plan for replacing the WebView2/React editor UI
> with native GPU panels, using the same presentation pattern that was proven
> on the preview monitor. Every phase stays `NOT STARTED / IN PROGRESS / DONE /
> VERIFIED` until its verification gate produces real output.

---

## 1. What "GPUI" means in this plan

The goal is **not** to adopt a third-party Rust UI framework. It is to repeat,
for every panel, the exact thing that was done for the preview monitor:

> a native Win32 child window with a wgpu swapchain presents pixels directly
> to the screen, with no WebView2 in the frame path.

"GPUI" here = **that native GPU presentation approach**, extended from one
surface (the preview monitor) to every UI element of the editor.

| Preview monitor (done) | Every other panel (this plan) |
|---|---|
| Win32 child HWND over a React-measured rectangle | same, one per panel or panel group |
| `SurfacePresenter` (wgpu swapchain, Fifo) | same presenter, shared device |
| React queries status, measures bounds, attaches | same command contract |
| Fail-closed: any error deactivates, WebView resumes | same rule, per panel |
| Raw GPU texture blit, no widget layer | **new:** a small in-house GPU UI renderer + widget set |
| 6–46% measured performance gain | gain must be measured per panel, not assumed |

**Endpoint:** WebView2, Tauri's webview shell, React and the React/Zustand
state layer are removed only at the final deletion gate. Until then they are
the fallback and the visual reference.

---

## 2. Ground rules (non-negotiable, from repo engineering standards)

1. **Do not touch the working preview path.** `preview_surface/**`,
   `rust/export/crates/gpu/src/surface.rs`, and the preview loop are the proven
   reference. No refactor of them during this work.
2. **Fail closed, per panel.** Any native panel error deactivates that panel
   and the React version resumes immediately. Sticky failure: a heartbeat must
   never silently reactivate a surface that just failed.
3. **One owner per property.** All panel state reads/writes go to the single
   authoritative Rust `Store`. No TypeScript mirror, no second state system.
4. **Preserve behaviour, not just appearance.** Keyframe gestures, auto-keyframe,
   drag commit semantics, IME text entry and playhead interactions are behaviour,
   not styling. They must survive the conversion or be explicitly deferred.
5. **Visual parity is a measured gate.** A panel is not "converted" until its
   golden screenshot matches the React version at defined states.
6. **No disruption to users.** Every native panel ships behind an opt-in flag
   with the React panel as fallback until parity is verified in a fresh process.
7. **Line limits:** new files ≤ 320 lines; > 400 not permitted. Split only into
   cohesive modules — no `part_01/part_02` chains.
8. **Typed boundaries.** No `any`, no `unwrap` in production paths, no panic on
   a present failure. Errors are typed and recoverable.
9. **Parallel by layer, not by technology.** Streams own disjoint files. See §5.
10. **Report honestly** with the 8 states: Implemented · Unit-tested ·
    Contract-tested · Integration-tested · E2E-tested · Independently audited ·
    Deferred · Not implemented.

---

## 3. Architecture to build

```
native_panel/                     (new, in the Tauri shell)
  win32.rs        child HWND lifecycle, UI-thread dispatch, bounds/geometry
  surface.rs      panel state, attach/bounds/visible/detach, fail-closed
  renderer.rs     wgpu draw-to-texture (rects, text, then widgets)
  input.rs        Win32 mouse/keyboard routing to the focused panel
  commands.rs     Tauri commands: status/attach/set_bounds/set_visible/detach/draw
  widgets/        FieldRow, SectionShell, TabStrip, ProgressBar, Modal, ColorField

state bridge                      one authoritative Rust Store; panels read/write
                                  directly; DTO bridge kept only while React lives

panel conversions                 effect-controls, text/subtitle, timeline, ...

shell replacement (LAST)          native event loop, native menus/dialogs/file
                                  pickers/IME; Tauri + WebView2 removed
```

Reused, never forked: `ner_gpu::SurfacePresenter`, `GpuDevice`, the process's
one warm device, `region::plan` for CSS→physical mapping, the engine crates.

---

## 4. The repeatable loop (per panel)

```
1. MEASURE   capture React panel at defined states -> golden screenshots
2. BUILD     port the panel's pure logic into Rust (inside its own stream)
3. RENDER    build the panel's GPU view on the shared widget set
4. WIRE      attach native surface, measure bounds from the host, draw, present
5. GUARD     opt-in flag + fail-closed fallback to React
6. VERIFY    cargo check -> golden screenshot parity -> fresh-process E2E
7. FLIP      enable by default for that panel only after parity
```

A module only counts as DONE when a real panel uses it and its gate passes.

---

## 5. Parallel streams (start together after the contract freeze)

The only sequential step is a short **contract freeze** (§6 P0): store read/write
API, theme tokens, widget prop signatures, and the native panel command names.
Without it, parallel streams produce incompatible panels.

| Stream | Owns | Does not touch |
|---|---|---|
| A — Foundation | `native_panel/**`, command registration, state field | any panel implementation |
| B — Effect controls | effect-control panel files + its widgets' usage | other panels, React sources |
| C — Text/subtitle | subtitle panel files + its widgets' usage | other panels, React sources |
| D — Timeline | timeline files + its widgets' usage | other panels, React sources |

Duplicated helper math between streams is acceptable during the parallel phase;
consolidate after integration. React sources are **read-only reference** for all
streams. Each stream commits independently behind its own flag.

---

## 6. Master checklist

Legend: `[ ]` not started · `[~]` in progress · `[x]` verified done · `[!]` blocked.

### P0 — Contract freeze and safety baseline  `[ ]`
- [ ] Record the preview path as read-only reference; no edits to it.
- [ ] Define the typed store read/write API the panels will use.
- [ ] Define theme tokens (colors, spacing, typography) from the React UI.
- [ ] Define widget prop signatures: `FieldRow`, `SectionShell`, `TabStrip`,
      `ProgressBar`, modal, `ColorField`.
- [ ] Define native panel command names and status shape.
- [ ] Build the golden-screenshot harness: fixed states + fresh-process runner.
- [ ] GATE: contract document committed; parity harness runs against React.

### P1 — Foundation (Stream A)  `[ ]`
- [ ] `native_panel/win32.rs` — child HWND lifecycle (pattern: `preview_surface/win32.rs`).
- [ ] `native_panel/surface.rs` — state, attach/bounds/visible/detach, sticky fail-closed flag.
- [ ] `native_panel/renderer.rs` — draw a solid colour into a texture via the
      shared device; present through `SurfacePresenter` with generation guard.
- [ ] `native_panel/commands.rs` — status/attach/set_bounds/set_visible/detach/draw.
- [ ] First slice: a named native panel displays a solid colour over a measured
      React placeholder; any error falls back to React.
- [ ] GATE: `cargo check`; geometry proof matches; parity harness shows the
      native rectangle exactly covering the placeholder.

### P2 — Shared GPU widget set (Stream A)  `[ ]`
- [ ] `FieldRow` (slider + number + reset, commit-on-release).
- [ ] `SectionShell` / `SectionRenderer` (descriptor-driven).
- [ ] `TabStrip`, `ProgressBar`, modal/portal, `ColorField`.
- [ ] Text rendering primitive and input focus routing (`input.rs`).
- [ ] GATE: a test panel using every widget passes screenshot parity.

### P3 — Panel streams B/C/D (parallel)  `[ ]`
- [ ] **B — Effect controls:** port `kfEpsilon`, keyframe add/remove at playhead,
      auto-keyframe, and `beginEffectDrag/tick/endEffectDrag` intact. Sections are
      descriptor-driven (~90% boilerplate). Do NOT flatten `PropertyRow` into
      `FieldRow` — it carries behaviour.
- [ ] **C — Text/subtitle:** move duplicated pure helpers first (`getTextShadow`,
      `getStyleName`, `NONE_PRESET`, `applyPreset`). Port callback-only controls.
      IME text input last, inside this stream. Keep the incompatible
      `subtitle-animation` vocabulary separate.
- [ ] **D — Timeline:** port canonical time math first (`engine/time-scale`,
      `timeline-math` — extend, never fork), then static ruler/tracks, then the
      playhead (imperative position, 3px drag threshold, rAF-throttled seek,
      synchronous release commit), then drag gestures. Treat as a subsystem.
- [ ] GATE per panel: `cargo check` → golden screenshot parity → fresh-process
      E2E → flag flipped for that panel only.

### P4 — State bridge consolidation  `[ ]`
- [ ] All native panels read/write the single Rust `Store`.
- [ ] Remove panel-local mirrors; the DTO bridge shrinks to the fallback only.
- [ ] GATE: no panel writes through a second state path; undo/redo and save/load
      verified from a fresh process.

### P5 — Shell replacement  `[ ]`
- [ ] Native event loop/window, native menus, dialogs, file pickers, IME.
- [ ] All panels native; opt-in flags become defaults.
- [ ] GATE: full suite + E2E green with WebView2 present but unused.

### P6 — Deletion gate  `[ ]`
- [ ] Proof of zero importers for React/Tauri/webview code.
- [ ] Full suite green; golden parity green; fresh-process E2E green.
- [ ] Remove React, Tauri, WebView2 and the DTO fallback.
- [ ] GATE: repository builds and runs with no web technology in the runtime path.

### P7 — Acceptance  `[ ]`
- [ ] Record exact test counts, changed files, line counts and remaining limitations.
- [ ] Independent audit by a session that did not implement the code.
- [ ] Final report using the 8 states.

---

## 7. Per-panel notes (grounded in the existing analysis)

- **Effect controls:** `effect-controls-panel.PropertyRow` and
  `color-controls/part_01.ControlRow` were audited during globalization and
  explicitly **not** merged into `FieldRow` — they own keyframe and drag
  semantics. Preserve that decision in Rust.
- **Text/subtitle:** the controls are callback-only (`clipId`, `details`,
  `onPropertyChange`) and carry no store import — the cleanest port. Text input
  with IME is the single hardest widget and must not block the other controls.
- **Timeline:** the most duplicated math and the only perf-critical interactive
  surface. `playhead.tsx` uses imperative positioning and a release commit;
  any native clone must preserve that or playback scrubbing regresses.
- **Never part of this plan:** engine boundary, VCS/history, WebGPU preview
  surface, AI agent, media search, browser agent, Recordly domain logic.

---

## 8. Verification commands

Run from `apps/desktop/src-tauri` unless stated:

```bash
cargo check                         # every slice
cargo test -p octavius-tauri-shell  # affected crate at phase boundaries
# parity harness and fresh-process E2E: commands defined in P0
```

Tiering: `cargo check` per slice; targeted test for touched behaviour; full
suite only at phase gates. Never claim green without verbatim output.

---

## 9. Status log (append only, with real output)

| Date | Phase | Action | Command | Result | Status |
|---|---|---|---|---|---|
| — | P0 | Plan created | — | Plan only; no implementation | NOT STARTED |

---

## 10. Reporting format at every phase boundary

1. What changed (files + behaviour delta)
2. Why
3. Which files
4. Which architecture rules were affected
5. Tests executed
6. Exact results (counts from real output)
7. Known limitations
8. Remaining work

End every verification with `VERDICT: PASS` or
`VERDICT: FAIL -- <reason with failing output>`.
