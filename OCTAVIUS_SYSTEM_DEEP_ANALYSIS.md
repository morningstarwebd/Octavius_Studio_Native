# Octavius Studio — End-to-End Codebase, Rendering, and Native-Port Analysis

**Source snapshot:** Code4AI context bundles supplied on 9 October 2026 (`apps` and `rust/engine`).  
**Purpose:** Explain the editor to a beginner while retaining the technical detail needed to trace bugs, implement effects, and verify preview/export parity.  
**Scope note:** This is a source-bundle review, not a live checkout/build. I did not run a new Cargo/Next.js build in this session. Test outcomes below are reported by the uploaded source/audit documents and are labelled accordingly.

---

## 0. How to read this report

There are two related systems in the supplied material. They must not be mixed together:

1. **The frozen web editor** — React/TypeScript, with the main editor under `editor-ui/src/features/editor/`. This is the behaviour/reference implementation the native port is intended to match.
2. **The native desktop port** — Slint UI + Rust crates under `rust/engine/` and `apps/desktop/`, using a shared native evaluation/render/audio runtime (`ner-evaluation`, `ner-renderer`, `ner-audio`, and associated encoder/muxer crates). The native port reuses this runtime rather than translating every browser drawing API literally.

The intended goal is not “make Rust source look like TypeScript source.” The goal is to preserve the same user-visible semantics—clip timing, parameter values, effect order, transitions, fonts, text layout, audio behaviour and export frames—while replacing browser-specific mechanisms with native ones.

A further caution: the bundles contain both implementation code and architecture/migration documents. A diagram or file existing in a bundle does not prove every path is live. The later native fidelity audit explicitly found cases where a registry or module existed but the actual panel was not connected, and cases where a feature worked in a test but failed through the real UI path.

### Evidence vocabulary used here

- **Confirmed in source:** the bundle names the file/function and gives implementation details.
- **Reported test evidence:** the uploaded audit/checkpoint says a test passed or failed; this report did not rerun it.
- **Known divergence:** the audit identifies behaviour that differs from the frozen web reference.
- **Not established:** the bundle does not prove the detail end-to-end. I do not assume it works just because a registry, type, shader string, or UI control exists.

## 1. Executive assessment

The architecture has a recognizable, coherent shape:

- The **project model** stores sequences, tracks, clips, effects, transitions, text/caption details, keyframes, masks, colour/audio settings and media references.
- The **command/state layer** applies edits and maintains selection, playhead, layout and history.
- The **evaluation engine** converts the editable project into the concrete state for a particular time: which clip is active, what source time to read, evaluated transforms/effects/keyframes and transition progress.
- The **renderer** turns that frame state into pixels. Browser preview may rely on CSS, WebGL, Canvas, DOM text and browser compositing. Native rendering uses the shared Rust runtime and native rendering backends.
- The **audio pipeline** maps clip/track state to an audio snapshot and mixes PCM.
- The **export pipeline** iterates over frame times, evaluates/renders each frame, mixes audio, encodes and muxes the result.

The core architectural rule is: **editable state → one frame’s evaluated state → pixels/audio → encoded file**. Preview and export need not use identical drawing APIs, but they must agree on what should be visible and audible at each timestamp.

### The current native-port status is not “fully complete”

The uploaded audit for N0–N13 says the fidelity gate **failed**. Its summary records 267 audited findings: 143 equivalent, 23 intentional divergences, 84 functional discrepancies, 9 visual discrepancies, 7 unverified items and 1 blocked item. Severity counts are 3 blocker, 32 high, 46 medium, 60 low and 126 informational. The same report says N14/N15 had not started at the audit checkpoint.

The most important findings are:

1. **Blocker — keyframes are created in timeline milliseconds in the native UI, while evaluation expects clip-local milliseconds.** Keyframes on clips starting after time zero can fire late or not at the intended moment.
2. **High — 24 of 52 enabled native transition kinds silently render as cross-dissolves.** Their UI names remain visible, but their dedicated transition algorithms are absent from the CPU renderer.
3. **High — transition easing differs from the TypeScript reference.** Some functions use cubic Bézier curves where the browser uses exact polynomial curves; `ease-in-out-cubic` and `spring` pass through linearly in the audited runtime path.
4. **High — Source and Project panels are label-only stubs in the audited native shell.** Media import/probe code exists, but the audit says the app-facing panel does not expose it properly.
5. **High — native export is not reproducible in a clean environment because the muxer relies on an external FFmpeg executable that is not bundled or resolved through a deterministic app-owned path.** A prior successful test is recorded, but a later clean-environment audit reproduces a failure.
6. **High — native persistence format differs from the frozen web format.** Native serializes a `{ schemaVersion, project }` envelope, while the web app stores the bare project under `acs_project_v1`.
7. **Native audio playback to a real device is still a deferred boundary.** The audio mixer/export path exists, but the audit says the native device sink is not implemented (NullSink).
8. **The curve editor, several native interactions, menus/shortcuts, file-dialog integration and packaging remain deferred or incomplete.**

These issues explain a recurring engineering lesson: a feature can be defined, selectable, serializable and covered by a low-level test, and still not be correct when a user activates it from the actual window.

---

## 2. The whole architecture in one map

```text
USER INTERACTION
  ├─ panel control, hotkey, pointer drag, timeline edit, AI tool
  ▼
EDITOR COMMAND / STATE MUTATION
  ├─ select clip, change effect param, add keyframe, move clip, set playhead
  ├─ undoable mutation → history
  └─ transient action (playhead/play/pause/selection/view) → no edit history
  ▼
CANONICAL PROJECT STATE
  ├─ sequences + tracks + clips + source refs
  ├─ clip details: transforms, effects, masks, text/captions, audio settings
  ├─ transitions and keyframe tracks
  └─ UI state: selection, playhead, zoom, scroll, panels
  ▼
TIME / SCENE EVALUATION
  ├─ timeline time → active clips and source time
  ├─ evaluate keyframes / speed ramps / transforms / opacity
  ├─ compute transition intervals and progress/easing
  └─ create the per-frame evaluated state
  ▼
RENDERING
  ├─ resolve source image / text / graphic / caption
  ├─ crop + transform + effect parameters + opacity/masks
  ├─ transition handling + layer ordering + compositing
  └─ produce final RGBA frame
  ▼
OUTPUT CONSUMER
  ├─ preview monitor (interactive frame requests, can discard stale requests)
  ├─ thumbnail / scope / diagnostics consumers
  └─ export frame loop (must render every required frame deterministically)
  ▼
EXPORT
  ├─ render frames at output canvas/rate
  ├─ build/mix audio snapshot → PCM samples
  ├─ encode video + audio → mux into container
  └─ report path, status, error and summary
```

### Three questions that prevent architectural confusion

**Question A — What should happen?**  The project model and time/evaluation engine decide the intended state: clip activity, interpolated values, source time, transition progress, word visibility, and similar decisions.

**Question B — What must be drawn for this frame?** The evaluator produces values such as `sourceTime`, `x`, `y`, `scale`, `rotation`, `opacity`, effect parameters, `transitionProgress` and resolved text/word properties.

**Question C — How are pixels actually created?** The renderer executes those values using browser or native graphics APIs. A render graph or scene node is only a description until the backend really implements the operation.

The separation is important. If a UI slider changes state but never reaches the evaluator, nothing visible changes. If the evaluator correctly generates an effect instruction but the render backend treats it as a no-op, the export still looks wrong. If pixels are correct but the muxer cannot find FFmpeg, no final MP4 is produced.

---

## 3. Source-of-truth layers and important directories

### 3.1 Frozen web editor (React/TypeScript)

Important locations in the supplied `apps` bundle:

- `editor-ui/src/features/editor/editor.tsx` — top-level editor composition; mounts `EngineProvider`, panel providers, `EditorShell`, `BrowserAgentWindow`, and the audio graph mount.
- `editor-ui/src/features/editor/engine/engine-core.ts` — canonical project/store model and command processing.
- `editor-ui/src/features/editor/engine/commands.ts` — command factories and mutation API.
- `editor-ui/src/features/editor/engine/selectors.ts` — derived queries for selected clips, ordered tracks, active clip, targets and similar views.
- `editor-ui/src/features/editor/engine/keyframe-engine.ts` — keyframe evaluation/interpolation and time-remapping math.
- `editor-ui/src/features/editor/engine/clip-time.ts` — conversion between timeline and clip-local time.
- `editor-ui/src/features/editor/engine/preview-cache-middleware.ts` — listens to engine changes and invalidates preview cache entries only when needed.
- `editor-ui/src/features/editor/data/video-effects.ts` — video effect registry (46 entries in the audited snapshot).
- `editor-ui/src/features/editor/data/video-transitions.ts` — transition registry (67 entries in the audited snapshot).
- `editor-ui/src/features/editor/data/audio-effects.ts` — audio effect registry (24 entries in the audited snapshot).
- `editor-ui/src/features/editor/panels/` — effects, effect controls, transitions, text, subtitle, colour, keyframes, scopes, audio graph, rotoscope, project/source controls, render queue and related panels.
- `editor-ui/src/features/editor/player/` — preview playback and DOM/browser rendering. Preview is not a single monolithic pixel shader: CSS filters, Canvas, WebGL, DOM text/browser typography, animation components and compositing each handle different concerns.
- `editor-ui/src/features/editor/render/` — render, evaluation, scene/IR, preview cache and export-adapter code.
- `editor-ui/src/features/editor/ai/tools/` — tools that read/write canonical state through the engine API. Mutating tools are expected to verify their results by reading state back, rather than claiming success just because a command was sent.

The main web editor uses the engine provider and `engineStore` pattern described in the bundle. The context bundle also contains archived migration documents that describe earlier Zustand wiring problems. Do not take the old “broken state” diagrams in those archive files as a statement about the current frozen TypeScript implementation; the current source uses engine commands/selectors and installs preview-cache middleware.

### 3.2 Native port

The Rust/Slint snapshot places responsibility roughly as follows:

- `ui/main.slint` — native window and panel/widget declarations; callbacks are the boundary from visible controls into Rust.
- `apps/desktop/src/main.rs` and `lib.rs` — actual app binding points, including effects/transitions/text/keyframe/audio/export bindings where connected.
- `crates/octavius-app/` — application adapters and UI operations: command dispatch, timeline operations/view model, effect/transition operations, keyframe operations, export manager, media/persistence operations, colour/audio operations.
- `crates/octavius-core/` — canonical project state, commands, reducers/history, registries and pure data/algorithms (effects, transitions, keyframes, text, masks, fonts, audio definitions, colour definitions).
- `crates/octavius-media/` — media identity, hashing, file-kind/probe/thumbnail/source support.
- `crates/octavius-playback/` — transport/player clock, frame cache, scene conversion, effect/keyframe/transition/text/colour render integration, audio chain and export chain.
- `native-export-runtime` shared crates, referred to as `ner-*` in the audit — canonical evaluation, CPU rendering, audio mixing, encoding and muxing. The native wrapper is intended to reuse these authorities rather than duplicate their mathematics.
- `engine/docs/native/` — generated inventories, dependency/migration maps, per-cycle checkpoints and the N0–N13 fidelity audit. These documents are valuable evidence, but a “cycle complete” label must be read alongside the later fidelity audit.

### 3.3 Runtime reuse boundary

The runtime is the authoritative execution layer for many native capabilities:

```text
Octavius Project / Editor State
          ↓ project_to_state / snapshot bridge
ner-evaluation (time, keyframes, transforms, effects, transitions)
          ↓ EvaluatedFrame / render instructions
ner-renderer (per-kind image rendering + compositing)
          ↓ frame bytes
Monitor / Export Frame Loop

Project audio settings ──→ project_to_audio_snapshot ──→ ner-audio::AudioMixer
                                                       ↓ PCM samples
                                                muxer / output file
```

This avoids having one effect implementation in the UI and a second incompatible one in export. However, registry parity alone is not pixel parity. The runtime must support the effect/transition kind, and the application must pass the right parameters and timing units into it.

---

## 4. Project data model: what is actually being edited

A useful mental model is that the project is a structured database, not the preview image itself.

### Project

The project holds collections of clips, tracks and sequences, media/assets and project-level information. It also holds UI state needed to restore the editor view. In the TypeScript model the primary project is serialized to local storage key `acs_project_v1`, with debounced saves (800 ms) and loading/validation logic. The native model uses Rust structs and Serde serialization.

### Sequence

A sequence defines the working canvas (width/height/background), frame rate and timeline context. The root sequence determines the main program monitor. Nested sequences can act as compound clips if the evaluation/runtime supports them.

### Track

A track/lane organizes clips over time and carries track-level state such as ordering, visibility/hide, lock, mute/solo where applicable, and its media role. Video, audio, text/title and subtitle/caption content may be organized into different lane groups. Track ordering affects both display and compositing order; these are related but not identical concerns.

### Clip

A timeline clip refers to source media or a generated item and includes a time interval. Common concepts include:

- `display.from` / `display.to` — where the clip appears in sequence/timeline time.
- `trim.from` / `trim.to` — which region of the source is selected.
- source speed/playback rate and time-remapping keyframes.
- transform/crop/motion details.
- `appliedEffects` (each with an identity, a kind/type, parameters, enabled/muted status and potentially masks).
- text/caption detail properties when the clip is generated text or caption content.
- audio volume, mute/fades and applied audio effects when the clip carries audio.

The distinction between timeline time and clip-local/source time is one of the most important parts of the engine. A clip placed at 10 seconds in the timeline is not automatically at 10 seconds inside its source or within its own keyframe track.

### Effect instance

A registered effect definition describes a *kind* of effect and its available controls. A particular applied effect instance stores the user's parameter values and on/off state. For example, the definition “Gaussian Blur” supplies the parameter schema; an instance on Clip A might have radius 8 while another instance on Clip B has radius 2.

The effect registry is metadata and UI schema; it is not the pixel implementation. The renderer/runtime uses effect kind IDs to dispatch to algorithms.

### Transition instance

A transition relates an outgoing clip and an incoming clip, or a clip edge and a black counterpart for fade-in/fade-out. It includes a kind, timing/alignment, controls, easing and reverse-related state. The evaluator resolves the active overlap and progress, and the renderer does the actual image blend/transition.

### Keyframe track

A keyframe track associates a property path with time/value points and interpolation metadata. Built-in properties (e.g. transform and opacity) and effect parameter properties share the keyframe engine. Time is expected in clip-local milliseconds in the frozen web implementation.

### Mask

Masks store geometric shapes and properties that constrain an effect or opacity. Mask definition/storage, drawing/editing UI, tracking, evaluator transport and rendering are separate links in a chain; having only the data type does not make the entire mask user experience complete.

### Text/caption clip

Text clips store typography/layout/animation details and render as a visual layer. Captions also carry timing and word-level properties such as active-word state, colour/highlight, styling and animation. The evaluator must determine which caption/word is visible at each frame before the renderer draws it.

---

## 5. Commands, history, selection, and cache invalidation

### 5.1 The safe mutation route

The intended path for an editing operation is:

```text
Control/pointer/shortcut
  → command factory (or native EditorCommand)
  → Store dispatch
  → undo history when command is an edit mutation
  → reducer mutates canonical project state
  → selectors/UI projection refresh
  → preview cache invalidation where required
  → evaluation/render of the affected frame
```

A component should not maintain a second independent copy of the real effect/clip settings. For instance, the Colour Workspace explicitly reuses the same per-clip Lumetri and ASC-CDL effect instances that Effect Controls uses. This is why its changes are intended to remain consistent with timeline selection, undo, persistence and export.

### 5.2 Undoable vs transient actions

Changing a clip, parameter, keyframe, track or transition is normally an edit operation and should be undoable. Moving the playhead, toggling playback, setting selection, changing view zoom or dragging the timeline viewport are high-frequency/transient operations and should not fill edit history.

The native `Store` is documented as the central dispatch authority. The audit notes an intentional architecture divergence in history behaviour: TypeScript uses one history model while native uses a 120-step snapshot-based history (redo semantics are documented as divergent). Thus “undo/redo exists” does not by itself prove identical history behaviour for every compound operation.

### 5.3 Preview-cache invalidation

The TypeScript cache middleware skips known no-op-for-render changes such as playhead, play/pause, playback rate, selection, zoom/scroll, panel state and markers. That matters because `SET_PLAYHEAD` may fire at playback frequency; allocating cache invalidation work for every tick would be wasteful. Project/effect/clip changes are instead evaluated by the specific invalidation rules.

Cache invalidation is correctness-sensitive: skipping invalidation for a change that affects pixels produces a stale preview, while invalidating on every transient update can cause needless work. The native audit reports preview-cache middleware invalidation is not fully wired natively at the audit checkpoint.

### 5.4 AI tools are an alternate command client

The web AI tools are not intended to be a separate editor engine. They look up clips, use the same command APIs, ask approval where required, and verify postconditions by rereading real state. A request like “make it 2×” should be verified by reading the resulting playback rate, not by assuming a dispatched command succeeded. Native parity for the AI-panel layer is not established by these bundles, so do not assume that the whole web AI surface exists in the native app.

---

## 6. Timeline: timing, lanes, editing, and display

### 6.1 The timeline is a coordinate view of time

The timeline maps between milliseconds/frames and horizontal pixels. Conceptually:

```text
screen_x ≈ (timeline_time_ms - scroll_origin_ms) × pixels_per_ms
```

The inverse mapping is used for click/drag seeking. Zoom changes pixels-per-time; scroll changes the visible origin. Track height/group/lane mapping turns vertical pixels into a target track. Clip bars are visual projections of canonical clip intervals; they are not the source of truth for clip timing.

### 6.2 Playhead and transport

The program monitor and ruler share a playhead/transport concept: play/pause, stop, seek, one-frame stepping, playback-rate changes, looping and mark-in/mark-out. Native N5 reports an engine-owned playback controller/clock, play/pause/stop/seek/±1-frame stepping, playhead clamping and end-pause behaviour. The native UI should request seeks via the app/store controller rather than keeping a disconnected DOM/player reference.

The native audit still lists playhead clock quantisation/end-stop as unverified in some cases, and one important consumer—keyframe creation—uses the wrong time domain even though the main playhead path is wired.

### 6.3 Common editing operations

- **Select:** change selected clip/transition IDs in UI state; inspector panels read the same selection.
- **Move:** change the clip's timeline interval and possibly its track/lane. Moving a clip must preserve source trim/speed and, when appropriate, linked audio/video relationships.
- **Trim:** change a clip edge and source range rather than treating it as a generic move. Playback-rate-aware trim mapping is required when clip speed is not 100%.
- **Split/razor:** partition a clip into segments, update source trims and duration, and remap/partition its keyframes and attached transition relationships.
- **Delete:** remove a clip while preserving valid track/sequence structure.
- **Ripple delete:** remove an interval and move downstream content earlier. This can affect clips, linked audio/video, markers, selected IDs, playhead position, keyframes and transitions that overlap the deleted interval.
- **Snap/guideline:** choose a nearby clip edge/marker/playhead target. The uploaded audit says the magnetic snap math (thresholds, nearest search, hysteresis and pull behaviour) is among the mathematically checked areas.
- **Track operations:** add/remove/reorder/lock/hide/mute tracks; selection and timeline geometry should not imply that hidden/locked tracks are editable.
- **Markers:** time-based bookmarks with names/colours; these do not alter clip pixels but must move with ripple edits where the reference behaviour says so.
- **Copy/cut/paste, batch drag and multi-select:** compound commands need single, source-faithful history behaviour. Some clip/split/clone/link edge cases remain discrepancies in the audit.

### 6.4 Native timeline status

The N4 checkpoint reports ruler seeking/ticks, trim handles, track controls, pan/zoom, snapping/guidelines, marker operations, clipboard/marks shortcuts and batched-drag/history parity. The later N0–N13 audit nevertheless marks N4 as having functional discrepancies, including a track-group reverse detail and zoom/default differences. It also places context menus and the full keyboard/shortcut/drag-drop/resize cycle in N14, which had not started in the snapshot.

So use this statement: **the native timeline has a substantive working core, but the audit does not certify complete behaviour or interaction parity.**

---

## 7. Time domains and time remapping

There are at least three relevant times:

1. **Timeline/sequence time:** where the playhead currently is in the whole edit.
2. **Clip-local time:** elapsed time measured from the clip's own start and used for many property keyframe tracks.
3. **Source/media time:** the timestamp inside the original media that should be sampled after trim and playback speed/time remapping.

The conversion is not a single subtraction for all cases. The frozen web code has `getTimelineTimeMs` and `getClipLocalTimeMs`, and its source-time mapping accounts for clip interval, trim and speed. The native audit specifically notes the runtime keyframe read domain as `timeline time - display.from + trim.from` in its relevant bridge context, while keyframe insertion must match the reference clip-local conversion for the keyframe model.

For normal constant-speed playback, source time can be understood as a mapping from the clip's visible start to the trimmed source start, scaled by playback rate. For a speed ramp, speed changes over time, so source time is accumulated by integrating the speed curve rather than simply multiplying all elapsed time by one fixed percentage. The shared evaluation runtime implements time-remap integration, and the native core has a typed keyframe/time-remap port.

**Implementation consequence:** never pass a naked timestamp across UI, model and evaluator boundaries without documenting whether it is timeline, clip-local or source/media time. Many subtle “keyframe fires late,” “trim jumps,” and “speed ramp is wrong” defects are unit/domain mismatches, not failures of curve mathematics.

---

## 8. Keyframes, interpolation, value graphs and velocity graphs

### 8.1 How a keyframe works

A keyframe stores a property value at a time. Two points such as:

```text
Time 0 ms:   Scale = 100%
Time 5000 ms: Scale = 130%
```

define an animation. At a time between them the evaluator calculates a value according to the outgoing interpolation of the earlier keyframe and relevant in/out handles. A property can be a built-in transform/opacity field or a path such as `effect.<effectId>.<param>`.

The audited inventory has **19 built-in animatable properties**, plus effect parameter tracks and legacy aliases (for example `positionX → x` and `rotation → rotate`). A track is associated with a clip, and its keyframe times are not raw global timeline positions.

### 8.2 Linear, hold and Bezier

For a segment between values `v0` and `v1`, first normalise time to `u = (t - t0) / (t1 - t0)`. Then calculate progress `p(u)` and blend the endpoints:

`value(t) = v0 + (v1 - v0) × p(u)`

- **Linear:** `p(u) = u`. Value progresses at a constant rate.
- **Hold/step:** keep the earlier value until the next keyframe, then switch.
- **Ease-in/ease-out/ease-in-out:** apply a nonlinear progress curve so the rate of change is slower/faster at the beginning/end.
- **Bezier:** use control handles to shape progress. The evaluator must solve the cubic Bézier's horizontal/time component to find the curve parameter, then read the corresponding vertical/value component. Treating a Bézier y-coordinate as if it were time is mathematically wrong.
- **Preset curves:** names such as quadratic, cubic, quartic, quintic, sine, exponential, circular and `snappy` map to explicit mathematical functions in the keyframe engine.

The audit says the native `ner-evaluation` keyframe interpolation/preset implementation reproduces most of those formulas coefficient-for-coefficient. One narrow discrepancy is recorded in the fallback used for a missing incoming Bezier handle: the native code does not match the TypeScript fallback to the previous keyframe’s incoming handle in that corner case.

### 8.3 Value graph and velocity graph

A **value graph** shows property value over time. The vertical axis is the value (scale, opacity, volume, effect amount); horizontal is time. It is useful to see overshoot, holds, ramps, and the shape of a zoom/fade.

A **velocity graph** shows the rate at which that property changes. A flat value graph means constant property value; a flat velocity graph means constant rate of change. For easing, velocity approaches zero near the endpoint(s); for a linear change, velocity is approximately constant across the segment.

The web Effect Controls/keyframe UI describes keyframe lanes and graph controls with draggable Bezier influence handles. In the native snapshot the keyframe lane exists and add/clear mutation reaches the runtime; the native curve editor is explicitly recorded as a deferred N15 seam. Therefore, do not say the full native graph-editing experience is complete just because interpolation evaluation exists.

### 8.4 The critical native keyframe defect

The audit reports this exact failure path:

```text
ui/main.slint keyframe-add callback
  → sends root.playhead-ms (timeline time)
  → octavius_app::keyframe_ops stores Keyframe.time verbatim
  → runtime later evaluates that value in clip-local time
```

Example: a clip starts at timeline 1,000 ms. At playhead 1,500 ms the corresponding clip-local keyframe time should be 500 ms. The native UI stores 1,500 ms, which can cause the property change to happen about one second late or not where expected. The test suite’s controller-level test passes a time value directly and bypasses the broken Slint call site, so it does not catch this integration defect.

**Required boundary invariant:** convert timeline time to clip-local time when creating the keyframe, and test through the actual UI callback with a non-zero clip start. Also test the reverse projection: displaying the keyframe in timeline coordinates must add the clip start back.

### 8.5 Time-remap curves are not ordinary value curves

When the animated value is speed percentage, the evaluator must integrate speed over elapsed output time to calculate the source/media timestamp. It is not enough to evaluate “speed at this moment” and multiply by the time at that moment. The supplied native implementation includes per-segment integration for hold, linear and eased/Bezier segments. The UI curve editor is still a separate completion item.

---

## 9. Effects: definition, application, evaluation, rendering and export

### 9.1 Registry size and enablement

The frozen TypeScript registry has **46 video-effect definitions**. The ported native registry has 46 entries in the same order and, according to the audit’s field-by-field comparison, zero differences in IDs, names, categories, disabled flags and parameter-control schema. That registry match is useful but is only the first layer of evidence.

The TypeScript panel has a disabled-category gate: six categories disable 28 kinds, leaving **18 applicable kinds** in the default UI. The native panel is intended to match that gate. The engine still retains/evaluates disabled kinds so an older project containing one can continue rendering. This is different from deleting unsupported kinds from the project format.

### 9.2 How a user adds or changes an effect

```text
Effects Browser selects a registry item
  → UI validates the kind/control values
  → APPLY_EFFECT creates an instance (ID + kind + params + enabled)
  → the clip's appliedEffects list changes
  → selection/Effect Controls reads the same instance
  → UPDATE_EFFECT merges changed parameter values
  → evaluator converts generic parameters into canonical runtime params
  → renderer dispatches by kind and applies the pixel algorithm
  → preview is invalidated and redraws
  → project persistence/export consumes the same instance
```

The registry contains controls such as range sliders, colour controls, selects and toggles, including defaults, min/max/step/unit/options and animatable flags. The panel creates controls from that metadata. A new effect requires a correct definition, parameter translation and an actual rendering route; adding a UI row alone only produces a cosmetic feature.

### 9.3 Type families represented by the registry/runtime

The uploaded implementation references effect families and render paths for:

- **Basic tone/colour:** brightness, contrast, saturation, hue rotation, tint, colour balance, levels, ProcAmp, ASC CDL and Lumetri.
- **Image/tonal operations:** invert, grayscale/black-and-white, posterize, extract and related colour adjustments.
- **Blur/sharpen:** Gaussian blur, camera blur, directional blur, unsharp mask and sharpen.
- **Distortion:** displacement, twirl and wave warp, alongside additional catalogue kinds.
- **Lighting/stylisation:** lighting effects and glow paths plus other procedural looks.
- **Keying/matte-related processing:** the registry includes effect controls for alpha/colour/luma/matte-related operations, while the rendering implementation is provided by the underlying runtime route.
- **Legacy or disabled effects:** preserved for compatibility even when the current panel does not allow users to add them.

The runtime path enumerated in the audit explicitly names implementations/routes including blur, brightness, contrast, saturate, hue-rotate, sepia, invert, sharpen, tint, colour balance, extract, Lumetri, ASC CDL, levels, ProcAmp, posterize, lighting, glow, camera blur, directional blur, unsharp mask, displacement, twirl and wave warp. Other catalogue kinds may be handled by aliases/fallbacks or disabled UI status; do not infer a unique native shader exists for every name.

### 9.4 Browser preview effects do not all execute through one technology

The web rendering code documents a CSS-filter path for effects that map naturally to CSS, a WebGL/shader path for pixel processing, plus other rendering/compositing methods. Examples of CSS-compatible operations include brightness, contrast, blur, saturation, hue rotation, sepia, grayscale and invert. More specialised colour work (Lumetri, ASC CDL, extraction, sharpening or some blur implementations) is routed differently rather than simply appended to one CSS `filter` string.

There are also shader-family definitions and staged code in the web bundle. Some shader strings are placeholders or explicitly marked as future work—for instance, one effect shader shown in the bundle returns the original sampled pixel rather than implementing the promised operation. A shader source file existing is therefore not evidence that its full algorithm is active in the current path.

### 9.5 Effect order matters

Effects form an ordered stack. In general, operations are not commutative: blur→sharpen can produce a different picture from sharpen→blur, and colour-transform order can change results. The browser preview composes its selected CSS/WebGL/DOM operations according to its own pipeline. The native evaluator/render integration has a canonical effect chain, and the N6 audit says controls drive actual rendered pixels through `UPDATE_EFFECT` → canonical runtime params → renderer.

The audit also records limitations/unverified items: pixel fidelity can be difficult to compare when the frozen CSS implementation itself is an approximation; keyframed effect-parameter property keys and per-effect spatial masks were not fully verified at that checkpoint.

### 9.6 Effect masks

An effect may carry masks that limit its spatial influence. For a masked effect, the intended semantic operation is to mix original and effected result according to mask coverage. Opacity masks act on the layer. The mask model has its own geometry and keyframe concerns (see Section 12). A render backend that skips this layer of behaviour may render an effect on the whole clip even when the UI shows a restricted mask.

### 9.7 Presets and favourites

The web bundle describes effect presets with an ID/name/effect kind/parameter map/category and support for built-in, custom, favourite and recent entries, with JSON export/import for presets. Applying a preset is fundamentally a shortcut for applying/updating ordinary effect instances; it should not create a second rendering model. Preset math and default values must remain aligned with registry schemas.

---

## 10. Transitions: relationships, overlap, easing and actual pixels

### 10.1 Actual transition inventory

The source-derived TypeScript/native inventory is **67 transition definitions**, with **52 enabled and 15 disabled**. This supersedes stale prose in one AI tool that claimed “104 kinds”; the audit explicitly checked the source array and registry rather than trusting the stale comment.

The list spans:

- **Dissolves:** Additive Dissolve, Cross Dissolve, Dip to Black, Dip to White, Film Dissolve, Non-Additive Dissolve.
- **Film-Impact motion family:** Block Motion, Flip Motion, Fold Motion, Pop Motion, Pull Motion, Spin Motion, Spring Motion, Typewriter.
- **Distortion/impact family:** Earthquake, Flicker, Glitch, Liquid Distortion, VHS Damage, Blur to Color, Burn Chroma, Chaos, Mosaic Impact, Star Wipe, Stretch.
- **Smart Tools:** Motion Camera, Motion Tween, Shape Flow.
- **Transformers:** 3D Roll, 3D Spin, Film Roll, Louver, Mirror Impact, Page Peel Impact, Panel Wipe, Plateau Wipe, Slice, Split Impact, Stretch Wipe, Wave.
- **Immersive:** VR Chroma Leaks, VR Gradient Wipe, VR Iris Wipe, VR Random Blocks, VR Spherical Blur.
- **Iris/page operations:** Iris Box, Iris Cross, Iris Diamond, Iris Round, Page Peel, Page Turn.
- **Slide/standard/legacy-style types:** Band Slide, Center Split, Push, Slide, Whip, Checkerboard, Clock Wipe, Inset, Pinwheel, Radial Wipe, Random Blocks, Random Wipe, Spiral Boxes, Wedge Wipe, Wipe, Cross Zoom.

The exact authoritative ordering, IDs, parameter fields, defaults, disabled flags and category values live in `data/video-transitions.ts` and the generated Rust `transitions_registry.rs`. The audit says all 67 entries match field by field, including aliases such as `t-cross-dissolve → fade` and `t-iris-round → circle`.

### 10.2 How the UI applies one

The TypeScript transition panel resolves where a transition belongs (auto/closest junction, start, end or between an adjacent pair), checks disabled kinds/duplicates/overlaps/available handles, builds numeric parameter defaults, then dispatches `APPLY_TRANSITION`. The native `octavius-app::transition_ops` ports the pair-resolution rules, including small timing tolerances and default parameters. The timeline draws a bridge at the appropriate clip cut, makes it selectable, and exposes duration resize handles and an inspector.

The transition inspector in the frozen web reference provides duration, alignment, easing and reverse controls. `spring` is documented as presentation timing rather than stored transition engine state in the native audit. Thus it should not be described as an independent algorithmic key stored in the Project.

### 10.3 Evaluation of the overlap

The transition evaluator must compute at least:

- the render/presentation overlap interval;
- the handle-aware transition window;
- whether it is an incoming edge, outgoing edge or transition between clips;
- normalized transition progress `p ∈ [0,1]` at the current time;
- the selected easing result;
- reverse/direction semantics;
- the pair of clip frames to render (or a black counterpart at an edge).

The source audit says `ner-evaluation::transition_eval` is the canonical owner of overlap/progress/easing, while `ner-renderer` owns per-kind pixel renderers. It also verifies the evaluation ordering: each clip's effects are evaluated first, transition opacity/Transition-node state is then calculated, clips are z-sorted, and the renderer composites clip pixels attenuated by their transition opacity.

In simple terms: first make the outgoing/incoming clip images correct for this frame; then decide how much of each should be visible; then render/composite the transition. The order is tested because effects on a transitioning clip must still change its actual transition image.

### 10.4 Dissolve vs non-dissolve transitions

- A **dissolve** normally combines A and B through two-layer opacity weighting. At progress 0, output should be A; at progress 1, output should be B.
- A **non-dissolve transition** needs a per-kind render path, often represented by a transition node/operation that receives A and B and makes a wipe, movement, distortion or similar result.
- A clip-edge transition uses black as the counterpart where appropriate.

The renderer must never assume that all non-dissolve transition kinds can be implemented by the dissolve formula. That assumption is exactly what causes the native degradation documented below.

### 10.5 Severe transition gaps in the audited native runtime

The native transition registry is complete as data, but the CPU renderer has dedicated pixel implementations for **32** transition kinds. The other **24 of the 52 enabled kinds** fall through to cross-dissolve. The audit reports this is a silent degradation in desktop preview and CPU export, signalled only by a rate-limited log line rather than a visible warning or export preflight error.

The 24 specifically listed degraded kinds are:

`fi-block-motion`, `fi-blur-to-color`, `fi-burn-chroma`, `fi-chaos`, `fi-earthquake`, `fi-flicker`, `fi-flip-motion`, `fi-fold-motion`, `fi-glitch-2`, `fi-liquid-distortion`, `fi-mosaic-impact`, `fi-pop-motion`, `fi-pull-motion`, `fi-spin-motion`, `fi-spring-motion`, `fi-star-wipe-impact`, `fi-stretch-impact`, `fi-typewriter-impact`, `fi-vhs-damage`, `vr-chroma-leaks`, `vr-gradient-wipe`, `vr-iris-wipe`, `vr-random-blocks`, `vr-spherical-blur`.

Therefore, the picker may show a transition with a distinctive name and parameter UI while the actual output behaves like a cross dissolve. This is a high-severity feature correctness issue even if the project serializes the selected transition correctly.

### 10.6 Transition easing math mismatch

The frozen TypeScript reference has exact polynomial definitions for `ease-in`, `ease-out`, `ease-in-out` and `ease-in-out-cubic`:

- ease-in: `t²`
- ease-out: `1 − (1 − t)²`
- ease-in-out: `3t² − 2t³`
- ease-in-out-cubic: `4t³` when `t < 0.5`, otherwise `1 − (−2t + 2)³/2`
- linear/default: `t`; the web contract also treats `spring` as presentation-only/linear engine progress.

The audit says the native `apply_easing` path instead uses cubic Bézier approximations for some named easings, and routes `ease-in-out-cubic` and `spring` through a linear fallback. At `t = 0.25`, native `ease-in-out-cubic` returns 0.25 while the source polynomial returns 0.0625. Keyframe easing was separately found largely faithful; this discrepancy concerns transition easing, not the same keyframe evaluator.

### 10.7 Transition testing that is still needed

For every enabled kind: verify a dedicated render path or make the UI clearly state its fallback. Add pixel tests for all supported easing values, reverse, duration changes, edge transitions, direction controls, and representative members of each transition family. Verify that a changed duration changes the actual frame interval—not just the inspector number—and that undo/redo restores the transition/hard cut correctly.

---

## 11. Text, titles, captions, fonts and animation

### 11.1 Text and captions are different semantic objects

A title/text clip represents styled typography/graphics over a time interval. A caption/subtitle clip is timed language content that can be displayed as lines/words, with word-level active states. Both are rendered as visual layers, but caption evaluation has additional time/word visibility semantics.

Text details include font family/source, style/weight, size, colour/fill/gradient, alignment, spacing/line layout, background box, stroke, shadow/glow and transform/opacity. Some of these are ordinary clip properties, while others are text-detail values. The native bridge converts those details to the canonical runtime representation rather than creating a second text model.

### 11.2 Source-backed inventory

The native inventory records:

- **991 font rows**, organised into **187 families** and 5 source categories.
- **124 UI font definitions** across 15 font-category groups.
- **30 caption templates** across 8 ordered categories.
- **11 caption animation taxonomy entries** and **12 word-behaviour modes**.
- **12 animation-gallery actions**.
- **61 legacy animation preset names**.

The font/template/animation registries are generated from frozen TypeScript data and compared by count/order/defaults. Registry counts do not imply that every font file is embedded locally: font metadata and the ability to load a face are different things. The test notes mention downloaded TTF faces as a way to verify that different font selections change rendered glyph pixels.

### 11.3 Caption template and word behaviour

Caption templates establish typography, colours and effects such as glow, plus word/line animation behaviour. Examples of behaviour modes in the inventory include plain text, keyword highlight, current-word highlight, bubble highlight, inactive-word blur, split blocks, double line, single-word punch, retro pixel, glass, travelling pill and stacked lines.

Animation types in the inventory include none, fade in, slide up, scale pop, bounce, pulse glow, word reveal, karaoke, type-in, impact slide-up and staggered line reveal. The 12 gallery actions have concrete animation keys and default durations/stagger values. The evaluator computes canonical per-word values such as position, font style/weight, opacity, colour, stroke/shadow, scale/translation/blur and active visibility; the renderer should draw those resolved values rather than independently calculating the word animation a second time.

### 11.4 Font/text creation and editing route

In the web editor, text creation and panel changes flow through canonical clip commands. The source analysis describes one selection authority for Text/Caption targets; text detail patches preserve nested `effects`; font selection writes canonical font metadata; animation-gallery buttons patch `animations`, `animDurationMs` and `perWordStaggerMs`; template application patches details and stamps the applied template ID.

In native, those behaviours are ported through `octavius-core::text`, generated font/caption registries, `octavius-app::text_ops` and `octavius-playback::text_chain`. The player evaluates at actual sequence canvas dimensions then downsamples for the monitor; that avoids laying out text at small monitor size and then scaling the wrong glyph positions.

### 11.5 Important native text gaps

- Automatic transcription is explicitly a remote backend boundary; the native app should not invent a local transcript or return a fake success result.
- The `flip`/`flipEntry` text animation and aliases (`flipIn`/`flipOut`) are documented as degraded to fade because the native port does not currently reproduce the 3D CSS `rotateY` behaviour.
- The Source/Project panels and file-dialog/media-loading path are not fully integrated at the audited snapshot, which limits how naturally a user can get footage into the title/caption workflow.
- Per-word caption timing remains listed among not-fully-verified native behaviours in the audit.

### 11.6 Text export

The native export design uses the same evaluated frame path as the monitor, including text/caption details, fonts and animations. That is the right architecture: evaluation determines the active words and exact style at frame time; renderer rasterizes them at export canvas size. But the final export still inherits the global export issues—external FFmpeg availability, missing queue/progress UI and any evaluator or runtime divergences.

---

## 12. Masks, crop and rotoscope

### 12.1 Mask data and spatial semantics

Mask support is made from several layers:

1. a stored mask representation (ellipse/custom path/vertices/handles and parameters);
2. canonicalization/normalization of older or alternative shapes;
3. spatial coverage maths for each pixel;
4. optional mask-keyframe evaluation;
5. a UI for drawing/selecting/editing it on the preview;
6. optionally feature-based tracking;
7. runtime/render integration that actually uses that coverage.

The web implementation describes custom paths with Bezier handles and mask geometry; the native `octavius-core::masks` port is reported as matching the source normalization/flattening policy (`SEGMENTS_PER_CURVE = 32`) and preserving a legacy migration from `cdlMasks` to `effectMasks`. The scene bridge forwards clip-level masks and translates canonical crop units.

### 12.2 How a mask affects pixels

For a masked effect, coverage `c` mixes the original and effected pixels: `out = original + (effected − original) × c`. A fully covered pixel gets the effect; an uncovered pixel gets the original; feathered edges contain a fractional mix. Opacity masks instead scale the layer coverage.

Mask coverage and mask editing are not the same. A model may store and serialize a perfect mask but still have no mounted UI or no renderer consuming it. The audit says native mask data/bridging and some pixel contracts exist, while mask/curve/crop UI is not mounted/complete in the audited shell. This is a specific end-to-end gap.

### 12.3 Crop

Crop is an editable spatial constraint/transform-like property, not a colour effect. The data bridge normalizes older percent-based crop fields into the native runtime’s fraction contract. The native audit considers the canonical state contract ported but the crop modal/related interaction UI a later polish seam.

### 12.4 Rotoscope

The web tree contains a rotoscope panel/mount and state around rotoscope panel position and “text behind rotoscope.” This proves a visible/tooling subsystem exists in the web source; it does not prove full native parity. The native audit lists scene Moveable-equivalent overlays and certain native selection/gesture mechanics as unresolved boundary work. Do not infer that the full web rotoscoping interaction has been ported just because the native state contains rotoscope/crop-related fields.

---

## 13. Colour grading, Lumetri, scopes and LUTs

### 13.1 Seven Lumetri modules

The canonical Lumetri model has seven modules:

1. Mask
2. Basic Correction
3. Creative
4. Curves
5. Color Wheels & Match
6. HSL Secondary
7. Vignette

The inventory also records **12 input-LUT options**, **11 creative-look options**, **5 colour-space options** and **38 parameter clamps**. These are configuration/control definitions, not proof that corresponding LUT binary assets are available at runtime.

### 13.2 The Colour Workspace is another UI over the same effect

The colour-workspace source explicitly says that it does not create an independent grading model. It uses the existing per-clip `lumetri-color` and `asc-cdl` effect instances and the same engine commands as Effect Controls. A grading bridge maps the workspace’s paths into the canonical nested `LumetriColorParams` shape, creates the backing effect if needed, clamps values and updates the selected clip.

That design is essential: if Basic Correction and Effect Controls stored separate temperature values, the two panels could disagree about what will export.

### 13.3 Curves and HSL Secondary

RGB curves have master/red/green/blue channels; hue/saturation curves use control points; HSL Secondary selects a colour range through hue/saturation/luminance and applies a targeted correction. The native audit explicitly says RGB and hue curves evaluate through the runtime Lumetri path rather than being replaced with a brightness/contrast approximation.

### 13.4 Scopes

The web bundle includes waveform, RGB parade, vectorscope and histogram rendering. The native audit describes Rec.709 scopes computed from real monitor bytes at a documented sampling resolution: a 320×256 waveform, parade, 4×256 histogram and 8192-float vectorscope buffer, with source U/V coefficients.

Scopes are diagnostics derived from the picture; they do not themselves alter the render. Their consistency is useful as a validation oracle: a colour control should change the evaluated image and therefore the scope display.

### 13.5 LUT caveat

The native audit explicitly says LUT/look/colour-space option lists are state-only in this snapshot because runtime LUT assets are not wired. Therefore, the presence of an “Input LUT” option in the inspector must not be confused with a complete asset-backed LUT execution path. This should be gated or clearly surfaced until assets and lookup/evaluation are connected.

---

## 14. Audio: clip effects, automation, mixer, waveform and export

### 14.1 Inventory and control schema

The source audit measures **24 audio effect definitions**, 8 categories, 22 production effects and 2 analysis effects. Five are in a hide list, fourteen are removed from the add menu, and ten chainable/menu kinds remain; six rack presets are named (`voice-cleanup`, `podcast-voice`, `music-balance`, `telephone-voice`, `room-ambience`, `broadcast-loudness`). The registry has an expansion for parametric-EQ `bandControls` with 33 controls (3 high-pass filter controls plus 6 bands × 5 controls).

The audio registry is separate from the video-effect registry, although the user interface can expose both through a generic Effects tool.

### 14.2 Audio signal path

The native audit documents this route:

```text
Project / clips / audio effect lists / keyframes / mute / volume / fades
        ↓
project_to_audio_snapshot
        ↓
ner-audio::AudioMixer (effect racks + track routing)
        ↓
PCM audio samples
        ├─ meters/waveform analysis
        └─ export muxer audio input
```

Volume uses percent from 0–200 where 100 is unity. Track mute is honoured by skipping muted tracks. Clip fades are documented as linear-gain ramps, with fade-in at the clip start and fade-out at the trimmed end. The audio export snapshot also carries applied effects and keyframes, so the mixer has the information needed to apply them.

### 14.3 Audio effects versus audio transitions

An **audio effect** is an operation on a signal (EQ, dynamics, cleanup/noise reduction, spatial, creative, time/pitch etc.). An **audio transition/fade** controls the gain envelope over time at a boundary or clip edge. Audio effects belong in the rack/effect chain; fades belong in the time-varying gain path. The video transition renderer should not be responsible for audio gain curves.

### 14.4 Audio graph and panel

The web source has `audio-graph-mount.tsx`, `audio-graph-panel.tsx`, audio monitor/scope/analysis components, and a timeline decibel meter. The native port reports an audio panel with effect list, volume, mute and fade controls; meters/waveform peaks are fed from mixed PCM. The exported audio mix uses the actual `ner-audio::AudioMixer`, and tests reportedly exercise mute, volume and fade controls.

### 14.5 What is still missing

The audit says the native device sink (`cpal`/WASAPI) is absent and the current sink is a NullSink/deferred boundary. This means the audio mixer/export pipeline can be real while ordinary playback to a physical output device is not yet complete. Keep that distinction clear when evaluating “audio is implemented.” The audit also calls out a native volume-unit mismatch in one keyframed/default-value path and recommends a test proving that 200% keyframed volume yields roughly 2× amplitude.

---

## 15. Preview: where the visible frame comes from

### 15.1 Browser preview is multi-technology

The web bundle explicitly warns against treating preview as one renderer. Depending on the content it may use:

- decoded browser media frames;
- CSS filter processing for basic effects;
- WebGL/shaders for effects that need GPU pixel math;
- Canvas 2D for particular rendering/export paths;
- DOM/browser typography and animated text components;
- browser transforms/compositing/opacity;
- resolved captions/word animations;
- timeline evaluation and transition state.

The output that the user sees is the composition of these systems.

### 15.2 Player and frame evaluation

The player controls playback and updates timeline time. At a time `t`, the evaluation step determines which clips are active, how to map into source time, what transform/effect values apply and which transition/caption state is active. The frame renderer consumes the resolved values and draws/composites them.

The preview cache and frame scheduler need to handle rapid scrubbing. It is acceptable to skip intermediate preview frames during a very fast drag if the latest requested time is rendered; it is not acceptable to settle on an earlier frame than the position where the user stopped. The native GATE checklist in the bundle spells out this behaviour for the native-preview switch, paused seek, one-frame stepping and pause position.

### 15.3 Native preview

The N5 checkpoint says the native monitor renders real evaluated frames from the `Project → ner snapshot → EvaluationEngine → renderer` path and shares the controller-owned clock with the store. Playback/seek requests drive a monitor render, and a test demonstrates a visible raster change in the window for a simple dissolve.

But the overall fidelity audit still marks N5 as containing functional discrepancies. Real media providers, panel surfaces, playhead timing consumers and UI boundaries are not all complete. A real frame from a generated/test fixture is important proof, but not the same thing as complete real-media playback and all-panel fidelity.

---

## 16. Rendering pipeline and the browser/native parity boundary

### 16.1 Evaluation produces canonical frame state

A frame should be evaluated once for a requested time. Conceptually it includes:

- active clip set and z/order;
- source/media timestamp for each clip;
- transform/crop/opacity/volume values after keyframe evaluation;
- resolved effect parameter values;
- transition overlap/progress/opacity;
- text layout and font choice;
- caption line/word visibility and animation values;
- masks and colour parameters;
- audio state for the matching time/range.

The native audit describes `ner-evaluation` as canonical for clip/effect/keyframe/transition evaluation and `ner-renderer` as the owner of image rendering. The renderer should not independently recalculate transition progress or text animation from raw project objects; otherwise preview and export can diverge.

### 16.2 CPU and GPU are execution backends, not separate editors

The desired native design is a canonical evaluated frame/RenderGraph that can be run through a GPU/wgpu backend or a CPU fallback. The supplied `apps` bundle contains architecture plans for a GPU graph but also explicitly warns that a RenderGraph, WGSL string or backend capability report is not enough: actual GPU work requires shader modules, pipelines, bind groups/uniforms, textures, render passes, intermediate targets and correct output composition.

The web source also contains older/incomplete renderer abstractions. One Canvas renderer reports limited capability—CSS-like filters/text/transforms can be handled, masks are simplified, blend modes are limited, and some GPU-only effects are unsupported—and its `evaluate`/`render` interface is shown as a placeholder. Another report explicitly says the WebGL backend is “not yet implemented.” This is why old “estimated parity” values or renderer interfaces must not be treated as evidence that every export path is live.

### 16.3 The correct parity rule

The browser and native technologies do not need to be identical. CSS may correspond to WGSL; DOM typography may correspond to a native text rasterizer; browser compositing may correspond to a native compositor. But for a fixed project and time, they should agree in visible semantics and sufficiently close pixels.

A sound verification chain is:

```text
frozen TS source behaviour
  → canonical project/state
  → native conversion/bridge
  → evaluator result for a fixed time
  → renderer output
  → monitor pixels
  → export frame pixels
```

If an end-to-end render is wrong, compare those boundaries in order. Do not begin by rewriting shaders before confirming the correct effect params, time domain and transition progress entered the render stage.

---

## 17. Export: how the final MP4 is made

### 17.1 Intended native flow

The audited native export path is:

1. The navbar Export callback calls into `MainWindow`/`bind_export`.
2. The app sets export status to running, resolves an output path (an explicit property or a temp-directory fallback), and takes a project snapshot/copy.
3. `octavius_playback::export_chain::export_project_to_mp4` iterates output frame indices `i` from zero to the total frame count.
4. For frame index `i`, output time is computed from the output frame rate (documented as `t = i × 1000 / fps` milliseconds).
5. Each frame is rendered at the production canvas through `render_monitor_with_providers`—the same evaluation/render entry intended for the monitor—then normalized to encoder width/height/RGBA expectations.
6. Audio is converted through `project_to_audio_snapshot` and `ner-audio::AudioMixer` to samples.
7. The muxing path writes video/audio into MP4 using H.264/AAC via the `Mp4Muxer` wrapper.
8. The app reports done + output path or failed + error. `encode_project_frames` provides a render/encode dry-run path without final muxing.

The desired property is **preview/export parity by construction**: the same frame-evaluation/render authority is used for monitor and export, so the two do not each implement independent keyframe, transition or text maths.

### 17.2 The current blocking export issue

The uploaded checkpoint records an earlier export-panel test passing and an MP4 with H.264, 1920×1080, 30 fps, 0.267 s and 7,726 bytes. However, the later N0–N13 audit reproduces an export-panel failure: `ffmpeg not found for muxing`. The executable happened to be on a Git Bash PATH but not on the Windows process PATH inherited by the app/test; the application did not bundle FFmpeg or set `OCTAVIUS_FFMPEG` to a deterministic path.

The correct conclusion is not “export works” or “export never worked.” It is: **the code path can produce an MP4 in a suitable environment, but the supplied audit says it is not reproducible from a clean environment; export is therefore a release blocker until FFmpeg resolution/bundling is deterministic.**

### 17.3 Export UI gaps

The same checkpoint says the current shell export is single-shot and synchronous: status flips idle → running → done/failed, but it does not stream partial progress. A multi-job render queue and progress streaming are still deferred; output frame rate is fixed at 30 in the shell binding even though the config supports more rates. The app also passes an empty provider map for export in the audited shell, so actual file-backed media requires the proper media-provider wiring.

### 17.4 Effect/transition/text/audio parity implications

Even with the shared frame path, export only gets what the runtime actually implements:

- a transition kind with no dedicated renderer still becomes cross-dissolve;
- incorrect native transition easing affects both preview and export;
- incorrectly timestamped keyframes affect both evaluation and export;
- absent font/LUT/media assets or missing providers can lead to wrong/empty content;
- missing audio device output does not prevent an offline audio mix, but it affects playback validation;
- an external FFmpeg resolution failure prevents the final container from being muxed.

Therefore parity must be tested on actual rendered frame bytes and the final encoded file, not inferred from “the export path calls the evaluation engine.”

---

## 18. Persistence, import, media identity and source/project panels

### 18.1 Frozen web persistence

The web source stores the project JSON under `acs_project_v1` in local storage with an 800 ms debounce so it does not synchronously serialize the project on every playhead tick/drag event. On load it validates the parsed object and checks for the required clips/tracks/sequences. The source includes logic to discard dead `blob:` uploads from a retired import path and use native path identity when available. This is an example of why media URLs and persistent asset identity must not be treated as interchangeable.

### 18.2 Native media model

The native audit says it has an `AssetKind`/extension mapping for common video, audio, still image and subtitle types, streaming SHA-256 hashing, ffprobe JSON metadata (dimensions, duration, fps, sample rate, channel count), and a single-frame thumbnail path. The ProjectFile Serde envelope can round-trip tracks, clip details, keyframes and effects while rejecting a mismatched schema version.

### 18.3 Compatibility problem

Despite the useful native model, the native persistence format is recorded as `{ schemaVersion, project }`, while the web source writes a bare project to `acs_project_v1`. The audit marks this as a mismatch and says earlier source/doc citations about persistence did not match files actually present in the frozen repo. Interoperability cannot be assumed until the serialization contract and migration policy are corrected.

### 18.4 UI integration problem

The audit identifies Source and Project panels as single-label stubs in the native shell, despite N5/N12 checkpoint claims. It says no usable media import entry point is exposed in the shipped app path. This is an important end-to-end failure mode: asset registry, hashing, probe and thumbnail code can compile and pass their unit tests, but a user cannot use the functionality if the panel and callbacks are disconnected.

**Required end-to-end test:** open the actual desktop app, import a file using the visible UI, verify a Project-panel row and metadata/thumbnail, put that asset on the timeline, preview it, save/reload it, and export it from a clean process environment.

---

## 19. Panels and their responsibilities

This is a functional map, not a claim that every native panel is complete.

| Panel / surface | Owns / displays | Should read/write | Status notes in the bundle |
|---|---|---|---|
| Navbar / menus / toolbars | Workspace navigation, import/export, editing tools, commands and status | Dispatches editor commands and opens UI actions | Native menu/shortcut/context-menu/drag-drop completeness is deferred to N14. |
| Project/Media panel | Imported assets, file identity, media metadata, thumbnails/bins | Media registry + import/probe state | Native panel is called out as label-only stub in the fidelity audit. |
| Source monitor | Preview of source media separately from the edited sequence | Media source + source time/transport | Native source-panel chrome/transport integration remains incomplete/deferred in the checkpoint. |
| Program monitor / Player | Current rendered sequence frame | Shared evaluation/render pipeline + transport clock | Native path can render evaluated frames, but overall N5 audit still has discrepancies. |
| Timeline | Tracks, clip intervals, transitions, markers, playhead and edit gestures | Canonical clips/tracks/selection/time + commands | Substantive core is present; audit identifies interaction/parity gaps. |
| Effects browser | Definitions and addable effect kinds | Video-effect registry; add command | Native 46 rows and disabled-category gate reported wired. |
| Effect Controls | Selected clip's current effects and parameters | Same effect instances, `UPDATE_EFFECT` | Registry/parameter-change pixel tests reported; effect keyframing/masks not fully verified. |
| Transition browser/inspector | Transition types, placement, duration, alignment, easing, reverse/remove | Transition registry + apply/update/remove commands | Native picker/bridge/inspector exist; 24 enabled kinds degrade and easing math differs. |
| Text properties | Text content, fonts, style, transforms, graphics and animation | Clip details and font/text registries | Text pathway rendered/tested, but flip animation degrades. |
| Subtitle panel | Caption timing/content/template/word style | Caption clips/templates and canonical text state | Source inventory and render path exist; automatic transcription requires remote backend; word timing needs more verification. |
| Animation gallery | Preset text/caption animation actions | Animation keys/duration/stagger patches | 12 gallery actions are ported; not all animations have exact visual parity. |
| Colour Workspace | Basic/creative correction, wheels, curves, HSL secondary, LUT/ASC-CDL/vignette; scopes and mini timeline | Same Lumetri/ASC-CDL instances as Effect Controls | Modules/scopes and control paths are reported wired; LUT/look/space assets remain state-only. |
| Video scopes | Waveform, parade, vectorscope, histogram | Reads final monitor pixels | Native scopes computed from monitor bytes in the audit. |
| Audio graph/panel | Clip audio effect chain, volume/mute/fades, meter/waveform | Audio effect registry, clip/track audio state, mixer | Mixer/export path reported functional; native device sink absent. |
| Keyframe panel | Keyframe lane, property track/stop selection and add/clear | Keyframe tracks and canonical property paths | Lane exists, but add uses wrong timestamp domain; curve editor is a deferred seam. |
| Masks/rotoscope/crop UI | Create/modify spatial masks, handles, transform/crop overlays | Mask/crop model, pointer/controller layer | Native data bridge partly exists; mask/curve/crop modal/Moveable-equivalent UI not complete. |
| Render queue/export status | Output jobs, progress, result path/error | Export manager + export chain | Native single-shot status works when export path can run; live progress/multiple jobs remain deferred. |
| AI/browser agent surfaces | Natural-language operations, live browser/research workflows | Calls to engine commands and backend services | The web source has an agent/tool subsystem; equivalent complete native AI surface is not established by this audit. |

---

## 20. Audio/video render order and visual ordering

The system must keep three orders separate:

1. **Timeline/lane order:** how tracks and clips are presented to the editor.
2. **Evaluation order:** the order in which properties, effects, transition progress and text state are calculated.
3. **Compositing order:** the order in which the render backend places layers over the output image.

For a typical clip frame, the pipeline is:

```text
source frame/media time
  → source scale/canvas mapping
  → crop and clip transform
  → effect stack (using values evaluated at this time)
  → effect masks and opacity/transition attenuation according to the runtime contract
  → layer ordering and compositing with the background/other tracks
  → monitor bytes or export frame
```

Exact relative ordering of a particular operation should be verified in the authoritative evaluator/runtime code. Do not casually swap crop/transform/effects/opacity or assume the UI order is the same as the low-level order. The audit has a dedicated test proving clip effects are applied before transition attenuation, so the effect changes the transitioned clip itself rather than being applied to the already blended frame in some unrelated order.

For audio, the comparable path is source samples → clip gain/effect rack → track routing/mute/fade → mix bus → PCM consumer (device or export). Video transitions must not accidentally affect audio fades, and video mute/hide semantics should not be confused with audio track mute.

---

## 21. Known gaps, grouped by severity

### Blocker

- **N11 keyframe creation timestamp domain:** timeline time is written where clip-local time is expected. Must be corrected at the UI→keyframe API boundary and verified with a non-zero clip start.

### High severity

- **N7 transition visual degradation:** 24 enabled kinds render as cross-dissolve without UI warning or export preflight.
- **N7 transition easing mismatch:** named easing curves do not match TypeScript formulas; `ease-in-out-cubic` and `spring` fall through linearly.
- **N1 Source/Project panels:** labels/stubs; import/probe isn't reachable from the shipped UI path.
- **N13 export self-containment:** FFmpeg not reliably found/bundled, so clean-environment export fails.
- **N12 persistence format:** native envelope differs from the bare TypeScript project representation, breaking straightforward interchange.

### Medium/other discrepancies called out by the audit

- Default/cold-open visual and timeline settings do not completely match.
- A track-group reverse detail differs from the TypeScript lane presentation.
- Bare-key shortcuts and roughly 13 callback interactions are not fully wired in the native shell; N14 was not started.
- Audio volume uses percent 0–200, but one keyframe/default path can use inconsistent units.
- Media file extension mapping differs from the wider source hints, and audit requests a better extension/magic-byte policy.
- Marker `CLEAR_ALL` field semantics differ in one command path.
- Native playhead clock quantisation/end-stop, reverse transition semantics and some transition parameter/control resolutions remain unverified.
- Some caption flip animations render as fade; exact per-word caption timing remains unverified.
- Curve editor, crop modal, mask drawing/tracking, scene Moveable equivalent and physical audio sink remain incomplete/deferred boundaries.

### Architecture cautions in the web source

- Several old Canvas/WebGL export renderer abstractions are incomplete/placeholders. The renderer-contract file explicitly has a Canvas class whose evaluation/render calls throw because export orchestration is intended to supply them, and a WebGL renderer with unimplemented methods. A capability report is not a running render backend.
- CSS/WebGL shader strings can be placeholders or partial paths. A shader returning the original sample does not implement the effect it is named for.
- The old web Canvas export capability report itself marks masks approximate, blend modes limited, and some effects unsupported. The source includes later/native export plans and adapters; these should not be confused with the state of every older experimental backend in the same repository.
- Preview/export parity is intended, but only actual per-frame/final-file tests can establish it.

---

## 22. How to verify one feature all the way through

Use a vertical slice rather than starting by reading every file in isolation. The following template works for any feature—effect, transition, keyframe, text, mask or audio setting.

### Example: add a blur

1. **Definition:** find the effect in `data/video-effects.ts` and note exact ID/kind and control parameter name, default and unit.
2. **Panel:** confirm the effect is enabled/addable; the control reads the selected clip's actual effect instance.
3. **Command:** inspect `APPLY_EFFECT` / `UPDATE_EFFECT`; verify duplicate handling, parameter merge and history rules.
4. **Project state:** inspect `clip.appliedEffects`; verify the ID, kind, enabled state and parameter values are persisted.
5. **Evaluation bridge:** verify the effect is turned into the canonical runtime effect/params and evaluated at the intended clip-local time if animated.
6. **Renderer:** trace the kind through `ner-renderer::apply_effects` or the actual backend implementation. Do not stop at a registry or shader string.
7. **Preview:** capture frame bytes before/after parameter change at a fixed time and verify the cache invalidated.
8. **Export:** use the exact same project and timestamp/output settings; compare the rendered frame to monitor output, then verify the MP4’s frame count/size/rate/audio.
9. **Undo/redo:** verify the effect is removed/restored and the output pixels change back/forward accordingly.
10. **Native integration:** perform the operation from the Slint window rather than calling a Rust API directly, so the UI binding/time conversion is actually exercised.

### Example: apply a transition

1. Find exact registry `id` and `kind`; check the disabled gate.
2. Confirm clip pair or edge target, available handles, placement and duplicate/overlap guards.
3. Inspect the stored transition interval, alignment, easing, reverse and params.
4. Calculate expected transition window/progress numerically at start/middle/end.
5. Confirm the transition kind has a dedicated renderer. If unsupported, fail loudly or show an explicit fallback instead of silent cross dissolve.
6. Render A and B individually; then render at `p=0`, `0.25`, `0.5`, `0.75`, `1`.
7. Test reverse, duration resize, edge-in/edge-out and effect-stack composition.
8. Check timeline bridge placement/handles, inspector values, undo/redo and serialization/reload.
9. Compare preview frame bytes with the export frame for those exact timestamps.

### Example: create a keyframe

1. Read the selected clip’s `display.from` and current playhead time.
2. Confirm the keyframe API expects clip-local time.
3. From the real UI, add a keyframe and inspect its serialized time. On a clip starting at 1,000 ms, a keyframe at the 1,500 ms playhead should store 500 ms clip-local time, not 1,500.
4. Render before, at and after that keyframe and verify the property values.
5. Test linear/hold/Bezier/ease variants and preset interpolation numerically.
6. Test the graph UI’s drag handles, undo/redo and save/reload.
7. Test speed-ramped clips separately because time-remap curves require integration.

### Example: text/caption export

1. Verify text/caption model details and font identity.
2. Confirm current word/line visibility at the target timestamp in evaluation output.
3. Verify native font data is actually resolvable rather than only a registry row.
4. Render at production canvas size; do not lay out at monitor-thumbnail resolution and then scale the wrong layout.
5. Compare actual text pixels and timing against preview.
6. Confirm audio transcription is a real backend call or clearly unavailable—not a fake transcript—and confirm the export path can resolve its media/font/backend assets.

---

## 23. Prioritised remediation order

This order follows the highest impact and dependency structure in the uploaded audit.

### P0 — Restore correctness and reproducibility

1. Fix keyframe timeline→clip-local conversion in the real UI callback and reverse projection; add an integration test on an offset clip.
2. Make FFmpeg discovery deterministic and bundle/ship the exact required runtime, or switch to a verified in-process encoder. Re-run export tests from a clean shell/environment.
3. Fix transition easing formulas to match the TypeScript reference exactly, including all supported names and endpoints.
4. Either implement the 24 degraded transition kinds or make fallback behaviour explicit in the picker/preflight and do not claim a dedicated transition is present.
5. Correct persistence interchange (bare-project compatibility or a documented migration/import/export adapter).

### P1 — Make core user workflows reachable

6. Wire real Project/Media import, probe, thumbnail and timeline-placement operations through the native app-facing panels.
7. Wire media providers through the actual preview and export path and prove a real file-backed clip produces frames.
8. Fix audio unit conventions and validate 200%-volume amplitude; wire or explicitly defer real device playback.
9. Complete masks/crop/rotoscope input surfaces and ensure the evaluated mask is actually consumed by renderer for effect and opacity paths.
10. Verify all text/font/caption animations against fixed timestamp/pixel tests; implement or clearly disclose the flip animation fallback.

### P2 — Complete interactions and polish after P0/P1 are stable

11. Implement the native value/velocity curve editor and handle interaction; test it against the already-ported interpolation math.
12. Complete menus, shortcut coverage, context menus, drag/drop/resize and remaining track-order/zoom defaults.
13. Add render queue job management and live progress; expose output FPS/size settings consistently.
14. Add preflight capabilities and render diagnostics: effects/transitions requiring fallback, missing font/LUT/media assets, missing FFmpeg, remote services unavailable.
15. Perform panel-by-panel visual and interaction parity review for every visible control, including disabled/selected/focused states, mouse/keyboard behaviour, notices/errors and undo/redo.

---

## 24. What not to conclude from this codebase

- **“The registry contains it, so the effect works.”** Not necessarily. The entry may be disabled, state-only, partially implemented, or routed to a fallback.
- **“The slider changes, so the rendered pixels changed.”** Not necessarily. The parameter may not reach the evaluator or invalidate the cache.
- **“The Rust function has a unit test, so the UI workflow works.”** Not necessarily. The native keyframe test bypasses the broken Slint timestamp boundary.
- **“The project saves, so the web and native projects are compatible.”** Not while their persisted JSON envelope differs.
- **“The export function exists, so export is shippable.”** Not while clean-environment FFmpeg resolution fails.
- **“The transition is enabled, so the named visual will render.”** Not while 24 enabled transition kinds silently degrade to cross-dissolve.
- **“There is a GPU renderer, so effects and transitions are GPU-accelerated.”** Only the operations that have real, correctly wired GPU execution can be described as accelerated. Other operations may still take a CPU fallback or may be incomplete in an experimental backend.
- **“Preview and export must use identical code.”** They must use the same semantics and preferably shared evaluation authority, but may use different pixel-generation APIs. Parity must be demonstrated, not assumed.

---

## 25. File index by investigation task

Use this as the fastest route into the source when you want to follow a specific feature.

| Question | Start here | Then trace to |
|---|---|---|
| What clip/track is selected? | `engine-core.ts`, `selectors.ts` | panel binding and command/reducer |
| How does a clip move/trim/ripple? | `commands.ts`, `timeline_ops.rs`, `ripple_delete.rs` | timeline view/pointer bridge, history, transition/keyframe repairs |
| Why did a parameter change not render? | effect panel, `engine-core.ts` reducers | preview-cache middleware, effect registry, evaluation, renderer dispatch |
| What are effect kinds and controls? | `data/video-effects.ts`; native `effects_registry.rs`; `docs/native/EFFECT_INVENTORY.json` | `ner-evaluation::effect_eval`, `ner-renderer::apply_effects` |
| Why does a transition look wrong? | `data/video-transitions.ts`, web `transition-panel.tsx` | `engine/transition-overlap.ts`, `ner-evaluation::transition_eval`, `ner-renderer` CPU kind dispatch |
| Why is easing different? | TypeScript transition overlap/easing source | native `easing_catalog.rs` / `transition_eval.rs` |
| Why did a keyframe fire late? | `engine/clip-time.ts`, `keyframe-engine.ts` | `ui/main.slint` keyframe callback, `octavius-app/keyframe_ops.rs`, `ner-evaluation` keyframe sampling |
| Why is a speed ramp wrong? | `keyframe-engine.ts` time-remap routines | native keyframe bridge / `compute_source_time_at_frame` |
| Why is text layout off? | `text-properties-panel.tsx`, font registry, caption templates | `octavius-core::text`, `octavius-playback::scene/text_chain`, `ner-renderer` typography |
| Why isn't a mask visible? | mask data + UI mount/drawing code | canonicalization, snapshot/scene bridge, evaluator, renderer mask use |
| Why do colour panels disagree? | `color-workspace.tsx`, `grading-bridge.ts`, `lumetri-types.ts` | effect instance, canonical params, Lumetri evaluator, rendered pixels/scopes |
| Why is the audio panel silent? | `audio-graph-panel.tsx`, `audio-effects.ts` | audio snapshot → mixer → sink/device, or export PCM route |
| Why is the preview stale? | `preview-cache-middleware.ts`, invalidation rules | player/frame scheduler and monitor bridge |
| Why is the export missing content? | `render/native-export-adapter.ts`, export chain | canonical evaluation, renderer, audio snapshot, encoder/muxer and FFmpeg resolution |
| Why won't a project reopen interchangeably? | TypeScript `acs_project_v1` storage | Rust `ProjectFile` schema/envelope and migration code |
| Which native behaviours remain mismatched? | `docs/native/N0_N13_FIDELITY_AUDIT.md/.json` | the linked checkpoint and corresponding real UI test |

---

## 26. Final mental model

Imagine each timeline frame as a question: **“At this exact timestamp, what should every visible and audible thing be doing?”**

The project model provides the editable instructions. The command/state layer changes them. Time evaluation resolves them. Rendering turns the resolved state into pixels. The audio mixer turns audio state into samples. Preview asks for frames quickly and can discard obsolete work. Export asks for every required frame and audio sample in a stable order and packages them into a file.

Every capability must be complete across that entire chain. An effect is complete only when it can be selected, represented, changed, evaluated, rendered, persisted, undone/redone and exported. A transition is complete only when timing, overlap, easing, per-kind pixels, selection/resize UI and export all agree. A keyframe is complete only when the UI writes the correct time domain, the evaluator samples it with the correct curve and both preview/export show the resulting motion. Text and captions are complete only when their fonts, layouts, active-word timing and animations survive monitor scaling and export resolution. Media is complete only when a user can import a real file, the provider can decode it, the preview can show it and export can read it again after save/reload.

That is the standard against which to judge the codebase. At the uploaded snapshot, Octavius has meaningful working foundations and source-derived registries, but the N0–N13 audit explicitly fails full source-fidelity. Fix the boundary defects first—keyframe time domain, transitions/easing, import/persistence, and reproducible export—then complete the remaining native UI wiring and interaction fidelity. That sequence is safer than adding more visible features on top of mismatched state, timing or render semantics.

---

## Source bundles reviewed

- `Pasted text(20261009-091410).txt` — `apps` context bundle: frozen React/TypeScript editor, rendering/export material, UI panels and supporting documentation.
- `Pasted text (2)(20261009-091442).txt` — `rust` context bundle: native Rust/Slint crates, shared runtime references, generated inventories, N0–N13 migration checkpoints and fidelity audit.

The report preserves discrepancies identified by the supplied sources and does not claim a fresh build/test run in this session.
