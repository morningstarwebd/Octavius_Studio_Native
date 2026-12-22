# 04 · GAP-02 TEXT-BASED EDITING IMPLEMENTATION BLUEPRINT

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell), inspected 2026-12-22.
- **Mode:** read-only repo inspection. No builds, no tests, no source modification. The only writes are this document and blueprint 03.
- **Target hardware for budgets:** 8 GB RAM, GTX 1650-class GPU, Windows (baseline `i5-10300H/GTX 1650`,
  `analysis-output/forensic-2026-12-21/BENCHMARK_BASELINE.json`).
- **Companion inputs:** `analysis-output/competitive-intelligence/GAP_ANALYSIS_CODE_LEVEL.md` GAP-02,
  drafts 01/02/03 and `GAP_ANALYSIS_CODE_LEVEL.md` GAP-06 (the LLM refiner is an identity stub).
- **Anchor discipline:** every anchor below was re-opened in source in this session. Where a draft
  anchor was stale, it is corrected and marked.

## Evidence legend

| Label | Meaning |
|---|---|
| **VERIFIED** | Read directly in source at the cited `path:line`. |
| **PARTIALLY VERIFIED** | Some anchors read; the rest of the area only sampled. |
| **INFERRED** | Conclusion reasoned from verified facts; not itself in source. |
| **NOT FOUND** | Absent from a stated search boundary; the boundary and method are recorded. |
| **NOT TESTED** | No runtime/build executed; behaviour unproven. |
| **BLOCKED** | Cannot be settled on this host (no runtime, no benchmark, no device). |

Everything proposed in E2–E8 is **PROPOSED** and **NOT TESTED**. No performance number is measured.

---

## E1 · EXISTING IMPLEMENTATION MAP

### E1.1 What exists, in one paragraph

The repository has a real offline ASR engine (whisper.cpp) that produces caption layers with
word-level text and timing provenance, and it persists the result as ordinary caption *clips*
(`details.words[]`) on a subtitle track. It has no transcript document, no transcript editing
surface, and no compiler from text edits to timeline operations. The only text-editing UI is the
Subtitle Edit panel, which edits caption styling and retokenizes caption text without changing
the timeline. Ripple/trim/split/move primitives that a text-based editor would need already exist
and are heavily tested.

### E1.2 ASR engine and word timing (VERIFIED)

The captions crate (`rust/engine/crates/octavius-captions`) is offline, in-process and typed:

```rust
// src/word.rs:8-17
pub enum AlignmentMethod {
    /// Boundaries came from real Whisper token timestamps.
    WhisperToken,
    /// Boundaries came from acoustic forced alignment (reserved, not linked).
    ForcedAlignment,
    /// Boundaries were evenly interpolated inside a known text window.
    Interpolated,
}
```

```rust
// src/word.rs:37-53
pub struct Word {
    pub word: String,
    pub start: f64,
    pub end: f64,
    pub score: f64,               // legacy quality score
    pub is_power: bool,
    pub alignment: AlignmentMethod,
    /// `None` means no inference evidence was available. Never default to 1.0.
    pub timing_confidence: Option<f32>,
}
```

`ForcedAlignment` is declared but **never constructed in production**: a repo-wide search over
`rust/**/*.rs` returns only `word.rs:14,31,88`. The whisper backend produces `WhisperToken` when
token timestamps exist:

```rust
// src/inference/whisper.rs:25-26
/// Whisper's native time unit is 10 ms (centiseconds).
const TIME_UNIT_S: f64 = 0.01;
```

```rust
// src/inference/whisper.rs:62-64
// EXPERIMENTAL in whisper-rs, but it is the only acoustic word-timing
// source we have. Missing/zero values are handled downstream.
params.set_token_timestamps(true);
```

```rust
// src/inference/whisper.rs:82-104 (abridged)
let seg_start = state.full_get_segment_t0(i).unwrap_or(0) as f64 * TIME_UNIT_S + offset_s;
let seg_end   = state.full_get_segment_t1(i).unwrap_or(0) as f64 * TIME_UNIT_S + offset_s;
...
let probability = if data.p.is_finite() && (0.0..=1.0).contains(&data.p) { Some(data.p) } else { None };
let t0 = data.t0 as f64 * TIME_UNIT_S + offset_s;
let t1 = data.t1 as f64 * TIME_UNIT_S + offset_s;
if t0 < seg_start - 0.02 || t1 > seg_end + 0.02 { continue; }
tokens.push(RawToken { text: token_text, t0, t1, probability });
```

The evidence merge is explicit about measured vs estimated:

```rust
// src/alignment/evidence.rs:180-196 (abridged)
let (start, end, method, confidence) = match found {
    Some((index, candidate)) => {
        used[index] = true;
        (candidate.start_s, candidate.end_s, AlignmentMethod::WhisperToken, candidate.confidence)
    }
    None => (f64::NAN, f64::NAN, AlignmentMethod::Interpolated, None),
};
```

Unmatched words are interpolated inside the sentence window and clamped to be monotonic
(`evidence.rs:197-222`). Evenly distributed fallback is explicit and labelled
(`evidence.rs:140-161`; `alignment/engine.rs:11-31`).

Pipeline output types:

```rust
// src/types.rs:14-20
pub struct Segment { pub text: String, pub start: f64, pub end: f64, pub words: Vec<Word> }
// src/types.rs:31-37
pub struct PipelineResult { pub status: String, pub segments: Vec<Segment>,
    pub metrics: PipelineMetrics, pub audio_duration_s: f64 }
```

The editor-facing mapping preserves provenance:

```rust
// src/caption_layer.rs:9-27
pub struct CaptionLayerWord { pub text: String, pub start: f64, pub end: f64,
    pub score: f64, pub bold: bool, pub alignment: AlignmentMethod,
    pub timing_confidence: Option<f32> }
pub struct CaptionLayer { pub text: String, pub start: f64, pub end: f64,
    pub words: Vec<CaptionLayerWord> }
```

### E1.3 Native generation command (VERIFIED)

`apps/desktop/src-tauri/src/commands/captions.rs` converts the whole media file to a temporary
16 kHz mono WAV, runs the pipeline on a blocking worker, validates layers and returns a typed DTO:

```rust
// captions.rs:242-263 (abridged)
tauri::async_runtime::spawn_blocking(move || -> Result<GenerateResult, String> {
    let _token = TokenGuard { app: app.clone(), job_id: job_id.clone(), generation: true };
    let dir = data_dir(&app)?;
    let ffmpeg = ner_decoder::find_ffmpeg()...;
    let tmp = TempWavDir(std::env::temp_dir().join(format!("octavius-captions-{}", uuid::Uuid::new_v4())));
    ...
    cmd.arg("-i").arg(&source_path).arg("-vn")
        .arg("-c:a").arg("pcm_s16le").arg("-ar").arg("16000").arg("-ac").arg("1")
        .arg(&wav).status()...
```

```rust
// captions.rs:269-305 (abridged)
let result = run_pipeline(&wav, &options, &engines, &cfg, |ev| { emit progress }, || cancel.load(...))?;
let layers = segments_to_caption_layers(&result);
validate_layers(&layers).map_err(err)?;
Ok(GenerateResult {
    layers: layers.into_iter().map(|l| CaptionLayerDto {
        text: l.text, start_ms: (l.start * 1000.0) as i64, end_ms: (l.end * 1000.0) as i64,
        words: l.words.into_iter().map(|w| CaptionWordDto {
            text: w.text, start_ms: (w.start * 1000.0) as i64, end_ms: (w.end * 1000.0) as i64,
            score: w.score, bold: w.bold, alignment: w.alignment.as_str().to_string(),
            timing_confidence: w.timing_confidence,
        }).collect(),
    }).collect(),
    audio_duration_s: result.audio_duration_s, ...
})
```

Cancellation uses a per-job `Arc<AtomicBool>` with a RAII `TokenGuard`
(`captions.rs:24-48`), and the temp WAV is removed by `TempWavDir`'s `Drop`
(`captions.rs:50-57`). Model profiles are `quality` and `lite` (`captions_dto`), with the
transcription model at ~1.08 GB / min 4 GB RAM (quality) and ~190 MB / min 2 GB (lite)
(`octavius-captions/src/models/manifest.rs:88-110`).

Frontend client (`apps/editor-ui/src/features/editor/bridge/native-captions-client.ts`):

```ts
// :59-72
export interface CaptionLayerDto {
  text: string; startMs: number; endMs: number;
  words: Array<{ text: string; startMs: number; endMs: number; score: number;
    bold: boolean; alignment: "whisper_token" | "forced_alignment" | "interpolated";
    timingConfidence: number | null }>;
}
```

```ts
// :131-149
export function generateCaptionsNative(args: {
  sourcePath: string; language: string; intensity: string;
  profile: CaptionProfileId; wordsPerLine: number; jobId?: string;
}): Promise<NativeCaptionResult | null> {
  const jobId = args.jobId ?? newJobId("caption-generate");
  lastGenerateJobId = jobId;
  return invokeNative<NativeCaptionResult>("octavius_captions_generate", {...}, { timeoutMs: 0 })
    ?? Promise.resolve(null);
}
```

### E1.4 Caption persistence: captions are clips, `Project.captions` is unused by the editor

`Project.captions` exists in both languages and is owned by VCS, but the editor never writes it:

```rust
// rust/engine/crates/octavius-core/src/model.rs:1188-1189
#[serde(default)]
pub captions: HashMap<String, serde_json::Value>,
```

```ts
// apps/editor-ui/src/features/editor/engine/engine-core/types/part_01.ts:19
captions: Record<string, unknown>;
```

- TS factory initialises it empty (`engine-core/factories.ts:48`).
- The native reducer never touches it: a search for `captions` under
  `rust/engine/crates/octavius-core/src/reducer/` returns **zero** matches; only the fixture
  `fixtures.rs:349` inserts a record.
- VCS owns it and documents it as "a keyed map of opaque caption records ... Word-level data
  (including English / Hindi / Hinglish cues) is preserved verbatim through serialization and
  merging" (`octavius-vcs/src/adapter/caption.rs:1-25`; schema
  `schema/caption_schema.rs:1-36`, `project.captions` opaque, keyed map, unit milliseconds,
  entity id identity).

Instead, generated captions are ordinary `Clip`s on a subtitle track:

```ts
// apps/editor-ui/src/features/editor/timeline/header.tsx:306-342 (abridged)
const captionItems = captions.map((cap) => { ...
  return { id: cap.id, name: "Caption", display: { from: cap.from, to: cap.to },
    details: { text: cap.text, fontSize, fontFamily, fontUrl, textAlign: "center",
      words, color: "#FFFFFF", wordBehavior: defaultWordBehavior, ... },
    metadata: { sourceUrl: sourceName, words, generatedCaptionFor: { sourceName } } };
});
```

```ts
// header.tsx:344-433 (abridged)
const subtitleTracks = selectTracksByGroup("subtitle")(currentState);
let track = subtitleTracks[0];
const staleIds = Object.values(currentState.clips).filter((c: any) => c?.type === "caption"
  && c.metadata?.generatedCaptionFor?.sourceName === sourceName
  && c.display?.to > newFrom && c.display?.from < newTo).map((c: any) => c.id);
if (staleIds.length > 0) createCmds.push(deleteClips(staleIds));
...
const applied = await dispatchEditorCommands(createCmds);
```

`createCaptionClip` / `make_caption_clip` produce the same clip shape
(`octavius-core/src/text.rs:195-252`; `caption-clip-factory.ts`), and a caption track is created
on demand (`text.rs:254-274`).

The TS subtitle track selector is `selectTracksByGroup` at
`apps/editor-ui/src/features/editor/engine/selectors/part_01.ts:332`.

### E1.5 The Subtitle Edit panel edits text and style, not the timeline (VERIFIED)

Selection model:

```ts
// panels/subtitle-edit-panel.tsx:38-42
export interface Selection {
  type: "caption" | "line" | "word" | "multi-word";
  wordIndices: number[];
  lineIndex?: number;
}
```

Property writes dispatch `UPDATE_CLIP` details/transform patches to every selected caption
(`subtitle-edit-panel.tsx:57-72`, `:151-200`). Editing the caption text retokenizes
`details.words` and re-times only the caption's own word estimates via LCS matching; it never
moves clips:

```ts
// panels/utils/caption-text.ts:6-11 (header)
// The textarea ... lets the user freely type text ... The `details.words` array that
// drives the player is structured (each word carries start/end timestamps)
// and must be regenerated every time the text changes.
```

```ts
// caption-text.ts:165-171
// TXT-044: identity-matched timing. Exact-match tokens (LCS) keep
// their previous timing across insertions; unmatched tokens between
// two matches interpolate/chain in the gap; unmatched tokens outside
// the matched range keep the legacy by-position inheritance ...
```

The call site is `panels/components/text-section.tsx:195-208` (`retokenizeCaptionText` then
`onPropertyChange("words", words)`).

Word selection is UI-only (`panels/caption-preview.tsx:200-232, 559-664`); it selects indices for
styling, not for timeline edits.

Caption file import (SRT/VTT) produces synthetic word timings and says so:

```ts
// captions/caption-import-adapter.ts:24-26
/** File formats carry no word timings: these are derived, not speech-aligned. */
wordTimingSource: "synthetic";
```

```ts
// caption-import-adapter.ts:48-64 (abridged)
export function distributeWordTimings(text: string, from: number, to: number): ImportedWord[] {
  // proportional split by word length, 1 ms floor, last word ends exactly at `to`
}
```

Import is planned as one `ADD_CLIP` batch (`caption-import-command.ts:37-77`) and applied through
the facade.

### E1.5b Caption word times are ABSOLUTE timeline ms and are NOT retimed by timeline moves

This is the central synchronization trap for any text-based edit.

- Generation comment: "Word times are absolute timeline milliseconds, matching the renderer's
  expectations" (`header.tsx:306-308`).
- The evaluator compares them to absolute frame time:
  ```rust
  // rust/export/crates/evaluation/src/typography_eval/builder.rs:696
  /// Evaluate per-word animation state at `time_ms` (absolute timeline).
  // :739-741
  let (start, end) = (start_ms.unwrap_or(0.0), end_ms.unwrap_or(f64::MAX));
  let is_active = time_ms >= start && time_ms < end;
  ```
  ```rust
  // rust/export/crates/evaluation/src/word_animation.rs:410-416
  let start_frame = (start_sec * fps).round();
  let end_frame = (end_sec * fps).round();
  let is_active = frame >= start_frame && frame <= end_frame;
  ```
- `MOVE_CLIP` changes only `display`; it never touches `details.words`:
  ```rust
  // octavius-core/src/reducer/clips.rs:725-729
  if let Some(c) = project.clips.get_mut(clip_id) {
      c.display.from = new_start;
      c.display.to = new_start + duration;
      c.track_id = next_track_id;
      true
  }
  ```
- The ripple planner's update record carries only geometry:
  ```rust
  // octavius-core/src/ripple_delete/types.rs:37-41
  pub struct RippleUpdate { pub new_display: TimeRange, pub new_trim: TimeRange }
  ```
  Search over `octavius-core/src/ripple_delete/**/*.rs` for `details|words` returns only
  `playbackRate` reads (`transitions.rs:127,136`) and test fixtures; the planner never rewrites
  word times.

**Consequence (INFERRED from verified facts):** after any ripple/move that touches caption
clips, each caption's word highlighting is offset by the accumulated shift. Any text-based
editing design must retime caption word times explicitly (E3.6) or rebuild captions.

### E1.6 Timeline/source-time mapping primitives (VERIFIED)

Three mappings coexist, all constant-rate:

1. `captionPlacementFromClip` / `mapSourceMsToTimelineMs` in the caption builder:
   ```ts
   // captions/caption-timeline.ts:178-200
   export function captionPlacementFromClip(clip: { display; trim; details }): CaptionPlacement {
     ...
     return { timelineOffsetMs: display.from,
       sourceMapping: { trimFromMs: trim.from, ...(hasTrimEnd ? { trimToMs: trim.to } : {}),
         speedFactor: speedFactorFromDetails(details), reverse: details.reverse === true } };
   }
   ```
   ```ts
   // caption-timeline.ts:203-223
   export function mapSourceMsToTimelineMs(sourceMs, timelineOffsetMs, mapping?) {
     ...
     if (reverse && trimToMs !== undefined && trimToMs > trimFromMs)
       return timelineOffsetMs + (trimToMs - sourceMs) / speedFactor;
     return timelineOffsetMs + (sourceMs - trimFromMs) / speedFactor;
   }
   ```
   The speed factor is `(timeRemap/100) * playbackRate`, floored at 0.0625, throwing on
   non-finite persisted values (`caption-timeline.ts:152-170`). The header explicitly says this
   covers the constant-rate leg only; keyframed variable speed is not integrated
   (`caption-timeline.ts:129-136`).
2. `ActiveClipContext` in playback: `source_ms = trim.from + local_ms * effectiveRate`
   (`octavius-playback/src/scene/projection.rs:609-656`), with the same scalar rate inputs
   (`:622-641`).
3. `SourceMapping` in the clipping crate: typed three-domain mapping with fail-closed
   construction (`octavius-clipping/src/timebase.rs:67-195`).

Exact rational time types are in `octavius-core/src/time.rs:9-28` (`TICKS_PER_SECOND =
254_016_000_000`) with sequence rate authority on `Sequence` (`model.rs:329-358`).

### E1.7 Editing primitives a text-based editor can reuse (VERIFIED)

- `RIPPLE_DELETE` is one command carrying multiple regions:
  ```rust
  // octavius-core/src/commands.rs:537-543
  #[serde(rename = "RIPPLE_DELETE")]
  RippleDelete {
      regions: Vec<TimeRange>,
      scope: RippleScope,
      #[serde(default = "default_true")]
      preserveLinkedSync: bool,
  },
  ```
  ```rust
  // commands.rs:45-52
  pub enum RippleScope {
      #[serde(rename = "all-unlocked")] AllUnlocked,
      #[serde(rename = "selected-tracks")] SelectedTracks { trackIds: Vec<String> },
  }
  ```
- The Rust planner is a pure plan → apply pipeline (`ripple_delete/planner.rs:37,360-434`), with
  explicit outcomes:
  ```rust
  // planner.rs:350-357
  pub enum RippleApplyOutcome { Applied(Project), Invalid, Stale, NoOp }
  ```
  **Known defect to avoid inheriting:** `apply_ripple_delete_plan` returns
  `Some(state.clone())` for invalid or stale plans (`planner.rs:407-421`), so callers that do not
  use `apply_ripple_delete_outcome` cannot distinguish "nothing happened" from "applied".
- Scope resolution honours locks and expands linked tracks when `preserveLinkedSync`
  (`ripple_delete/scope.rs:8-127`).
- Split/trim/move/overwrite primitives: `reducer/clips.rs:396-535` (split),
  `reducer/trim.rs:8-296` (trim edge + ripple + locked atomic decline),
  `timeline_ops.rs:148-418` (overwrite), `clips.rs:684-733` (move).
- Batch transaction: `Store::begin_batch/end_batch/cancel_batch`
  (`octavius-app/src/dispatch.rs:435-582`) collapses a gesture into one history entry and one
  revision bump; the fenced path adds `TransactionReceipt`
  (`octavius-app/src/dispatch_fenced.rs:20-109,211+`).
- The Auto Cut Silence flow is a working end-to-end precedent for "analyze → plan → apply as one
  gesture": analysis in `auto-cut-silence-panel.tsx:90-145`, plan/apply in
  `engine/silence-apply.ts:61-207`, dispatched as one ordered native batch
  (`silence-apply.ts:209-220`, `header.tsx`-style `dispatchEditorCommands`).
- Source Monitor insert/overwrite is the precedent for "choose source range → build clips →
  one atomic batch" (`panels/source-monitor/source-edit.ts:77-164,166-230`).

### E1.8 Dispatch, transaction and reconciliation path (VERIFIED)

```ts
// bridge/dispatch-facade.ts:232-267 (abridged)
export function createEditorDispatcher(dispatchLocal, deps = defaultDeps) {
  return (command, opts) => {
    if (isBlockedDuringPreview(command.type)) { ... return Promise.resolve(false); }
    if (isProjectSwitchInProgress()) return Promise.resolve(false);
    const localSkipHistory = deps.isAuthority() ? true : (opts?.skipHistory ?? false);
    const frozenCommand = snapshotCommand(command);
    dispatchLocal(frozenCommand, { skipHistory: localSkipHistory });
    ...
    if (deps.router.dispatchFenced) { return trackNativeDispatch(deps.router.dispatchFenced(...)) }
    return trackNativeDispatch(deps.router.dispatch(frozenCommand)...);
  };
}
```

Batches:

```ts
// dispatch-facade.ts:419-446 (abridged)
export function createEditorBatchDispatcher(dispatchLocal, deps) {
  return (commands, opts) => {
    if (commands.length === 0) return Promise.resolve(null);
    if (isProjectSwitchInProgress()) return Promise.resolve(false);
    const localSkipHistory = deps.isAuthority() ? true : (opts?.skipHistory ?? false);
    for (const command of commands.map(snapshotCommand))
      dispatchLocal(command, { skipHistory: localSkipHistory });
    const routable = commands.filter(isNativelyRoutable);
    if (routable.length === 0 || !deps.isShell()) return Promise.resolve(null);
    return trackNativeDispatch(mirrorOrderedBatch(deps, routable, opts));
  };
}
```

`mirrorOrderedBatch` replays in order inside `batchBegin`/`batchEnd`, and on a decline or throw
cancels with `restore: true` (`dispatch-facade.ts:449-531`). Native side: `octavius_batch_begin`
(`commands/dispatch.rs:413-415`), `octavius_batch_end` (`:423-439`), `octavius_batch_cancel`
(`:445-461`); store side `begin_batch`/`end_batch`/`cancel_batch`
(`octavius-app/src/dispatch.rs:435-582`).

**Critical reconciliation fact:** the `project-changed` event does NOT hydrate the TS project.
The revision mirror records the revision and refreshes history only:

```ts
// bridge/native-revision-mirror.ts:9-15
// DELIBERATE SCOPE: the event carries the revision, not the project. The
// mirror records it and refreshes the CHEAP history snapshot ... it never
// fetches the whole project per event. Full hydration ... happens at
// explicit gesture boundaries owned by the callers that mutated ...
```

So a composite command whose TS leg does nothing will not appear in the UI until the caller
hydrates. The hydrate entry point is `hydrateFromNativeProject`
(`bridge/native-authority-hydrate.ts:43`) and the decline path is `reconcileNativeDecline`
(`:101-122`).

### E1.9 History and memory (VERIFIED)

```rust
// octavius-core/src/history.rs:483-495
pub enum HistoryEntry {
    Snapshot(String),
    ParamDiff { clip_id, effect_id, before, after },
    Clips(ClipDelta),
    Patch(ClipPatch),
    Split(SplitDelta),
}
```

`MAX_DEPTH = 120` (`history.rs:45`), `MAX_HISTORY_BYTES = 64 MiB` (`:52`). Exact inverses exist
for only 7 command variants (`history.rs:927-1156`); `RippleDelete` is not one of them, so a
ripple falls back to a whole-project snapshot.

### E1.10 Absence of the text-based workflow (NOT FOUND)

Search method: repo-wide content search over `*.rs/*.ts/*.tsx`:

- `text-based|text_based|textBased` → **0 matches**.
- `diariz|speaker_id|speakerId|speaker_label|SpeakerLabel` → **0 matches**.
- `transcript` in the UI source → 25 matches, all unrelated to transcript editing: AI chat
  transcript cleanup (`ai/ui/cancel-parts.ts`, `ai/hooks/use-agent-chat.ts`), caption model role
  strings (`captions/model-setup-dialog.tsx:119`), progress copy
  (`caption-copy.ts:90`), the AI `transcribe_media` tool (`ai/utils/transcribe.ts`), the
  "Clip this video" candidate snippet (`timeline/clip-this-video-panel.tsx:301`,
  `bridge/native-clipping-client.ts:58`), and comments.
- There is no transcript document type, no transcript panel, no transcript→timeline command and
  no speaker field anywhere in the model.

### E1.11 Tests relevant today (VERIFIED inventory, NOT TESTED)

- `octavius-captions`: integration tests under `tests/` (`integration.rs`, `evidence_and_quality.rs`,
  `model_manager.rs`), inline tests in `word.rs`, `caption_layer.rs`, `alignment/engine.rs`.
- `octavius-core`: caption template tests (`caption_templates.rs`), text tests (`text.rs`),
  ripple tests (`ripple_delete/tests.rs`, 15 `#[test]`), trim (21), timeline ops (18).
- `octavius-app` integration: `bridge_wire_contract.rs`, `parity_replay.rs`,
  `drop_wire_contract.rs`, `settings_wire_contract.rs`, `transition_visual_guard.rs`
  (files under `rust/engine/crates/octavius-app/tests/`).
- Frontend: `apps/editor-ui/tests/*.test.ts` (378 test files per draft 01), but CI runs only
  `pnpm typecheck` (`apps/editor-ui/package.json:18-20`;
  `.github/workflows/engine-workspace-gate.yml:84-107`).
- Transcript-edit tests: **NOT FOUND**.

### E1.12 Capability classification

| Capability | State | Evidence |
|---|---|---|
| Offline ASR with word timestamps | Implemented | `inference/whisper.rs:62-104` |
| Word timing provenance | Implemented | `word.rs:8-53`, `alignment/evidence.rs:180-222` |
| Forced alignment | Declared only | `word.rs:13-14`; no constructor |
| Transcript document model | **NOT FOUND** | `Project.captions` unused; no transcript type |
| Caption clips from ASR | Implemented | `header.tsx:306-433`, `caption-timeline.ts:315-359` |
| Subtitle styling/text edit | Implemented | `subtitle-edit-panel.tsx:38-200`, `caption-text.ts:119-227` |
| Word-level timeline editing from text | **NOT FOUND** | no compiler, no command |
| Edit intent → validated timeline ops | **NOT FOUND** | no type, no planner |
| Fenced transaction/receipt for text edits | Primitive exists | `dispatch_fenced.rs:20-109`; no producer |
| Ripple delete primitive | Implemented | `commands.rs:537-543`, `ripple_delete/planner.rs:37` |
| Caption word retiming on timeline move | **NOT FOUND** | `clips.rs:725-729`; `ripple_delete/types.rs:37-41` |
| Speaker labels / diarization | **NOT FOUND** | repo-wide 0 |
| Overlapping-speech handling | **NOT FOUND** | no speaker model; regions are global |
| Source-accurate mapping incl. keyframed speed | Partial | constant rate only (`caption-timeline.ts:129-136`) |
| Undo for composite text edit | Primitive exists | batch/one entry (`dispatch.rs:446-558`), snapshot fallback |

---

## E2 · CHANGE INVENTORY

Actions are **PROPOSED**. This blueprint deliberately composes existing commands for the timeline work and adds only the transcript persistence + one composite command.

| File | Current responsibility | Required action | Why | Dependencies |
|---|---|---|---|---|
| `rust/engine/crates/octavius-core/src/transcript.rs` (new) | none | **CREATE** | Own `TranscriptDoc`, binding/word-span resolution, edit intents, compiler, caption reconciliation, errors | E3.1–E3.6 |
| `rust/engine/crates/octavius-core/src/lib.rs` | crate exports | **MODIFY** | `pub mod transcript;` | transcript.rs |
| `rust/engine/crates/octavius-core/src/commands.rs` | 118 wire variants | **EXTEND** | `SetTranscript`, `RemoveTranscript`, `TranscriptEdit` (composite), optionally `TranscriptReorder` | E3.4 |
| `rust/engine/crates/octavius-core/src/command_registry.rs` | exhaustive capability manifest | **EXTEND** | New variants require entries (`command_registry.rs:10-11`) | commands |
| `rust/engine/crates/octavius-core/src/reducer/reduce.rs` | authoritative mutation match | **EXTEND** | Three/four new arms | E3.4 |
| `rust/engine/crates/octavius-core/src/reducer/transcript.rs` (new) | none | **CREATE** | Reducer arms; apply plan to a clone then assign | reduce.rs |
| `rust/engine/crates/octavius-core/src/reducer/mod.rs` | module list | **MODIFY** | Register `transcript` | transcript.rs |
| `rust/engine/crates/octavius-core/src/reducer/locks.rs` | central lock guard | **MODIFY** | `TranscriptEdit` must be guarded on the tracks its regions touch (it mutates clips) | E3.4 |
| `rust/engine/crates/octavius-core/src/history.rs` | exact inverses for 7 variants | **MODIFY** (decision T-04) | A transcript edit snapshot includes the whole transcript; exact inverse or accept reduced depth | E6 |
| `rust/engine/crates/octavius-app/src/changed_slices.rs` | command → slice classifier | **EXTEND** | New commands need a mapping; use `SLICE_PROJECT` for composites (`changed_slices.rs:80-101`) | commands |
| `rust/engine/crates/octavius-format/src/lib.rs` | decode/repair | **MODIFY** (small) | Decide validation of `project.captions` transcript records on load; do not silently drop | E5 |
| `apps/desktop/src-tauri/src/commands/transcript.rs` (new) | none | **CREATE** | `octavius_transcript_plan` (read-only typed preview) and optional `octavius_transcript_captionize` (rebuild captions from a transcript) | E3.7 |
| `apps/desktop/src-tauri/src/commands/mod.rs` | command modules | **MODIFY** | Register the module | commands |
| `apps/desktop/src-tauri/src/app.rs` | 274-command registration macro | **MODIFY** | Register the new commands | commands |
| `apps/editor-ui/src/features/editor/engine/engine-core/types/transcript.ts` (new) | none | **CREATE** | TS mirror of the Rust JSON | E3.5 |
| `apps/editor-ui/src/features/editor/engine/engine-core/types/part_01.ts` | `Project` interface | **MODIFY** (only if a typed accessor is added) | `captions` already exists (`:19`); no new field needed | TS types |
| `apps/editor-ui/src/features/editor/engine/engine-core/commands.ts` | TS command union | **EXTEND** | Same variants; the scope contract test derives both sides | E3.5 |
| `apps/editor-ui/src/features/editor/engine/commands/part_0X.ts` | factories | **EXTEND** | `setTranscript`, `transcriptEdit`, ... | commands.ts |
| `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts` | 2,332-line TS reducer | **EXTEND** | `SET_TRANSCRIPT` mirrors; `TRANSCRIPT_EDIT` is a native-authoritative no-op + explicit hydrate (decision T-05) | E3.5 |
| `apps/editor-ui/src/features/editor/bridge/native-transcript-client.ts` (new) | none | **CREATE** | Typed IPC for plan/captionize; literal command names | E3.7 |
| `apps/editor-ui/src/features/editor/transcript/` (new) | none | **CREATE** | Transcript panel, word/sentence selection, intent builder, preview of regions/collateral, confirmation dialog | E3.5 |
| `apps/editor-ui/src/features/editor/layout/sidebar-panels.tsx` | right sidebar tabs (`:59-79`) | **MODIFY** | Mount a Transcript tab/panel | UI |
| `apps/editor-ui/src/features/editor/panel-visibility-context.tsx` | panel defaults (`:8-32` per draft 01) | **MODIFY** | Add visibility entry if it is a first-class panel | UI |
| `apps/editor-ui/src/features/editor/panels/subtitle-edit-panel.tsx` | subtitle edit UI | **EXTEND** | Link selected caption → transcript; show "edit from text" affordance | UI |
| `apps/editor-ui/tests/transcript-*.test.ts` (new) | none | **CREATE** | TS unit/parity tests | E8 |
| `rust/engine/crates/octavius-core/src/transcript_tests.rs` (new) | none | **CREATE** | Rust unit tests | E8 |

---

## E3 · PROPOSED CONTRACTS

**All items in E3 are PROPOSED and do not exist.** Serde is `rename_all = "camelCase"` throughout, matching `Clip`.

### E3.1 Transcript document (Rust, PROPOSED)

```rust
// PROPOSED - octavius-core/src/transcript.rs
pub const TRANSCRIPT_SCHEMA_VERSION: u32 = 1;

/// Persisted in `Project.captions[transcript.id]` as an opaque JSON record.
/// `Project.captions` is already owned and merged by the VCS CaptionAdapter
/// (octavius-vcs/src/adapter/caption.rs:1-25); no new Project field is needed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptDoc {
    pub id: String,                    // "transcript-<uuid>"
    pub schema_version: u32,
    pub kind: TranscriptKind,          // Transcript | CaptionSet (forward compatibility)
    pub binding: TranscriptBinding,    // source asset + optional clip hint (E3.2)
    pub language: String,
    pub model: TranscriptModelInfo,
    pub segments: Vec<TranscriptSegment>,
    /// Bounded newest-last log of applied intents (for the UI and audit).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edit_log: Vec<TranscriptEditRecord>,
    pub revision: u64,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum TranscriptKind { Transcript, CaptionSet }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptModelInfo {
    pub engine: String,        // "whisper.cpp"
    pub model_id: String,      // "whisper-large-v3"
    pub quantization: String,  // "Q5_0"
    pub profile: String,       // "quality" | "lite"
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptSegment {
    pub id: String,
    pub index: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,   // manual label; no diarization exists
    pub text: String,
    pub start_ms: f64,             // SOURCE media ms
    pub end_ms: f64,
    pub words: Vec<TranscriptWord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptWord {
    pub id: String,               // stable opaque id
    pub text: String,
    pub start_ms: f64,            // SOURCE media ms
    pub end_ms: f64,
    pub alignment: WordTimingProvenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing_confidence: Option<f32>,
    /// Soft delete: the word is removed from the timeline but kept in the
    /// document so the transcript can display and restore it without undo.
    #[serde(default)]
    pub removed: bool,
}

/// Mirrors octavius-captions AlignmentMethod wire strings plus import.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WordTimingProvenance {
    WhisperToken,       // same string as AlignmentMethod::WhisperToken
    ForcedAlignment,    // reserved
    Interpolated,       // same string as AlignmentMethod::Interpolated
    ImportedSynthetic,  // SRT/VTT-derived (caption-import-adapter.ts:24-26)
}
```

### E3.2 Binding and source-time mapping: resolve words against live clips (Rust, PROPOSED)

A single anchor clip id cannot survive the first text edit: deleting a sentence in the middle of a
clip makes the ripple planner split it and mint new ids
(`RipplePlan.split_new_ids_by_original`, `ripple_delete/types.rs:75`; the same pattern as
`SPLIT_CLIP` at `reducer/clips.rs:438-441`). An anchor keyed on the old clip id would be stale
immediately. The mapping is therefore resolved per word against every live clip of the source
asset, which also handles manual trims and multiple split pieces.

```rust
// PROPOSED
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptBinding {
    /// The source asset the word times are expressed in.
    pub asset_id: String,
    /// Optional disambiguation hint: the clip the transcript was generated from.
    /// Never required for resolution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_clip_id: Option<String>,
    /// Diagnostics only: clip geometry at capture. NOT a staleness gate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captured_clip_digest: Option<String>,
    pub captured_at_ms: i64,
}

/// One word resolved onto the live timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedWordSpan {
    pub word_id: String,
    pub clip_id: String,
    pub track_id: String,
    pub source: TimeRange,
    pub timeline: TimeRange,
    pub speed_factor: f64,
    pub reverse: bool,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TranscriptMappingError {
    #[error("no clip on the timeline carries asset {0}")]
    AssetNotOnTimeline(String),
    #[error("word {word_id} is ambiguous: {count} clips of asset {asset_id} contain it")]
    AmbiguousInstance { word_id: String, asset_id: String, count: usize },
    #[error("word {word_id} at source {from}..{to} ms is outside every clip of asset {asset_id}")]
    OutsideWindow { word_id: String, asset_id: String, from: f64, to: f64 },
    #[error("clip {clip_id} has invalid speed {speed}")]
    InvalidSpeed { clip_id: String, speed: f64 },
    #[error("clip {clip_id} has keyframed speed, unsupported by the constant-rate mapping")]
    KeyframedSpeed { clip_id: String },
}

pub fn resolve_word_spans(
    project: &Project, doc: &TranscriptDoc, word_ids: &[String],
) -> Result<Vec<ResolvedWordSpan>, TranscriptMappingError>;
```

Resolution rules (PROPOSED, deterministic):

1. Candidates are all clips whose `asset_id == binding.asset_id`, excluding caption/text clips
   (they are overlays, not the speech source). A split preserves `asset_id` (`..original.clone()`,
   `reducer/clips.rs:490-511`), so every surviving piece is a candidate.
2. For a word `[start, end]`, a candidate contains it when
   `clip.trim.from - 0.5 <= start && end <= clip.trim.to + 0.5` (half-millisecond tolerance).
3. Exactly one candidate → resolve.
4. More than one candidate:
   - if every candidate maps the word to the same timeline time within 1 ms (a linked video/audio
     pair does), accept the candidate on the higher-priority track (video group first,
     `select_ordered_tracks`, `selectors.rs:30-48`);
   - else prefer the candidate whose clip id equals `preferred_clip_id`;
   - else `AmbiguousInstance` (a hint whose clip was split away is ignored, not guessed).
5. No candidate → `OutsideWindow` (the word was trimmed away or already removed).
6. Speed is the scalar `(timeRemap/100) * playbackRate`, floored at 0.0625, exactly as
   `effective_playback_rate` does (`projection.rs:622-641`) and the caption mapping
   (`caption-timeline.ts:152-170`). If `project.keyframes_by_clip[clip_id]` has a `playbackRate`
   or `timeRemap` track (canonical names, `audio_export.rs:284-286`) → `KeyframedSpeed`.
7. Mapping: `timeline = display.from + (source - trim.from)/speed`, mirrored inside the trim
   window when `details.reverse == true` (`caption-timeline.ts:203-223`).

The plan records `base_mapping_digest` = hash over the resolved spans (word id, clip id, timeline
from/to). The reducer recomputes it on apply and refuses a mismatch, which is the fence against a
timeline that changed between preview and apply. `preferred_clip_id` is rewritten after an edit to
a surviving piece; it is a hint, never a correctness gate.

The clipping crate's `SourceMapping` (`octavius-clipping/src/timebase.rs:67-195`) remains the
precedent for the fail-closed three-domain contract; it cannot be reused directly because
`octavius-clipping` depends on `octavius-core`, not the reverse (`octavius-clipping/Cargo.toml`).

### E3.3 Edit intents (Rust + TS, PROPOSED)

```rust
// PROPOSED
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TranscriptEditIntent {
    DeleteWords { wordIds: Vec<String>, #[serde(default)] ripple: bool },
    DeleteSegments { segmentIds: Vec<String>, #[serde(default)] ripple: bool },
    MuteWords { wordIds: Vec<String> },
    RemovePauses { minGapMs: f64, keepMs: f64, #[serde(default)] maxGapMs: Option<f64> },
    RemoveFillers { #[serde(default)] minConfidence: Option<f32> },
    SetSpeaker { segmentIds: Vec<String>, speaker: Option<String> },
    ReorderSegments { order: Vec<String> }, // Phase 2
}
```

Semantics:
- `DeleteWords`/`DeleteSegments`: remove the spoken material from the timeline (ripple by
  default; `ripple: false` means lift only, leaving a gap).
- `RemovePauses`: between consecutive words of the same segment, if `gap >= minGapMs`, remove
  `[prev.end + keepMs/2, next.start - keepMs/2]`, capped by `maxGapMs`.
- `RemoveFillers`: words matching the existing filler lexicon
  (`octavius-captions/src/text/filler.rs:5-18`) with confidence ≥ `minConfidence` (when set).
- `SetSpeaker`: metadata only, no timeline change.
- `MuteWords`: keep the timeline duration, split at word boundaries and set the audio volume to
  0 on the split piece. Phase 2: it shares the split/keyframe-partition machinery with reorder.
- `ReorderSegments`: Phase 2 (E3.8).

v1 support matrix (PROPOSED): `DeleteWords`, `DeleteSegments`, `RemovePauses`,
`RemoveFillers` and `SetSpeaker` are v1. `MuteWords` and `ReorderSegments` are Phase 2 and
return a typed `UnsupportedIntent` in v1 rather than a half-implementation.

### E3.4 Commands and reducer (Rust, PROPOSED)

```rust
// PROPOSED - commands.rs additions
pub enum EditorCommand {
    // ...
    /// Persist a transcript record in Project.captions.
    SetTranscript { transcript: TranscriptDoc },
    RemoveTranscript { transcriptId: String },
    /// Native-authoritative composite: compile, plan, apply atomically.
    TranscriptEdit {
        transcriptId: String,
        intent: TranscriptEditIntent,
        /// Explicit user override for removing speech from another speaker.
        #[serde(default)] allowCollateral: bool,
        /// Optional plan digest from octavius_transcript_plan; the reducer
        /// recompiles and refuses if the recomputed digest differs.
        #[serde(default)] expectedPlanDigest: Option<String>,
    },
    /// Phase 2: reorder segments by rebuilding the span.
    TranscriptReorder { transcriptId: String, order: Vec<String> },
}
```

Reducer semantics (PROPOSED):

| Command | Rule | Returns false when |
|---|---|---|
| `SetTranscript` | id matches `transcript.id`, schema version supported, segments/words finite and monotonic per segment, words inside segment ± tolerance, `binding.assetId` exists in the project (load may preserve an unresolved record, but a new write requires a live asset) | malformed doc, unsupported version, missing asset, duplicate id with different payload |
| `RemoveTranscript` | removes the record only; never touches clips | unknown id |
| `TranscriptEdit` | E3.6 below | any compile/plan/apply failure |
| `TranscriptReorder` | E3.8 | any validation failure |

`SetTranscript`/`RemoveTranscript` are `OperationClass::Content` and mutate `project.captions`.
`TranscriptEdit` is a composite like `RIPPLE_DELETE` (`commands.rs:537-543`;
`reduce.rs:1080-1091`) and maps to `SLICE_PROJECT` in `changed_slices`.

### E3.5 TypeScript mirror (PROPOSED)

```ts
// PROPOSED - engine-core/types/transcript.ts
export type WordTimingProvenance =
  | "whisper_token" | "forced_alignment" | "interpolated" | "imported_synthetic";

export interface TranscriptWord {
  id: string; text: string; startMs: number; endMs: number;
  alignment: WordTimingProvenance; timingConfidence?: number | null; removed: boolean;
}
export interface TranscriptSegment {
  id: string; index: number; speaker?: string | null;
  text: string; startMs: number; endMs: number; words: TranscriptWord[];
}
export interface TranscriptBinding {
  assetId: string; preferredClipId?: string;
  capturedClipDigest?: string; capturedAtMs: number;
}
export interface TranscriptDoc {
  id: string; schemaVersion: number; kind: "transcript" | "caption-set";
  binding: TranscriptBinding; language: string;
  model: { engine: string; modelId: string; quantization: string; profile: string };
  segments: TranscriptSegment[];
  editLog?: TranscriptEditRecord[]; revision: number;
  createdAtMs: number; updatedAtMs: number;
}
export type TranscriptEditIntent =
  | { kind: "deleteWords"; wordIds: string[]; ripple?: boolean }
  | { kind: "deleteSegments"; segmentIds: string[]; ripple?: boolean }
  | { kind: "muteWords"; wordIds: string[] }
  | { kind: "removePauses"; minGapMs: number; keepMs: number; maxGapMs?: number }
  | { kind: "removeFillers"; minConfidence?: number }
  | { kind: "setSpeaker"; segmentIds: string[]; speaker?: string | null }
  | { kind: "reorderSegments"; order: string[] };
export interface TranscriptEditPlan {
  transcriptId: string; baseMappingDigest: string; intentDigest: string;
  regions: Array<{ from: number; to: number }>;
  scope: { mode: "all-unlocked" } | { mode: "selected-tracks"; trackIds: string[] };
  preserveLinkedSync: boolean;
  removedMs: number; collateralWords: Array<{ wordId: string; text: string; startMs: number; endMs: number }>;
  captionActions: Array<{ kind: "delete"; clipId: string } | { kind: "update"; clipId: string; display: { from: number; to: number }; words: unknown[] }>;
  warnings: string[];
}
```

TS reducer: `SET_TRANSCRIPT`/`REMOVE_TRANSCRIPT` mirror the write. `TRANSCRIPT_EDIT` is
native-authoritative: the TS leg returns the state unchanged, and the caller hydrates after the
native receipt (decision T-05; rationale in E1.8). The command exists in the TS union so it can be
constructed and so the scope contract test sees both sides.

### E3.6 The compiler: intent → validated timeline operations (Rust, PROPOSED)

```rust
// PROPOSED
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TranscriptEditError {
    #[error("transcript {0} not found")]
    TranscriptNotFound(String),
    #[error("transcript is not a usable document: {0}")]
    MalformedTranscript(String),
    #[error("no words selected")]
    NoWords,
    #[error("word {0} is not in this transcript or is already removed")]
    UnknownWord(String),
    #[error("word {0} lies outside the anchored clip window")]
    WordOutsideWindow(String),
    #[error(transparent)]
    Mapping(#[from] TranscriptMappingError),
    #[error("edit would remove speech from another speaker: {word_ids:?}")]
    CollateralSpeech { word_ids: Vec<String> },
    #[error("track {0} is locked")]
    LockedTrack(String),
    #[error("too many regions: {count} > {max}")]
    TooManyRegions { count: usize, max: usize },
    #[error("ripple plan is invalid: {0}")]
    InvalidRipplePlan(String),
    #[error("caption reconciliation failed: {0}")]
    CaptionReconcile(String),
    #[error("intent {0} is not supported in this version")]
    UnsupportedIntent(&'static str),
}

pub const MAX_REGIONS_PER_EDIT: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptEditPlan {
    pub transcript_id: String,
    pub base_mapping_digest: String,
    pub intent_digest: String,
    pub regions: Vec<TimeRange>,
    pub scope: RippleScope,
    pub preserve_linked_sync: bool,
    pub removed_ms: f64,
    pub collateral_words: Vec<CollateralWord>,
    pub caption_actions: Vec<CaptionReconcileAction>,
    pub transcript_after: TranscriptDoc,
    pub warnings: Vec<TranscriptWarning>,
}

pub fn compile_transcript_edit(
    project: &Project, doc: &TranscriptDoc, intent: &TranscriptEditIntent,
) -> Result<TranscriptEditPlan, TranscriptEditError>;
```

Compilation steps (PROPOSED, deterministic):

1. **Resolve words against live clips** (`resolve_word_spans`, E3.2): selected ids must exist
   and not be `removed`; each word must resolve to exactly one clip piece; keyframed speed and
   ambiguous instances are refused. A digest of the resolved spans is the plan's
   `base_mapping_digest`.
2. **Collect source and timeline ranges**: each resolved span yields both; words that no
   surviving clip contains are refused with `OutsideWindow`.
3. **Guard low-confidence boundaries**: for `DeleteWords`/`DeleteSegments`, if a word's
   `alignment != WhisperToken` or `timing_confidence < 0.5` (when present), expand the region by
   `GUARD_MS = 40` on both sides (bounded by neighbours / clip window). The plan records the
   expansion as a warning. Rationale: whisper times are 10 ms units (`whisper.rs:25-26`) and
   interpolated times are estimates (`evidence.rs:190-196`); cutting a word short is worse than
   cutting 40 ms of adjacent silence.
4. **Frame-snap**: convert to sequence frames with the exact rational timebase
   (`Sequence::timebase`, `model.rs:329-344`; `Tick`, `time.rs:9-28`). Deletion start floors, end
   ceils, so the whole word is covered. Clamp to `[0, sequence duration]`.
5. **Merge and validate regions**: sort, merge gaps < `MERGE_GAP_MS = 30`, reject empty or
   non-finite, cap at `MAX_REGIONS_PER_EDIT`.
6. **Collateral detection**: for every non-target word in the transcript whose timeline range
   intersects a region (different speaker or same speaker, not selected), collect it. If any and
   the intent does not allow collateral, return `CollateralSpeech`. The UI may re-issue with an
   `allowCollateral` flag (PROPOSED field on the command, not silently added).
7. **Scope**: `AllUnlocked` by default; `preserve_linked_sync: true` so linked A/V tracks follow
   (`scope.rs:53-127`). Subtitle tracks are handled by caption reconciliation, not by the
   ripple (decision T-06).
8. **Ripple plan**: build `RippleOperation { regions, scope, preserve_linked_sync }`, call
   `plan_ripple_delete(project, &op)` (`planner.rs:37`), require `plan.valid`.
9. **Transitions**: the ripple planner already plans transition removal/update
   (`ripple_delete/transitions.rs`; `RipplePlan.transition_removed_ids/updated`,
   `types.rs:77-79`). No extra work, but the plan surfaces the affected transition ids.
10. **Caption reconciliation** (E3.6b) from the sorted regions (no post-ripple state needed).
11. **Transcript after**: mark deleted words `removed = true`; for `MuteWords` keep them; for
    pauses/fillers mark the removed gap's boundary words unchanged and record the operation in
    `edit_log`; recompute `revision += 1`, `updatedAtMs`.
12. **Intent digest**: stable hash of the serialized intent + `base_mapping_digest` +
    transcript revision. The reducer recomputes and compares when `expectedPlanDigest` is supplied.
13. **Warnings**: low confidence, guarded boundaries, collateral overridden, transitions
    removed, captions detached, VFR source, word span clamped.

### E3.6b Caption reconciliation (Rust, PROPOSED)

```rust
// PROPOSED
pub enum CaptionReconcileAction {
    Delete { clip_id: String },
    Update { clip_id: String, display: TimeRange, words: Vec<serde_json::Value> },
}

pub fn reconcile_captions(
    project: &Project, doc: &TranscriptDoc, regions: &[TimeRange],
) -> Result<Vec<CaptionReconcileAction>, TranscriptEditError>;
```

Rules (PROPOSED):

1. Target caption clips are those on subtitle tracks whose `metadata.transcriptId == doc.id`,
   or (legacy) `metadata.generatedCaptionFor.sourceName == asset name`
   (`header.tsx:336-340`).
2. Map each caption word's absolute time through the same region transform used by the ripple
   (drop if fully inside a region; shift left by cumulative removed time if after; clamp if
   partially inside). The transform is computed from the sorted regions, not from the planner's
   internal moves.
3. If no word survives, delete the caption; else rebuild `details.words` and `metadata.words`
   with the transformed absolute times, set `display = [min(start), max(end)]`, and keep every
   other detail (style) untouched.
4. Unrelated caption clips that intersect a region are reported as a warning. They are not
   silently moved or deleted. (Decision T-06.)
5. The action list is applied after the ripple in the same reducer arm; if any action fails
   validation, the whole edit is refused.

### E3.7 IPC for planning and captionization (PROPOSED)

```rust
// PROPOSED - apps/desktop/src-tauri/src/commands/transcript.rs
#[tauri::command]
pub fn octavius_transcript_plan(
    state: State<'_, AppState>, transcript_id: String, intent: TranscriptEditIntent,
) -> Result<TranscriptEditPlan, crate::error_envelope::CommandErrorEnvelope>;

#[tauri::command]
pub fn octavius_transcript_captionize(
    state: State<'_, AppState>, transcript_id: String, words_per_line: usize,
) -> Result<Vec<String>, crate::error_envelope::CommandErrorEnvelope>; // planned caption clip ids
```

`octavius_transcript_plan` is read-only: lock the store, clone what the compiler needs, release,
compile, return. It gives the UI exact regions/collateral/warnings before confirmation. The apply
is the existing `octavius_dispatch_fenced` with `TRANSCRIPT_EDIT`; no new transaction machinery.
`octavius_transcript_captionize` is optional (regenerate caption clips from the transcript); it
would be a composite that deletes the old derived captions and adds new ones.

### E3.8 Reordering (Phase 2, PROPOSED)

```rust
// PROPOSED
pub struct TranscriptReorderPlan {
    pub span: TimeRange,
    pub pieces: Vec<ReorderPiece>, // { segment_id, source: TimeRange, new_timeline: TimeRange }
    pub transition_removals: Vec<String>,
    pub caption_actions: Vec<CaptionReconcileAction>,
}
```

Algorithm: resolve each segment's source range, order as requested, lay pieces consecutively
from `span.from`, then replace the span: delete/trim existing clips (overwrite rules,
`timeline_ops.rs:148-418`), insert pieces with explicit ids, partition keyframes
(`partition_keyframe_values_multi`, used by unmerge at `reducer/clips.rs:74`), re-link A/V by
piece index, and shift downstream by the duration delta. Transitions in the span are removed and
reported. This is the highest-risk operation; it is deferred until the deletion path is proven.

### E3.9 Persisted record shape (PROPOSED)

```json
{
  "captions": {
    "transcript-7f3a...": {
      "id": "transcript-7f3a...", "schemaVersion": 1, "kind": "transcript",
      "binding": { "assetId": "asset-1", "preferredClipId": "clip-1",
                   "capturedClipDigest": "sha256:...", "capturedAtMs": 1766400000000 },
      "language": "en",
      "model": { "engine": "whisper.cpp", "modelId": "whisper-large-v3",
                 "quantization": "Q5_0", "profile": "quality" },
      "segments": [
        { "id": "seg-1", "index": 0, "text": "Hello world", "startMs": 4000, "endMs": 6000,
          "words": [
            { "id": "w-1", "text": "Hello", "startMs": 4000, "endMs": 4600,
              "alignment": "whisper_token", "timingConfidence": 0.93, "removed": false },
            { "id": "w-2", "text": "world", "startMs": 4700, "endMs": 6000,
              "alignment": "whisper_token", "timingConfidence": 0.81, "removed": false }
          ] }
      ],
      "revision": 3, "createdAtMs": 1766400000000, "updatedAtMs": 1766400000000
    }
  }
}
```

---

## E4 · EXACT INTEGRATION PATH

### E4.1 Generate and persist a transcript

1. **User**: selects a media clip on the timeline, chooses "Generate transcript".
2. **UI**: resolves the clip's `details.nativePath`/`src` (the native path is what the shell needs;
   the same resolution as caption generation) and calls `generateCaptionsNative`
   (`native-captions-client.ts:131-149`) with the installed profile.
3. **Shell**: `octavius_captions_generate` (`commands/captions.rs:219-305`) converts audio,
   runs whisper, returns `CaptionLayerDto[]` with word provenance.
4. **UI mapping**: build a `TranscriptDoc` (PROPOSED helper in `captions/transcript-from-layers.ts`):
   segment per layer, word per layer word, source ms = layer time (the whisper timeline is the
   source media timeline of the converted audio), binding = `{ assetId: clip.assetId,
   preferredClipId: clip.id, capturedClipDigest, capturedAtMs }`. Provenance strings map 1:1 from
   `alignment: "whisper_token" | "forced_alignment" | "interpolated"`.
5. **Command**: `setTranscript(doc)` → facade → native dispatch → `SetTranscript` reducer →
   `project.captions.insert(doc.id, json)` → history → revision → `project-changed`.
6. **UI**: the transcript panel reads `project.captions[doc.id]`.

### E4.2 Plan a text edit (read-only preview)

1. **User**: selects words/sentence in the transcript panel, clicks "Delete from timeline".
2. **UI**: builds `TranscriptEditIntent { kind: "deleteWords", wordIds, ripple: true }`.
3. **IPC**: `octavius_transcript_plan { transcriptId, intent }` (`native-transcript-client.ts`,
   PROPOSED).
4. **Shell**: `state.store.lock()` → clone the project (or borrow under the lock and compile) →
   release → `compile_transcript_edit` → `TranscriptEditPlan`.
5. **UI**: renders regions on the timeline ruler (like the ripple preview,
   `timeline-overlays-layer.tsx:136-160`), the removed duration, collateral words, warnings and
   caption actions. Nothing has been mutated.

### E4.3 Apply through a fenced transaction

1. **User**: confirms.
2. **UI**: `transcriptEdit(transcriptId, intent, { allowCollateral, planDigest })` command.
3. **Facade**: `dispatchFenced` (`dispatch-facade.ts:284-341`) with the last fence
   (`native-content-driver.ts:466-505`) and a fresh transaction UUID.
4. **TS local leg**: the `TRANSCRIPT_EDIT` case is a no-op under native authority (decision
   T-05); the command still exists in the union.
5. **Rust**: `octavius_dispatch_fenced` (`commands/dispatch.rs:782-866`) →
   `Store::dispatch_fenced` (`dispatch_fenced.rs:211+`) → fence check (`:231-235`) →
   `reduce` → `reducer/transcript.rs` arm.
6. **Reducer arm** (PROPOSED, atomic):
   - load doc from `project.captions`;
   - `compile_transcript_edit` → `TranscriptEditPlan`;
   - build `RippleOperation { regions: plan.regions.clone(), scope: plan.scope,
     preserve_linked_sync: plan.preserve_linked_sync }` and `plan_ripple_delete(&project, &op)`;
   - `apply_ripple_delete_outcome(&project, &ripple_plan)` → only `Applied(next)` proceeds
     (never the `Some(state.clone())` defect, `planner.rs:407-421`);
   - apply caption actions to `next`;
   - insert `transcript_after` into `next.captions`;
   - `*project = next; true`.
7. **Receipt**: `FencedDispatchResponse { applied, fence, receipt, changed }`
   (`commands/dispatch.rs:860-865`). The UI stores the receipt for idempotent retries.
8. **Reconciliation**: on `applied`, the caller explicitly hydrates the project from the
   envelope (`hydrateFromNativeProject`, `native-authority-hydrate.ts:43`) because no
   `project-changed` hydrate happens automatically (`native-revision-mirror.ts:9-15`). On
   `noop`/`rejected`, the facade's decline path already reconciles
   (`dispatch-facade.ts:308-340`; `native-authority-hydrate.ts:101-122`).

### E4.4 Undo/redo

1. **User**: Ctrl+Z.
2. **UI**: `nativeHistoryClient.undo()` (native authority), not the TS stack
   (`store.ts:264-278`; `setHistoryRecording(false)` at boot).
3. **Rust**: `octavius_undo` → `Store::undo` (`dispatch.rs:596-608`) → one history entry for the
   whole `TRANSCRIPT_EDIT` → revision bump → `project-changed`.
4. **UI**: hydrates (undo is an explicit gesture boundary).

### E4.5 Caption preservation path

The `TranscriptEdit` plan already contains `caption_actions`. They are applied inside the same
reducer arm, so a failed caption reconciliation refuses the whole edit. Caption clips not owned by
the transcript are left alone with a warning (decision T-06).

### E4.6 Minimum viable workflow (MVW)

1. Import a clip with speech; place it on V1 (audio extracted or linked).
2. Select it → "Generate transcript" (quality or lite profile). A `TranscriptDoc` is persisted in
   `project.captions`.
3. Open the Transcript panel; it lists segments and words with provenance badges
   (measured / interpolated / low confidence).
4. Select a sentence → "Delete" → preview shows exact removed range and collateral.
5. Confirm → `TRANSCRIPT_EDIT` applies: A/V and captions are reconciled, one undo entry.
6. Ctrl+Z restores; Ctrl+Y reapplies.
7. Repeat with "Remove pauses" (min gap 500 ms, keep 100 ms) and "Remove fillers".
8. Reordering and speaker reassignment are visible but disabled until Phase 2.

Acceptance for MVW is A1–A5 in E8.

### E4.7 Mermaid

```mermaid
flowchart TD
  subgraph Source of truth
    MEDIA[Media clip<br/>display + trim + details]
    TX[TranscriptDoc<br/>Project.captions keyed record]
    CAPS[Caption clips<br/>details.words absolute ms]
  end
  subgraph Text surface
    PANEL[Transcript panel]
    SEL[Select words / sentence]
    INTENT[TranscriptEditIntent]
    PLANREQ[octavius_transcript_plan]
    REVIEW[Regions + collateral + warnings preview]
  end
  subgraph Rust authority - one Store lock
    FENCE[dispatch_fenced<br/>RevisionFence + tx UUID]
    COMPILE[compile_transcript_edit]
    MAP[resolve_word_spans<br/>source to timeline per live clip<br/>frame snap + guards]
    RPLAN[plan_ripple_delete]
    RAPPLY[apply_ripple_delete_outcome]
    CREC[reconcile_captions]
    TAFTER[transcript_after]
    COMMIT[*project = next]
    RECEIPT[TransactionReceipt]
  end
  subgraph Reconciliation
    HYDR[hydrateFromNativeProject]
    PREV[preview render]
    AUD[audio session]
    HIST[History one entry]
  end
  PANEL --> SEL --> INTENT
  INTENT --> PLANREQ --> COMPILE
  PLANREQ --> REVIEW
  INTENT --> FENCE --> COMPILE
  COMPILE --> MAP --> RPLAN --> RAPPLY --> CREC --> TAFTER --> COMMIT --> RECEIPT
  COMMIT --> HIST
  RECEIPT --> HYDR --> PREV
  HYDR --> AUD
  TX --> COMPILE
  MEDIA --> MAP
  CAPS --> CREC
```

---

## E5 · STATE AND DATA LIFECYCLE

| Entity | Creation | Identity | Ownership | Serialization | Hydration | Mutation | Undo/redo | Copy | Relinking | Deletion | Refcount | Recovery | GC |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `TranscriptDoc` | Generate transcript / import | `id` = `transcript-<uuid>` | `Project.captions[id]` value (CaptionAdapter owns the map) | opaque JSON in project | serde through `HashMap<String, Value>`; typed parse on read | `SetTranscript`, `TranscriptEdit`, `RemoveTranscript` | Content; snapshot fallback unless exact inverse added | copied with project | asset relink by `assetId`; clip trims change word resolution, not the doc | `RemoveTranscript` only; never cascades to clips | none | project recovery snapshot includes it | explicit only |
| Binding | at transcript creation | `assetId` + optional `preferredClipId` | inside doc | JSON | re-resolved per edit (E3.2) | `preferredClipId` rewritten to a surviving piece | Content | with doc | asset relink by id | with doc | n/a | with doc | none |
| Word | ASR | `id` opaque | inside segment | JSON | validated monotonic | soft `removed` | via doc | with doc | n/a | soft delete only | n/a | with doc | prune edit log |
| Caption clip | ASR/import/manual | clip id | `Project.clips` | normal clip | normal | reconcile `Update/Delete` inside the composite | one entry with the composite | normal | normal | normal | n/a | normal | normal |
| Edit plan | `octavius_transcript_plan` | `intentDigest` | runtime only (IPC return) | not persisted | none | recomputed on apply | none | none | none | discarded | none | lost on restart (safe) | request-scope |
| Receipt | `dispatch_fenced` | transaction UUID | `Store.receipts` bounded 256 (`dispatch_fenced.rs:20`) | in memory | none | idempotent replay | none | none | none | evicted FIFO | none | lost on restart (safe) | bounded deque |

Invariants (PROPOSED):

1. The transcript is a *project document*; the caption clips are a *derived view*. Deleting a caption clip does not delete the transcript.
2. A transcript edit either changes both the timeline and the transcript, or neither.
3. Word source times are immutable under timeline edits. The timeline mapping is re-resolved from the live clips on every edit.
4. A word that cannot be resolved to exactly one live clip never produces a timeline edit.
5. Soft-deleted words stay in the document until the transcript is regenerated; regeneration is an explicit destructive action (new document id, old one removed in the same batch or kept as a version).
6. Caption word times are kept absolute and consistent with the timeline after every edit owned by this system; captions outside the system are warned about, not silently moved.
7. The transcript record survives load even when its parent clip is gone (dangling is reported in the UI, never a load failure). (Decision T-07.)

---

## E6 · CONCURRENCY AND PERFORMANCE (8 GB RAM, GTX 1650 baseline)

Every number below is arithmetic from verified code constants or a stated budget (**INFERRED**);
none was measured in this session (**NOT TESTED**). The benchmarks that would settle them are E8
items 23–25.

**Threads and locks**

- Whisper inference is serialized by a `Mutex<WhisperState>` (`whisper.rs:19-23`) and uses
  `min(available_parallelism, 8)` threads (`:46-47`). One generation at a time per model.
- Caption generation runs on `spawn_blocking` with a per-job cancel flag and RAII cleanup
  (`captions.rs:24-57,242-305`). The webview never blocks.
- Transcript plan/apply run under the single `AppState.store` mutex
  (`state/core.rs:54`). Compilation must do no file I/O and no decode.
- The playback lock is never held with the store lock (`state/core.rs:54-60`).

**Memory**

- ASR memory is dominated by the model (~1.08 GB quality / ~190 MB lite,
  `manifest.rs:88-110`) and the decoded WAV. `decode_wav` loads the **whole** file into
  `Vec<f32>` and first collects a `Vec<i16>` (`audio.rs:19-45`): 1 hour mono 16 kHz ≈ 115 MB
  i16 + 230 MB f32 transient ≈ 345 MB; 3 hours ≈ 1.0 GB. The 30 s chunking (`audio.rs:70-89`)
  happens after this load and does not bound it. **PROPOSED fix:** stream the WAV in windows
  (hound supports reading sample ranges) or decode chunks directly. Until then, document a
  duration limit for 8 GB machines (INFERRED: ≈ 2 hours is the safe ceiling with the quality
  model and playback running).
- Transcript size: ~120 bytes/word in JSON. 1 hour of speech (~10k words) ≈ 1.2 MB. A 3-hour
  interview ≈ 4 MB.
- History: whole-project snapshots include the transcript (`HistoryEntry::Snapshot(String)`,
  `history.rs:483-501`). With a 64 MiB budget (`:52`), a 5 MB project yields ~12 entries; a
  20 MB project ~3. **PROPOSED mitigation:** add exact-inverse capture for `SetTranscript`
  (one record before/after) and for `TranscriptEdit` (regions + record delta), or exclude
  transcript payloads from snapshot accounting by storing them as shared `Arc<str>`. Decision T-04.
- Plan memory: one clone of the transcript (≤ 4 MB) plus the ripple plan (O(affected clips)).
- Caption reconcile: O(captions × words), bounded by the number of caption clips.

**CPU**

- Compile is O(words + regions × log regions + clips). 10k words and 1k regions is trivial
  (< 5 ms, INFERRED; not measured).
- Ripple planning is the dominant cost and already exists (`planner.rs:37-348`). It is run
  synchronously under the store lock; the existing `RIPPLE_DELETE` accepts the same cost.
- Whisper is the long pole (seconds to minutes); it runs outside the store lock and is
  cancellable.

**IPC**

- Transcript JSON crosses IPC on generation return (1–4 MB for long media), on `SetTranscript`,
  and on envelope resync. Per-edit payloads (`intent`, `plan`) are small: ids + regions
  (< 100 KB even for 4k regions). Do not ship the whole transcript in the edit command.
- `octavius_transcript_plan` returns the plan, not the transcript (omit `transcript_after` from
  the DTO; it is an internal field).

**Cancellation / backpressure / low memory**

- ASR cancellation checks in whisper-rs are limited by the library; the pipeline checks between
  chunks and phases (`run_pipeline` cancel closure at `captions.rs:285`).
- One caption job per model; a second is rejected by job id
  (`CAPTION_JOB_ALREADY_RUNNING`, `captions.rs:237-239`).
- Under memory pressure, `try_reserve` is used in the audio analysis path
  (`analysis/mod.rs:415-417,515-517`); the transcript path should use fallible allocations for
  plan vectors (`Vec::try_reserve`) to return a typed error instead of aborting.
- Low-memory behaviour (8 GB): refuse a transcript generation for media longer than a configured
  duration when the quality profile is installed and available RAM is below the manifest's
  `min_ram_gb` (the probe already reports available RAM: `CaptionCapabilities` in
  `native-captions-client.ts:31-36`).

**GPU**: not involved in ASR or the compiler. Caption rendering is unchanged.

---

## E7 · FAILURE HANDLING (NO PARTIALLY MUTATED STATE)

| Failure | Detection | Result |
|---|---|---|
| Invalid intent (empty ids, unknown word) | compiler validation | typed `NoWords`/`UnknownWord`; reducer false; nothing changed |
| Unresolvable word (no surviving clip contains it) | `resolve_word_spans` | `OutsideWindow`; UI marks the word orphaned; no mutation |
| Ambiguous word (asset used twice) | `resolve_word_spans` | `AmbiguousInstance`; UI asks which instance; no mutation |
| Keyframed speed ramp | keyframe track lookup | `KeyframedSpeed`; no mutation (constant-rate mapping is the only verified one) |
| Word outside the clip window | mapping `OutsideWindow` | refused; no mutation |
| Low-confidence / interpolated timing | provenance + confidence | region guarded by 40 ms and a warning; user can cancel; never silently cut short |
| Overlapping speech (collateral words) | interval intersection | `CollateralSpeech`; user must explicitly override; default refuses |
| Locked track in scope | central lock guard / scope resolution | whole edit declined; nothing moved (same policy as trim, `trim.rs:206-247`) |
| Invalid ripple plan | `plan.valid == false` | refused before apply |
| Ripple plan stale between plan and apply | `apply_ripple_delete_outcome` → `Stale` | refused; no mutation (use the outcome API, never `Some(state.clone())`) |
| Caption reconciliation fails | validation of rebuilt caption ranges | whole edit refused |
| IPC timeout (60 s default, `native-invoke.ts:44`) | promise rejection | the client queries `octavius_transaction_status` before deciding, then resyncs the envelope on `Unknown` (`native-content-driver.ts:549-572`); no duplicate apply |
| App restart mid-edit | single command, atomic in memory; project save | old or new project, never half |
| Project file corrupt / transcript malformed | serde / document validation on load | load refuses by name or preserves the opaque record and marks it unusable; never silently deletes (decision T-07) |
| OOM while building the plan | fallible allocation | typed failure; process not aborted; no state |
| Whisper model missing | `ModelNotInstalled` (`inference/mod.rs:60-68`) | UI offers model setup; no transcript written |
| ASR fails | typed `CaptionError` | no transcript written |
| ASR cancelled | cancel flag | temp WAV removed (`TempWavDir`), no transcript; job token removed (`TokenGuard`) |
| Duplicate job | job map | `CAPTION_JOB_ALREADY_RUNNING`; second job refused |
| Duplicate `SetTranscript` id with different payload | reducer | refuse (last-write-wins is a data-loss vector) |
| Fenced revision mismatch | `dispatch_fenced.rs:231-235` | `StateDiverged`; UI hydrates; no mutation |
| Duplicate transaction replay | receipt lookup (`dispatch_fenced.rs:221-229`) | same receipt returned; no second apply |
| Reused transaction id with different payload | digest compare | `IdReused`; no mutation |
| Project switch during dispatch | facade barrier (`dispatch-facade.ts:252-258`) | refused |

Commit point: the single `*project = next` assignment at the end of the `TranscriptEdit` arm.
Every earlier step is a pure plan over a clone.

---

## E8 · MEASURABLE TESTS AND ACCEPTANCE CRITERIA

All tests are **PROPOSED** and **NOT TESTED** in this session.

### Unit (Rust, `transcript_tests.rs`)

1. `resolve_word_spans`: forward/reverse mapping at 1x, 2x, 0.5x; round-trip
   `timeline_to_source(source_to_timeline(x)) == x` within 1e-6; outside-window error;
   two split pieces resolve adjacent words to the correct piece; linked video+audio agreeing
   maps pick one; a second timeline instance is `AmbiguousInstance`; keyframed speed error.
2. Region building: merge adjacent words, gap threshold, frame snap floor/ceil, clamp at 0 and
   sequence end, empty region rejection.
3. Low-confidence guard: interpolated word expands by 40 ms bounded by neighbours; a warning is
   recorded.
4. Collateral: overlapping speaker word is detected; the same-speaker adjacent word is not.
5. Pauses: 1,000 ms gap with keep 100 removes ~900 ms; a 300 ms gap is untouched; a gap
   containing another speaker's word is not removed.
6. Fillers: the lexicon from `text/filler.rs:5-18` matches whole words only
   (`um` not `summary`), and only with confidence above the threshold when set.
7. Caption reconciliation: shift after a region; delete when fully covered; clamp when partially
   covered; style fields preserved byte-for-byte; unrelated caption untouched.
8. Transcript document validation: non-monotonic words, NaN times, word outside segment,
   unsupported schema version, duplicate word ids are all rejected.
9. JSON round-trip: transcript record via `Project.captions`; absent field compatibility.

### Parity (TS ↔ Rust)

10. `SET_TRANSCRIPT` produces the same `project.captions` JSON in both reducers
    (extend `bridge_wire_contract.rs` / `parity_replay.rs`).
11. `TRANSCRIPT_EDIT` wire payload deserializes; TS declares it and `native-command-scope`
    contract passes. (No TS plan mirror by design, T-05.)
12. `command_registry` wire names are unique and every new variant is classified.

### Integration (Rust, store level)

13. Generate a fixture transcript for a 10 s clip, delete one sentence:
    - removed duration equals the sentence span ± one frame and guard;
    - downstream clips shifted by exactly that amount on all linked tracks;
    - transcript words marked `removed`;
    - linked captions retimed/deleted;
    - exactly one history entry; undo restores byte-identical JSON; redo reapplies byte-identically.
14. Locked companion track: the same edit is declined and the project is byte-identical.
15. Trim the source clip so a word is no longer inside any clip, then edit → `OutsideWindow`,
    project byte-identical. Place the same asset twice and select a word in both → `AmbiguousInstance`.
16. Overlapping speaker: two segments overlap; deleting one is refused without override and
    succeeds with override, removing exactly the union.
17. Fenced: stale fence → `StateDiverged`, unchanged; replay same tx/payload → same receipt;
    different payload → `IdReused`.
18. Batch: delete + pause removal as one batch → one undo entry; cancel with restore →
    byte-identical baseline.

### Persistence / VCS

19. Save → load → transcript record byte-equal; caption clip word times equal.
20. Legacy project without transcripts loads and saves unchanged.
21. VCS: two branches edit different transcripts → merge keeps both; same transcript → typed
    conflict, publication blocked; an unresolved binding is preserved (T-07).
22. Recovery: crash snapshot with a transcript restores it; the session is offered only when
    dirty.

### Runtime / benchmark (BLOCKED on this host; run on the 8 GB target)

23. 1-hour transcript generation: wall time reported, peak RSS ≤ model + 500 MB (after the
    streaming WAV fix) or ≤ model + 900 MB (today's full-load path).
24. Plan+apply for 1,000 regions on a 2,000-clip project: store-lock hold time < 100 ms,
    peak extra memory < 50 MB.
25. 50 consecutive text edits: undo depth ≥ 25 entries with a 2 MB project (snapshot fallback),
    or ≥ 100 with exact inverses.

### Golden fixtures

26. `transcript_v1.json` (one doc with provenance variants), `edit_plan_delete_sentence_v1.json`,
    `caption_reconcile_after_ripple_v1.json`, `transcript_after_edit_v1.json`.

### Negative controls

27. A transcript whose asset is no longer on the timeline never edits another asset's clips.
28. A corrupted word time (NaN) is rejected, never clamped to 0.
29. A plan with an empty region list does nothing and creates no history entry.
30. `apply_ripple_delete_plan`'s stale/`Some(state.clone())` path is never used by the new command
    (a test injects a stale plan through the internal helper and asserts the command refuses).

### Measurable acceptance criteria

- **A1**: Deleting a sentence removes timeline material equal to the selected words' span within
  one frame plus at most 80 ms of guard per edit, and no other speaker's word is removed without
  an explicit override.
- **A2**: One undo restores the project byte-identically (serialized string equality).
- **A3**: An unresolvable or ambiguous word, a locked track, an invalid plan and a malformed
  transcript all leave the project byte-identical.
- **A4**: After an edit, every surviving caption word's absolute time maps to the same source word
  as before within 1 ms (caption preservation).
- **A5**: The edit never leaves a caption referencing a deleted word or a word outside its
  caption window.
- **A6**: The transcript record and the timeline are updated in the same history entry; undoing
  once restores both.
- **A7**: On the 8 GB target, the 1-hour benchmark passes its RSS budget or the feature is
  reported BLOCKED with measured numbers.
- **A8**: 100 randomized delete intents over a fixture project produce 100 plans that either
  apply cleanly or fail typed; zero partial states (project hash unchanged on failure).

---

## UNRESOLVED DECISIONS

| ID | Question | Options | Proposed default |
|---|---|---|---|
| T-01 | Where do transcripts live? | `Project.captions` (existing VCS-owned map) · new `Project.transcripts` field + adapter · sidecar file | `Project.captions` (no schema/VCS change; opaque records already documented for word timings) |
| T-02 | Merge granularity | One record per transcript · one per segment · one per word | One per transcript for v1; finer keys later if collaboration is enabled |
| T-03 | Word identity | UUID · `segmentIndex:wordIndex` · monotonic counter | Opaque minted id (stable across reorder, compact enough) |
| T-04 | History cost of transcripts | Accept snapshot fallback · exact-inverse capture · share transcript strings | Exact-inverse capture for `SetTranscript`; measure `TranscriptEdit` before deciding |
| T-05 | TS mirror of the composite | Full TS compiler mirror · native-only no-op + hydrate | Native-only no-op + explicit hydrate (no parity liability) |
| T-06 | Caption tracks in the ripple | Include subtitle tracks + retime all words · exclude + reconcile transcript-linked captions | Exclude and reconcile transcript-linked captions; warn about the rest |
| T-07 | Dangling transcript on load | Refuse project · preserve and mark unusable · delete | Preserve and mark unusable (never silent data loss) |
| T-08 | Word guard for low confidence | 0 ms · 40 ms · refuse | 40 ms with a warning |
| T-09 | Soft delete vs hard delete | `removed: bool` · remove from doc | Soft delete (restorable without undo; bounded by regeneration) |
| T-10 | Collateral speech default | Refuse · remove silently · ask | Refuse; explicit override only |
| T-11 | Reorder timing | Phase 2 · now | Phase 2 after deletion is proven |
| T-12 | Speaker labels | Manual string · future diarization ids | Manual string now; `None` means unknown |
| T-13 | Mute semantics | Split + volume 0 · gain envelope · source mute | Split + `details.volume = 0` on the piece (no gain envelope exists) |
| T-14 | Pause removal uses ASR gaps or native silence detection | ASR word gaps · `silence_types` analysis · both | ASR gaps for v1; native silence as a cross-check later |
| T-15 | Do we regenerate captions after an edit or reconcile them? | Reconcile (preserve style) · regenerate from transcript | Reconcile; offer regeneration as an explicit action |
| T-16 | Transcript language/model provenance | Store strings only · store model hash | Store engine/model/quantization/profile; no hash needed |
| T-17 | Mapping identity after splits | Single anchor clip id · per-word resolution over all clips of the asset | Per-word resolution (E3.2): a split mints new ids, so a clip-id anchor cannot survive the first edit |
| T-18 | When the word mapping is resolved | At transcript creation · at every edit | At every edit from live clips, with a digest fence between plan and apply |

---

*End of blueprint 04. Repository source was not modified; this document and blueprint 03 are the only writes.*
