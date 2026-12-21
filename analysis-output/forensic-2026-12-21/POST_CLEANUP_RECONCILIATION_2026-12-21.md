# Post-Cleanup Repository-State and Architecture Reconciliation

**Date:** 2026-12-21 · **Repository:** `D:/Octavius_Studio_Native`
**Question answered:** *What is actually left in the repository now, and how does the surviving implementation map to the defective pipeline?*
**Method:** fresh read-only state capture at the current HEAD (not the earlier snapshot), content checks against HEAD, existence checks for every cited architecture path, and a compatibility read of the workspace/panel storage. No file was modified in this reconciliation.

---

## 1. Frozen state (captured now, not assumed)

| Field | Value |
|---|---|
| Branch | `production-readiness` |
| HEAD | **`4f826cbe9`** - "chore(add): verify/timeline-parity.mjs" |
| Distance from the cleanup's starting HEAD | **225 commits** after `e0e39ab8d` |
| Working tree | **0 modified, 0 deleted, 0 staged**, 15 untracked entries |
| Stashes | 2 entries, both dated **2026-11-29** (`On node-editor` / `On (no branch)`), unrelated to this work |
| Tracked diff / staged diff | empty / empty |

**Material state change since the cleanup report:** another actor committed the working tree (225 commits, including the previously untracked release-gate workflow, scripts, tests, parity runner and the cleanup itself). I did not create those commits; the cleanup report's statement "no commit occurred" was true when written and is now superseded by external history. No attribution is made. The two stashes predate this session and were not created by it.

### Cleanup content verified in HEAD (not presumed)
| Check | Result |
|---|---|
| UI delete records absent | **93 / 93** |
| UI preserve records present | **48 / 48** |
| `@ffmpeg/*` in editor `package.json` | absent |
| `audioMeters` in panel visibility | absent |
| `octavius_extract_thumbnail` registration / TS `extractThumbnail` | absent / absent |
| `ner-capabilities` crate and manifest entries | absent (export workspace resolves 19 packages) |
| Dead Rust modules (`cache.rs`, `transition_cache.rs`, `parallel.rs`, autosave) | absent |

## 2. Reconciliation of the two anomalies

### 2.1 The `analysis-output` files
- `analysis-output/{report.json,files.csv,REPORT.md}` are **tracked and clean at HEAD**.
- `docs/analysis-output/{...}` are **untracked and not identical**: report.json 5,612.8 KB vs 5,860.2 KB, files.csv 777.6 vs 782.9 KB, REPORT.md 107.5 vs 109.3 KB (different SHA-256). They are two different generations of the same analysis, not copies of one file.
- **Did the restore lose local changes?** No. At baseline the three files were unmodified (no `M`/`D` entries for them), and the aggregate tracked diff insertions were exactly **5,044 before and after** the restore. Restoring HEAD therefore restored the only existing content. The `docs/analysis-output` copies are a separate untracked artifact and are left untouched.

### 2.2 The root `pnpm-lock.yaml`
- It was **untracked and never in git history** (`git log --all -- pnpm-lock.yaml` is empty). There is no committed state to recover or lose.
- The lockfile actually used by the editor, `apps/editor-ui/pnpm-lock.yaml`, is **tracked, present and intact** (updated by the cleanup with 35 deletions and no unrelated churn).
- Conclusion: no repository state was lost; the untracked duplicate disappeared in a shared working tree and cannot be attributed.

## 3. Surviving architecture baseline (current HEAD)

```
USER
  │
  ▼
apps/editor-ui   Next.js / React / TypeScript
  EngineStore (optimistic mirror) ── verify/timeline-parity.mjs (120 ops, 8 rates, PASS)
  bridge/dispatch-facade.ts → CommandMailbox → bridge/native-content-driver.ts
  panels: project-panel.tsx · timeline/header.tsx · export-workspace · player/webgpu-preview-canvas.tsx
  stores: store/upload-store.ts · bridge/media-reconciliation.ts
  │
  ▼  Tauri 2 IPC  (275 commands, app.rs generate_handler!)
apps/desktop/src-tauri
  Rust authority: octavius-app/src/dispatch.rs + dispatch_fenced.rs
    └ octavius-core: reducer · history.rs · model.rs · keyframes.rs · ripple_delete/planner.rs
  media:      commands/media.rs · media_ops.rs · asset_store.rs · octavius-media
  persistence: persistence_ops.rs · octavius-format (bare project JSON + atomic write)
  VCS:        octavius-vcs  (product switch OFF: state/core.rs + TS native-vcs-client.ts)
  preview:    preview_loop/delivery.rs · preview_pipeline · preview_render · octavius-playback
  export:     commands/export.rs → ExportQueue → ner-runtime
  shell:      state/core.rs (72 fields) · process_lifecycle.rs · media_fetch.rs
  │
  ▼
rust/export  19 packages
  snapshot → evaluation (lib.rs · clip_eval.rs · keyframe_eval.rs)
           → render-graph/builder.rs → renderer/timeline/{core,clips}.rs  or  gpu/executor/{core,fp16}.rs
           → encoder · audio · muxer → runtime/{pipeline,validate,native_config}.rs
```

## 4. Surviving implementation → defective pipeline

Each row names the surviving files that own the defect, so repair starts at the right boundary. All paths verified present at this HEAD.

| Defect | Severity | Surviving owner(s) | Repair boundary |
|---|---|---|---|
| D-01 merged clips blank on GPU | P0 | `rust/export/crates/render-graph/src/builder.rs:1134-1146`; `renderer/src/timeline/clips.rs:1246`; `gpu/src/executor/core.rs` | Expand merged interiors in `evaluation` before graph build, or add a GPU merged node; GPU/CPU golden |
| D-02 hidden tracks render | P0 | `evaluation/src/clip_eval.rs:152`; `evaluation/src/lib.rs:113-123`; `snapshot/src/project_state.rs:229`; editor `render/export/snapshot.ts` | One hidden gate in evaluation; fixture |
| P-N1 4 MiB delivery gate | P1 | `apps/desktop/src-tauri/src/preview_loop/delivery.rs:10,326` | Gate on in-flight bytes only / admit one frame |
| R-N1 double opacity on GPU | P1 | `render-graph/src/builder.rs:318,343,791`; `gpu/src/shaders/composite.rs:174` | Apply once at the layer; pixel test per clip type |
| R-N7 FP16 preflight gap | P1 | `gpu/src/executor/fp16.rs:37-47`; `preflight/src` | Preflight gates by the executor's own list |
| D-03 lock bypass on ripple trim | P1 | `octavius-core/src/reducer/trim.rs:206-232`; `reducer/locks.rs:115-147` | Full move-set lock validation |
| D-04 batch undo corruption | P1 | `octavius-app/src/dispatch.rs:423-431,570-578` | Decline undo while `batch_depth > 0` |
| D-05 ripple wipes solo/effects | P1 | `octavius-core/src/ripple_delete/planner.rs:509-517` | Remove the two struct overrides |
| D-12 sequence export broken | P1 | `runtime/src/native_config.rs:38-42`; `muxer/src/lib.rs:444-459`; `commands/export.rs` | `%06d` pattern + streaming, or remove formats |
| D-15 weak export validation | P1 | `runtime/src/validate.rs:70-150` | Content, codec, container and audio-duration checks |
| EXPORT-N1 missing-source time domain | P1 | `runtime/src/pipeline.rs:682-710`; correct helper `snapshot/src/validate.rs:307-315` | Intersect with `start_frame`/`end_frame` |
| D-18 audio prep latency | P1 | `octavius-playback/src/audio_session.rs:1921-2270`; `ner-audio` | Profile, cut prep, reuse windows (the "34 s" figure is unsupported) |
| D-19 window effect discontinuity | P2 | `audio_session.rs:4184-4310,5289-5315`; `audio/src/lib.rs:807-826` | Carry rack state or crossfade |
| D-20 one-shot resampler | P2 | `audio/src/lib.rs:2560-2626` | Streaming resampler with flush/delay compensation |
| AUDIO-N6 volume discontinuity | P1 | `audio/src/rack/automation_helpers.rs:164-191` | One unit convention |
| AUDIO-N1 device stride | P2 | `audio_session.rs:4544,4616-4642` | Real channel count + mapping |
| D-22 extracted-audio unit | P1 | `commands/media.rs:1182`; `commands/audio_lab.rs:310` | milliseconds with a unit type |
| D-23 fingerprint loss | P2 | `commands/media.rs:1316-1333`; `upload-store.ts:988-1001`; `reducer/reduce.rs:843-855` | Preserve probe; merge instead of replace (mechanism corrected) |
| MEDIA-N1 lossy mirror | P1 | `upload-store.ts:988-1001,1350-1372`; `bridge/media-reconciliation.ts:366-398` | Send/merge the full record |
| D-24 inventories/no GC | P2 | `octavius-core/src/model.rs:1170-1201`; `persistence_ops.rs:66-83`; `octavius-media/src/registry.rs:216-227` | One inventory, delete command, GC |
| D-26 VFR unused | P2 | `octavius-media/src/media_probe.rs:59,349-379`; `decoder/src/video_provider.rs:1095` | Honour timestamps or reject VFR |
| D-27 VCS/recovery unreachable | P1 | `apps/desktop/src-tauri/src/state/core.rs:43-46`; `native-vcs-client.ts:29,472` | One switch source; enable or remove |
| D-28 Ctrl+S no-op | P2 | `navbar.tsx:110-141` | Bind to project save |
| D-29 unversioned project file | P2 | `octavius-format/src/lib.rs:36-43,136-141`; `persistence_ops.rs:66-78` | Versioned envelope + migration |
| D-30 restore overwrites newer edits | P2 | `commands/vcs.rs:55-74,249-589`; `history-workspace-modal.tsx` | Expected-revision guard + barrier |
| D-31 recovery session lifecycle | P2 | `octavius-format/src/recovery.rs`; `commands/vcs.rs:609-665` | Rebind/close on project switch |
| VCS-N2 three representations disagree | P1/P2 | `octavius-vcs/tests/three_representation_test.rs:40`; `octavius-vcs/src`; `octavius-format/src/lib.rs` | Shared canonicalization; decode idempotent |
| D-32 shutdown disconnected | P2 | `app.rs:682-701`; `process_lifecycle.rs:175-249`; `preview_render/service.rs:188-193` | One coordinator on exit |
| D-33 software-decode latch | P2 | `decoder_policy.rs`; marker in app data | PID-liveness check |
| D-34 double reconcile | P2 | `octavius-preview-cache/src/store.rs:159`; `preview_render/service.rs:259` | Single reconcile, off-thread |
| D-37 GPLv3 FFmpeg | S2 | `tauri.conf.json` bundle; `ffmpeg-9.0.2-essentials_build/LICENSE.txt`; packaging | Notices + source offer, or LGPL build |
| D-39 SSRF | S3 | `media_fetch.rs:17-48,147-160`; `browser/acquisition_engine.rs`; browser fence | Validate resolved IPs and every hop |
| D-40 CSP/scopes | S3 | `tauri.conf.json`; capabilities | Tighten CSP, fix `$APPDATA` scopes, drop unused `fs:default` |
| D-41 CI minority | P1 | `.github/workflows`; `scripts/ci/windows-release-gate.ps1` (now committed) | Full suites + installer + clean-VM test |
| D-43 caption accuracy | P1 | `octavius-captions/tests/eval_real_audio.rs:62-87` | Committed fixture + measured WER/CER |

## 5. Residue register and decisions

| Item | Verified state | Decision / recommendation |
|---|---|---|
| `"audiometers"` in `FLOATING_PANEL_IDS` (`layout/editor-context.tsx:48`) | No DOM element has that id, no setter uses the string, and the saved `workspace` field stores a workspace name (`ui.workspace`, e.g. "edit"), not a panel id - so it is **not persisted**. Consumers are `resizable-panel-wrapper.tsx:77` and `use-panel-fullscreen-animation.ts:25`. | **Safe to remove.** It is runtime-unreachable and has no saved-state compatibility impact. Not removed in this reconciliation (scope). |
| **`audioMeters` removal compatibility** | New finding: `workspace-storage.ts:19-22` accepts a saved visibility object only if **every key** is in `PANEL_KEYS` or `LEGACY_PANEL_KEYS`. `audioMeters` is no longer in either, so any pre-cleanup saved workspace containing it is **silently filtered out** by `listWorkspaces()`. | **Add `audioMeters` to `LEGACY_PANEL_KEYS` and strip it in `stripLegacyVisibility`**, so old saved workspaces still load. This is a small real regression from the cleanup. |
| 22 restored + 25 test-closure UI files | Preserved; tests import them or read them as text. | Decide feature-by-feature; do not bulk-delete and do not delete their tests to get green. |
| `octavius_compute_scopes` | Implemented in Rust, no UI caller; scopes panel computes in JS. | Repair by wiring the panel (and drive by events) - a separate task. |
| `trimora-bootstrap` | No packaging reference; excluded from the workspace; installer prints a stale "Trimora" name. | Product decision: is an updater part of the product? Do not delete until answered. |
| 57 `verify/integrated-*` probes | Not referenced by CI (only bridge-wiring, historical guard, timeline parity are). | Classify as regression evidence / active tooling / obsolete; preserve meanwhile. |
| `CpalSink` (`audio_sink.rs`) | Live `NullSink`/`PreviewAudioSink` used by the shell; `CpalSink` is behind a never-enabled feature. | Remove only the `cpal_impl` module + `Cpal` variant + feature during audio work. |
| CRAFT codec features | `octavius-audio-lab-core` enables `decode-native`; shell enables only `pcm-encode`. | Separate measured dependency investigation (EO03-CRAFT). |

## 6. New baseline for the defect-correction phase

- **Code identity:** `production-readiness` @ `4f826cbe9`; clean except 15 untracked evidence/artifact entries.
- **Known-red baseline that must stay visible:** 5 editor TS failures (2 integrated-four-panel, 1 native-command-snapshot, 2 native-content-driver-contract) · 8 shell library failures · 4 VCS three-representation failures · 1 evaluation text-shadow failure · 2 load-sensitive GPU `cold_start` flakes (pass isolated). One `diff-based-undo` timing test is load-flaky and passes alone.
- **Green evidence available now:** engine/render/audio/runtime suites listed in `BENCHMARK_BASELINE.json`; bridge-wiring gate PASS; timeline parity PASS (120 ops, 8 rates).
- **Not available:** live UI E2E, clean-machine install, Premiere/Resolve execution, full playback suite on this 8 GB host, caption accuracy.
- **Architecture map:** `ARCHITECTURE_DUPLICATION_MAP.md` remains valid; section 4 above supersedes the pre-cleanup file inventory for repair ownership.

## 7. Confirmations

- This reconciliation made no file changes.
- I performed no staging, commit, push, reset, stash or clean at any point. The HEAD advance and the disappearance of the untracked root lockfile are external to my actions and are reported, not attributed.
- Protected subsystems (VCS library, recovery journal, rendering contracts, audio engine, CRAFT, adopted components, codec integrations) were not functionally modified by the cleanup.
