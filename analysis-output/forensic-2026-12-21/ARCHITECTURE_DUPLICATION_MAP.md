# Architecture Duplication Map

**Date:** 2026-12-21 · **Repository:** `D:/Octavius_Studio_Native` at HEAD `e0e39ab8d` (working tree dirty; evidence is from the working tree unless stated).

**Rule used:** a duplicated implementation is a defect only when two components claim the same responsibility and can disagree. Deliberate projections (UI mirror, preview cache vs disk artifact store) are kept, but must be proven equal by an executing gate. This map records the owner, the duplicate, the evidence that they disagree, and the canonical contract.

---

## 1. Ownership summary

| Domain | Canonical owner | Duplicate / projection | Do they disagree? | Verdict |
|---|---|---|---|---|
| Project state | Rust `Store` (`octavius-app::dispatch`) | TS `engineStore` reducer (optimistic mirror; sole store off-shell) | Yes, outside the parity script's coverage | **Keep the mirror; extend the gate** |
| Time mapping | `octavius-core` rational timebase + typed domains | f64 ms on the wire; seconds in `MediaAsset.duration`; frames in the UI | Yes (D-07, D-22, source_ms rounding) | **One typed time contract per boundary** |
| Media inventory | None (three writers) | `Project.uploads`, `Project.media_assets`, `Project.assets`, `ui.folderVideos` | Yes (D-24, D-25) | **Unify to one typed inventory** |
| Persistence | User project file (document) | LocalStorage autosave, recovery journal, VCS DAG, undo history | Yes (D-29, D-31, N-01, N-03, N-13) | **Declare one authority per purpose; remove dead ones** |
| Command entry | `octavius_dispatch_fenced` | `octavius_dispatch`, clipboard endpoints, VCS direct invokes | Yes (D-10; VCS bypasses mailbox) | **One entry point with operation classes** |
| Video rendering | Shared evaluation + render graph | GPU executor vs CPU `TimelineRenderer`; TS export snapshot vs native preview projection | Yes (D-01, N1, N2, N8, N13) | **One semantic reference + executing parity per clip type** |
| Transition table | None (several allowlists) | `from_str` arms, SUPPORTED 48, CPU_ONLY 85, VERIFIED 155 entries (133 distinct), parity-verified 69/68, 3 broken | Yes (D-16, compiler-confirmed) | **One generated table** |
| Keyframe sampling | `ner-curves` numeric core | UI sampler, `octavius-core::keyframes`, `evaluation::keyframe_eval` | Yes (N3, N4, N5) | **One sampler consumed by all three** |
| Audio DSP | `ner-audio` rack | Preview whole-buffer path vs export streaming path; legacy `CpalSink` | Yes (D-19, D-20, A-N5) | **Preview uses streaming primitives; delete legacy sink** |
| Captions | `caption-clip-factory` | ≥5 creation paths, legacy caption UI, global last-job id | Yes (UI investigation N5, N6) | **One factory + one job identity** |
| VCS enablement | None (two constants) | Rust `VCS_ENABLED`, TS `VCS_ENABLED` | Yes (D-27) | **One switch source** |

---

## 2. Project state: two reducers, one narrow parity gate

**Canonical:** Rust `Store` over `octavius_core::model::Project`; the TS store is an optimistic preview under native authority.
**Gate:** `verify/timeline-parity.mjs` drives 15 operations per rate across 8 frame rates (120 checks) through both reducers and compares canonicalized project JSON. **Executed 2026-12-21: PASS, 0 diffs, negative control active.**

**What the gate cannot see:**

- Its script covers `SET_FPS, SET_PROJECT_NAME, ADD_CLIP×2, MOVE_CLIP, TRIM_CLIP_EDGE (ripple:false), UPDATE_CLIP, SET_KEYFRAME_TRACK, SPLIT_CLIP, LINK_CLIPS, UNLINK_CLIPS, REMOVE_KEYFRAME_TRACK, DELETE_CLIP, UNDO, REDO`. It does **not** cover ripple trim, ripple delete, multi-track edits, track locks, batch gestures, clipboard, transitions, merged clips, speed/reverse clips.
- `canonicalize()` drops `sceneMoveableRef`, empty arrays (`appliedEffects`, `markers`, `guides`, `keyframes`, `effectIds`, `keyframeIds`) and `solo: false`. **By construction it cannot detect the D-05 track-flag wipe** (solo true→false is dropped; appliedEffects emptied is dropped).
- Known divergences outside the script: D-03 (lock coverage), D-05 (track flags), D-07 (three display→source mappings).

**Verdict:** the mirror is a deliberate architectural choice and should stay. The defect is that the executing gate covers a small fraction of the semantics that have already diverged. Contract: every semantic the TS mirror implements must be in the parity script or have a dedicated cross-language test.

## 3. Time domains

Observed representations: rational frame timebase (`octavius-core::temporal`), f64 milliseconds (snapshot/export), frame indices (UI ruler, decoder), seconds (`MediaAsset.duration`), and source-time vs display-time.

- D-22 is a unit bug at a boundary: `duration_ms: existing.duration` where `duration` is seconds.
- D-07: TS overwrite mapping vs Rust `source_at_ms` vs split/trim `timeRemap% × playbackRate`.
- `octavius-core::keyframes` defines a 4-ULP equality helper that `ner-curves`' sampler does not use.

**Contract:** one canonical rational time inside the engine; f64 ms only at the IPC/snapshot wire; explicit `SourceMs`/`DisplayMs`/`Frame` newtypes at each conversion; a single conversion module tested against a golden matrix for all 8 rates.

## 4. Media inventories

`Project` (measured, `octavius-core/src/model.rs:1170-1201`) carries `assets: HashMap<String, Value>`, `uploads: Vec<UploadedFile>` and `media_assets: Vec<MediaAsset>`, plus `ui.folderVideos` on the UI side.

- `REMOVE_UPLOAD` deletes only uploads; **no remove-media-asset command exists in either language**.
- Save rewrites the inventory (`octavius-app/src/persistence_ops.rs:66-78` prunes dangling clip refs and synthesizes missing media assets), so the file can differ from memory.
- Adoption re-registers media under a fresh id every boot (media investigation pending final detail).
- `AssetRegistry::unreferenced_assets` has no production caller.

**Contract:** one typed inventory keyed by content identity; `uploads` becomes a UI ordering/folder view over it; deletion command; GC driven by references from clips, VCS snapshots and history.

## 5. Persistence: five mechanisms, no declared authority

| Mechanism | Authoritative for | Status |
|---|---|---|
| LocalStorage autosave (`acs_project_v1`) | cross-launch session recovery | live; backup key `acs_project_v1_recovery` is written but never read |
| Bare project JSON | the user's document | live; no schema marker, unknown fields dropped |
| Recovery journal | crash snapshot | written in production, but `shutdown`/`mark_clean` have no production caller; UI unreachable |
| VCS DAG | version history | library substantial (623 tests pass, 4 fail); disabled in release |
| Undo history | in-session undo only | not persisted |

Additional conflict: the VCS working file `<project_id>.octavius` is a second project file; plain Save does not update it, and the VCS dirty guard checks only that file (persistence investigation N-01).

**Contract:** user file = document of record; recovery journal = crash only; VCS = explicit history; LocalStorage = last-resort fallback with a single documented precedence. Every other file representation must be derived, never independently written.

## 6. Dispatch entry points

- Fenced: `octavius_dispatch_fenced` via `CommandMailbox` (production write path).
- Unfenced: `octavius_dispatch` (used by clipboard and some paths), clipboard endpoints, VCS commands invoked directly through `invokeNative` (not the mailbox).
- D-10: the fenced path bypasses store-local commands outside a batch.
- VCS restore/combine/recover replace the live store without a revision re-check (D-30) and outside the mailbox ordering.

**Contract:** one command entry with an explicit `OperationClass`; persistence/history operations ordered behind in-flight edits; every store replacement guarded by an expected revision.

## 7. Rendering: one pipeline, two backends, two snapshot producers

Shared: `EvaluationEngine` → `RenderGraphBuilder` → `RenderPipeline` (GPU first, CPU fallback/routing). Preview and export both consume it. But:

| Divergence | Evidence |
|---|---|
| Merged clips: GPU emits alpha-0 solid; CPU renders children | D-01 (source re-verified) |
| Hidden tracks: flag carried, never read by evaluation/renderer | D-02 (source re-verified) |
| Opacity applied twice on GPU for Text/Caption (layer + node alpha) | render investigation N1 (mechanism verified in builder/shader; no pixel test) |
| Media opacity dropped inside non-dissolve transitions | render investigation N2 (source) |
| CPU merged path double-applies owning clip opacity | render investigation N13 (source) |
| Track-scoped video effects never applied | render investigation N8 (source) |
| FP16 profile supports 7 transition kinds; preflight does not gate the profile | render investigation N7 (source; zero fp16 refs in preflight verified) |
| Two snapshot producers: TS export snapshot vs native preview projection; mask keyframe units differ | render investigation (latent) |

**Contract:** define one semantic reference (the CPU renderer is the more complete implementation today), then require every GPU clip type to pass a pixel golden against it. Route unsupported types explicitly to CPU rather than emitting blank nodes.

## 8. Transition and effect registries

- `TransitionKind::from_str` has 158 arms / 135 distinct strings / **23 unreachable** (rustc confirmed 23 `unreachable_patterns` warnings during the runtime suite).
- Allowlists disagree: SUPPORTED 48, CPU_ONLY 85, VERIFIED 155 entries (133 distinct), `parity-verified.json` 69, TS 68, 3 export-allowlisted kinds declared broken. The named generator `verify/promote.mjs` does not exist.
- Effects: `EffectKind` 156 = `CPU_EFFECT_KINDS` 128 + 28 audio; 106 have GPU shaders; 22 are pinned CPU-only. The partition is currently consistent (render investigation verified) but is maintained by hand in several places.

**Contract:** one machine-readable capability table (kind, string id, backend tier, implementer), generated into Rust and TS; round-trip test exhaustive over all kinds.

## 9. Keyframe sampling

Three samplers: UI (`engine/keyframe-engine/part_01.ts`), engine (`octavius-core/src/keyframes.rs`), pixel evaluation (`evaluation/src/keyframe_eval.rs`). Confirmed drift:

- Export ignores legacy whole-keyframe `handles` (render investigation N3).
- `octavius-core` reads the left key's in-handle for the right key (N4; pinned by a test).
- `octavius-core::sample_number` drops preset params (N5).

**Contract:** `ner-curves` is the single numeric sampler; UI and engine import it (or are tested against a shared golden corpus).

## 10. Audio

Two execution styles for the same signal chain:

- Preview: whole-clip one-shot `SincFixedIn`, clip-sized buffers, full-buffer rack render, then 5 s windows with fresh rack state.
- Export: streaming `SincFixedIn` with persistent state and bounded flush, persistent clip/track racks, master limiter.

Also: the legacy `CpalSink` duplicates the output-stream builder and format-dispatch logic (dead in the desktop build), and the cpal session callback has the mono/multichannel stride bug A-N1.

**Contract:** preview and export share the same streaming primitives and the same stateful effect chain; the legacy sink is removed.

## 11. Captions

At least five creation paths produce different clip shapes for the same speech (timeline header, AI transcribe, media toolbar, menu adoption, AI caption tool), plus a legacy caption panel and a global `lastGenerateJobId` shared between header and AI. The word-regroup UI dispatches to an event bus with no subscribers.

**Contract:** one `caption-clip-factory` used by every entry point; per-job ids; remove the dead bus or implement its subscribers.

## 12. Enablement switches and dead surfaces

- VCS: Rust and TS constants, both false; recovery depends on the TS one.
- Dead product surfaces confirmed: menu-item/control-item family (no setter/mount), workspace save/load handlers (no producer), `audioMeters` panel key (no component), `octavius_compute_scopes` (no caller), legacy captions panel, `RenderGraphCache`, `TransitionCache`, `renderer::parallel`, native autosave ring, `BatchMemberGuard`, `preview_render::reap`.
- Empty crate directories with no manifest: `octavius-audio-session`, `octavius-audio-transit`, `octavius-compat`, `octavius-plugins`, `bitstream`, `h264-backend`, `h264enc`.

**Verdict:** remove proven-dead surfaces (E1) after confirming no dynamic dispatch/generated registration/plugin loading; keep adopted third-party functionality and its attribution.

---

## 13. Migration dependencies and regression risk (summary)

1. Render truth first (D-01/D-02/N1) with GPU/CPU goldens - it unblocks export correctness.
2. Timeline transaction integrity (D-03/04/05/06) with parity-script expansion - it unblocks persistence work.
3. Media inventory unification (D-24) before VCS/recovery product decisions, because both persist media.
4. Audio window/state continuity before preview/export parity claims.
5. Keyframe sampler unification before transition/effect parity can be trusted.
6. CI expansion last, but before any release claim.

Risk: the render and timeline repairs touch the same snapshot contract; doing them in the opposite order risks re-creating removed fields. Audio session is an 11,325-line file - changes there need window-boundary golden tests before refactoring.
