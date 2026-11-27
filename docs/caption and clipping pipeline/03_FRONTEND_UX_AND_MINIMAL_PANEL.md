# 03 — Frontend, exact user experience, and the minimum results panel

## 1. What you asked for (restated so we can measure against it)

1. The video editor already has a frontend; do **not** create another frontend/app for these subsystems.
2. Create only a **minimum results surface** that:
   - shows **progress** while generating;
   - shows the **preferred short clips** (typically 15–20) as playable/selectable results;
   - does the same for **captions**;
   - lets the user **select / accept / reject** results;
   - keeps results visible **until the user deliberately closes, cancels, or rejects** them;
   - can be **minimized / maximized** so the timeline stays usable;
   - then places accepted results on the timeline (captions → subtitle layer, clips → timeline).
3. Unselected results remain available until explicitly rejected.

---

## 2. Current user experience — captions

### 2.1 Trigger points

| Trigger | File | State |
|---|---|---|
| Timeline header "Generate Captions" button | `timeline/header.tsx:634-660` | Live, primary |
| AI agent "transcribe" tool | `ai/tools/ai-tools.ts:25-94`, `ai/utils/transcribe.ts:48-215` | Live, no progress UI |
| `useAutoCaption` hook | `hooks/use-auto-caption.ts:31-168` | Dead code — no consumers |
| `menu-item/captions.tsx` (Python `/api/transcribe`) | `menu-item/captions.tsx:335-357` | Stale path, effectively unreachable, still calls Python |

### 2.2 The flow step by step

1. **Configure:** `AutoCaptionModal` (`timeline/auto-caption-modal.tsx:19-79`) asks language, words-per-sentence (1–8), power level (1/2/3). Footer button "Generate Captions" (`:73`). No results UI.
2. **Model gate:** `header.tsx:211-227` probes models and opens `captions/model-setup-dialog.tsx:33-200` if none verified. That dialog shows RAM/disk facts, Quality (~1.08 GB) vs Lite (~190 MB), live download progress, cancel, and local GGUF import.
3. **Progress:** subscribing to `octavius://captions-progress` (`header.tsx:232-238`) renders a fixed 360 px inline overlay with spinner, status text, percent bar, and "Cancel generation" (`header.tsx:769-809`).
4. **Generation:** native `generate` converts the media to 16 kHz mono WAV using ffmpeg (`captions.rs:183-200`), runs the pipeline (`captions.rs:201-219`), maps layers (`captions.rs:221-235`).
5. **Result:** `header.tsx:250-257` reads **only** `layers[*].words`. The returned metrics (`totalChunks`, `accepted`, `rejected`, `avgScore`) are ignored by every caller.
6. **Commit:** words are regrouped by `wordsPerSentence`, styled, and written to the subtitle track (`header.tsx:261-389`) via the native dispatch facade.

**Critical UX fact:** there is **no results step**. Generation immediately mutates the authoritative timeline. There is no accept/reject gate, no candidate list, no persisted result set, and nothing to minimize/maximize.

### 2.3 Cancellation caveat
The pipeline checks a cancel flag (`captions.rs:218`), but the ffmpeg audio conversion (`captions.rs:187-200`) is an uninterruptible subprocess. Also, the TS client disables the invoke timeout (`native-captions-client.ts:117-123`, `timeoutMs: 0`), so a webview reload during generation can leave the promise unsettled.

---

## 3. Current user experience — clipping

### 3.1 Trigger
Right-click a **video** timeline clip → "Clip this video" (`timeline/clip-context-menu.tsx:203`). The menu manager stores `{clipId, clipName}` and opens `timeline/clip-this-video-panel.tsx` (`timeline-context-menu-manager.tsx:73,301-309,390-396`). This is the **only** UI entry point — no toolbar or menu item.

### 3.2 The flow step by step

1. **Checking:** panel starts in `checking` and calls `clippingResults(clipId)`. If a persisted set exists, it opens directly in `results` with **all candidates selected by default**; otherwise `start` (`clip-this-video-panel.tsx:38,64-87`).
2. **Start:** "Analyze clip" → `startClipping(clipId)` (`clip-this-video-panel.tsx:218-229,128-143`). Rust validates a video clip with a resolvable file, rejects a concurrent job with `CLIPPING_ALREADY_RUNNING`, and spawns a worker (`clipping.rs:86-199`).
3. **Progress:** panel shows percent, stage text, `ProgressBar` and Cancel (`clip-this-video-panel.tsx:232-241`), fed by `octavius://clipping-progress`. Terminal `octavius://clipping-done` (ok/cancelled/error/preview_count) comes from `clipping.rs:162-187`.
4. **Results:** panel re-fetches `clippingResults(clipId)` and renders a 1/2/3-column gallery of `<video>` cards with title, duration, score, story name, transcript snippet, and hook/body/ending lines (`clip-this-video-panel.tsx:250-299`).
5. **Select:** clicking a card toggles local React `selected` state (`:155-159,261-267`).
6. **Accept:** "Import N to timeline" calls `importClipping(clipId, selected, revision)` with `nativeHistoryClient.storeRevision()` (`:161-181`). Rust import is authoritative (`clipping_import.rs:17-146`); TS just closes the dialog.
7. **Reject:** there is **no per-candidate reject**. The only destructive action is "Delete results" with a `window.confirm` (`:183-199,256-258`), which deletes the whole set. Rust refuses deletion while any imported clip or media asset references the MP4s (`clipping.rs:236-261,277-292`).

### 3.3 Count and persistence
- Cap is `PREVIEW_TOP_K = 20` (`config.rs:11-12`); score gate 0.35, 15–90 s window, ≤30 s gaps mean **fewer than 20 (or zero) is normal**. There is no minimum 15.
- Set JSON + MP4s live under `app-data/clipping/sets/`, survive restart and panel close, and reopen when the same source clip is right-clicked.
- But there is **no `list` command**: `ClipSetStore::list` exists (`store.rs:165-179`) but no Tauri command calls it, so results cannot be discovered globally.

### 3.4 Bugs you will hit in this UI
1. **Model directory mismatch (critical):** caption setup installs to `<app-data>/models`, clipping looks in `<app-data>/clipping/models` and forces `Profile::Lite`. Every job fails closed with `ModelMissing`.
2. **Event race:** `onProgress`/`onDone` filter on `jobId` (`clip-this-video-panel.tsx:89-97`), but `jobId` is set only after `startClipping` resolves (`:135-136`). Early events (preflight/audio/transcribe 20–40%) are dropped; while `jobId` is null, *any* job's `done` event is accepted.
3. **Progress is not resumable:** closing the dialog unsubscribes (`:119-126`); reopening starts at `checking/start`. `octavius_clipping_status` exists but is never called, and completed jobs are removed from the queue.
4. **`<button>` cards contain `<video controls>`** (`:264-277`), so clicking player controls can also toggle selection.
5. **Progress moves backwards** (caption 40% → pipeline 20% / chunking 10%; see `02_… §3.2`).

---

## 4. UI surface inventory (live vs dead)

| Surface | File | Status | Notes |
|---|---|---|---|
| Auto Caption modal | `timeline/auto-caption-modal.tsx:22-79` | **Live** | Config only; no results |
| Caption model setup dialog | `captions/model-setup-dialog.tsx:33-200` | **Live** | Download/import, real progress |
| Caption generation overlay | inline `header.tsx:769-809` | **Live** | Transient 360 px, no minimize |
| CaptionReviewPanel | `panels/caption-review-panel.tsx:39-177` | **Dead** | Not imported anywhere; shows already-committed clips |
| CaptionPreview | `panels/caption-preview.tsx:51-135` | **Live** | Editing preview, not results |
| `menu-item/captions.tsx` | `menu-item/captions.tsx:31-164,335-357` | **Orphan** | Still calls Python `/api/transcribe` |
| `useAutoCaption` | `hooks/use-auto-caption.ts:31-168` | **Dead** | No consumers |
| Clip this video panel | `timeline/clip-this-video-panel.tsx:50-317` | **Live** | Only clipping UI; fixed Radix dialog `max-h-[86vh]`, `min(1100px,94vw)` |
| Timeline clip context menu | `timeline/clip-context-menu.tsx:203` | **Live** | Entry point |

There is no second Tauri window, no persistent results dock, and no GPUI-side equivalent.

---

## 5. Gap analysis against your requested minimum frontend

| Requirement | Today | Missing |
|---|---|---|
| Persistent results screen for captions | None — auto-commit | No caption result store, no `captions_results` command, no results component, no candidate IDs in the DTO (`captions_dto.rs:57-64`) |
| Persistent results screen for clips | Per-clip modal only | No global gallery, no `list` command, no dock |
| Progress display | Caption overlay yes; clipping yes while dialog open | Clipping progress lost on close; status unused; jobs deleted |
| Caption candidate gallery | N/A | Need typed caption candidates with stable IDs and a renderer |
| Clip candidate gallery | Up to 20 video cards exist | Not available outside a per-clip modal; no minimum 15 |
| Select / accept / reject | Clips: toggle + Import. Captions: none | No per-candidate reject; no persisted decision state; no accept gate for captions |
| Minimize / maximize | Neither surface implements it | Need collapsed/expanded state that survives re-open |
| Results persist until explicit rejection | Clips: whole set in app-data; captions: only as committed clips | No per-item reject; whole-set delete blocked once imported; captions cannot be recalled |
| Timeline insertion | Works for both | Captions unconditional (needs a new typed "accept selected" path); clips bake cuts into MP4 |

---

## 6. Recommended minimum design (concrete, buildable)

This is a design specification, not a claim that it exists. It is deliberately small and reuses current infrastructure.

### 6.1 One shared results shell
Create a single React component, e.g. `features/editor/results/generation-results-dock.tsx`, mounted once at the editor layout level (not inside a modal) with:
- **Header:** title ("Caption results" / "Clip results"), source name, state pill (working / ready / partial / error), **Minimize** and **Close** buttons.
- **Progress row:** phase label + percent bar + Cancel. For clipping, subscribe to progress events **before** starting the job and keep the subscription alive even when minimized.
- **Body:** tabbed gallery — `Captions` and `Clips` — each listing result sets.
- **Footer:** "Import selected to timeline" and "Reject selected".

Minimize collapses the body to a 40 px bar pinned above the timeline; the job continues and events keep arriving. Close hides the dock but **does not delete results** (only explicit Reject/Delete does).

### 6.2 Native additions (small, typed)
| Need | Addition |
|---|---|
| Caption results to show | Persist `PipelineResult` layers into a caption result store keyed by source clip id; add `octavius_captions_results(clip_id)` and `octavius_captions_delete(clip_id)`. |
| Caption candidate IDs | Add a stable `candidate_id` per caption layer/group in the DTO so "selected" survives reload. |
| Clip results discovery | Expose `octavius_clipping_list()` backed by `ClipSetStore::list`. |
| Resumable progress | Keep job records after terminal state; make `octavius_clipping_status` actually return completed jobs and feed the dock on mount. |
| Per-item reject | Add `octavius_clipping_reject(clip_id, candidate_ids[])` and `octavius_captions_reject(...)`, implemented as a typed edit of the persisted set (never delete MP4s still referenced by the timeline). |
| Correct model path | Point the clipping worker at `<app-data>/models` (or pass the same `data_dir` used by caption setup) and stop forcing `Profile::Lite` silently. |

### 6.3 Behaviour to preserve carefully (project engineering rules)
- Native stays authoritative: UI never writes project state directly; all imports go through the existing dispatch/import commands.
- Candidate-project rule for every mutation: clone → mutate → validate → publish; active project untouched on validation failure.
- Rejecting a result must not delete media referenced by timeline clips (`clipping.rs:277-292` already enforces this for whole-set delete; per-item reject needs the same check).
- No Python, no HTTP, no new frontend app, no new paid dependencies.
- Keep files ≤320 lines; split the dock into small components if it grows.

### 6.4 UX details that matter
- Show **why fewer than 20 clips** were produced (score gate / duration gate / gaps) instead of an empty screen — the user expects 15–20.
- Show per-candidate score and the three lines (hook/body/ending). Currently hook/body/ending scores are computed but dropped from the DTO (`clipping_dto.rs:46-58`); add them if the user wants to understand selection.
- Show caption word-level bold ("power words") in the preview, using the existing `is_power → bold` mapping (`caption_layer.rs:37`).
- Do not auto-commit on generation any more; generation produces results, the user accepts, then the timeline changes. This is the single biggest UX change.
- Make progress monotonic: filter/normalize out-of-order percent values in the UI until the Rust phases are fixed.

---

## 7. Status summary (8-state vocabulary)

| Item | Status |
|---|---|
| Caption generate → timeline | Implemented · Contract-tested (static) · Compile-verified per docs · **Not E2E-tested** |
| Caption results review screen | **Not implemented** |
| Clipping generate → results → import | Implemented · Unit-tested · Contract-tested (static) · Integration-tested at crate level · **Not E2E-tested** |
| Clipping results dialog | Implemented (per-clip modal), with known event race and no resume |
| Persistent dock, minimize/maximize, per-item reject | **Not implemented** |
| Independent audit | Caption port: **Not implemented** per `11_…:16` (no fresh audit recorded); clipping: done once with remediation, **second audit not run** (`INDEPENDENT_AUDIT.md:30-35`) |
