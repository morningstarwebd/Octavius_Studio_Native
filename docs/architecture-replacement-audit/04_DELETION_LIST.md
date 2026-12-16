# F. EXPLICIT DELETION / RETIREMENT LIST

Ordered by safety and certainty. Every item lists repository locations and dependencies. Line counts are measured at `838c75a0f` and include in-`src` tests. **[SRC]** unless tagged otherwise.

## F.1 Tier 0 — Delete now (dead code, zero product behaviour change)

| # | Item | Location | Size | Dependency check | Action |
|---|---|---|---:|---|---|
| D-01 | Vendored Transit DAW engine (36 crates) | `rust/engine/vendor/transit/crates/transit-*` | **379,142 lines** | Shell `Cargo.toml:114-115` declares `transit-audio-backend`, `transit-audio-wasapi`; **0 code references** (`grep -rn "transit_" apps/ rust/engine/crates/` empty) | Remove workspace glob members, remove two shell deps. **Keep** `vendor/transit/crates/cpal` (15,198 lines, used by shell + playback) — move it to its own path or upstream the fixes. |
| D-02 | `craft-media` | `rust/engine/crates/craft-media` | **35,444 lines**, 90 files | Referenced only by `craft-audio` (85 refs) and `craft-xml`; **0 refs** from shell or engine code | Delete after D-03/D-04. |
| D-03 | `craft-audio` | `rust/engine/crates/craft-audio` | **60,183 lines**, 167 files | Shell uses only `craft_audio::encode/decode` for float32 WAV (`commands/audio_lab.rs:132-143`) and `AudioBuffer` alias in `octavius-audio-lab-core` | Replace WAV I/O with a small WAV writer/reader (or `ner-audio`); replace `AudioBuffer` type with local struct; delete crate. |
| D-04 | `craft-xml` | `rust/engine/crates/craft-xml` | **3,116 lines**, 6 files | Referenced only by `craft-audio` (5 refs) | Delete with D-03. |
| D-05 | `craft-docpath` (vendored) | `rust/engine/vendor/transit/crates/craft-docpath` | small | Referenced only by `transit-engine/src/io.rs` | Delete with D-01. |
| D-06 | Empty stub crates | `rust/engine/crates/{octavius-compat, octavius-plugins, octavius-audio-session, octavius-audio-transit, bitstream, h264-backend, h264enc}` (dirs with no source) | 0 | not workspace members | Delete directories. |
| D-07 | Empty app dirs | `apps/native-gpui`, `filmcraft-main`, `Trimora_v2`, `native/cef-host` | 0 | no source files | Delete directories (verify git history retention first). |
| D-08 | Unused `curves-wasm` crate | `rust/export/crates/curves-wasm` | 131 lines | 0 references outside crate (TS twin is `easing.wasm.generated.ts`) | Delete crate or wire it; do not keep an unused twin. |
| D-09 | Tracked verification artifacts in git | `verify/` 1,634 files (~605 MB), `packaging/output.msi` (untracked) | — | Evidence only; reproducible scripts can stay | Move bulk artifacts to external storage/LFS; keep scripts. |
| D-10 | Unwired connector (decision) | `connector/` (57 files, 4,698 lines) | — | Not referenced by editor runtime | Either wire it into a shipped command or delete; do not keep an unwired second interchange path. |

**Tier 0 total: ≈ 478,000 lines of Rust removed with no user-facing behaviour change** (379,142 transit + 60,183 craft-audio + 35,444 craft-media + 3,116 craft-xml + 131 curves-wasm + small). **[SRC]** counts; **[REC]** that traced call sites are the only dependencies.

## F.2 Tier 1 — Retire after a single-owner replacement passes parity

| # | Item | Location | Size | Blocked by | Replaced by |
|---|---|---|---:|---|---|
| D-11 | Per-frame FFmpeg decode path | `ner-decoder/src/video_provider.rs` (FFmpeg spawn branch, `-ss … -frames:v 1`) | 994-line file (partial) | GStreamer export provider parity harness | Persistent GStreamer `FrameProvider` |
| D-12 | Legacy text painter + legacy test default | `evaluation/src/text_renderer/word_run.rs`, legacy branch in `pipeline.rs` (`!cfg!(test)` at `:113`) | — | Skia feature parity + golden fixtures | Skia (+ paragraph) painter |
| D-13 | u8 grading path + duplicate GPU grading math | `ner-renderer/src/grading.rs`, `ner-gpu/src/shaders/grading.rs` (old math) | — | OCIO + float frame slice | OCIO transforms + single float grade implementation |
| D-14 | CPU effect kernels | `ner-renderer/src/timeline/effects.rs` (1,606 lines), `ner-renderer/src/effects/*`, blend/transition CPU arms | substantial share of 39,656-line renderer | GPU parity for remaining CPU-only kinds (85 CPU-only transitions, CPU-only effects such as `alpha-glow`, `bokeh-blur`) | GPU shaders (or retire unsupported kinds explicitly) |
| D-15 | Duplicate transition/effect metadata lists | `evaluation/types/animation.rs`, `evaluation/types/transitions.rs`, `evaluation/transition_catalog.rs`, `octavius-core/transitions_registry.rs` (3,467 generated lines), preflight tables, TS catalogs | 5+ files, ~10k lines incl. generated | Single manifest + codegen | Generated from manifest |
| D-16 | `soundcraft-dsp` as separate stack | `rust/engine/crates/soundcraft-dsp` | 9,420 lines | Port biquad/meter/spectrum into `ner-audio` (or keep one) | `ner-audio` DSP |
| D-17 | Custom `ort_sys.rs` ONNX FFI | `ner-mask-intel/src/ort_sys.rs`, `ort_probe.rs`, `provider*.rs` | part of 6,413-line crate | `ort` crate parity (DirectML + CPU) | `ort` crate |
| D-18 | Caption alignment heuristics | `octavius-captions/src/alignment/evidence.rs` interpolation, equal-division windows in `pipeline.rs:198-204` | — | Forced-aligner integration + metric harness | Offline aligner |
| D-19 | `power-word-detection/` from product path | `power-word-detection/` (Python) | — | Optional: keep as research asset outside product tree | deterministic caption heuristic |
| D-20 | `ner-encoder` convert layer (if unused) | `ner-encoder/src/convert.rs` | 947-line crate | Confirm no caller depends on conversion | FFmpeg does RGBA→YUV in streaming path |
| D-21 | `localStorage` autosave mirror | `editor-ui/src/.../editor-storage.ts` | — | SQLite/transactional autosave decision (R-10) | One save authority |
| D-22 | TS reducer twin | `editor-ui/src/features/editor/engine/engine-core/reducer.ts` (2,324 lines / 90 KB), `commands.ts`, `factories.ts` | ~4k lines TS | Optimistic patch layer + Rust authority parity | Rust reducer |
| D-23 | One of the two preview presentation paths | webview blit (`player/preview-blit-renderers.ts`, `webgpu-preview-canvas.tsx`) **or** native surface (`shell/src/preview_surface/`, `monitor_presentation/`) | — | Presentation-path decision (R-11) | Single surface |
| D-24 | Preview cache (conditional) | `octavius-preview-cache` | 5,410 lines | Measure GStreamer streaming seek/scrub without it | GStreamer decode/buffering |
| D-25 | `octavius-playback/audio_session.rs` monolith | `octavius-playback/src/audio_session.rs` | 10,802 lines | Extract shared `MixPlan` + null-test parity | Decomposed live host over one graph |
| D-26 | Generic VCS plumbing (conditional) | parts of `octavius-vcs` (object store, refs, transactions, locks, recovery) | up to ~20k of 27,934 lines | Git/gix spike (R-09) | `gix`/`git2` + LFS; retain semantic merge |

## F.3 Tier 2 — Investigate before any deletion

| Item | Location | Question |
|---|---|---|
| `ner-render-graph` (2,480 lines) | `rust/export/crates/render-graph` | Does the graph abstraction earn its keep over direct pass scheduling? |
| `octavius-vcs` (27,934 lines) | `rust/engine/crates/octavius-vcs` | How much is generic VCS vs product semantic merge? |
| `octavius-core/transitions_registry.rs` generation pipeline | `octavius-core/src/transitions_registry.rs` | Source is a TS file split into `data/video-transitions/`; regenerate from one manifest instead of generated-then-drifted. |
| `ner-color` (2,814 lines) | `rust/export/crates/color` | Keep as OCIO-independent test oracle or delete after parity? |
| `octavius-clipping` (4,524 lines) | `rust/engine/crates/octavius-clipping` | Product feature retained; evaluate overlap with scopes/analysis. |
| `octavius-audio-lab-core` voice cleanup | `rust/engine/crates/octavius-audio-lab-core` | Retain feature; depends on craft-audio type — rehome after D-03. |
| `transit cpal` fork (15,198 lines) | `rust/engine/vendor/transit/crates/cpal` | Upstream the WASAPI fixes and use crates.io cpal, or keep fork documented. |

## F.4 Do NOT delete (retain list)

- `octavius-core`, `octavius-app`, `octavius-format` (model, commands, undo, atomic saves), `octavius-media`, `octavius-preview-cache` (until measured), `octavius-captions` (ASR core), `octavius-clipping`, `octavius-audio-lab-core` (feature).
- `ner-evaluation` (frame evaluation), `ner-gpu` (wgpu), `ner-runtime` (export pipeline), `ner-muxer` (legality rulebook + FFmpeg args), `ner-preflight`, `ner-curves`, `ner-forensic`, `ner-effects`, `ner-snapshot`, `ner-protocol`, `ner-capabilities`, `bootstrap`.
- `ner-decoder` (the `FrameProvider` seam and GStreamer provider; FFmpeg CLI only for fallback until parity).
- `ner-audio` (mixer/DSP, after consolidation), `ner-mask-intel` (design, after FFI swap), `ner-color` (until OCIO parity).
- Shell: Tauri shell, browser host, AI gateway, resource governor, packaging.
- `vendor/transit/crates/cpal` fork.

## F.5 Deletion safety rules

1. Delete Tier 0 only after CI exists (R-17) so `cargo check`/`cargo test` proves the graph still builds.
2. Every Tier 1 deletion is gated by the parity/measurement harness named in its "Blocked by" column.
3. No deletion of a crate that has an unresolved `[UNV]` dependency; no "comment out" — use git history.
4. After each deletion batch, record: commit, `cargo tree` before/after, workspace member list before/after, build time, test result.
