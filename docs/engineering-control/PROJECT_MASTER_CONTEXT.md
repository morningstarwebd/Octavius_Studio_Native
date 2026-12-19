# PROJECT MASTER CONTEXT

> Shared context for every AI agent working on Octavius Studio.
> Status: **DRAFT for human review.** Derived from the repository at
> `rename/catalogue-rebrand` / `6e531fa13` on 2026-12-17. Not a substitute for
> source code.

## 1. What Octavius Studio is

Octavius Studio Native is a Windows desktop non-linear video editor with a
hybrid architecture:

- **Editor UI** (`apps/editor-ui`) — Next.js / React / TypeScript.
- **Native editing engine** (`rust/engine`) — Rust: project model, command
  reducer, undo/redo, timeline operations, media probe, persistence, version
  control, playback, preview scheduling.
- **Desktop shell** (`apps/desktop/src-tauri`) — Tauri 2 host, typed IPC
  commands, native preview surface, browser host, AI gateway.
- **Export / render stack** (`rust/export`) — Rust: snapshot, preflight,
  evaluation, render graph, GPU (wgpu/WGSL) and CPU renderers, decoder,
  audio mixer, encoder, muxer, validation.
- **Interchange** (`connector`) and **captions** (`octavius-captions`,
  `power-word-detection` tooling) as supporting systems.

Primary evidence: `Readme.md`, `rust/engine/Cargo.toml`,
`rust/export/Cargo.toml`, `apps/desktop/src-tauri/tauri.conf.json`.

## 2. Architecture in one paragraph

The UI dispatches typed `EditorCommand`s through one boundary
(`apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts`). Inside the
Tauri shell, the Rust `Store` (`octavius-app::dispatch`) is the authoritative
writer; the TypeScript reducer runs first as a synchronous optimistic preview
and never owns undo in the shell. Media is content-addressed. Preview frames are
produced by Rust (`ner-evaluation` + `ner-renderer`, wgpu or CPU) and presented
through the webview (WebGPU/WebGL2) or a native Win32 child surface. Export runs
the same evaluation/render core in-process and publishes output atomically after
FFprobe validation.

## 3. Non-negotiable product constraints

- Windows desktop; Tauri shell; offline-first.
- No mandatory paid AI APIs; no unnecessary cloud dependency.
- Practical on modest hardware (historically 8 GB RAM / GTX 1650 / i5 class).
- Rust owns native processing; TypeScript owns the frontend and editing UX.
- No Python in the editor processing pipeline.
- Preserve existing user data and working implementations unless a measured,
  approved replacement justifies change.

## 4. Engineering standards

- Correctness before convenience; architecture before implementation speed.
- Deterministic behaviour wherever possible; rational timebase where specified.
- Fail closed on invalid state; never silently repair or discard user data.
- Candidate-project rule for mutations: clone → mutate → validate → publish
  only if valid.
- Typed models over untyped JSON; one owner per canonical property.
- No file over 400 lines without an explicit architectural exception
  (currently widely violated; see `KNOWN_ISSUES_AND_BLOCKERS.md`).
- Evidence states: `Implemented · Unit-tested · Contract-tested ·
  Integration-tested · E2E-tested · Independently audited · Deferred ·
  Not implemented`.
- Full detail: the project engineering standard loaded via the
  `octavius-studio-engineering` skill and `docs/00_GOVERNANCE/`.

## 5. Major subsystems

| Area | Location | Notes |
|---|---|---|
| Project model, commands, reducer, history | `rust/engine/crates/octavius-core` | 120-step native undo, byte budget |
| Store, timeline/media ops, persistence, export manager | `rust/engine/crates/octavius-app` | |
| Project format, autosave, recovery | `rust/engine/crates/octavius-format` | versioned envelope, atomic writes |
| Version control | `rust/engine/crates/octavius-vcs` | content-addressed DAG, merge engine; shell kill-switch currently off in production (`apps/desktop/src-tauri/src/state/core.rs:44-46`) |
| Playback / preview / audio session | `rust/engine/crates/octavius-playback` | reuses export evaluation and renderer |
| Preview cache | `rust/engine/crates/octavius-preview-cache` | content-addressed |
| Media identity / probe / thumbnails | `rust/engine/crates/octavius-media` | SHA-256, ffprobe |
| Export runtime | `rust/export/crates/runtime` | render → encode → mux → validate → promote |
| Evaluation / keyframes / text / effects | `rust/export/crates/evaluation` | |
| CPU + GPU rendering | `rust/export/crates/renderer`, `gpu` | WGSL shaders, wgpu |
| Decode / encode / mux | `rust/export/crates/decoder`, `encoder`, `muxer` | GStreamer preview; FFmpeg CLI export |
| Audio | `rust/export/crates/audio` | Symphonia, rubato, BS.1770, true peak |
| Colour | `rust/export/crates/color` | linear-light transforms, LUTs, BT.2390 |
| Masking / rotoscoping | `rust/export/crates/mask-intel` | SAM 2.1 Tiny ONNX, ORT DirectML/CPU |

## 6. Current phase context

The EO (Execution Order) programme is tracked in
`docs/engineering-control/MASTER_EXECUTION_ROADMAP.md`. As of this draft:
EO01 is accepted/closed, EO02 is complete, EO03 is in progress with
EO03-TEPA-A closed and EO03-CRAFT paused. EO04–EO18 have no repository-defined
scope yet (EO08 canonical frame contract and EO16 KI-19 are the exceptions
recorded in the roadmap).

A separate human-directed **rendering precision workstream** (outside the EO
numbering) is tracked in `CURRENT_PROJECT_STATE.md` §3.1 and AD-10/AD-11:
Wave 1 (RGBA8 infrastructure) complete; Wave 2A (production FP16 integration)
complete and accepted 2026-12-19; Wave 2B (full FP16 rendering subsystem
support) implementation-complete with substantial completion accepted
2026-12-19 and formal acceptance pending integration/qualification gaps;
Wave 2C (preview delivery, precision-aware cache, export integration, profile
selection, KI-28 streaming, end-to-end qualification) ACTIVE 2026-12-19.
`Rgba8Fast` remains the default profile; `Rgba16FloatQuality` must fail
explicitly rather than silently downgrade. FP16 working precision is distinct
from high-bit-depth source preservation: 8-bit GStreamer streams and stills
participating in FP16 rendering does not recover original source precision.
Wave 2A/2B unresolved items are carried forward, not reopened for broad
investigation; see `CURRENT_PROJECT_STATE.md` §3.1 and AW-20261219-03.

## 7. Evidence rules for agents

- Documentation is a claim to verify; source code is truth.
- Never claim a feature is professional, integrated or fixed because it
  exists, compiles, or has unit tests.
- Separate verified findings from hypotheses.
- Cite exact paths, symbols and commits.
- If evidence is missing, state what is missing and how to obtain it.
