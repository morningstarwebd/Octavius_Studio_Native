# Phase 2 Runtime Issues — Code-Level Analysis & Implementation Plan

Date: 2026-12-12. Investigator: OpenCode (independent re-verification pass).
Source: `codex/phase2b-color-matte` worktree @ `188b9d771` (code = Phase 2B `9b3701d`).
Companion tracker: `docs/PHASE_2_RUNTIME_ISSUES.md` (Codex investigation copy).
Method: read-only source tracing + log/hash verification. No source was modified.
Diagnostic app process was stopped during this pass; hashes re-verified after.

**User direction:** Issues 1, 2, 3 are genuine (user-reported, long-standing).
Trust the reports; the job here is to find *where the code diverges* and why.

---

## Issue 3 — Adjustment Layer + effect shrinks/moves the video

### What the code proves (export path is exonerated)

- Render-graph builder, Adjustment arm (`rust/export/crates/render-graph/src/builder.rs:981-1001`):
  adjustment clip with effects feeds `Port::new("__composite_accumulator")` into
  `RenderNode::Adjustment` and returns `(adjust_id, None)` — **no Transform node is
  created for the adjustment clip**.
- Builder compositing convention (`builder.rs:240-257`): `dest_rect = None` means
  full canvas (a rect equal to 0,0,width,height is explicitly normalized to `None`);
  the adjustment layer is pushed with `dest_rect: final_rect` = `None`.
- GPU executor (`rust/export/crates/gpu/src/executor/composite.rs:600-620`):
  `render_adjustment` copies the accumulated frame at `frame_width × frame_height`
  and applies effects full-frame. No geometry input exists in this path.
- CPU export path is likewise full-canvas (per Codex reading of
  `rust/export/crates/renderer/src/timeline/clips.rs:1085-1145`).

**Conclusion so far:** the export render graph cannot shrink the picture — it has no
geometry to shrink by. The user's live symptom (video squeezed to top-left in the
Program Monitor, normal again when the adjustment clip is deleted, normal with the
same effect on the clip itself) must originate in a path the export builder does not
share: the **preview path** (preview snapshot/evaluation → monitor draw).

### Where the divergence must be (candidates, in code order)

1. `apps/desktop/src-tauri/src/commands/preview.rs:111,228` — preview DTO carries
   `is_adjustment` per clip **plus `transform.width/height` for every clip**
   (`preview.rs:191-203`). If the frontend monitor (or preview graph assembly)
   uses a clip's transform rect to place media, the adjustment clip's rect
   (source-less clip; dims are not the canvas) becomes the placement rect for the
   composited result → shrink to corner.
2. Preview loop graph construction (`apps/desktop/src-tauri/src/preview_loop/render.rs`)
   — if it builds layers differently from the export builder (e.g. treats the
   adjustment clip as a normal layer with its own rect), same symptom.
3. Evaluation (`rust/export/crates/evaluation/src/clip_eval.rs` adjustment marking,
   `:126,447`) — if the media clip *under* an adjustment inherits the adjustment
   clip's evaluated transform width/height, the media itself is drawn small.

### Professional reference (from Codex pass, cited there)

Premiere Pro / DaVinci Resolve / Final Cut adjustment layers apply effects to clips
below without altering their geometry; deliberate Scale/Position on the adjustment
layer itself is the only thing that changes affected area (Adobe resize guide).
Extract with no intentional geometry change must not move the picture. **Gap confirmed
at behavior level; exact code fault isolated to preview-only path (candidates above).**

### Fix plan (Issue 3)

1. Reproduce once on current build and capture one preview frame + one export frame
   from the *same* project/playhead (adjustment+Extract vs Extract-on-clip).
   - If export is correct and preview shrinks → fault is preview-only (candidates 1–2).
   - If both shrink → fault is in evaluation (candidate 3).
2. Fix at the responsible layer only; do not touch the export builder (proven correct).
3. Regression test: adjustment+effect frame must match clip+effect frame geometry
   (pixel-diff outside effect areas ≈ 0). Re-run existing render-graph adjustment tests.

**Confidence:** divergence localized; exact fault line pending the preview-vs-export
frame comparison in step 1. **Not** the originally suspected Transform node — that
hypothesis is refuted by `builder.rs:981-1001`.

---

## Issue 1 — Play/pause intermittently appears to do nothing

### What the code proves (delay is designed-in, toggle race is real)

- Native play does **not** start transport synchronously. `transport_play_checked`
  (`apps/desktop/src-tauri/src/state/transport.rs:89-184`) *arms a preroll*:
  publishes the desired preview frame, bumps generation, seeks audio to start,
  dispatches playhead — and returns the transport **still reporting paused**.
  Actual start happens at promotion in the playback clock.
- Promotion (`apps/desktop/src-tauri/src/playback_clock.rs:169-229`): poll every 8 ms;
  promote when the matching preview frame is ready, or forced at
  `PREROLL_MAX_WAIT = 500 ms` (`state/core.rs:34`). Identity churn (generation/revision
  mismatch) retargets the arm on the *same* deadline (`playback_clock.rs:186-206`).
- Toggle races are acknowledged in code comments (`transport.rs:102-106`): redundant
  Play while already playing returns current state; **while preroll is armed, a second
  Play returns the still-paused transport unchanged** (`transport.rs:118-120`).
  Frontend toggle converts from UI `isPlaying` state
  (`preview-transport.tsx:272`, `native-transport-driver.ts`), so during the preroll
  window the UI still believes "paused": a user's second press (meaning *stop*) is
  sent as *play*, consumed as redundant, and nothing visible happens — then playback
  starts anyway. To the user: "I pressed space and nothing happened" / "it played
  when I pressed stop". This matches the reported intermittency exactly.
- Observed delays (Codex live trial, current source): 746 ms and 1,302 ms
  intermediate states — **beyond** the 500 ms preroll bound, so post-promotion
  latency (first frame publish/display, store adoption, separate audio intent in
  `preview-transport.tsx:269-274`) also contributes. Codex's log check (verified by
  me: `tauri-codex-issue1.log` = 0 decode timeouts / 0 blank fallbacks / 0 governor
  reclamations, 1× `fetch_us=64315`) excludes the earlier decode-stall hypothesis
  **for that trial**.

### Professional reference (from Codex pass, cited there)

Premiere Pro (Space/Play-Stop toggle; yellow dropped-frame indicator with count),
DaVinci Resolve 20 (Space start/stop), Final Cut Pro (Space start/stop; optional
stop-and-warn on dropped frame). Commands are immediate toggles; overload is made
*visible*. Octavius diverges: silent pending window + toggle-intent loss during it.

### Fix plan (Issue 1)

1. Instrument first (no behavior change): timestamps at gesture → IPC issue/return →
   preroll arm → promotion → store adoption → first displayed frame. Files:
   `preview-transport.tsx`, `timeline/header.tsx`, `native-transport-driver.ts`,
   `commands/playback.rs`, `playback_clock.rs`, `state/transport.rs`.
2. Then fix the measured segment(s):
   - Toggle during armed preroll must be honored as pause-intent (cancel arm),
     not swallowed as redundant play (`transport.rs:118-120` region + driver latch).
   - Transport control shows an immediate pending/buffering state from the gesture,
     so feedback is never silent.
   - Keep the 500 ms forced-start bound; investigate why observed latency exceeds it.
3. Verify: scripted toggle trials (rapid double-toggle, toggle during preroll) on the
   4K clip + a light clip; visible state must track intent within one frame of promotion.

**Confidence:** mechanism code-confirmed (silent preroll window + toggle swallow);
exact latency split pending instrumentation numbers.

---

## Issue 2 — Delete leaves audio or video behind

### What the code proves (deletion logic is correct *when linkage exists*)

- TS reducer `DELETE_CLIP` expands the link group before deleting
  (`engine-core/reducer.ts:650-656` via `getLinkedClipIds`, `factories.ts:255-260`).
- Rust mirror does the same: `delete_clips_linked`
  (`rust/engine/crates/octavius-core/src/reducer/clips.rs:8-21`), wired in
  `reducer/reduce.rs:178`, with an existing parity test
  (`delete_clip_command_expands_to_whole_link_group`, `edit_ops_tests.rs:200`).
- Delete Tracks *dialog* semantics are intentionally per-type independent
  (matches Premiere's Delete Tracks checkboxes) — that dialog deleting only video
  tracks while audio tracks remain is **by design**, not this bug.

### Where the divergence must be (linkage creation/timing)

- Paired placement links companions **asynchronously and fire-and-forget**:
  `upload-store.ts:1070-1077` — audio clip dispatch, then
  `void dispatchEditorCommand(linkClips([videoClip.id, audioClipId]))` (not awaited),
  inside a backgrounded placement promise. `placeMediaDrop` can return success
  before the link lands. A delete in that window (or if the link dispatch fails)
  expands a group that does not exist yet → companion orphaned. This is a concrete,
  code-visible race matching "sometimes deletes one, keeps the other".
- Other creation paths strip linkage: duplicate operations set
  `linkGroupId: undefined` (`timeline/timeline.tsx:247`, `menu-bar.tsx:871`) —
  correct for the copy, but any path that *replaces* a clip (overwrite, slip,
  range ops in `audio-range-ops.ts`) must re-link companions or the pair silently
  unlinks. Each such path is a suspect until audited.
- Split reassigns groups (`reducer.ts:799,808`); split-one-side paths are suspects.

### Professional reference (from Codex pass, cited there)

Premiere linked selection selects picture+sound together by default (Alt/Option or
Linked Selection off for single portion); Resolve linked selection likewise;
Final Cut imported picture+sound is one clip until explicitly detached. Divergence:
Octavius deletion is correct only if linkage metadata/timing is correct — creation
side is not yet guaranteed.

### Fix plan (Issue 2)

1. Capture the failing case precisely (user's exact gesture + before/after clip IDs
   and linkGroupIds, in an isolated project). Determine which entry point orphaned:
   dialog (by design?), Delete key, toolbar, ripple delete, or editor command.
2. Make linkage atomic with placement: await the link dispatch before placement
   resolves (`upload-store.ts:1075-1078`); audit overwrite/slip/split/range paths
   for link preservation.
3. Regression tests: place paired clip → immediate delete (both via DELETE_CLIP and
   keyboard path) → both gone, in TS reducer and Rust mirror (parity).

**Confidence:** expansion logic exonerated; linkage timing/preservation is the
divergence. Exact failing entry point pending step 1 capture — do not guess-fix blindly.

---

## Issues 4–11 — status carried from Codex pass (spot-verified sample)

| # | Codex finding | My re-verification |
|---|---|---|
| 4 | Color card unconditional in Effect Controls | **Verified personally:** `effect-controls-inner.tsx:126-137` renders both sections with no workspace gate; `handleAdjustment` syncs into appliedEffects (`:73-88`) |
| 5 | In/Out + pre-bake path code-confirmed | Not re-traced by me; Codex citations recorded in tracker |
| 6 | Cut-tool click fallback code-confirmed | Not re-traced by me; likely shares Issue 1 input-stall factors |
| 7 | Browser pill code-confirmed | Not re-traced by me; user screenshot evidence stands |
| 8 | Preset mismatches code-confirmed | Not re-traced by me |
| 9 | Sequence-settings wiring code-confirmed | Not re-traced by me |
| 10 | Menu miswires code-confirmed | Not re-traced by me (menu states verified from user photos) |
| 11 | Export paths/gaps code-confirmed; speed unverified | Not re-traced by me; note diag runs forced `OCTAVIUS_HWACCEL=none` |

Fix order after 1–3: 4 (small, already fully localized), then 7, 5/6, 9, 10, 8, 11
per Codex tracker detail. Each still needs its own live verification on current build.

---

## Verification protocol for every fix (non-negotiable)

1. Rebuild from current source only (never the old EXE). Frontend:
   `tsc` connector + `next build --webpack` + assemble `out/`; shell via proven diag recipe.
2. Re-run the exact user reproduction; record before/after data (screenshots, pixels,
   probes, logs, hashes).
3. Hash gates before and after: UAT project `8814C4F0…FDD0CA5` unchanged;
   real shared cache (current baseline `76E6B29F…EB96C4`) unchanged by isolated runs.
4. Focused automated tests for the touched module + typecheck; broader suites only
   at commit boundary. One heavy process at a time (8 GB machine).
5. No source edit lands without the divergence above being addressed at its actual
   layer (preview vs export, linkage creation vs deletion, preroll state machine).

## Integrity at time of writing

- UAT project SHA-256 `8814C4F0…` ✅ unchanged · real cache `76E6B29F…` ✅ unchanged
- Worktree @ `188b9d771`, tracked tree clean (analysis only, no source edits)
- Diag app stopped; port 3212 free
