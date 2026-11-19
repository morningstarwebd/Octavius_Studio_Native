Octavius Studio — Native Preview, Live Effects, and Output Reliability Repair Plan
Scope and acceptance standard
This task is to make already-adopted and existing features work reliably from UI edit through native render and final MP4. Do not expand the FilmCraft transition adoption inventory in this task. Keep the separate Adopted Transitions panel and current adoption statuses intact. A targeted fix to prevent a video transition being attached to an audio clip is in scope because it is a correctness/routing defect, not additional transition adoption.
Preserve the current UI, project model unless a schema change is demonstrably necessary, Rust/Tauri ownership model, existing undo/redo and persistence, media ingest, evaluation/render pipeline, native exporter, and working effect algorithms. Do not introduce a second editor, renderer, export pipeline, or fake implementation under a donor feature's name. Do not use Python or Playwright for this work.
A feature is not done just because it compiles, appears in a registry, or passes an isolated kernel test. It is done only when:
1. The edit is represented correctly in TypeScript and the authoritative Rust project.
2. The correct processing stage receives the edit.
3. Preview produces a new valid frame without starvation, black frames, or silent stale state.
4. Reset, remove, undo, redo, save, and reload remain consistent.
5. The existing exporter produces the intended result in a real MP4.
6. Automated tests and separately recorded desktop checks support the claim.
Source-confirmed starting findings
The source-only audit identified the following:
- apps/editor-ui/src/features/editor/panels/effect-controls-panel.tsx sends effect/adjustment edits through generic editor commands. Clip.appliedEffects is a shared list without an explicit processing-domain field.
- rust/export/crates/evaluation/src/clip_eval.rs includes enabled clip effects in the evaluated list without filtering audio effect kinds from the video pixel-effect list.
- rust/export/crates/renderer/src/lib.rs rejects unknown CPU pixel effects with [CPU] Unsupported effect '<kind>'. Preflight bug.
- Preflight currently treats audio rack kinds such as compressor and pitch-shift as CPU-supported because the audio mixer can process them. Audio-stage support must not imply video-pixel-stage support.
- native-preview-revision.ts calls its 120 ms refresh a debounce, but does not restart the timer when newer edits arrive.
- native-preview-scrub.ts keeps one in-flight and one queued request, but a new paused request cancels the in-flight render. This is appropriate for a true seek but can starve a slow renderer during continuous slider edits.
- apps/desktop/src-tauri/src/lib.rs::render_frame_png creates a fresh PreviewRenderContext for every paused frame and renders/encodes a PNG per request. The streaming worker has a persistent context.
- The native dispatch facade applies the command optimistically to the TypeScript store, then routes it to Rust. On the single-command path, a Rust reducer decline (false) can pass back without reconciliation; the hook path is fire-and-forget.
- PropertyRow can still fall back to a non-finite value, and handleAdjustment maps a non-finite value to 0, which is not the identity value for brightness, contrast, or saturation (their identity is 100).
- Reverse mapping can seek exactly to the exclusive trim.to endpoint. Frame Blend reads a prior source frame without accounting for reverse direction and trim bounds.
- The overflow panic's exact multiplication is not known from the error text. A Rust backtrace is required before naming the offending expression.
- Both existing and adopted transition panels choose activeClip ?? playheadClip without ensuring it is visual. Both TypeScript and Rust reducers likewise need a visual-clip guard. Fix this guard only; do not port pending transition kernels here.
Non-goals
Do not:
- Port the 67 pending FilmCraft transition kernels or rewrite the 10 partial transition algorithms.
- Change the adopted-transition inventory or merge the separate transition panel into the existing panel.
- Rewrite already-working effect algorithms merely because a preview request failed.
- Add fake CPU pixel dispatch cases for audio effects.
- Silently skip unsupported effects, silently substitute a dissolve, or swallow panics.
- Increase the 60-second IPC timeout as a substitute for fixing a render stall.
- Remove all diagnostics before the overflow and timing problems are understood.
Phase 0 — Establish a reproducible baseline and instrumentation
0.1 Reproduce and label render requests
Add a monotonically increasing preview request ID across the UI request and Rust task. Log only through an environment-gated diagnostic helper, not unconditional console.log calls inside every slider event.
For each request, record:
- request_id
- target timeline time and frame index
- native project revision / snapshot revision
- preview generation
- requested output dimensions and internal raster scale
- reason: scrub, effect-drag, effect-final, transport-seek, or content-refresh
- whether it was queued, superseded, cancelled, rejected, or published
- per-stage durations and the effect kind in progress when relevant
The Rust native_preview stage timings already report evaluation, media-fetch, effects, composition, grading, output size and total time. Reuse them. Add missing timing around source resolution, temporal neighbour decode, effect dispatch, resize and PNG encoding instead of inventing a parallel metrics system.
0.2 Capture the overflow location
Launch the actual Tauri development process with RUST_BACKTRACE=full set in that process environment. Reproduce the smallest project and action that yields attempt to multiply with overflow.
On Windows PowerShell, set the environment before running the repository's actual desktop-dev script:
$env:RUST_BACKTRACE = "full"
# Run the existing Tauri/desktop development command for this repository.
Correlate the backtrace with request_id and stage logs. The 60-second JS timeout in native-invoke.ts is a separate mechanism from the spawn_blocking task-panic-to-error mapping. Do not assume the timeout and task-305 panic are the same request unless their IDs prove it.
0.3 Add checked arithmetic at buffer boundaries
Anywhere a frame size is computed from user/media dimensions, use checked arithmetic and return a useful error before allocation. Example Rust pattern:
fn rgba8_len(width: u32, height: u32) -> anyhow::Result<usize> {
    let pixels = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| anyhow::anyhow!("frame dimensions overflow: {width}x{height}"))?;
    pixels
        .checked_mul(4)
        .ok_or_else(|| anyhow::anyhow!("RGBA buffer length overflow: {width}x{height}"))
}
Use this helper where the semantics are RGBA8. Do not blindly replace all integer multiplications with wrapping/saturating operations: use wrapping arithmetic only for hash/noise code whose intended algorithm requires it. This hardening does not replace identifying the exact panic site.
Phase 0 exit: there is a repeatable desktop repro or a documented reason it cannot be reproduced, request IDs correlate front-end requests with Rust work, and the overflow stack identifies the responsible function/expression—or the issue is explicitly still unlocated.
Phase 1 — Make effect processing domains explicit
1.1 One authoritative classifier, not one giant renderer registry
Create a central classification at the effect adapter/snapshot/evaluation boundary. Use the actual registries to populate and test it; do not duplicate a hand-written list in every panel and renderer.
Illustrative TypeScript contract (adapt names to repo conventions):
export type EffectDomain =
  | "video-pixel"
  | "audio-dsp"
  | "clip-time"
  | "analysis-only"
  | "unknown";

export function effectDomain(kind: string): EffectDomain {
  if (isRegisteredAudioEffect(kind)) return "audio-dsp";
  if (isRegisteredClipTimeEffect(kind)) return "clip-time";
  if (isRegisteredAnalysisEffect(kind)) return "analysis-only";
  if (isRegisteredVideoEffect(kind)) return "video-pixel";
  return "unknown";
}
The registered sets must derive from or be contract-tested against the existing authoritative effect definitions. Do not make unknown default to video-pixel.
If adding a domain field to every persisted effect is not necessary, do not do so. Classify the existing kind at the boundary and keep legacy project serialization stable. If a persisted domain is truly required, document migration/default semantics and add save/reload tests first.
1.2 Split evaluated effects before video pixel dispatch
The video evaluation path must never hand compressor, pitch-shift, or any other audio-dsp kind to ner_renderer::TimelineRenderer::apply_effects.
Illustrative Rust pattern:
let video_effects: Vec<EvaluatedEffect> = clip.effects.iter()
    .filter(|effect| effect.enabled)
    .filter(|effect| effect_domain(effect.kind.as_str()) == EffectDomain::VideoPixel)
    .map(|effect| evaluate_video_effect(/* existing arguments */))
    .collect();

// Keep audio effects in the project/audio snapshot consumed by the existing
// audio mixer. Do not delete or silently discard them during visual evaluation.
Implement this at the real shared adapter/evaluation boundary, maintaining the current parameter conversions, masks, ordering, keyframes and effect IDs for visual effects. If video clips carry an audio stream, their audio-effect instances must reach the audio path when that is supported by the existing audio architecture. If the product intentionally disallows an audio effect on a clip without a routable audio stream, show an explicit UI rejection; never let the bad kind crash the visual frame.
Do not add fake "compressor" or "pitch-shift" arms to CPU pixel rendering.
1.3 Make capability/preflight stage-aware
Refactor the capability contract so these are distinct facts:
- video pixel CPU support
- video pixel GPU support
- audio DSP/mixer support
- temporal/source-time support
- analysis-only availability
The present assertion cpu.is_effect_supported("compressor") is ambiguous because cpu_supported() is being used as if it means “this native export can process the effect somewhere.” Replace it with explicit audio capability assertions, while separately asserting that the video pixel renderer does not advertise those audio kinds.
Required invariant tests:
assert!(audio_capabilities.supports("compressor"));
assert!(audio_capabilities.supports("pitch-shift"));
assert!(!video_cpu_capabilities.supports("compressor"));
assert!(!video_cpu_capabilities.supports("pitch-shift"));
Use actual repo types rather than these illustrative names. Overall export preflight should pass when a valid audio effect has an audio execution path, but it must fail early with a precise stage-specific message when a required path is truly unavailable.
1.4 Required end-to-end regression tests
- A video clip with a valid video effect renders a frame.
- A video clip with its audio stream plus compressor/pitch-shift sends those kinds to the audio path and still renders its image.
- An audio-only clip with these effects never enters the video pixel-effect list.
- A video-only clip with no audio cannot accidentally claim that an audio DSP effect changed video pixels.
- Unknown effect kinds report effect kind unknown / processing domain unknown during validation rather than failing deep in a frame render.
- Export preflight, live preview, and final export classify the same kind consistently.
Phase 2 — Make live sliders responsive without starving renders
There are two queues to manage independently: (1) edit commands flowing to the authoritative Rust project and (2) preview requests flowing through the native frame renderer. Fixing only the preview timer is insufficient if each pointer movement still queues a new native mutation and cancels the active render.
2.1 Continuous-edit scheduler contract
Implement two modes for slider-like interactions:
- During drag: update the TypeScript UI state synchronously; coalesce pending native values by entity/parameter; deliver a bounded stream of the latest native state (initial target 20–30 updates/s); request an interactive-quality preview from that state.
- On drag completion: flush the final value synchronously through the queue, close the undo batch, and request one final full-quality preview.
Keep at most one native render in flight and one latest preview target queued. Do not cancel a render on every slider event. Publish a frame only if its project revision, request generation, preview-enabled state and playback ownership are still current. A stale result must be dropped, but its work should not be restarted repeatedly when a drag produces another event a few milliseconds later.
Hard cancellation remains appropriate when the user disables preview, loads a different project, tears down the surface, or starts transport playback/seek that takes ownership of monitor pixels. Use distinct cancellation semantics for those events versus an ordinary content revision.
Illustrative scheduler state machine:
type PreviewReason = "scrub" | "effect-drag" | "effect-final" | "transport";

interface PreviewTarget {
  timeMs: number;
  revision: number;
  reason: PreviewReason;
  quality: "interactive" | "full";
}

// invariant: one in-flight request; pendingTarget always contains only the
// newest target. A completed request is published only if still current.
Do not implement a busy loop, requestAnimationFrame loop detached from actual gestures, or a queue of every intermediate slider value.
2.2 Make the revision refresh a real debounce
For normal paused content changes, use a trailing-edge timer: each new relevant edit resets the timer. During an active gesture, use the explicit interactive scheduler instead of scheduling an additional 120 ms render for every native project-changed notification.
Illustrative debounce:
let refreshTimer: ReturnType<typeof setTimeout> | undefined;

function scheduleFinalRefresh(): void {
  if (refreshTimer) clearTimeout(refreshTimer);
  refreshTimer = setTimeout(() => {
    refreshTimer = undefined;
    requestFinalPreviewForLatestRevision();
  }, FINAL_REFRESH_DEBOUNCE_MS);
}
Use existing lifecycle/disposal conventions so timers are cleared during project switch/unmount. Do not allow a trailing timer from the previous project to render into the new monitor.
2.3 Avoid invalidating the active render on every edit
Trace the native octavius_dispatch → revision publish → invalidate_render_caches / bump_preview_generation / cancellation-flag path. Keep cache invalidation and frame publication correctness, but do not necessarily cancel the running CPU render for every pointer event.
Preferred behaviour:
- An old request may finish against its immutable snapshot.
- The old frame is discarded because its revision is no longer current.
- The latest queued target is then rendered against the latest published snapshot.
- Destructive events (project unload, preview disabled, transport ownership switch) hard-cancel as needed.
If a content revision currently flips the cancellation flag used by all in-flight render stages, split “mark cached results stale” from “cancel this computation.” Do not permit an old frame to paint over a newer one.
2.4 Interactive quality versus final paused quality
Use the existing raster_scale/PreviewQuality support. During drag, render an appropriately scaled internal raster with the existing aspect ratio and bounded longest edge. On pointer-up/commit, request the full paused-preview quality. Keep the requested monitor dimensions and final export dimensions semantically separate; do not make the low-resolution interaction path leak into export.
A small typed quality option is preferable to silently changing width/height across callers. If the Tauri command signature changes, preserve a backwards-compatible default for non-slider callers and update command contract tests.
2.5 Reuse a dedicated paused render context
render_frame_png currently constructs PreviewRenderContext::new() on every one-shot request. Add a persistent paused-preview context owned by AppState, protected by its own mutex, and reuse it across scrub/final still requests.
Conceptually:
pub struct AppState {
    // Existing fields remain.
    paused_preview_context: Mutex<PreviewRenderContext>,
    // Do NOT share this mutable context with the live playback worker.
}
Use the context inside spawn_blocking, keep all existing stale-result checks, and verify that provider references, fonts, renderer dimensions, cancel flags and snapshot revisions are refreshed correctly. The paused context must not share mutable rendering state with the live streaming worker.
2.6 Slider edit coalescing and undo integrity
For high-frequency parameters, coalesce by stable identity, not display label:
- UPDATE_EFFECT: key by (clipId, effectId) and merge latest parameter patches without losing unrelated params.
- Quick adjustment: key by (clipId, adjustment property) and keep details plus canonical appliedEffects consistent.
- Any other high-frequency property: define a specific merge rule; do not coalesce arbitrary commands generically.
Use the existing native and local batch/history mechanisms to make one drag one undoable user intent. Begin the batch once for the gesture; send the latest values during the gesture; flush the final value before ending; safely close/cancel the batch on unmount, cancellation, project switch and error. Do not invent a second undo stack.
Do not defer all native writes until pointer-up: the program monitor is native, so that would make the slider appear non-live. The bounded native update stream is what allows genuine live native feedback without saturating the IPC queue.
Add tests for ordering, merge semantics, final-value flush, cancellation, one undo entry, reset/remove while queued, project switch, and a rejected native update.
Phase 3 — Prevent TypeScript/Rust state divergence
3.1 Do not treat every reducer false as a transport failure
The native router returns false when the Rust reducer declines a command. Some declines may be harmless no-ops (same value, duplicate item); others indicate real divergence (stale IDs, unsupported command state, reducer validation disagreement). A fire-and-forget caller cannot distinguish these correctly today.
Add a typed command result or an equivalent reconciled response for render-affecting mutations. Preferred result semantics:
type NativeMutationResult =
  | { status: "applied"; revision: number }
  | { status: "unchanged"; revision: number }
  | { status: "rejected"; revision: number; reason: string }
  | { status: "unavailable" };
This is an illustrative contract: adapt Rust serialization and TS command types consistently. unchanged must be verified against authoritative state where necessary; do not blindly relabel every false as harmless.
For a rejected render-affecting command:
1. Log the command type and safe entity identifiers in diagnostics (not full media paths or secrets).
2. Hydrate/reconcile from the authoritative Rust project using the existing project-read path, or roll back that optimistic command using existing rollback conventions.
3. Surface a concise error in the UI when an intended edit was rejected.
4. Ensure a preview render follows the reconciled revision, not the stale optimistic state.
Keep the TypeScript mirror synchronous for responsiveness, but do not claim that it is authoritative in the desktop build. Preserve the web-only path.
3.2 Reset, remove and reapply must be deterministic
Verify the canonical state for quick adjustments and generic effects. The current intended quick-adjustment mappings are:
blur      -> kind "blur",    param "radius",     identity 0
brightness-> kind "brightness", param "brightness", identity 100
contrast  -> kind "contrast",   param "contrast",   identity 100
saturation-> kind "saturate",    param "saturation", identity 100
Preserve adjustment-effects.ts's ownership-by-ID rule so resetting a quick adjustment cannot delete a separate generic effect of the same kind. Do not rewrite syncAdjustmentEffects unless a test proves it is broken. Fix delivery and state reconciliation first.
Regression sequence: add generic Blur → change quick Blur → reset quick Blur → change generic Blur params → remove generic Blur → undo → redo → save → reload. Verify the two effect instances remain independent.
Phase 4 — Make numeric values finite before UI/state/render use
4.1 PropertyRow must never receive NaN
Current failure shape:
value={Math.round(localValue * 100) / 100}
This remains unsafe if localValue is NaN. Add one resolver and use it for initial state, evaluated keyframes, props, text inputs and slider arrays.
Illustrative resolver:
function finiteControlValue(args: {
  raw: unknown;
  defaultValue?: unknown;
  min?: number;
  max?: number;
}): number {
  const isFiniteNumber = (v: unknown): v is number =>
    typeof v === "number" && Number.isFinite(v);

  let value: number;
  if (isFiniteNumber(args.raw)) value = args.raw;
  else if (isFiniteNumber(args.defaultValue)) value = args.defaultValue;
  else if (isFiniteNumber(args.min)) value = args.min;
  else value = 0;

  if (isFiniteNumber(args.min)) value = Math.max(args.min, value);
  if (isFiniteNumber(args.max)) value = Math.min(args.max, value);
  return value;
}
Use PROPERTY_DEFAULTS[property] as the control default and clamp only according to that control's contract. A valid numeric raw (including the static prop when the control is not animated) wins; malformed animated values fall back to a finite default. Do not silently clamp arbitrary effect parameters to [0,100] when their definitions legitimately use another range.
Also normalise malformed numeric data at the project load/validation boundary, while preserving valid strings, booleans, colours and other typed parameters.
4.2 Fix the quick-adjustment fallback
Current handler uses Number.isFinite(value) ? value : 0. That incorrectly turns malformed brightness/contrast/saturation values into zero, which is a strong effect instead of the identity setting.
Use the default from ADJUSTMENT_DEFS[key] for invalid values:
const def = ADJUSTMENT_DEFS[key];
const safeValue = Number.isFinite(value) ? value : def.defaultValue;
Validate the key is present before indexing the definition. For invalid input text, do not dispatch a partial numeric parse; retain the last valid local value until the user commits a finite number.
Required tests include NaN, Infinity, -Infinity, malformed stored keyframes, empty number input, valid out-of-range text, and identity reset for all four adjustment types. The browser console must contain no React Received NaN for the value attribute warning.
Phase 5 — Fix reverse playback and Frame Blend boundaries
5.1 Reverse uses an end-exclusive valid source interval
The current reverse mapping can compute exactly trim.to at the start of reverse playback. Since trim.to is an exclusive endpoint in normal source-range semantics, a provider may return an empty/black frame.
Create one shared, tested source-time mapping rule used by preview and export. It must handle:
- source trim starts above zero
- reverse on/off
- static playback rate and static time remapping
- animated time-remap keyframes / speed curves
- source frame rates and actual source duration
- transition windows / hold-last-frame boundaries
The final reverse time should target a valid source frame inside the trim range, derived from source frame metadata where available—not a hard-coded 30 fps assumption if the source metadata says otherwise. Keep display-relative keyframe time distinct from source-media seek time.
5.2 Frame Blend neighbour selection
The current renderer divides frameBlend by 100.0; preserve that conversion. Do not divide a second time.
Replace the current unconditional “prior frame unless time is exactly zero” neighbour rule with direction-aware selection. Pass or derive the evaluated source-time direction explicitly. Clamp the neighbour to the valid source trim interval and use the provider's frame rate. At a trim boundary, choose the only valid neighbour or leave the primary frame untouched.
Required invariant:
Failure to decode an optional neighbouring frame must never turn a valid primary frame into a black frame.

Test Frame Blend at 0%, mid-value and 100%; forward, reverse and animated retiming; first and last valid source frames; non-zero trims; source FPS differing from sequence FPS; missing optional neighbour. Preview and export must use the same source-time semantics.
Phase 6 — Existing transition target safety only (not transition adoption)
Do not port pending transition kernels or change the adoption inventory. Fix only the existing type/track guard that lets a video transition target an audio clip.
Both panels currently use the equivalent of activeClip ?? playheadClip, meaning a selected audio clip can win over a visual clip underneath the playhead. Both TypeScript and Rust reducers validate IDs and same-track constraints but need to reject invalid visual targets.
Rules:
- Prefer the selected clip only if it is a valid visual transition target.
- Otherwise use a visual clip at the playhead if one exists.
- If no valid visual target exists, show “Select a video clip” / a similarly explicit message.
- For a between-clip transition, both clips must be supported visual clips on an allowed visual track, and must satisfy existing same-track/placement rules.
- Enforce in UI handler, TypeScript reducer, Rust reducer and evaluation validation so malformed saved projects cannot silently route audio transitions into visual composition.
- Keep audio fades and audio-specific transitions in the audio subsystem.
Regression: select an audio clip while a video clip is under the playhead; apply a video transition; verify it either targets the valid visual clip according to the explicit selection rule or rejects with a message. Assert no audio clip ID is stored in a video transition.
Do not include transition kernel parity or newly adopted transition implementation in this task's acceptance checklist.
Phase 7 — Clean diagnostics and preserve real final output
7.1 Keep useful diagnostics, remove hot-path noise
Keep structured Rust native_preview timing and the new request correlation while the system is being debugged. Gate high-volume diagnostics behind the existing NATIVE_DIAG / development diagnostic mechanism. Unconditional per-scrub console.log messages can themselves burden the browser console during slider movement; gate or remove them once the failure is diagnosed. Never remove the useful error from the unsupported-effect branch or swallow renderer failures.
Normal output should have:
- No repeated success log per slider sample.
- No React NaN warning.
- No unsupported audio effect reaching video pixel dispatch.
- No unexplained preview timeout/panic.
- Concise surfaced errors for an actual rejected native operation.
7.2 Preview/export parity
Do not replace the exporter. After the above fixes, render a deterministic test project through the existing native exporter and the paused preview path. Use the same media, project revision, time map, effect state and transitions. Compare decoded output frames at selected timestamps and inspect audio independently.
Include at least:
- no-effect baseline
- each basic adjustment individually and combined
- one previously verified adopted effect from each relevant processing family
- an audio effect on a clip with audio
- reverse and frame blend with non-zero trim
- a speed curve
- reset/remove/reapply sequence
- final output with real audio, clip endings and synchronization
Use the repository's existing FFmpeg/ffprobe validation path if available; do not add Python/Playwright. Record actual output file path, dimensions, frame rate, duration, video codec, audio codec, audio stream presence, decode errors and the frame-difference method/threshold. Compare intended visual output, not base64 strings or PNG container bytes if encoding metadata can differ.
A test report must distinguish:
- automated test result
- successful compile/build
- live Tauri preview manually verified
- actual exported MP4 manually inspected
Do not label the feature “complete” solely because tests compile or registries contain the effect.
Required end-to-end acceptance matrix
Scenario	Expected result
Drag Blur / Brightness / Contrast / Saturation	Monitor updates during dragging at a stable interactive rate; final frame returns to full quality.
Drag an adopted effect's parameters	Latest parameters appear in native preview; no starvation; values survive undo/redo and save/reload.
Reset then reapply an effect	UI, TypeScript mirror, Rust project and output agree.
compressor / pitch-shift on valid clip audio	Audio DSP gets the effect; the visual renderer receives no audio-domain effect kind.
Audio-only clip	Never enters video effect dispatch.
Select audio clip, video clip at playhead	Video transition target is validated safely; no audio-target transition is written. No transition-adoption work is implied.
Reverse on a trimmed clip	First, middle and last displayed frames are valid and in reverse order.
Reverse + Frame Blend + speed curve	No black endpoint; correct neighbour; no incorrect repeated/forward neighbour.
Malformed numeric/keyframe value	No NaN UI value or native arithmetic contamination; safe identity fallback.
Rejected native render-affecting edit	Explicitly classified and reconciled; UI cannot silently remain divergent.
Reproduce former integer-overflow case	No panic. If another failure occurs, request ID + backtrace identify its stage and expression.
Real exported MP4	Contains expected video effects, retiming/reverse and audible audio with valid duration/sync.


Required completion report
The coding agent must report:
1. Exact files changed and why each was necessary.
2. Root cause and evidence for every repaired bug; mark overflow as unresolved until its exact expression is known.
3. Tests added and exact commands run, with pass/fail counts.
4. Interactive preview timing before/after (median and p95, with output size and machine noted), render cancellation/supersession counts, and effect slider update rate.
5. Native state acknowledgement/reconciliation behaviour and undo entries per drag.
6. Whether a Tauri desktop repro was performed and whether a real MP4 was exported and inspected. Do not imply those manual checks passed if they were not run.
7. Any limitations remaining, with precise paths and reasons.
Suggested order of implementation
1. Reproduce and identify the Rust overflow.
2. Separate audio/video effect routing and make preflight stage-aware, with regression tests for compressor and pitch-shift.
3. Fix the revision/in-flight cancellation interaction; implement live-drag coalescing and final flush.
4. Reuse a dedicated paused-preview context and add interactive/final quality modes.
5. Make native mutation failures observable and reconciled; group slider gestures into one undo operation.
6. Fix finite numeric resolution and the quick-adjustment fallback.
7. Correct reverse and Frame Blend source-time bounds/direction.
8. Add the visual-only transition target guard without adopting new transition kernels.
9. Run the complete end-to-end matrix and export/inspect MP4.
10. Gate noisy logs, preserve useful diagnostics, update the manual test procedure and adoption/fidelity report without inflating adoption completion claims.
Work through this scope end-to-end without pausing for approval between phases. If a task is blocked, continue other independent tasks and report the exact blocker and evidence. Never claim a test or desktop check was run unless it actually was.