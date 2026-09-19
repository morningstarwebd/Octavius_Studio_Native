# PARITY REPORT — web (reference) vs native (implementation under test)

Generated: 2026-09-17 · Updated: 2026-09-18 (GATE 1 surfaces wired; GATE 2 protocol added;
scene render parity **PASS for identity transforms**, transform cases **BLOCKED (D-29)**) ·
Harness: `verify/parity/` · Step 14 **not started** (held pending this report)

## How this was measured

One neutral `{type, payload}` edit sequence (`sequence.json`, 24 actions) is replayed through
**both** engines and the resulting project JSON is diffed:

- **Web**: `apps/editor-ui/src/features/editor/engine/engine-core.ts` — the real reducer,
  via `EngineStoreClass`, run headlessly with `tsx`.
- **Native**: `octavius_app::dispatch::Store` (Rust).

This is possible because `EditorCommand` is `#[serde(tag="type",content="payload")]` with
SCREAMING_SNAKE variants — byte-identical to the TS action objects. All 24 actions
deserialized and dispatched on the native side without error, which itself confirms the
command wire format matches.

Random ids (uuid v4 in Rust, nanoid in TS) are generated at init and by SPLIT/TRANSITION,
so a raw byte diff is meaningless. Ids are canonicalised **by path**, so graph shape and
every deterministic value still compare exactly while deliberate randomness is absorbed.
Sequence-supplied ids (`c1/c2/a1/e1/k1/k2`) are short and deliberately not id-like, so they
are genuinely compared.

Reproduce:
```bash
cd rust/engine && PARITY_DIR='D:\Octavius_Studio_Native\verify\parity' cargo test -p octavius-app --test parity_replay
cd apps/editor-ui && PARITY_DIR='D:\Octavius_Studio_Native\verify\parity' ./node_modules/.bin/tsx ../../verify/parity/replay-web.ts
cd verify/parity && PARITY_DIR='D:\Octavius_Studio_Native\verify\parity' node diff.mjs
```

Scene render parity (native `render_monitor` vs web golden CanvasRenderer):
```bash
cd rust/engine && PARITY_DIR='D:\Octavius_Studio_Native\verify\parity' cargo test -p octavius-playback --test scene_parity
cd apps/editor-ui && node ../../verify/parity/capture-scene.mjs
cd verify/parity && PARITY_DIR='D:\Octavius_Studio_Native\verify\parity' node scene-diff.mjs
```
Requires Edge (`C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe`) and
`playwright`/`esbuild` from the isolated workspace (`~/.workbuddy-ai/binaries/node/workspace`).
A missing Edge makes `capture-scene.mjs` print `SKIP` and exit 0.

## Result

| Feature | Web | Native | Difference |
|---|---|---|---|
| Clip CRUD (add) | PASS | PASS | None |
| Timeline positioning (move) | PASS | PASS | None |
| Trim (edge, non-ripple) | PASS | PASS | None |
| Trim (edge, ripple) | PASS | PASS | None |
| Split | PASS | PASS | None (4 clips both sides) |
| Transforms / opacity | PASS | PASS | None (`x:10`, `opacity:0.5` both) |
| Effects (apply/update/toggle) | PASS | PASS | None (1 applied effect both) |
| Transitions | PASS | PASS | None (1 transition both) |
| Keyframes | PASS | PASS | None (`c2.opacity` k1/k2 both) |
| Playhead / marks / selection | PASS | PASS | None (1500, in 500, out 4000, sel `["c2"]`) |
| Canvas / fps | PASS | PASS | None (1920×1080 @ 24 both) |
| Undo / redo | PASS | PASS | None |
| Clip label | PASS | PASS | None |
| **Semantic verdict** | — | **PASS** | **0 value differences** |

## GATE 2 — native preview & transport: protocol ready, NOT RUN (added 2026-09-18)

GATE 1 wired two native surfaces into the shell. **Nothing in this report covers them**, and
none of it can be scored from here — they need a WebView, a GPU, a real audio device and real
pointer input. The protocol is `apps/desktop/MANUAL_TEST_CHECKLIST.md` §E. Status:

| Surface | Automated evidence | Manual status |
|---|---|---|
| Native transport — Rust clock owns the playhead | 41 contract tests (transport + driver): wiring, single-writer latch, no polling, camelCase args | **NOT RUN** |
| Native preview — stream (`octavius://preview-frame`) | 28 contract tests + 2 Rust payload tests | **NOT RUN** |
| Native preview — consumer (the raster that paints) | 15 contract tests, incl. inertness rendered with no `window` | **NOT RUN** |
| Native preview — the toggle | 17 contract tests | **NOT RUN** |
| Native preview — on-demand scrub (`octavius_render_frame`) | 16 contract tests | **NOT RUN** |

What the automated tests **cannot** say, and therefore what the manual run is for:

- that the native frame's **content** matches the web render at the same timecode (E10) — the
  only real parity question, and the one this report exists to answer;
- that the control is genuinely **absent in a browser** (E2). The contract tests prove it
  renders nothing with no `window` at all, which is stricter than a browser but is not one;
- that pausing and scrubbing **feel** right (E5–E8). Coalescing deliberately drops intermediate
  positions, and only a human can say whether that reads as responsive or as lag;
- that playback is smooth on real hardware (E12). Jitter is a two-clocks symptom that no
  headless test can produce.

**One expectation to set before the run.** The preview streams at a 640px longest edge
(`PREVIEW_LONGEST_EDGE`) and is upscaled to the monitor, so it is visibly **softer** than the
live tree. That is the streaming budget, not a parity defect — so a pixel-diff of the native
preview against the web preview is **not meaningful** until the I.4 low-copy path raises the
budget. Compare content and framing, not sharpness.

## Known difference (reported, not hidden)

**Byte-identical project JSON: 58 shape diffs → 2 (both intentional). RESOLVED 2026-09-18.**

The original measurement was 58 shape diffs: the native model serialised optional fields
explicitly (`null`, or `false` for default-false flags) where TS omits `undefined`. Plan N4's
acceptance is *identical* project JSON, so the native side was aligned to the TS writer by
adding `skip_serializing_if = "Option::is_none"` (and `skip_serializing_if = "is_false"` for
the default-false flags) to the fields the TS type declares `field?: T`:

`Clip`: `assetId, insertionIn, insertionOut, isMerged, isRotoscopeSubject, label, linkGroupId,
mergedClipData, metadata, rotoscopeMatteQuality, rotoscopeMatteSetId, rotoscopeMatteVersion,
rotoscopeSourceTrackId, sourceDuration, sourceFps`
`UiState`: `activeTrackId, rotoscopePanelPosition, audioGraphPanelPosition`
`GlobalGradingState`: `params` now defaults to `{}` (TS initialises it to `{}`).

The fix is deliberately **field-selective**: fields the TS type declares as `T | null` (e.g.
`Transition.incomingClipId`, `UiState.markIn`) KEEP emitting `null`, because TS emits `null`
there — a blanket `skip_serializing_if` would have broken them. Deserialization is unaffected
(`#[serde(default)]` turns a missing key back into the default), so files written by either
editor still load in the other.

**Remaining 2 shape diffs — intentional, not defects:** `playerRef` and `sceneMoveableRef`.
TS's `Project` carries these as `unknown` runtime refs and serialises them as `null`
(engine-core.ts:60-61,605-606); the native model deliberately does **not** — they are
non-serializable runtime refs owned by the playback/wgpu layer (documented at `model.rs:845`).
Emitting `playerRef: null` from native would be mirroring a TS runtime leak, not project data,
so this divergence is kept. Byte-identity therefore holds for every field except these two
documented non-serializable refs. Re-measured by `verify/parity/diff.mjs`:
`verdict: PASS, diffCount: 0, shapeDiffCount: 2`.

## NOT RUN — requires a live GUI, real media, or hardware

These are **not** passes. They were not exercised, and I will not score them:

| Feature | Status | Why |
|---|---|---|
| Import / media metadata | NOT RUN | needs real media files + probe pipeline |
| Preview rendering (visual A/B) | NOT RUN | needs running GUI for screenshot comparison |
| Seeking / frame accuracy | NOT RUN | needs live playback |
| Scrubbing | NOT RUN | needs live playback |
| Thumbnails / filmstrip | NOT RUN | needs decode + GUI |
| Audio (device output, A/V sync) | NOT RUN | needs audio hardware |
| Drag / drop, ripple-delete UI | NOT RUN | needs real pointer input |
| Mask / text typography rendering | NOT RUN | needs render comparison |

## Media metadata — 6/6 PASS (duration unit fixed 2026-09-18)

Both engines probed the **same generated file** (`media/clip.mp4` — 320×240, 30fps, 2s,
H.264 + AAC). Web = `mediainfo.js` + the canonical mapper; native = ffprobe JSON.

| Field | Web | Native | Status |
|---|---|---|---|
| width | 320 | 320 | PASS |
| height | 240 | 240 | PASS |
| frame rate | 30 | 30 | PASS |
| sample rate | 44100 | 44100 | PASS |
| channels | 1 | 1 | PASS |
| **duration (ms)** | **2000** | **2000** | **PASS** |

**FIXED (GATE 3A.1, 2026-09-18) — re-verified end-to-end, not asserted.** The file is 2 seconds
long, so 2000 ms is correct and the web value was wrong by 1000×. Root cause: `media-info-mapper.ts`
took MediaInfo's `Duration` verbatim as milliseconds (`durationMs = exactValue(rawDuration)`), but
mediainfo.js returns it in **seconds** (raw `Duration: 2`). The web tests baked in the pass-through
assumption (`Duration: 12_345` → `durationMs.value === 12_345`), so they never exercised a real file
and never caught it — *the test agreed with the bug*.

Two things made this a one-line conversion rather than a schema change:

- **The native side was right**, and it was never bent to match the bug.
- **The mapper was the only violator.** `browser-probe.ts` already did `video.duration * 1000`, and
  both consumers read the field as milliseconds (`normalize.ts` rounds it; `upload-store.ts` divides
  by 1000 to get the seconds it stores). So there was no second place to change and no
  double-conversion risk.

Closure evidence: `probe-web.json` regenerated from the real file (`durationMs.value: 2000`),
`probe-diff.json` → **verdict PASS, 6/6 fields**. The mapper suite now pins the conversion in
6 regression tests — including the video- and audio-track fallback paths, where a conversion applied
to only the `General` branch would leave those 1000× wrong — and **all 6 fail against the pre-fix
mapper**, so the coverage is falsifiable rather than decorative.

## Render parity — PROVEN for identity transforms; transform cases BLOCKED (2026-09-18)

`verify/parity/scene-diff.mjs` runs four cases. Result: **`solid` PASS (MSE 0, 4096/4096
identical)**; `scaled`, `offset`, `opacity` are **BLOCKED by an oracle limitation (D-29)**, not by
a native defect. Overall status **PARTIAL**.

### The proven case
`solid` (a 64×64 solid-red image filling a 64×64 canvas): native `render_monitor` and the web
golden CanvasRenderer produce a **pixel-identical** frame (`[255,0,0,255]`, MSE 0).

The earlier FAIL (MSE 21675, every pixel differing) was **entirely a harness fixture bug**, not an
engine divergence:

- The fixture (`scene_parity.rs`) used a `colormatte` clip. The web *golden* path
  (`render-instruction-builder.ts`) `switch (clip.type)` handles only `video`, `image`, `text`,
  `caption` — there is **no `colormatte` case** — so the web side fell through and drew nothing
  while the native side correctly drew solid red.
- **Fix:** the shared scenes use **`image`** clips (`details.src = "parity-solid"`, 64×64). Both
  engines key media by `details.src` (native `clip_eval.rs:239`, web `compile-scene.ts:187`), so
  each side is handed the *same* solid-red image — native via a `SolidFrameProvider`, web via
  `resolveMedia` in `scene-harness.ts`.
- **Falsifiability checked, not assumed.** Mutating the web colour to blue makes the differ FAIL
  (MSE 43350); restoring red returns it to PASS.
- The native guard is retained: the test asserts each case's frame actually has the expected
  content, so empty frames cannot fake a match.

### D-29 — the web scene evaluator drops static transforms (BLOCKED, not a native defect)
The three transform cases cannot be scored against the web golden oracle, for a reason that is
**not** a native problem. The static value is correct all the way to the SceneIR node and is then
lost in evaluation:

| Stage | `scaleX` (case `scaled`) |
|---|---|
| snapshot clip (`snapshot.ts:114` copies verbatim) | **0.5** ✓ |
| compiled SceneIR node (`compile-scene.ts:203/511`) | **0.5** ✓ |
| **evaluated clip** (`evaluateSceneAtTime`) | **1** ✗ |
| native `render_monitor` | **0.5** ✓ (renders a 32×32 centre block) |

`evaluateTransform` (`preview-evaluation.ts:538/548`) reads `clip.transform.scaleX` directly, so
the clip it receives already has the defaulted value. Net effect: the web golden/export scene
evaluator renders a **static (non-keyframed)** transform as identity; native applies it.

**Classification:** this is a gap in the *verification oracle* inside the frozen web render path.
The native implementation is correct. Fixing the web path is out of scope (no native impact), so it
is **recorded, not fixed** (D-29). The harness marks these cases `BLOCKED` with the reason rather
than `FAIL`, so a real regression cannot hide behind it — a non-declared divergence still fails the
run.

Fixed alongside: `scene-diff.mjs` read `preview_scene.rgba` *before* checking it existed, so its
`SKIP` branch was unreachable and a missing capture crashed the differ. It now checks both inputs
first and SKIPs (never passes, never fails).

**Scope:** this proves *render* parity for identity-transform content. It does **not** replace GATE 2
— real media decode, live playback smoothness, audio-device output and the real-browser absence
check still need the manual run.

## Closed since first run

**Export correctness — PASS** (internally verified). `rust/engine/crates/octavius-playback/tests/export_parity.rs`
exports the parity project (the one proven state-identical to the web reducer's output) and
verifies the file that lands on disk with ffprobe:

| Property | Expected (from project) | Actual (ffprobe) |
|---|---|---|
| codec | h264 | h264 |
| dimensions | 1920×1080 (project canvas) | 1920×1080 |
| frame rate | 24 | 24.0 |
| duration | 151 frames @ 24fps = 6291.7ms | 6291.7ms |

Caveat, stated plainly: this verifies the native export is **internally correct** against the
project it came from. It is **not** a web-vs-native file comparison — the web export path
needs a browser and ffmpeg.wasm. A byte/pixel comparison of the two MP4s is still outstanding.

Requires `OCTAVIUS_FFMPEG` / `OCTAVIUS_FFPROBE` (ffmpeg is not on the Windows PATH the test
process inherits). When absent the test prints an explicit **SKIP** — never a pass.

## Prior evidence already on record

- `verify/parity-report.json` + `parity-verified.json` — **69 transition kinds PASS**
  (pixel MSE vs web preview, threshold 4). That covers transition *rendering*, which this
  harness only covers at state level.
- `cargo test --workspace` — **342 passed, 0 failed** (native tests, not parity evidence).

## WebGL multi-pass cost audit — Fix 5b (2026-09-19)

Fix 5 changed the WebGL preview from one pass per effect *kind* to one pass per
effect *instance* (matching `gpu::executor::render_effect_stack`, which already
did this on the native/export path). Fix 5b audits the four cost axes the
playback-lag report implicates, so the multi-pass change is not accepted blindly.
Audited by reading the render path, not by sampling:

| Axis | Finding | Evidence |
|---|---|---|
| Framebuffer reuse | **Reused.** A 2-deep ping-pong pool keyed on `(context, canvas size)` is allocated once and recycled every frame; regenerated only when the context or size changes, at which point the old generation is deleted. | `gpu-video-wrapper.tsx:3399` `getChainTargets`; cache invalidation + `deleteFramebuffer`/`deleteTexture` at `3407-3412` |
| Texture allocation churn | **None per frame.** The pass targets are allocated with the pool, not per frame. The video upload uses `texSubImage2D` after the first alloc (`texImage2D` only on `texAllocatedSizeRef` change). | `3913-3918`; `texAllocatedRef`/`texAllocatedSizeRef` at `3658`, reset at `3827` |
| Shader / program caching | **Compiled once.** A single program is created in `initWebGL`, which is a `useCallback(..., [])`; the render loop only calls `useProgram` and reads cached uniform locations. | `programRef.current = program` at `3779`; `useProgram` at `3957`; init deps `}, [])` |
| Unnecessary GPU readbacks | **None on the normal path.** The only `gl.readPixels` sits inside the `__reproducer` diagnostic capture, gated on `__reproducer.captureNextPreviewPost`. | `4065` inside the `reproducer` block; no readback in the pass loop |
| LUT upload | **Not a cost.** `u_inputLut` is a procedural id-map (`applyInputLut`, 12 log curves in-shader); `createLUTTexture` is dead code with zero call sites. No LUT texture is bound or uploaded. | `applyInputLut` at `1518`; `createLUTTexture` at `70` has no callers |

**Cost model, measured from the loop structure:** the chain issues
`passCount` full-screen draws and `passCount - 1` intermediate framebuffer
binds. With `passCount === 0` the single identity pass is unchanged from
before Fix 5, so an effect-free clip costs exactly what it always did. The
added cost is therefore strictly proportional to the *number of enabled
GPU-backed effect instances* — which is the number of passes the native/export
path already performs for the same stack, so preview and export now agree on
both the picture and the pass count.

**Not measured, and why:** wall-clock frame time against a real clip on real
hardware. This environment has no GUI or GPU, so any figure produced here would
be fabricated. The numbers this audit produces are structural (allocation
counts, pass counts, bind counts), which is what Fix 6's matrix needs as its
baseline; the wall-clock half is carried in the report's **NOT RUN** section
below.

## Next

1. Decide the byte-identical vs semantic-equality question above.
2. Close the NOT-RUN rows that can be automated (export file comparison via ffprobe is the
   cheapest; render parity can reuse `verify/engine-harness.ts`).
3. Only then start Step 14.
