# Cleanup Verification (read-only) - 2026-12-21

**Repository:** `D:/Octavius_Studio_Native` at HEAD `e0e39ab8d`, working tree dirty (77 modified tracked files, 41 untracked). **Nothing was deleted, modified, staged or committed for this report.** Every candidate was re-checked against the current tree by reference search, import-graph reachability, manifest inspection and test mapping.

**Rules applied:** dead code is deleted; duplicates are consolidated; useful-but-incomplete code is repaired. A failing test is not dead code. A large file is not dead code. Adopted third-party code and vendor trees are protected.

## 0. Results in one line

- **Approve-ready deletion:** 7 empty directories, 5 dead Rust modules/APIs, 119 unreachable UI files (13,596 lines), 1 dead TS module + 3 npm deps + 32 MB of WASM assets, 1 unused Rust crate, 2 tracked historical logs.
- **Needs your decision:** 22 unreachable-but-tested UI files (2,622 lines); `octavius_compute_scopes` (repair vs delete); the bootstrap updater crate; `verify/` probes.
- **Corrections to the proposed inventory:** `control-item/` is NOT wholly dead (17 of its files are live); `tests2.txt` is at `rust/export/`, not the repo root; there are 57 `verify/integrated-*` probes, not 63; "WebGL stubs" could not be identified as a concrete file set.

---

## 1. Approve-ready: proven dead, no production or test importer

### 1.1 Empty crate directories (filesystem only; untracked, no manifest, no source)
```
rust/engine/crates/octavius-audio-session
rust/engine/crates/octavius-audio-transit
rust/engine/crates/octavius-compat
rust/engine/crates/octavius-plugins
rust/export/crates/bitstream
rust/export/crates/h264-backend
rust/export/crates/h264enc
```
Impact: none. They are not workspace members. (The export workspace lists 20 packages without them.)

### 1.2 Dead Rust modules and APIs
| Path | References found | Required edits |
|---|---|---|
| `rust/export/crates/render-graph/src/cache.rs` | only its own tests + re-export | delete file; remove `pub mod cache;` and `pub use cache::RenderGraphCache;` (`render-graph/src/lib.rs:2,8`) |
| `rust/export/crates/render-graph/src/transition_cache.rs` | only its own tests + re-export | delete file; remove `pub mod transition_cache;` and re-export (`lib.rs:3,9`) |
| `rust/export/crates/renderer/src/parallel.rs` | only its own definitions; zero callers of `parallel_composite_clip` / `parallel_render_shape` repo-wide | delete file; remove `pub mod parallel;` and `pub use parallel::*;` (`renderer/src/lib.rs:8,26`). **`rayon` stays**: still used by `effects/stylize.rs`, `vendor/adopted.rs`, `vendor/track_donor.rs`. |
| `rust/engine/crates/octavius-format/src/autosave.rs` | only the re-export in `lib.rs:18-21`; no consumer of any of its symbols | delete file and the re-export block. No dependency becomes unused (it uses only `std`). |
| `BatchMemberGuard` (`rust/engine/crates/octavius-app/src/dispatch_fenced.rs:95-115`) | only its own test at `:547` | delete struct/impl and the test's guard use |
| `PreviewRenderQueue::reap` (`rust/engine/crates/octavius-preview-cache/src/queue.rs:341`) | definition only | delete method (or wire it into the service; see remediation) |

### 1.3 Unreachable UI files: 119 files, 13,596 lines
Method: import-graph reachability from Next.js entry points (`ui_reachability.mjs`), test-import mapping (`ui_test_impact.mjs`), worker/dynamic-import false positives checked. The only worker entry (`rotoscope.worker.ts`) is excluded; no real non-literal dynamic import exists.

| Cluster | Files | Lines | Contents |
|---|---:|---:|---|
| `features/editor/control-item/` dead subset | 30 | 3,864 | includes `control-item.tsx`, `index.tsx`, `basic-{audio,caption,image,text,video}.tsx`, `animations.tsx`, `common/{caption-words,opacity,blur,brightness,...}.tsx`, `common/text/*`, `floating-controls/caption-preset-plan.ts` |
| `features/editor/menu-item/` | 13 | 2,453 | whole directory minus 3 test-referenced files |
| Other unreachable clusters | 76 | 7,279 | `features/editor/{engine 7, utils 10, panels 7, bridge 4, render 4, data 4, player 2, constants 3, rotoscope 1, audio 2, media 1}`; `components/{uploads/uploads.tsx, ui/dropdown-menu.tsx, ui/drawer.tsx, shared/portal-overlay.tsx, shared/draggable.tsx, ui/horizontal-scroll.tsx}`; `hooks/use-pexels-{videos,images}.ts`; `lib/media-search/*`; `lib/animation/adapters/*`; `snapshot-capture.ts` |

**Complete file-by-file list:** `CLEANUP_UI_DEAD_LIST.json` (141 records incl. the 22 decision files).

**17 control-item files are LIVE and must be kept** (imported by shipped panels): `clip-compat.ts`, the mask-editor/mask-tracking family, `animation-duration.tsx`, the floating pickers `floating-control.tsx`, `text-preset-picker.tsx`, `font-family-picker.tsx`, `animation-picker.tsx`, `animation-caption.tsx`, `caption-preset-picker.tsx`. Deleting the directory would break `editor.tsx`, `crop-modal`, `mask-overlay-host`, `time-opacity-section`, `presets-section` and `effect-mask-editor`.

### 1.4 Dead TS module and npm dependencies
| Item | Evidence | Action |
|---|---|---|
| `apps/editor-ui/src/features/editor/utils/audio-extractor.ts` (86 lines) | no importer anywhere; only user of `@ffmpeg/*` | delete |
| `@ffmpeg/ffmpeg`, `@ffmpeg/util`, `@ffmpeg/core` | referenced only by that module (and a comment) | remove from `apps/editor-ui/package.json` |
| `apps/editor-ui/public/ffmpeg/` (`ffmpeg-core.wasm` 32,232,419 B + `ffmpeg-core.js`) | consumed only by the dead module | delete directory |

### 1.5 Other approve-ready items
| Item | Evidence | Action |
|---|---|---|
| `audioMeters` panel key | fully plumbed in 5 places, no component renders it | remove from `panel-visibility-context.tsx:13,27,42`, `genie-panel.tsx:56`, `workspace-storage.ts:15`, `panel-animation-layer.tsx:22` |
| `ADD_ITEMS` / `LAYER_DELETE` dead constants | only dispatch is in unreachable `caption-words.tsx`; `header.tsx:2` imports `LAYER_DELETE` and never uses it | remove the two constants (`constants/events.ts:14,23`, `store/use-store.ts:15-16`, `control-item/common/aliases.ts:3-4`), the dead dispatch, and the unused import. Keep `events.ts` itself: it still handles live `ADD_ANIMATION`/`EDIT_OBJECT`. |
| `octavius_extract_thumbnail` IPC surface | TS client method has no caller (only its contract test); Rust command registered at `app.rs:99` | remove TS method, Rust command `commands/media.rs:927`, allowlist entry (`bridge-wiring-allowlist.json:253`) and the 2 contract assertions; keep `octavius_media::media_thumb::extract_thumbnail` (library function used by native-gpui docs/tests) |
| `ner-capabilities` crate (`rust/export/crates/capabilities`, 2 files/83 lines) | zero `use ner_capabilities` in any `.rs`; only manifest entries | delete crate; remove `apps/desktop/src-tauri/Cargo.toml:80`, `rust/export/Cargo.toml:136`, `rust/engine/Cargo.toml:57` |
| `rust/export/test_out.txt` (1,055 lines) and `rust/export/tests2.txt` (1,045 lines) | tracked historical test logs; no CI/script/doc consumes them (only inventory ledgers mention them) | delete (tracked - this is a git operation and needs approval) |

---

## 2. Needs a decision: unreachable in production but imported by tests (22 files, 2,622 lines)

For each, either **(a) delete the code and its test** (if the feature is abandoned) or **(b) wire it into a product path and keep the test** (if it is useful functionality).

| File | Test that imports it |
|---|---|
| `features/editor/ai/transport.ts` | `agent-transport.test.ts` |
| `features/editor/audio/preview-mixer.ts` | `audio-preview-mixer.test.ts`, `audio-transport-reanchor.test.ts` |
| `features/editor/audio/time-stretch/apply.ts` | `time-stretch-apply.test.ts` |
| `features/editor/bridge/preview-perf-{summary,transport}.ts` | `preview-perf-contract.test.ts` |
| `features/editor/control-item/common/caption-words-edit.ts` | `caption-words-edit.test.ts` |
| `features/editor/control-item/floating-controls/caption-preset-plan.ts` | `caption-preset-plan.test.ts` |
| `features/editor/data/effect-capability-manifest.ts` | `display-name-independence.test.ts`, `effect-capability-manifest.test.ts` |
| `features/editor/engine/range-effects.ts` | `audio-range-effects.test.ts` |
| `features/editor/media/detect/extension.ts` | `media-format-support.test.ts` |
| `features/editor/menu-item/ai-voice-add.ts`, `sfx-add.ts`, `voice-over-add.ts` | their own tests |
| `features/editor/panels/components/audio-readout-provenance.ts` | `audio-readout-provenance.test.ts` |
| `features/editor/render/preview-cache/invalidate-rules/index.ts` | `keyframe-cache-invalidation.test.ts` |
| `features/editor/snapshot-capture.ts` | `snapshot-capture.test.ts` |
| `lib/animation/adapters/{keyframe,remotion,wasm}.ts` | `animation-adapters.test.ts` |
| `lib/animation/alias.ts` | `animation-catalog-compat.test.ts`, `text-canonical-writers.test.ts` |
| `lib/animation/core/time.ts` | `animation-core-time.test.ts` |
| `lib/animation/drivers/framer.ts` | `animation-drivers.test.ts` |

Recommendation: most of these are small pure helpers whose production surface was superseded (e.g. `menu-item/*-add.ts` by the AI tools). Deleting code+test removes 2,622 lines and 22 test files' worth of maintenance. If any is intended future functionality (e.g. `range-effects`, `time-stretch/apply`), repair it instead. This needs product intent, so it is not in the approve-ready batch.

---

## 3. Do not delete: correct the classification

| Proposed | Verified reality | Recommendation |
|---|---|---|
| Delete `control-item/` and `menu-item/` wholesale | `menu-item/` is unreachable (only `control-item.tsx` imports it). `control-item/` has 17 live files used by shipped panels. | Delete the 30-file dead subset + `menu-item/` cluster; keep the 17 live files. |
| Delete `octavius_compute_scopes` | It is a real Rust implementation (`commands/scopes.rs:29`) with no UI caller; the scopes panel computes in JS and a performance report identifies that as a bottleneck (FE-002). | **Repair:** wire the panel to the Rust command (and drive it by events, not a 60 Hz rAF). Delete only if the product rejects the feature. |
| Delete the `audioMeters` "panel" | It is only a visibility key; no component exists. | Remove the key (1.5), not a component. |
| Delete `verify/integrated-*` probes | 57 files; CI references only `bridge-wiring-gate`, the historical guard and `timeline-parity`. Many are named after known defects (d10, d24, dialog, source, stress). | Preserve or archive; deleting risks losing reproduction evidence. Reassess each against `docs/` references first. |
| Delete `trimora-bootstrap` | No packaging/script reference was found, but it is the only update/install path and a product-intent question. | Defer; confirm whether an updater is planned before deleting. |
| "Retired WebGL stubs" | No concrete file set could be identified; WebGL2 fallback code is live (`webgpu-preview-canvas`, `curve-lut`). | Unverified - provide the file list or drop this item. |
| Unused `craft-media` codec features | `octavius-audio-lab-core` enables `decode-native` (which pulls many craft-media features); the shell enables only `pcm-encode`. This is the EO03-CRAFT workstream's job. | Defer to EO03-CRAFT after a dependency-tree check. |
| Legacy `CpalSink` | `audio_sink.rs` also contains the live `NullSink`/`PreviewAudioSink` used by the shell (`state/core.rs:72,472`; `lib.rs:88`). `legacy-audio-sink` is never enabled (only its own declaration). | Delete the `cpal_impl` module + `Cpal` variant + feature (do it with WP-05 audio work, not blind file deletion). |

---

## 4. Dependency and test impact summary

- **Manifests:** remove `ner-capabilities` from 3 manifests; remove 3 npm deps; no Cargo dependency becomes unused from the other deletions (`rayon` stays; `octavius-format` autosave uses only `std`).
- **Re-exports/registrations:** 4 re-exports (`render-graph` x2, `renderer` x1, `octavius-format` x1), 1 IPC registration (`app.rs:99`), 1 allowlist entry, 1 panel-visibility key family.
- **Tests to delete/update:** the thumbnail contract assertions (`native-media-client-contract.test.ts:84-132`); the `BatchMemberGuard` test block; `queue` reap tests if any; 22 UI test files if the decision batch is deleted.
- **Tests to keep:** every failing test identified in the forensic register (VCS three-representation, TS native-driver, shell worker-clock, GPU goldens, timeline parity, audio fidelity, GStreamer, Skia, SAM2). A failing test is not dead code.
- **Nothing in this report touches** the VCS library, the recovery journal, adopted FilmCraft/RNNoise/cpal code, GStreamer/FFmpeg/wgpu/Skia/Symphonia/rubato/Whisper/ONNX, or any existing effect/transition.

## 5. Proposed execution order (after approval)

1. Empty directories (zero risk, untracked).
2. Dead Rust modules + re-exports + `BatchMemberGuard`/`reap` (run the 3 affected crate suites after).
3. Dead UI subset (119 files) + `audioExtractor`/@ffmpeg/public WASM; run `tsc --noEmit` and the full TS suite after.
4. Panel key + dead constants + thumbnail IPC + `ner-capabilities`; run engine/export/shell checks.
5. Historical logs (tracked deletion).
6. Decide the 22 test-only files and the compute-scopes repair.

Each step is a separate change with a green (or explicitly unchanged) test run before the next.

---

# Execution record (2026-12-21)

**Mode:** implement/migration inside the approved deletion inventory. **No staging, commit, push, reset, stash or clean was performed.** Branch and HEAD unchanged: `production-readiness` / `e0e39ab8d52707fc97b9bb6c51229508b827ce46`.

## Final deletion manifest

| Category | Expected | Actual |
|---|---|---|
| Empty directories | 7 removed | **7 removed** (they contained only empty subdirectories) |
| Dead Rust modules/APIs | all approved | **6 removed**: `RenderGraphCache`, `TransitionCache`, `renderer::parallel`, native autosave ring, `BatchMemberGuard`, `PreviewRenderQueue::reap` (with declarations/re-exports) |
| Unreachable UI | 119 approved | **93 removed**; **48 preserved** (22 restored because tests read them as text, 25 test-closure files, 1 ambient `.d.ts`) |
| Dead audio extractor | removed | **removed** (had already been deleted with the UI batch; absence confirmed) |
| npm dependencies | 3 removed | **3 removed** (`@ffmpeg/core`, `@ffmpeg/ffmpeg`, `@ffmpeg/util`) |
| WASM assets | removed | **removed** (`public/ffmpeg`: 32,232,419 B wasm + 111,804 B js) |
| Dead panel/constants | removed | `audioMeters` removed from 4 files. **`ADD_ITEMS`/`LAYER_DELETE` retained** - see deviation 2 |
| Thumbnail IPC | fully removed | **removed**: TS interface + impl, Rust command, `app.rs` registration, allowlist entry, 2 contract assertions, stale doc comments |
| Capabilities crate | removed | **removed** + 3 manifest entries (export workspace now 19 packages) |
| Historical logs | 2 removed | **2 removed** (`rust/export/test_out.txt`, `tests2.txt`) |
| Test-only UI files | 22 preserved | **22 preserved** (plus 25 closure and 1 ambient) |
| Live control-item files | 17 preserved | **17 preserved** |
| Compute scopes / updater / verification probes | preserved | **preserved** (57 probes) |

## Deviations, with cause

1. **UI deletions: 93, not 119.** After deleting 116 files, `tsc`/tests proved 23 were still consumed by tests that read source files as text (relative paths such as `menu-item/texts.tsx`, not imports), so the import-graph scan could not see them. Per the governing rule (test-referenced unreachable code is preserved), 22 were restored byte-exactly (14 tracked from git, 8 untracked from an existing worktree after matching the pre-deletion census sizes) and `webgpu-ambient.d.ts` (ambient declaration, no importer by design). Their transitive closure (25 files) remains in the "decide" batch.
2. **`ADD_ITEMS`/`LAYER_DELETE` retained.** The preserved `control-item/common/caption-words.tsx` still dispatches them; removing them would break preserved code. They can be removed together with that file when the test-only batch is decided.
3. **One related residue not removed (out of approved scope):** `FLOATING_PANEL_IDS` in `layout/editor-context.tsx:48` still contains `"audiometers"` although no component renders audio meters. Reported for a follow-up decision.

## Validation executed

| Check | Result |
|---|---|
| `cargo test -p ner-render-graph -p ner-renderer --lib` | 1/1 and **471/471** pass |
| `cargo test -p octavius-format -p octavius-preview-cache -p octavius-app --lib` | **24**, **74**, **289 passed + 1 ignored** |
| `cargo metadata` (engine, export, shell) | all resolve; export = 19 packages; no `ner_capabilities` references |
| `cargo check -p octavius-tauri-shell --lib` | **Finished** (1m39s), only pre-existing warnings |
| `tsc --noEmit` | **exit 0** |
| `node verify/bridge-wiring-gate.mjs` | **PASS** (275/275 commands) |
| `native-media-client-contract.test.ts` | **7/7 pass** |
| Final full editor suite | **4,149 tests, 4,144 pass, 5 fail** - the 5 are pre-existing and unrelated (2 integrated-four-panel, 1 native-command-snapshot, 2 native-content-driver-contract) |
| `git diff --check` | **clean** |
| Removed-symbol sweep | zero source references to removed symbols/packages (only documentation JSON and stale comments, now cleaned) |

**Pre-existing failures preserved, not caused or hidden by this cleanup:** 5 editor TS, 8 shell library, 4 VCS three-representation, 1 evaluation text-shadow, 2 load-sensitive GPU `cold_start` flakes (pass isolated). One load-sensitive `diff-based-undo` timing test flaked in an intermediate run and passes alone; it is not in the final 5.

## Protected subsystems

No functional change to the VCS library or recovery journal, rendering contracts or pipeline, audio engine, CRAFT codec work, adopted FilmCraft/RNNoise/cpal components, GStreamer/FFmpeg/wgpu/Skia/Symphonia/rubato/Whisper/ONNX integrations, or existing effects/transitions/masks/rotoscoping/captions/editing features. The only edits in shared Rust files were the approved removal of dead module declarations/re-exports.

## Environment notes (reported, not attributed)

- An untracked root `pnpm-lock.yaml` observed at the start of the session later disappeared from the working tree; the tracked lockfile actually used by the editor (`apps/editor-ui/pnpm-lock.yaml`) is intact and was updated. The working tree is shared with other agent workstreams, so no attribution is made.
- Three tracked files under `analysis-output/` appeared deleted without any command of this assignment targeting them; they were restored exactly from HEAD (diff insertions returned to the baseline 5,044).

