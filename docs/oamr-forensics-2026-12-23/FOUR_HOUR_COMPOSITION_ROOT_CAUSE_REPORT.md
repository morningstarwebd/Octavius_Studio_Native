# Four-Hour Composition Root-Cause Report

**Target Fixture:** `docs/performance-investigation/OCTAVIUS_FULL_STRESS_TEST/12_CINEMATIC_PRODUCTION/project-4h-v3.json`  
**SHA-256:** `8e2191f5b30dfdf6b35c43935cc411dd8833a503de9b537c67997aac34f81a37`  
**Size:** `3,248,252` bytes (3.10 MiB)

---

## 1. Fixture Identity & Complexity Verification

Direct schema-aware inspection of `project-4h-v3.json` resolves the prior inventory discrepancy (2,640 clips vs 15 entries):
- **Format:** `schema_version: 1`, `project.version: 2`, root sequence `62b5f7c5-5ea8-4fd9-b3f2-3932f378f9e9` (`14,400,000.0 ms` = **4.000 hours** at `30.0 fps`).
- **Tracks:** `16` (`tracks` dict).
- **Clips:** `2,640` (`video`: 912, `audio`: 768, `caption`: 960).
- **Effects:** `880` clips carry `appliedEffects` (total **1,760** effect instances).
- **Masks:** `377` clips carry `details.masks` (total **377** masks).
- **Keyframes:** `528` entries in `keyframesByClip`.
- **Transitions:** `15` entries in `transitions` (this is the "15" count confused in earlier summaries, alongside `16` `mediaAssets`).
- **Media References:** `16` `mediaAssets` (`asset-0`..`asset-15`), all with `nativePath: null, sourceUrl: null` (logical IDs bound at runtime by stress drivers).

---

## 2. Four-Hour Subsystem Behaviour & Root Causes

### 2.1 Project Loading, Saving & Autosave
- **Observed:** Loading `project-4h-v3.json` takes ~132+ ms (2,000-clip reopen baseline = 132 ms debug). Saving via `octavius_project_save` (`apps/desktop/src-tauri/src/commands/project.rs:179-184`) writes the file and then executes `serde_json::to_string(&project)` **a second time** solely to compute `s.len()` (~3.25 MB redundant serialization).
- **UI Autosave:** `apps/editor-ui/src/features/editor/layout/editor-storage.ts:119` runs `localStorage.setItem(PROJECT_STORAGE_KEY, JSON.stringify(project))` synchronously on the UI thread, consuming ~3.25 MB of the browser's ~5–10 MB `localStorage` quota and blocking the main thread on large edits.

### 2.2 Timeline Editing (`Store::dispatch` & `History`)
- **Observed (`OFS-20261223-CINEMATIC-4H-01`):**
  - Delta-backed edits (`MOVE`, `SPLIT`, `DELETE`, `TRANSFORM`, `UPDATE_EFFECT`) complete in **0.99 – 1.41 ms** p50.
  - Snapshot-fallback edits (`ADD_EFFECT`, `REMOVE_EFFECT`, `TOGGLE_EFFECT`, `KEYFRAMES`, `ROLL`, `SLIDE`, `SLIP`) spike to **96.0 – 152.2 ms** p50 (max **292.6 ms**).
  - Batch edits (`Store::begin_batch` / `end_batch`, `dispatch.rs:448-579`) unconditionally clone the entire `Project` at `begin_batch`, check `before != self.project` (O(N)), clone `before` a second time (`let mut replay = before.clone()`) to validate merged deltas, and fall back to `History::push(&before)` (3.25 MB JSON serialization) whenever `merge_clip_edits` cannot merge heterogeneous edits (proven by `splitcompare`: `split+move` took 56.4 ms vs 4.3 ms for `split`).
- **Correctness Defect (`OFS-D-001`):** `History::push` (`history.rs:663-666`) and `History::restore` (`history.rs:712-720`) round-trip `Project` through `serde_json` strings without `float_roundtrip`, causing 1-ULP `f64` drift on every snapshot undo/redo.

### 2.3 Preview Evaluation & Playback
- **Evaluation:** `EvaluationEngine::evaluate_indexed` (`ner-evaluation/src/lib.rs:146-219`) uses `TimelineIntervalIndex` (`O(log N + K)`), avoiding full-clip scans during evaluation. However, **debug builds** run `IndexSignature::of(project)` (`O(N)` over 2,640 clips) on every call (`#[cfg(debug_assertions)]` at `lib.rs:182-183`).
- **Shell Hot-Path Leak:** `collect_skipped` (`apps/desktop/src-tauri/src/preview_pipeline/render.rs:602-627`) runs on **every rendered and cache-hit frame** in the live preview worker (`preview_loop/render.rs:758`) and performs an **unindexed `O(N)` scan** over `snapshot.project.clips.values()` (all 2,640 clips).
- **Snapshot Rebuild on Edit:** `preview_pipeline/snapshot.rs:488` calls `octavius_playback::scene::project_to_state(&project)` on every render-relevant edit (`72 ms` debug for 2,640 clips).

### 2.4 Audio & Export Qualification Status
- **Four-Hour Export:** **NOT QUALIFIED / BLOCKED** for full runtime execution (14,400 s @ 30 fps = 432,000 frames; at 720p multilayer 40.47 ms/frame release rate, video rendering alone would take ~4.85 hours, plus `ClipVoice::new` in `ner-audio` decodes all 768 audio clips twice in a pre-pass before streaming a single sample).
- **Four-Hour Playback:** **CONDITIONAL / UNQUALIFIED AT HIGH LAYER COUNTS** — metadata editing and interval-indexed evaluation scale to 2,640 clips, but 12+ concurrent video streams hit the decoder CPU/process cliff (`decode_stress.rs`: 3,577 ms p95 at 12 streams) and `collect_skipped` + `project_to_state` add per-frame/per-edit O(N) overhead.
