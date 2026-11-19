# Octavius Studio — Native Preview and Editor-Panel Correctness
## Final integrated implementation specification

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical spec. The audible preview authority is now the native `AudioSession` (`rust/engine/crates/octavius-playback/src/audio_session.rs`): render worker → 128-frame blocks → SPSC ring (default 2048 f ≈ 42.7 ms) → zero-DSP cpal callback. The Web Audio / legacy `CpalSink` paths this spec describes are dev/test-only or superseded. Specifically:
> - **N27 remains OPEN** — the whole-project render-on-load and the global-revision validity key defect are unchanged in the legacy path; the native session path avoids them by construction (per-clip decode + streaming blocks), but the clock still re-seeks the legacy sink at > 50 ms drift and the native path has no drift correction of its own.
> - The "measured interactive render ~19–32 ms per drag frame" figure and all other performance numbers in this spec are single-capture point values with **hardware unrecorded**; they were not re-measured on 2026-11-09 and are not reproducible baselines.
> - **A/V drift has never been measured**; no dropout counters are archived; `batch_2b_stage_b_streaming_benchmark` output has never been recorded.
> - Spec-era claims about the audio pipeline (e.g. `audio_sink.rs` "render once then stream") describe the legacy sink; `AudioSession` is the current architecture.

**Purpose:** implement the confirmed native-preview correctness fixes, the editor-to-renderer contract fixes, transition/effect parity corrections, bounded resource reuse, and the specific timeline/panel defects identified by the preview-pipeline report and full editor-panel audit.

**Important baseline rule:** the reports describe source snapshots, including an editor audit explicitly pinned to commit `534fd988`. Before editing, compare the current working tree and current HEAD against those snapshots and mark each finding `ACTIVE`, `ALREADY FIXED`, `CHANGED/REPLACED`, or `NOT PRESENT`. This is source reconciliation, not an experimental phase. Never paste a reported patch over a later fix. The final implementation is one coordinated change set, with automated tests added alongside the corresponding code changes and one manual acceptance pass at the end.

**Honesty boundary:** this specification makes the work deterministic and testable, but no implementation plan can truthfully guarantee absolute certainty before it has been applied to the actual current tree and executed. The acceptance contract below is how residual failures are made identifiable rather than guessed at.

---

# 1. Required end state

The native Program Monitor must satisfy all of these invariants:

1. **Non-blocking live decode.** A live `try_get_frame()` miss means “not ready yet”, never “decoder is broken”. Live rendering must not wait for an FFmpeg decode, spawn a decoder, reposition a stream, or take a lock held across slow decode work.
2. **No incomplete-frame publication.** The renderer either publishes a complete composite for one valid frame identity or holds the last complete frame. It must never publish a partially composed frame, a blank placeholder, or a stale frame from an earlier seek/revision over a good current frame.
3. **Stable identity through every stage.** A frame is identified by its target frame/time, transport sequence, preview generation, project revision, output size, and internal raster size. Evaluation, provider selection, caches, ring publication, and delivery must agree on that identity.
4. **Correct source identity during transitions.** Two overlapping clips that use the same underlying media file but need different source timestamps must not share one mutable decoder cursor. Graph clip IDs, provider keys, and source times must stay traceable.
5. **Single canonical parameter contract.** Panel values are stored in UI/project units; a single adapter converts them to canonical renderer values once. CPU/GPU/GLSL-reference paths cannot each invent their own interpretation.
6. **One canonical transition time model.** Duration, handle availability, placement, render window, easing, and transition progress are computed by the shared contract, not reimplemented in panels or renderers.
7. **One native mutation boundary.** In the desktop shell, every render-affecting panel edit uses the dispatch facade; no direct TS-store mutation may silently diverge from Rust authority.
8. **Bounded memory and bounded backpressure.** Cache and readback resources have explicit byte limits, reuse policies, and well-defined ownership. A slow sink may drop superseded frames, but must not block the renderer indefinitely or cause an empty screen.
9. **Measurable performance.** The pipeline retains existing correlated logs/counters. We do not add an automated “diagnostics test suite”; functional tests validate behavior, while the final manual run uses the existing console/terminal diagnostics.
10. **No silent wrong fallback.** Unsupported transitions, malformed frame payloads, missing provider identities, invalid dimensions, stale revisions, and renderer failures have explicit outcomes. A wrong cross-dissolve fallback is not an acceptable way to keep the frame moving.

# 2. Runtime flow and authoritative ownership

The shipping desktop path is native Rust rendering. The browser canvas blits delivered pixels; it does not apply the effect stack or transition uniforms in the live desktop Program Monitor.

```text
Editor control / timeline gesture
  -> engine/commands.ts
  -> useEngineDispatch() / dispatch-facade.ts
      -> optimistic TS mirror synchronously
      -> native-content-driver.ts -> octavius_dispatch
  -> Rust project reducer increments revision
  -> native revision mirror / preview revision scheduler
  -> snapshot rebuilder (coalesced; never holds project-store lock over expensive work)
  -> playback clock (anchor-based; newest desired frame)
  -> preview scheduler (desired target + bounded A/V lead)
  -> preview-render-worker
       -> cache probe
       -> immutable snapshot + evaluated scene
       -> provider identity / live non-blocking frame fetch
       -> render graph -> GPU, CPU fallback only on actual GPU-path unavailability
       -> validate hard failures / underruns / current generation+revision
       -> publish only a complete frame to PreviewRing
  -> preview-delivery-worker (newest completed frame)
  -> WebView2 SharedBuffer fast path
       -> native-preview-shared.ts -> one pending newest frame -> requestAnimationFrame -> WebGL2 blit
     or PNG/base64 fallback (existing throttled fallback)
```

**Do not regress:** the self-deadlock in the live render-result-check was already fixed by the code-level `live_cache_insert` approach described in the pipeline report. Preserve that atomic lock discipline and its production-function liveness regression test. The old `render-result-check` stall must not be “fixed” by moving slow decode or render work under the cache mutex.

# 3. Frame identity and math contracts

## 3.1 Frame identity

Represent identity explicitly in one internal struct (reuse an existing identity type if current code already has one; do not introduce a competing parallel definition):

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PreviewFrameIdentity {
    pub frame_index: i64,
    pub transport_sequence: u64,
    pub generation: u64,
    pub revision: u64,
    pub output_width: u32,
    pub output_height: u32,
    pub raster_width: u32,
    pub raster_height: u32,
}
```

Keep `target_time_ms: f64` with the render request/correlation record because floating-point time is not suitable as a direct equality/hash identity. The discrete `frame_index` plus FPS determines the nominal frame time; the exact source-local time remains attached to each media node.

Every `RenderRequest`, cache key, ring item, shared-buffer metadata record, and sink result must carry either this exact identity or a lossless equivalent. Do not reconstruct generation/revision from the current global atomics after render completion; retain the values captured when work started.

**Publication rule:** reject a result if its generation or revision is no longer current. Do *not* reject solely because the playhead advanced while the render was in flight: the existing newest-wins ring and supersession policy is deliberately designed to avoid starvation. A render may be published if it belongs to the active generation/revision; a newer ring entry can replace it naturally.

## 3.2 Time model

Transport uses an anchor, not incremental integration:

\[
t_{ms}(now)=\operatorname{clamp}\left(t_{anchor}+(now-t_{anchor,instant})\cdot1000\cdot r,\ 0,\ t_{upper}\right)
\]

For a clip, with `display.from` as timeline origin, `trim.from`/`trim.to` as the source window, and playback/time-remap factor `f`:

\[
\Delta t = t_{timeline}-display.from
\]
\[
f=\max\left(\frac{timeRemap\_pct}{100}\cdot\max(playbackRate,0),\ 0.0625\right)
\]
\[
t_{source}=\operatorname{clamp}(trim.from+\Delta t\cdot f, trim.from, trim.to)
\]

Apply reverse-time mirroring only through the shared evaluator rule, with the exclusive trim end nudged inside the valid range; do not reimplement this in the provider layer.

For a transition render window with start `s` and duration `d`:

\[
p_{raw}=\operatorname{clamp}\left(\frac{t-s}{d},0,1\right),\qquad p=E(p_{raw})
\]

The render window, not the nominal requested duration, is authoritative after handles have shortened a transition. A zero-length or missing clip pair must return a typed non-renderable/error outcome; it must never panic or divide by zero.

## 3.3 Frame budgets and memory math

At target frame rate `F`, frame budget is:

\[
B_{frame}=\frac{1000}{F}\text{ ms}
\]

At 30 FPS this is 33.333 ms; at 60 FPS it is 16.667 ms. Use these budgets to classify actual over-budget renders rather than using one arbitrary threshold for every FPS.

RGBA8 bytes are `W × H × 4`. For a GPU row pitch aligned to 256 bytes:

\[
rowPitch=\left\lceil\frac{4W}{256}\right\rceil\cdot256,\qquad readbackBytes=rowPitch\cdot H
\]

A 1920×1080 frame is 8,294,400 bytes before row padding (about 7.91 MiB). With one media texture, transform, one-effect input+output, composite target, output target, and readback at half scale, the reported transient footprint is approximately 20,736,000 bytes / 19.8 MiB. The implementation must calculate byte cost from *actual* dimensions; a fixed “number of frames” is not a memory limit.

Use byte-budgeted eviction for decoder memo frames, temporal cache, raster FrameCache, GPU last-good media and scratch textures. Apply a shared per-preview memory cap (initial policy: 512 MiB CPU-resident preview buffers/caches, including stream queues; make it a named configuration constant, and reduce queue depth adaptively for large frames). Derive per-stream capacity from available preview budget divided by source-frame bytes and concurrent stream count, clamped to a safe minimum/maximum. Do not allow two 4K cursors each to allocate eight unbounded frames just because `PREFETCH_CAP=8` was safe at 1080p.

# 4. Native decode correctness and provider identity

## 4.1 Separate “not ready” from hard failure

**Primary files**
- `rust/export/crates/gpu/src/executor.rs`
- `rust/export/crates/renderer/src/lib.rs`
- `rust/export/crates/renderer/src/pipeline.rs`
- `rust/export/crates/decoder/src/lib.rs`
- `rust/export/crates/decoder/src/streaming.rs`
- `apps/desktop/src-tauri/src/lib.rs`

The GPU live branch currently treats a `try_get_frame()` miss as `DecodeFailed` in the reported snapshot. That is invalid: `Option::None` from the non-blocking path is “not currently available”; there is no evidence that decode is permanently broken. Map it to the live-underrun counter, hold the last-good media texture/last complete composite, collapse A/V lead, and continue the clock. Reserve hard fetch failure for an actual `Err` from the blocking/explicit decode path or a typed fatal provider state.

Preferred internal model:

```rust
enum LiveFetch {
    Ready(VideoFrame),
    NotReady,             // normal live underrun
    Cancelled,            // expected generation/session cancellation
    Failed(ProviderError) // genuine permanent/current fetch failure
}
```

If changing the public `FrameProvider` trait creates unnecessary churn, retain `try_get_frame() -> Option<VideoFrame>` and treat `None` solely as `NotReady`; keep hard errors on `get_frame() -> Result<VideoFrame>`. Do not pretend the old `Option` can represent a hard failure.

Do not recognize invalid frames solely by scanning the RGBA bytes for a specific byte value such as all-16. Validate metadata (`width > 0`, `height > 0`, data length exactly `W*H*4`, explicit synthetic-fallback flag if one exists). A visual pixel pattern is not a reliable transport status code.

Live path requirements:
- `try_get_frame()` returns immediately and does not spawn/kill/seek FFmpeg, reposition the cursor, run fallback decoding, or wait on a slow-operation lock.
- `prime_for()` is non-consuming and belongs to the warmer thread.
- Reapply `live_nonblocking` after lazy GPU initialization and after renderer size/backend reseats.
- Cancellation is not reported as decode failure.
- Missing live frame increments underrun, not hard-failure count; the worker never publishes a hole.
- Stills/scrubs may use the blocking random-access decode ladder and must return an explicit error if all supported seek rungs fail; no synthetic grey frame is used as a success value.

## 4.2 Same-source transition clips require independent provider cursors

**Primary files**
- `apps/desktop/src-tauri/src/media_providers.rs`
- `rust/export/crates/evaluation/src/clip_eval.rs`
- `rust/export/crates/evaluation/src/transition_eval.rs`
- `rust/export/crates/render-graph/src/builder.rs`
- `rust/export/crates/decoder/src/streaming.rs`

For two clips with the same `src`, if display windows overlap or the clips form a transition pair, allocate distinct provider keys/cursors. The evaluator’s provider key must be derived from both `src` and the clip identity (the report’s `{src}\u{1}{clip_id}` convention is intended to avoid a collision with a bare source key). The graph builder must resolve that same key; no stage should silently fall back from a missing clip-specific key to a mutable shared cursor if that would change the requested source timestamp.

Automated tests must cover:
- same file, two clips, different `trim.from` values;
- same file, different playback rates/time remapping;
- `BETWEEN` transition where outgoing and incoming need simultaneous, distinct local timestamps;
- non-overlapping clips sharing a source may reuse a provider when safe;
- cancellation/seek/generation changes with two active live cursors;
- third conflicting source window: deterministic capacity/eviction policy and explicit outcome, never cursor corruption.

The current two-live-stream cap is a resource bound, not proof that every future overlap can be served concurrently. Keep it bounded and surface a typed capacity/underrun event for >2 simultaneous source windows; never evict the stream that owns a currently active render without generation-safe behavior.

## 4.3 Failure gates and atomic cache insert

**Primary file:** `apps/desktop/src-tauri/src/lib.rs`

Preserve the existing order of failure gates:
1. genuine hard fetch failure → hold last complete frame;
2. live underrun → collapse lead and hold last complete frame;
3. detect “visible clips > 0, rendered clips == 0” as a suspicious empty scene;
4. check generation/revision currentness;
5. publish the fully composed frame.

Do not reorder live-underrun classification ahead of fixing its source. Do not publish partial composite contents after any node fetch failed.

Fix the reported narrow prime-insert TOCTOU: revision/epoch-current check and cache insert must occur under one guard or through one atomic helper. Reuse the deadlock-safe `live_cache_insert` pattern. Never reacquire a non-reentrant `parking_lot::Mutex` while already holding it. Add tests against the production helper, not a mock implementation.

`last_good_media` must be bounded by bytes/LRU and cleared when a renderer/device/session identity makes its textures invalid. Key it by graph/media node identity to prevent two clips sharing a source from cross-contaminating, but evict it when no longer hot. Do not publish last-good *media* as if it were a current complete composite when the graph has failed; it may be used only as the documented local media fallback, while the published surface remains the last complete composite.

# 5. Transition model, control mapping and CPU/GPU parity

## 5.1 Canonical transition contract

**Primary files**
- `apps/editor-ui/src/features/editor/data/video-transitions.ts`
- `apps/editor-ui/src/features/editor/transitions/params.ts`
- `apps/editor-ui/src/features/editor/transitions/pipeline.ts`
- `apps/editor-ui/src/features/editor/panels/transition-panel.tsx`
- `apps/editor-ui/src/features/editor/panels/adopted-transition-panel.tsx`
- `apps/editor-ui/src/features/editor/engine/transition-overlap.ts`
- `apps/editor-ui/src/features/editor/render/transition-engine.ts` (reference/dormant path; preserve or retire deliberately)
- `apps/editor-ui/src/features/editor/render/transition-executor.ts` (remove duplicate formula or delegate)
- `rust/export/crates/evaluation/src/transition_eval.rs`
- `rust/export/crates/render-graph/src/builder.rs`
- `rust/export/crates/octavius-core/src/transitions.rs` or the current transition serialization module
- `rust/export/crates/gpu/src/executor.rs`
- `rust/export/crates/gpu/src/shaders.rs`
- `rust/export/crates/renderer/src/lib.rs`

The project stores panel-facing values and typed strings; the snapshot flattens/resolves values for the native renderer. Make that one boundary responsible for conversion. Structural fields (`duration`, `easing`, `alignment`, `reverse`) must not leak into shader uniforms.

```ts
const STRUCTURAL_TRANSITION_KEYS = new Set([
  "duration", "easing", "alignment", "reverse", "placement",
]);

// Pseudocode: keep this beside the existing typed encoder, not in each shader.
function resolveTransitionControl(key: string, value: unknown, control: TransitionControl) {
  if (STRUCTURAL_TRANSITION_KEYS.has(key)) return null;
  switch (control.type) {
    case "range": return finiteClamp(Number(value), control.min, control.max, control.default);
    case "toggle": return value === true ? 1 : 0;
    case "select": return optionIndex(control.options, value); // stable schema order
    case "color": return parseHexToRgbAndNormalizedN(value); // documented channel convention
  }
}
```

Use a per-transition control schema to map canonical UI control keys to backend fields. The current GLSL library uses uniforms such as `u_softness` / `u_direction`, whereas some code looks up unprefixed `softness` / `direction`; null uniform locations are not a successful write. For the shipped native path, ensure `resolved_controls` and WGSL construction receive the same documented canonical values. For the legacy GLSL path, either update the adapter to use the uniform-name mapping or mark that path as reference-only and test the mapping without claiming it ships in the desktop monitor.

Color controls must have one channel convention. For example, `dipColor` needs RGB channels with a documented 0..1 or 0..255 range, and both the Rust snapshot encoder and WGSL/CPU consumers must agree. Do not pass arbitrary string colors to a numeric uniform, and do not let color normalization happen once in TS and again in Rust.

## 5.2 Softness normalization

The panel controls softness in percent, `s_ui ∈ [0,100]`. Define one adapter output:

\[
s_{band}=\operatorname{clamp}(s_{ui},0,100)/100\times0.15
\]

The render backends consume `s_band` directly. They must not divide by 100 again. For wipe transitions, `s_band` is the smoothstep half-width around the progress edge. Add a table-driven contract test at UI values 0, 1, 50, 100; expected band widths are 0, 0.0015, 0.075, 0.15. This avoids the documented 100× GPU softness mismatch.

## 5.3 One easing implementation contract

Canonical formulae for `t ∈ [0,1]`:

- linear: `t`
- ease-in: `t²`
- ease-out: `1-(1-t)²`
- ease-in-out: `3t² - 2t³` (smoothstep)
- ease-in-out-cubic: `4t³` for `t<0.5`, otherwise `1-(-2t+2)³/2`
- spring, only if the UI continues to offer it: `1 - cos(2.5πt)·exp(-4t)`

The panel currently exposes a Spring option in some shared controls while the documented core enum has only five values. Resolve this mismatch explicitly: either extend TS/Rust serialization/model enums and all shipped backends to support spring, or remove/disable the option. Never silently coerce an offered easing to linear or cross-dissolve.

Remove duplicated easing laws. Runtime evaluation should use the canonical Rust evaluator; the TS implementation used for overlap previews/editor-time calculations must match via table-driven parity fixtures at `0`, `0.25`, `0.5`, `0.75`, and `1`. In particular, smoothstep gives `0.15625` at `t=0.25`, unlike quadratic ease-in-out’s `0.125`.

## 5.4 Transition shape parity defects

Implement the documented specific corrections:

1. **Circle/iris radius:** use one aspect-corrected maximum radius that reaches the farthest frame corner at `p=1`; derive the same normalized distance in CPU and WGSL. Remove CPU `p*0.71`, WGSL `p*0.70710678`, and GLSL `p*maxR` as separate laws.
2. **Clock wipe:** add the missing π angle offset in CPU so the sweep starts at 12 o’clock like the native shader path.
3. **Page peel/page turn:** CPU currently uses a corner triangle/fake shadow while WGSL/GLSL use a vertical-fold model. Port one well-defined geometry/occlusion/shadow model to CPU or explicitly mark CPU unsupported and refuse CPU fallback for that transition. Do not knowingly ship two different transitions under the same kind.
4. **Dip to white:** honor `dipColor` consistently; map the control to RGB and use it in every backend instead of hard-coded white.
5. **Rust encoder:** filter structural keys and emit color channel fields consistently.
6. **Unknown kind:** do not turn an unknown transition into a visually wrong cross-dissolve. Return a typed unsupported-kind result; hold last complete frame and log a single actionable error containing transition ID, kind, frame identity and renderer path. Project loading should remain resilient.
7. **Missing BETWEEN clip:** replace graph-builder panic with `Result<_, RenderGraphBuildError>` containing transition ID, missing outgoing/incoming clip IDs and revision. The preview may hold the last frame and report an error; it must not crash the render worker.
8. **Placement `IN`:** expose and serialize `IN` if supported by the data model. A single-edge transition should not always be rewritten to `OUT`; the user’s chosen IN/OUT placement must determine the interval and black-side composition.
9. **Duration clamping:** the panel must call the canonical `clampTransitionDuration` / Rust equivalent rather than maintaining a duplicate BETWEEN formula. Unit-test center/start/end and IN/OUT intervals, handle availability, shortened duration and 0.5 ms boundary behavior.
10. **CPU dissolve color space:** GPU sampling/render targets use the sRGB format contract, while the reported CPU cross-dissolve linearly interpolates byte values. Make CPU dissolve operate in the same color space as GPU (linearize, interpolate, re-encode) or make the GPU deliberately match CPU; select one documented behavior and pin it with pixel fixtures. Do not leave a backend-specific color result.

The preview-pipeline report records that a BETWEEN transition with a missing pair can panic the graph builder and unknown kinds fall back to cross-dissolve; these are correctness defects, not mere diagnostics.

# 6. Effect controls, canonical params, keyframes and command routing

## 6.1 Coalesce effect slider updates without dropping the final value

**Primary files**
- `apps/editor-ui/src/features/editor/panels/effect-controls-panel.tsx`
- `apps/editor-ui/src/features/editor/engine/commands.ts`
- `apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts`
- `apps/editor-ui/src/features/editor/player/effect-drag.ts`
- `apps/editor-ui/src/features/editor/player/native-preview-revision.ts`

The effect slider currently dispatches synchronously for every Radix `onValueChange`; clip `PropertyRow` changes are already rAF-coalesced. This can trigger repeated reducer/subscriber cascades. Store the latest slider values locally for immediate thumb feedback, issue at most one state command per animation frame, and synchronously flush the final pending value in `onValueCommit`/pointer-up before ending the gesture batch. Cancel scheduled rAF callbacks on unmount, but flush the last committed value first. Keep `beginEffectDrag`/`endEffectDrag` so a gesture creates one undo entry and the existing trailing full-quality refresh occurs once after release.

```ts
// Illustrative controller logic; adapt to the panel's existing hooks and cleanup.
const pending = useRef<{ key: string; value: unknown } | null>(null);
const raf = useRef<number | null>(null);

function queueParamChange(key: string, value: unknown) {
  setDraftValue(key, value);               // instant controlled UI
  pending.current = { key, value };        // latest value wins within a frame
  if (raf.current !== null) return;
  raf.current = requestAnimationFrame(() => {
    raf.current = null;
    const last = pending.current;
    pending.current = null;
    if (last) commitThroughDispatchFacade(last.key, last.value);
  });
}

function flushParamChange() {
  if (raf.current !== null) cancelAnimationFrame(raf.current);
  raf.current = null;
  const last = pending.current;
  pending.current = null;
  if (last) commitThroughDispatchFacade(last.key, last.value);
}
```

This is a design sample, not a drop-in replacement: the implementation must support changes to multiple controls inside a single animation frame, so the real pending collection should be keyed by `(clipId,effectId,paramKey)` rather than one single `pending` slot.

## 6.2 Stable effect IDs

Replace `id: `${effect.kind}_${Date.now()}`` in apply/create paths with one shared collision-resistant ID function, e.g. `effect_${crypto.randomUUID()}` with an injectable ID factory for deterministic tests. All effects must have stable IDs across keyframe creation, removal, reordering, undo/redo, snapshot serialization and export. Test two creates within the same mocked millisecond and cloned effect IDs.

## 6.3 Canonical effect parameter and keyframe paths

The native effect contract says browser-space values are normalized exactly once into `EffectParams` factor space (1.0 = identity); both CPU and GPU renderers consume that canonical structure. Preserve that contract.

Use `effect.{effectId}.{paramPath}` for tracks. The keyframe evaluator currently builds `effect.{id}.{prop_name}` from a flattened name while Lumetri UI writes nested paths such as `basicCorrection.whiteBalance.temperature`. Add one canonical path resolver that supports dotted paths end-to-end; do not strip nested parents or flatten to a short leaf name that can collide with another module’s `temperature`.

Test:
- nested object writes and values through panel → TS command → Rust command → Rust evaluator;
- keyframe at local clip time, including clip `display.from` offset and half-frame epsilon;
- undo/redo restores both params and corresponding keyframe tracks;
- numeric finite validation and documented defaults;
- bypass via `__muted` and `enabled !== false` consistency;
- audio effect keyframes redirected to the paired audible clip only when the documented source/window match holds.

## 6.4 Default and capability contracts

The audit reports `repeatEdgePixels` default disagreement across the Gaussian Blur panel fallback, effect catalogue and Rust mapping; choose one canonical default (`true` per the registry unless product intent says otherwise), update all defaults/migration paths, and test it. Never let “missing” mean false in the UI but true in Rust.

Do not treat catalogue counts as implementation proof: the audit reports 122 video effects, 105 Rust-adopted kinds and 23 browser-GPU-capable kinds, while `executionProfile` is metadata only. Maintain a testable capability manifest with explicit per-kind flags: `nativeCpu`, `nativeGpu`, `keyframes`, `mask`, `audioOnly`, and the policy for unsupported fallback. Generate or compare TS and Rust manifests in tests. Do not automatically run the declared CSS/WebGL fallback chain until that chain is actually implemented and verified; wrong fallback pixels are worse than an explicit unsupported result.

Remove or repair the CSS Lumetri fallback’s hard-coded `sepia(0.3) saturate(1.1)` for empty params. Empty/missing params must resolve to the canonical neutral defaults, not a non-neutral sepia look.

# 7. Color grading correctness

**Primary files to verify in current tree**
- `apps/editor-ui/src/features/editor/panels/lumetri-color-panel.tsx`
- `apps/editor-ui/src/features/editor/engine/property-registry.ts`
- color grading engine/shader modules used by the actual UI path
- `rust/export/crates/renderer/src/lumetri.rs`
- `rust/export/crates/gpu/src/executor.rs` / shader grading modules
- `apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts`

Fix all four reported functional issues:

1. `ColorGradingEngine` must execute the Curves pass at the documented position in the grading order. Keep master RGB curves then per-channel curves and pin order with one-pixel/gradient fixtures. The audit reports that CPU Lumetri orders white balance, exposure/contrast, saturation, RGB curves; the GPU must match the chosen canonical order.
2. Set the HSL secondary pass `u_feather` uniform from the canonical qualifier field at every draw. Read the actual shader declaration and parameter unit, normalize once at the adapter, and assert the expected uniform is present; never silently leave an unbound/default uniform.
3. Eyedropper color writes must use `dispatchEditorCommand`/the shared dispatch facade, not direct `engineStore.dispatch`, so native authority sees the change.
4. Side-by-side comparison must show original on one side and graded on the other using the same source frame and a common divider coordinate; it must not draw the graded frame on both sides.

Keep the source-scope distinction: the panel audit’s UI-layer defects should be fixed in the component/engine that is actually mounted. Do not resurrect orphaned workspace components merely because their names resemble the intended feature. Either route the feature to the live implementation with tests or label/remove dead code in a separate, deliberate cleanup.

# 8. GPU readback, cache reuse and resource bounds

**Primary files**
- `rust/export/crates/gpu/src/executor.rs`
- `rust/export/crates/gpu/src/texture.rs`
- `rust/export/crates/gpu/src/pipeline_cache.rs`
- `rust/export/crates/gpu/src/buffer_pool.rs`
- `rust/export/crates/renderer/src/lib.rs`
- `rust/export/crates/decoder/src/lib.rs`
- `rust/export/crates/decoder/src/streaming.rs`
- `apps/desktop/src-tauri/src/preview_pipeline.rs`
- `apps/desktop/src-tauri/src/preview_sink.rs`

The reported GPU readback does a fresh buffer allocation plus `device.poll(Maintain::Wait)` and synchronous channel receive per frame. This is a hard CPU/GPU synchronization point. The current executor also creates per-node uniform buffers and bind groups each frame, recomputes graph topological order each frame, and stores texture/pipeline/buffer cache objects that the report found are not actually read by the executor.

Required changes:

1. **Use real caches or delete dead ones.** Wire the existing pipeline cache into pipeline creation and the buffer pool into short-lived uniform/readback allocations, or remove duplicate unused cache types. Do not leave a cache-shaped object in the executor that does no work.
2. **Reuse render targets safely.** Add graph liveness/last-consumer calculation and a texture pool keyed by dimensions/format/usage. A scratch texture can be reused only after its final graph consumer finishes. Do not reuse the Media texture or `last_good_media` storage while a later node still references it.
3. **Cache topological order only when safe.** Use a graph topology signature that excludes time-varying pixel values but includes node types/edges/transition topology. Invalidate on graph topology change. Keep validation; do not cache away correctness validation or use a stale order for a different graph.
4. **Replace fixed-count cache eviction with byte-budgeted LRU.** The current frame cache is FIFO and the decoder memo cache evicts by lowest frame index, which is inefficient for looping/seeking. Track `last_used_sequence` or monotonic access order; evict least-recently-used entries until both entry count and byte budget satisfy the cap. Include pixel bytes and attached PNG bytes in the budget.
5. **Bound `last_good_media`.** LRU/byte budget plus explicit invalidation on source/provider/dimension/device changes.
6. **Readback ring.** Implement a small, fixed-size (start with three slots) readback ring if the renderer interface can expose pending GPU completion without forcing a synchronous CPU wait. Each slot has `Free → CopySubmitted → Mapping → Ready → Consumed` state, the captured frame identity, row pitch, dimensions and byte count. Never reuse a slot before the map callback/completion and consumer release. Poll the device without `Maintain::Wait`; queue/callback readiness returns to the delivery scheduler. When the ring is full, coalesce/droppable *superseded* frame readbacks under newest-wins policy; never overwrite a buffer that is mapped or being read. If the current synchronous public renderer API makes this impossible, refactor it to return a typed `RenderedFramePendingReadback`/completion handle and adapt the delivery worker as one coordinated interface change—do not bolt asynchronous mapping on with a blocking `.recv()` hidden in another helper.
7. **Preserve a bounded fallback.** The SharedBuffer path remains the preferred path. Existing fallback behavior—three consecutive SharedBuffer failures latches PNG/base64 with the ~66 ms/15 FPS cap and periodic reprobe—must remain deterministic. Do not just remove the fallback cap or force all frames through PNG. Validate byte lengths, row pitch and output dimensions before posting shared frames.
8. **Do not wire the placeholder Rayon renderer.** The audit says `renderer/src/parallel.rs` is unreferenced and its `composite_blend` is a placeholder. Activating it would introduce incorrect compositing, not a safe speedup.

Readback correctness tests must cover row padding (e.g. widths whose `4W` is not divisible by 256), map completion/cancel, ring-full coalescing, no double slot reuse, generation/revision propagation, buffer resize and device loss. These tests validate output/state behavior; they must not scrape or assert the diagnostic log registry.

# 9. Main-thread responsiveness and live edit path

**Primary files**
- `apps/editor-ui/src/features/editor/player/native-preview-revision.ts`
- `apps/editor-ui/src/features/editor/player/native-preview-scrub.ts`
- `apps/editor-ui/src/features/editor/player/live-playhead.ts`
- `apps/editor-ui/src/features/editor/scene/native-preview-surface.tsx`
- `apps/editor-ui/src/features/editor/bridge/native-preview-shared.ts` (use the current actual path)
- `apps/editor-ui/src/features/editor/panels/effect-controls-panel.tsx`
- the selector/subscription and caption overlay code shown by current traces

Maintain the current architecture: one native render request in flight for interactive scrub/edit, intermediate requests newest-wins, drag preview throttled around 33 ms, trailing full-quality refresh around 120 ms, and no browser WebGL effects in the native monitor. These values are deliberate because measured interactive render time was reported around 19–32 ms per drag frame. The effect-control path should stop flooding state dispatches; do not increase the render request frequency above measured capacity.

For main-thread work, fix only measured live call sites: avoid broad re-render fan-out for a playhead value that does not affect a selector; memoize selectors with correct equality; keep canvas painting on the shared-buffer/rAF path; avoid synchronous 2D canvas baking for every word/selection if the trace identifies it as a long-task source. Do not throttle the playback anchor or change transport authority as a guessed fix. Existing rAF clock and native anchor are authoritative; store writes are the reconciliation surface, not the transport clock.

The canvas bridge’s newest-only one-frame buffer is intentional. `arrived=496`, `presented=110`, `coalesced=386`, `errors=0` would mean about 77.8% of arrivals were superseded before presentation, not necessarily that 77.8% of visible frames failed. Counters must be interpreted per interval and in relation to ring publication, delivery takes, render time and display refresh. Do not “fix” this by queueing every frame; that would increase latency.

# 10. Command facade and state authority

**Primary files**
- `apps/editor-ui/src/features/editor/bridge/dispatch-facade.ts`
- `apps/editor-ui/src/features/editor/bridge/native-content-driver.ts`
- `apps/editor-ui/src/features/editor/engine/commands.ts`
- `apps/editor-ui/src/features/editor/engine/engine-provider.tsx`
- `apps/editor-ui/src/features/editor/panels/lumetri-color-panel.tsx`
- `apps/editor-ui/src/features/editor/timeline/silence-apply.ts`
- the specific current-tree files found by searching direct `engineStore.dispatch` calls

Desktop native authority means a render-affecting edit must be represented in the Rust store, which produces a project revision and causes native snapshot/re-render work. A TS-only mutation can make the UI appear changed while the native Program Monitor continues rendering old state.

Enforce this through an architectural test that scans only production editor sources for direct `engineStore.dispatch(...)` and permits it only in the dispatch facade, store/bridge internals and documented UI-only state helpers. For every detected exception, route a render-affecting command through `dispatchEditorCommand(s)` and use the ordered batch for operations where command order matters. The audit specifically called out Auto Cut Silence and the Lumetri eyedropper; the later native report describes a dispatch-facade refactor that may already have repaired several files, so check current HEAD before modifying them.

Test both modes:
- browser/mirror mode: commands still update local state without trying to call Tauri;
- desktop/native-authority mode: local optimistic state updates synchronously, native command accepted, native revision arrives, optimistic state reconciles; render-affecting decline surfaces an error and cannot leave the mirror permanently divergent;
- batches preserve command order and rollback on native decline;
- one user gesture creates one undo item; selection/playhead UI-only mutations do not create timeline history.

# 11. Timeline/panel defects from the panel audit

These are separate from the live preview worker, but they are confirmed editor defects in the audited tree and should be included in the same coordinated patch set if they remain active. They should not be used as explanations for the native frame freeze unless the failing reproduction exercises them.

## 11.1 Timeline math and interaction

- **Zoom Fit is 10× too far out.** `pixelsPerSecond = zoom × 100`. For usable timeline width `W_px` and duration `D_s`, set `zoom = W_px / (100 × D_s)`. If the current target is 2000 px, `zoom = 20 / D_s`, not `2 / D_s`. Test the resulting total clip span against the target width and viewport limits.
- **Hand tool pan is inert.** It mutates `ui.scrollX`, but no render consumer uses it. Route pan gestures to the actual timeline viewport scroll offset (and existing scroll-sync store), or make `scrollX` the authoritative source read by the viewport. Never maintain a write-only scroll value.
- **Locked tracks are not enforced during clip drags.** Enforce in the interaction layer *and* reducer/command validation so drag, trim, move, transition edit, paste/drop and AI commands cannot bypass the lock. Test every mutation family against a locked track.
- **Transition resizing creates many undo entries.** Wrap pointer gesture in one edit batch; coalesce updates while dragging; flush final duration on pointer-up. The history result must be one undo/redo item per gesture.
- **Add/Delete track modals are unbatched.** Use an ordered batch for all dependent track operations. N adds become one history item; deletion of a track and dependent clips/automation becomes one atomic item.
- **Ruler/playhead layering and height.** Share `RULER_HEIGHT`; when the ruler is hidden/collapsed, the playhead header must track the same geometry; correct z-order so the playhead head does not get painted under the ruler.
- **Timeline Fit, scroll, and overlays:** test horizontal/vertical scroll isolation, zoom-anchor preservation, auto-follow, and the hand tool at min/max zoom.
- **`pairedTrackId` is write-only:** either wire a real documented consumer or remove it. Do not manufacture behavior from an unused field.
- **Invalid Tailwind cursor string:** the audit says actual cursor is currently applied inline. Keep that as a cleanup-only issue unless the inline path is broken; do not spend preview work on a cosmetic class that is not used.

## 11.2 Explicitly missing timeline features (scope separately within this plan)

The audit also identifies absent functionality: marquee selection, clip fade handles/fade rendering, marker snapping and the `M` shortcut. These are not regressions in the native preview pipeline; they are feature gaps. Include them only if the implementation ticket is meant to deliver the complete audited editor surface. For each, define the model and command semantics before UI work:

- Marquee: screen-space rectangle → timeline-space bounds, selectable clip rectangles, modifier semantics, locked/hidden track behavior, deterministic selection order.
- Fade handles: canonical `fadeInMs`/`fadeOutMs` or the actual project model, clamped by clip display duration and source handles; CPU/GPU/render snapshot parity; audio/video separation.
- Marker snapping: marker time becomes a snap candidate alongside clip edges/playhead; use the same tolerance in timeline pixels and convert via `ms = px / pixelsPerMs`. Mount and test `M` key only when focus is not in a text input.

Do not silently present those feature gaps as fixes to the native preview issue. The manual plan must include separate acceptance items if they are included in scope.

# 12. Asset and project scoping

The panel report includes a waveform asset-path error where a path appears to belong to another project. Treat this as an asset-resolution correctness issue, not evidence of a video decoder defect by itself.

Resolve project media through stable asset identity/content hash plus project-visible registration. Before creating a provider, verify that the selected clip’s asset reference resolves within the snapshot/project scope and to the expected source. Do not use a stale path from another project just because the path string exists. If resolution fails, emit an explicit `AssetNotFoundInProject`/`AssetPathMismatch` error with clip ID, asset ID, project ID/revision and path identity redacted as appropriate; do not decode an unrelated file. Add import/open-project tests and an audio-waveform test using the same physical media file registered in two projects with distinct asset records.

# 13. Automated test plan (functional tests only)

No auto-captured diagnostics tests, no log scraping tests, no manual tests disguised as unit tests. Tests assert return values, state transitions, frame bytes, pixel values, command payloads and resource lifecycle.

## 13.1 Rust unit/integration tests

**Decoder/provider**
- `try_get_frame(None)` increments underrun and never records hard decode failure.
- `try_get_frame` returns promptly under a blocked/slow decode worker lock (bounded timeout used only as a liveness assertion, not as a performance benchmark).
- `prime_for` is non-consuming and does not advance/drop the next live frame.
- invalid dimensions, short/long RGBA buffers and cancelled decode produce distinct typed outcomes.
- same-source overlapping transition clips have distinct cursors and exact local source timestamps.
- cursor capacity overflow is deterministic and does not corrupt another clip’s timestamp.
- seek/play/pause generation change prevents old provider output from overwriting the new era.

**Cache/worker**
- `live_cache_insert` performs currentness test and insert atomically; revision changes cannot insert stale pixels.
- production deadlock regression continues to pass.
- hard fetch failure, live underrun, black-scene signal, stale revision and cancellation each take the expected branch and preserve the last complete frame.
- superseded-but-current-generation completed frames can publish; a newer ring frame replaces them without permanent starvation.
- frame key includes frame index, output dimensions, raster dimensions and revision invalidation.
- byte-budget LRU evicts correct least-recently-used entries; looping/rewind reuses recently accessed frames; PNG bytes count toward budget.

**Evaluation/render graph**
- clip display intervals are half-open; transition presentation windows honor IN/OUT/BETWEEN and start/end/center.
- transition handle and duration clamping returns correct values with empty/short handles and playback-rate floors.
- missing transition pair returns typed error, not panic.
- unknown kind returns unsupported result, not a different visual transition.
- provider key in evaluated clip maps to the exact graph Media node provider and local time.

**Transition pixels/params**
- table-driven ease values at 0/.25/.5/.75/1.
- softness conversion 0/1/50/100 → 0/0.0015/0.075/0.15.
- direction select string → defined stable option index.
- dipColor conversion preserves RGB in canonical range.
- circle reaches each canvas corner at progress 1 and matches CPU/GPU within tolerance.
- clock wipe starts at 12 o’clock.
- CPU/GPU wipe direction polarity and softness agree at representative pixels.
- page peel/page turn CPU and GPU use the declared same geometry or CPU reports unsupported.
- structural fields never appear in shader uniforms.
- linear-light dissolve CPU/GPU pixel fixtures match within defined quantization tolerance.

**GPU resource lifecycle**
- texture pool never reuses a target before the graph’s last consumer.
- readback ring cannot reuse in-flight/mapped slots, propagates identity, handles resize/device loss and does not block the caller on a synchronous receive.
- row-pitch/padded buffer math is correct for aligned and unaligned widths.
- ring saturation only coalesces safely superseded frames; current complete frame remains presentable.

## 13.2 TypeScript unit/integration tests

**Panel and keyframes**
- multi-control updates coalesce by key and final pending values flush before gesture close;
- unmount cancels rAF without losing committed final value;
- rapid repeated effect creation does not collide;
- nested Lumetri dotted paths round-trip panel → property registry → Rust serialized command/snapshot fixture → evaluator path;
- Gaussian repeat-edge default is identical in UI/registry/native defaults;
- empty Lumetri params produce neutral fallback values, not sepia.

**Dispatch authority**
- render-affecting command uses facade and reaches native router in native-authority mode;
- UI-only commands remain local as declared;
- native decline triggers reconciliation/error;
- ordered multi-command batches preserve dependencies and rollback;
- a static architecture test disallows new direct production `engineStore.dispatch` outside allow-listed internals.

**Grading and transitions**
- Curve pass order, HSL feather adapter values, split compare original-vs-graded, eyedropper through facade;
- canonical transition parameter encoder drops structural keys, maps uniform names, validates finite numbers and preserves color channels;
- UI `IN` placement serializes/loads and computes interval correctly;
- one drag gesture produces one undo entry.

**Timeline**
- Fit math reaches target width within one pixel or the defined integer rounding tolerance;
- hand tool changes actual viewport scroll position;
- locked tracks reject all mutation types;
- track add/delete and transition resize batch into one undo item;
- marker snapping threshold and M shortcut focus behavior;
- marquee/fade behavior tests only if those missing features are included in this deliverable.

## 13.3 Test commands

Use the repository’s current workspace/package scripts; do not invent a new test runner. Run the targeted Rust crate tests and TypeScript unit tests above, followed by the existing full typecheck/lint/test commands used by the repository. For GPU tests, use deterministic CPU/pixel fixtures as the required baseline and run adapter-backed tests where a compatible adapter exists; adapter absence must skip with an explicit reason, not pass by silently not executing assertions. No test should scrape terminal/console diagnostic strings.

# 14. Existing runtime logs and one final manual acceptance pass

Do not build a parallel diagnostics subsystem. Keep the existing correlated preview diagnostics and use them only in the final manual acceptance pass. For every sampled failure the same tuple should be traceable across clock/scheduler, render, ring, delivery and sink:

`frame_index, transport_sequence, generation, revision, target_time_ms`.

## 14.1 Required manual scenarios

1. **Plain single clip:** play, pause, scrub, step one frame, loop, reach tail, repeat after reopening the project.
2. **Cold first play:** hit Play immediately after opening; confirm preroll is bounded and that the first completed frame reaches the sink.
3. **Same-source transition:** two clips from one media file with different trim/time-remap settings; scrub across each transition boundary and play continuously.
4. **Decode underrun and recovery:** use a large/slow source and seek during playback; verify temporary underruns hold the last complete image, not black, and recover when a frame arrives.
5. **Edit while paused:** drag brightness, Gaussian blur, Lumetri nested temperature, HSL qualifier, and a transition’s softness/direction; verify interactive update and trailing full-quality update.
6. **Edit while playing:** issue effect/transition edits during playback; verify no stale-generation frame appears and no hard fetch failure is fabricated from a not-ready frame.
7. **GPU path and forced CPU path:** compare transition/effect fixtures with `OCTAVIUS_PREVIEW_BACKEND=cpu` and automatic GPU selection. Pixel-perfect or tolerance criteria must follow the declared backend contract; unknown/unsupported effects must be explicit rather than silently wrong.
8. **SharedBuffer fallback:** inspect existing sink counters only; verify fallback is entered after the configured failures, PNG frames remain correctly oriented and appropriately throttled, and shared delivery is reprobed.
9. **Resize / preview dimensions:** resize the Program Monitor, test non-256-aligned widths and full/half raster, then scrub again to ensure old dimensions are not cached/reused.
10. **Project switch/open:** open project A, then B using reused media paths; verify no provider or waveform resolves to the wrong project asset.
11. **Transition error fixtures:** load one intentionally malformed missing-pair transition and one unknown transition kind in a disposable project; the editor must remain alive, hold the last complete frame, and show actionable error details.
12. **Timeline acceptance:** verify Fit, hand pan, locked-track operations and one-undo-per-gesture; if marquee/fades/marker snapping are included, exercise their separate acceptance cases.

## 14.2 Reading the existing counters correctly

- `render_requests` rising while `ring_published` is flat means the render stage is not completing/publishing, or is deliberately holding due a failure gate; inspect active stage and render outcome.
- Both render requests and ring publication flat means the worker/scheduler did not receive work, is parked, or did not wake.
- Ring publication rising while delivery takes are flat means backpressure/wakeup problem in the ring/delivery worker.
- Delivery takes rising with `sink_shared_ok` flat and `sink_shared_err` rising indicates SharedBuffer post failure; PNG counters and sticky fallback state decide whether fallback took over.
- Shared `arrived - presented = coalesced` is expected under newest-wins when arrival outpaces display refresh. Check arrival/presentation rates over the same interval, not lifetime totals.
- `live_underruns` rising with hard fetch failures flat is a normal transient decoder readiness issue; it should hold the frame and later recover.
- hard fetch failures rising for a `try_get_frame()` miss means the decode contract is still incorrectly classified.
- a frame identity mismatch at any boundary means cache/ring/sink must reject the inconsistent record and emit one contextual error; it must never silently relabel old pixels with the new identity.
- render time greater than `1000/F` means the requested cadence is not sustainable at that raster/backend. The governor should step down by its documented hysteresis; it should not accumulate a queue of old frames.

## 14.3 Log fields required to identify a remaining defect

Prefer the already-existing structured fields and add only missing fields at the failure site, not periodic extra pollers: `frame_index`, `transport_sequence`, `generation`, `revision`, `target_time_ms`, `clip_id`, `transition_id` if applicable, `provider_key` (safe/redacted form), `source_time_ms`, `stage`, `path=cpu|gpu`, requested/output/raster dimensions, elapsed microseconds, typed outcome (`NotReady`, `Cancelled`, `Failed`, `Stale`, `Unsupported`, `Published`), and sink route (`shared`, `png`). Error events should carry one stable code and enough identity to correlate with the existing registry. Do not log media secrets or entire project payloads.

# 15. Known work deliberately not mixed into the live preview fix

- The audit also mentions export pipeline parity problems (the native export/SceneIR/CanvasRenderer history in the wider project context). Export has a different frame orchestration and audio/muxing lifecycle. It should receive its own acceptance matrix; do not claim that fixing the live preview fixes export effects, text, captions or audio.
- Browser WebGL transition/effect code reported as unmounted in the shipping desktop should be treated as a parity reference or explicitly retired; do not mistake its bug for the direct cause of pixels missing from the Rust Program Monitor. If browser mode remains supported, include contract tests for its reference shaders.
- The full motion-graphics, AI, rotoscope and export panels include independent correctness gaps beyond the preview-panel findings. Do not patch orphaned modules just because the audit lists them; identify the actual mounted producer/consumer path first. Rotocoping-specific reported gaps (matte quality/version invalidation/validator wiring) should be a separate rotoscope work package unless a failing preview uses rotoscope.

# 16. Definition of done

Implementation is done only when all applicable items are true:

- Live misses cannot become hard decode failures.
- The last complete frame survives live underrun, hard fetch error, stale snapshot and malformed transition; no incomplete composite is posted.
- Same-source transition clips resolve distinct source windows and exact provider keys.
- Generation/revision identity is consistent across render, cache, ring and sink.
- Transition parameter units, control names, color channels, easing, placement, duration and shape math use the one canonical contract.
- CPU/GPU transition fixtures agree within the defined byte/float tolerance; unsupported kinds never disguise themselves as another transition.
- Nested effect keyframes round-trip; effect slider updates are coalesced with final value flushed; IDs are collision-resistant; defaults agree across layers.
- Lumetri Curves/HSL feather/eyedropper/split-comparison defects are fixed in the actually mounted path.
- Native command authority cannot be bypassed for render-affecting edits.
- Cache/readback memory is byte-bounded and resource reuse has lifecycle tests; the dead placeholder parallel renderer is not activated.
- Applicable Rust and TypeScript functional tests pass; typecheck/lint/build pass.
- The single final manual pass produces enough correlated existing logs to classify any remaining discrepancy as scheduling, decoding, evaluation, rendering, publication, delivery, sink, or display rather than “preview broken”.

The final result is not “we added more logs”. It is that every outcome has one declared meaning, every render-affecting value follows one path, every backend shares the same math, every retained resource has a bound, and the remaining failures—if any—are classifiable from one frame identity across the pipeline.
