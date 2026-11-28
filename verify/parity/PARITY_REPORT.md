# PARITY REPORT — web (reference) vs native (implementation under test)

Generated: 2026-09-17 · Updated: 2026-09-19 (Fix pass 1–7 complete; regression re-run;
execution proof added; **all parity harnesses independently re-run after the fixes**
— state PASS diffCount 0, scene solid PASS / 3 BLOCKED on D-29, export PASS. GATE 1 surfaces
wired; scene render parity **PASS for identity transforms**, transform cases **BLOCKED (D-29)**) ·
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

## GATE 2 — native preview & transport: protocol ready, NOT RUN (added 2026-09-18; scope amended 2026-09-26)

GATE 1 wired two native surfaces into the shell. **Nothing in this report covers them**, and
none of it can be scored from here — they need a WebView, a GPU, a real audio device and real
pointer input. The protocol is `docs/20_SUBSYSTEM_SPECS/integration/MANUAL_TEST_CHECKLIST.md` §E. Status:
| Surface | Automated evidence | Manual status |
|---|---|---|
| Native transport — Rust clock owns the playhead | 41 contract tests (transport + driver): wiring, single-writer latch, no polling, camelCase args | **NOT RUN** |
| Native preview — stream (`octavius://preview-frame`) | 28 contract tests + 2 Rust payload tests | **NOT RUN** |
| Native preview — consumer (the raster that paints) | 15 contract tests, incl. inertness rendered with no `window` | **NOT RUN** |
| Native preview — the toggle | 17 contract tests | **NOT RUN** |
| Native preview — on-demand scrub (`octavius_render_frame`) | 16 contract tests | **NOT RUN** |

### Scope amendment (2026-09-26, Phase 5/6) — the comparison target is gone

Two things changed that alter what this gate means, and both make the run **more** important,
not less:

1. **The browser preview was deleted.** Phase 5 removed the Remotion `Player`, its composition,
   the WebM segment-cache bake pipeline (`segment-bake-host`, `segment-render`, `bake-engine`,
   `clip-render`, `preview-cache-bar`) and `@remotion/player` from the build. The native
   renderer is now the *only* renderer — see `NativePreviewSurface` in
   `scene/native-preview-surface.tsx`, which is the Program Monitor's sole pixel surface.

   Consequence: the "does the native frame match the web render" question (E10) can no longer
   be answered by diffing against a live web render, because there is no web render to diff
   against. The comparison target is now the **golden RGBA fixtures** already in this directory
   (`preview_scene*.rgba` vs `native_scene*.rgba`, driven by `scene-diff.mjs` /
   `probe-diff.mjs`), which were captured from the web reducer before removal. Those fixtures
   are the surviving parity baseline, and the manual run must confirm the native pipeline still
   reproduces them on real hardware.

2. **The default is now ON** (`PreviewDefault::NativeOnly`, `PROOF_RECORDED = false`). The
   browser fallback is gone, so a default-OFF policy would show a dead monitor on every launch.
   The removal is recorded as a fact about the codebase; the **parity proof is still owed** and
   is exactly what this gate records. See `docs/20_SUBSYSTEM_SPECS/native-core/NATIVE_PARITY_MEMORY.md` §"Lock 6 preview
   default policy".

What the automated tests **cannot** say, and therefore what the manual run is for:

- that the native frame's **content** matches the recorded golden fixtures at the same
  timecode (E10) — now the central parity question, and the one this gate exists to answer;
- that the control is genuinely **absent in a browser** (E2). The contract tests prove it
  renders nothing with no `window` at all, which is stricter than a browser but is not one;
  with the fallback deleted the browser build is now UI-only by design
  (`Preview is available in the desktop app`), so E2 becomes a confirmation rather than a
  comparison;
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

**Re-run 2026-09-19 (Fix 8):** the test was re-executed against the post-fix tree and
**passed — 1 passed / 0 failed**, i.e. it genuinely ran rather than printing SKIP. `ffprobe`
resolved through `ner_muxer::find_ffprobe()` despite the env vars being unset, because ffmpeg
is installed on this machine (`C:/ffmpeg/ffmpeg-8.1.2-essentials_build/bin`). This is why the
row below is recorded as RUN. It remains an **internal-correctness** check: the web-vs-native
file comparison is still outstanding and is not claimed.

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

## Fix pass 1–7 — implementation status (added 2026-09-19)

The 10-part defect order from the completed Gate 2 run is executed. This table is the
traceability record: what was changed, where, what proves it, and what remains unproven
**here** (i.e. needs the shell, a GPU or a human). Nothing in the "Proven by" column is a
claim — each entry names a file and a test that fails if the behaviour regresses.

| # | Defect | Fix | Files | Commit | Proven by | Test count | Not proven here |
|---|---|---|---|---|---|---|---|
| 1 | Timeline media drag/drop did not create tracks or reach the native store | Route drops through the native store; auto-create the target track | `bridge/native-drop-client.ts`, `timeline/timeline.tsx`, native `timeline_ops.rs` | `9b1f894` | `native-drop-client-contract.test.ts` (290 lines) + `octavius-app/tests/drop_wire_contract.rs` (231 lines) + bridge-wiring gate | 30 gate + 2 Rust files | Real pointer drag in the shell |
| 2 | Keyframe edits did not invalidate the preview cache | Keyframes are part of the cache identity | `render/preview-cache/*` | `8151f89` | cache-identity tests asserting a keyframe change re-keys the entry | +cache | Visual: a changed curve must re-bake |
| 2 | Keyframe **execution** (separate from cache) | Addressed via Fix 3 B2's shared sampler | `ner-evaluation` | `a44b95a`, `90600bf` | 276 `ner-evaluation` tests, incl. preset-aware sampling | 276 | — |
| 3 | Curve panel / prebuilt curves degraded to linear in native effect-param interpolation | One preset-aware sampler resolves presets instead of assuming linear | `ner-evaluation` sampler + evaluator | `a44b95a`, `90600bf` | preset-aware unit tests; `easing_catalog` is the single authority (39 ids) | 276 | Bezier timing at the frame level in the shell |
| 4 | Transitions — data not wired to native | Wire the transition data into the native store first | `menu-bar.tsx`, `panels/transition-panel.tsx`, `scene/droppable.tsx`, `timeline-toolbar.tsx` | `ac67286` | `native-content-driver-contract.test.ts` (288 lines) + `octavius-app/tests/bridge_wire_contract.rs` (372 lines) | 2 files | — |
| 4 | Transitions — render boundary | Include exact transition boundaries in the node path (inclusive-from / **exclusive-to**) | `render-graph` node builder | `b068900` | boundary tests incl. the exclusive-to edge | +node | 69 transition kinds already pixel-proven separately |
| 5 | Duplicate same-kind WebGL effects collapsed to one | **Multi-pass: one full pass per effect instance**, matching `gpu::executor::render_effect_stack` | `render/gpu-video-wrapper.tsx`, `player/items/video.tsx`, `player/items/image.tsx` | `9230bb1` | 10-case matrix + hygiene test; **mutation-verified (9/14 fail on the old per-kind Map)** | 14 + hygiene | Wall-clock cost (see 5b) |
| 5c | Adjacent kind-keyed lookups (adjustment panel, export boundary, playback override) | Resolve adjustment instances **by id, never by kind**; one exported ownership rule | `engine/adjustment-effects.ts`, `render/export/snapshot-canonicalize.ts`, `hooks/use-keyframe-playback.ts` | `3196dd3` | 13 identity tests; **mutation-verified (5/13 fail pre-fix, incl. a hard TypeError)** | 13 | — |
| 5b | Duplicate effects must not introduce avoidable GPU cost | Cost audit (FBO reuse, texture churn, program caching, readbacks, LUT) | (audit only) | `647b8aa` | the audit table in this report; FBO pool / no per-frame alloc / program compiled once / no readback | — | Wall-clock frame time (no GPU here) |
| 6 | WebGL playback performance — measure before fixing | **Instrument only**: 8 CPU phase taps + a native clone tap | `render/phase-timer.ts`, `render/gpu-video-wrapper.tsx`, `apps/desktop/src-tauri/src/lib.rs` | `7754957` | 7 tap tests incl. "at BASIC the taps are free"; `octavius_perf_snapshot` command | 7 | The numbers themselves (needs a run) |
| 7 | Native-vs-TypeScript execution was unprovable | Shell-only, default-OFF execution proof + a readout in the monitor strip | `player/native-execution-proof.ts`, `scene/native-execution-readout.tsx`, 4 gate sites | `34a97ed` | 12 tests; **mutation-verified (1 fails if a site reads the proof back)** | 12 | The manual §E17–E20 rows |

### Regression results — Fix 8, 2026-09-19

Run in this order. Every row is the post-fix state; the "baseline" column is the value
before this pass began, so a regression would show as a delta.

| Suite | Command | Baseline | Now | Verdict |
|---|---|---|---|---|
| editor-ui typecheck | `apps/editor-ui && ./node_modules/.bin/tsc --noEmit` | 87 errors | **87 errors** | **Unchanged** — no new type errors |
| editor-ui unit + contract | `./node_modules/.bin/tsx --test tests/*.test.ts` | 1467 / 0 fail | **1514 / 1501 pass / 0 fail / 13 skipped** | **+47 tests, 0 fail** |
| Tauri shell (Rust) | `cd apps/desktop/src-tauri && cargo test` | 48 / 0 fail | **48 / 0 fail** | **Unchanged** |
| octavius-app | `cd rust/engine && cargo test -p octavius-app` | — | **192 / 0 fail** (175+9+7+1) | PASS |
| octavius-core | `cd rust/engine && cargo test -p octavius-core` | — | **149 / 0 fail** | PASS |
| ner-evaluation | `cd native-export-runtime && cargo test -p ner-evaluation --lib` | 276 | **276 / 0 fail** | **Unchanged** |
| Production build | `cd apps/editor-ui && next build` | — | **✓ Compiled successfully in 37.3s; 14/14 static pages** | **PASS** (1 pre-existing NFT warning in `next.config.ts`) |

The `tsc` count is a **fixed baseline, not a target**: the 87 are pre-existing and none is
in the files this pass touched. Holding at exactly 87 is the regression signal.

**Two mutation controls, both verified by temporarily reintroducing the defect:**

- Fix 5's per-kind `Map` collapse restored in `getEffectPasses` → **9 of 14** matrix cases
  fail. The shipped file was then restored byte-identically (`git diff` empty).
- A gated site made to read the proof back → **1 of 12** Fix 7 cases fail.
- (Fix 5c's control, from the previous pass: the kind-keyed lookup restored → **5 of 13**
  identity cases fail, one with a hard `TypeError`.)

### Limitations, degradations, and what is still unresolved

**D-29 — the web scene evaluator drops static transforms. BLOCKED (web-side, not a native
defect).** Unchanged from the previous run and not addressed by this pass, which was scoped
to the 10-part defect order. Transform render-parity cases remain blocked on it; see the
dedicated section above.

**Not proven here — requires a live GUI, GPU, audio device or human judgement:**

| Item | Why it cannot be scored here |
|---|---|
| Fix 5b wall-clock frame time | No GPU/display. The audit measures structure only and says so rather than fabricating numbers |
| Fix 6 phase numbers | The taps are wired and tested; the readings need a run against real media |
| §E17–E20 (the execution proof's own manual rows) | Needs the shell to confirm the readout shows `native` per surface live |
| §E12 jitter / §E5–E8 feel | Jitter is a two-clock symptom no headless test can produce; coalescing "feel" is human judgement |
| §E10 preview content parity | The 640px stream is deliberately softer; a pixel-diff is not meaningful until I.4 |
| Web-vs-native exported **file** comparison | The native export is internally correct — **re-run and PASSED this pass** (ffprobe, not SKIP) — but a byte/pixel comparison of the two MP4s needs a browser + ffmpeg.wasm |

**Degradations accepted, recorded rather than hidden:**

- The preview raster streams at a 640px longest edge and is upscaled — visibly softer than
  the live tree. This is the streaming budget (I.4 low-copy path pending), not a defect.
- The execution proof is an observer that allocates one record per surface and polls only
  while its panel is open. It is default-OFF and cannot be enabled outside the shell, so it
  contributes nothing to the web build and nothing to the shell until a user opens it.

### Independent re-run of the parity harnesses — post-fix (2026-09-19)

The fix pass touched the export canonicalizer (`snapshot-canonicalize.ts`, Fix 5c) and the
keyframe cache identity (Fix 2), so the state-parity claim was re-established end-to-end
rather than inferred from the earlier run. All three harnesses were re-executed in order:

| Harness | Command | Result |
|---|---|---|
| Native replay | `cargo test -p octavius-app --test parity_replay` | **1 passed / 0 failed** |
| Web replay | `tsx ../../verify/parity/replay-web.ts` | **24 actions dispatched** |
| State differ | `node diff.mjs` | **verdict PASS · diffCount 0 · shapeDiffCount 2** |
| Scene differ | `node scene-diff.mjs` | `solid` **PASS (MSE 0)** · `scaled`/`offset`/`opacity` **BLOCKED (D-29)** · overall PARTIAL |
| Export (ffprobe) | `cargo test -p octavius-playback --test export_parity` | **1 passed / 0 failed** (ran, not SKIP) |

The 2 shape diffs are the same intentional pair as before (`$.playerRef`, `$.sceneMoveableRef`
— D-22), so the fix pass introduced **no** new divergence. The 3 BLOCKED scene cases are D-29,
unchanged and out of this pass's scope.

## Next

1. Decide the byte-identical vs semantic-equality question above.
2. Close the remaining automatable rows (a web-vs-native exported **file** comparison still
   needs a browser + ffmpeg.wasm; the internal-correctness half is now confirmed RUN).
3. Run the manual §E protocol (now including E17–E20) in the shell and fold the results into
   the "Not proven here" rows above.
4. Only then start Step 14.
