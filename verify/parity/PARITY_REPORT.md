# PARITY REPORT — web (reference) vs native (implementation under test)

Generated: 2026-09-17 · Updated: 2026-09-18 (GATE 1 surfaces wired; GATE 2 protocol added) ·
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

**Byte-identical project JSON: FAIL** — 58 key-spelling differences across 15 fields.

Every one is the same class: the native model serialises optional fields explicitly
(`null`, or `false` for default-false flags) where TS omits `undefined`:

`assetId, insertionIn, insertionOut, isMerged, isRotoscopeSubject, label, linkGroupId,
mergedClipData, metadata, rotoscopeMatteQuality, rotoscopeMatteSetId,
rotoscopeMatteVersion, rotoscopeSourceTrackId, sourceDuration, sourceFps`

Semantically equivalent — `!undefined === !false`, and `null` deserialises to `None` — so
behaviour matches and this does **not** fail the semantic comparison. But plan N4's
acceptance is "scripted edit sequence yields **identical** project JSON", and it is not
identical. Concretely: a project saved by the native app and one saved by the web app will
not be byte-for-byte equal even for the same edits, which matters for golden-file tests and
for any future web↔native project exchange. Either add `skip_serializing_if = "Option::is_none"`
on the native side or relax N4's acceptance to semantic equality. **Decision needed.**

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

## Render parity — harness WORKING end-to-end, but NOT YET PROVEN

The harness now runs end-to-end (bundle loads, page evaluates, RGBA captured, MSE computed).
The first scene did **not** produce a valid comparison, and the reason matters:

- **Native: correct.** `octavius-playback/tests/scene_parity.rs` builds a 64×64 solid-red
  ColorMatte scene, writes `scene-project.json` (both engines render the identical scene),
  dumps `render_monitor` RGBA → `native_scene.rgba`. Centre pixel `255,0,0,255`, with a guard
  so two blank frames can't fake a match.
- **Web: renders nothing for this scene.** First diff: MSE 21675, all 4096 pixels differ;
  native `255,0,0,255` vs web `0,0,0,0`.
- **Attribution — this is my harness's fault, not the engines'.** Diagnostics from inside the
  web render confirm the scene itself is fine: `fps 30, timeMs 500, snapshotClips 1,
  evaluatedClips ["colormatte:cm1"]`. The clip is present and evaluated at the right time.
  But `renderers/canvas-renderer.ts` and `render-instruction-builder.ts` contain **no
  colormatte handling at all** — the golden CanvasRenderer path simply cannot draw a
  ColorMatte clip. So I chose a clip type that path doesn't support.

**Not scored.** This is NOT RUN — and explicitly *not* a native defect. Two false readings
were avoided here: reporting "render parity FAIL" (would have blamed the engine for a
harness bug), and reporting "PASS" (nothing was actually compared).

One earlier blocker was also mine, now fixed: the dev server was routing `/_scene.html` to
the older `verify/harness.html`, which imports the transition bundle → 404.

To close: use a clip type the web CanvasRenderer *does* support. Measured from
`render-instruction-builder.ts`, the supported kinds are **`video`, `image`, `text`,
`caption`** — not `colormatte`, not `shape`.

- `text`/`caption` need a `typography` object on the *evaluated* clip (fontFamily, fontSize,
  color, …), so the next step is confirming which `details` keys the web evaluation maps into
  `typography` — otherwise the frame comes back empty again. Expect font-rasterisation noise,
  so MSE≤4 may need a different threshold.
- `image`/`video` need media: the harness already accepts a `resolveMedia` callback, so a
  64×64 PNG passed as a data URL would work on the web side; the native side would need a
  matching `FrameProvider` (`render_monitor_with_providers`). `playwright` is not a dependency of `apps/editor-ui` — it was
installed into an isolated workspace so the web app's dependencies stay untouched.

I built a scene-level render harness (not just transitions) and got the native side working;
the web capture is blocked.

- **Native: done and passing.** `rust/engine/crates/octavius-playback/tests/scene_parity.rs`
  builds one deterministic scene (64×64 canvas, single solid-red ColorMatte clip), writes it
  as `scene-project.json` so **both** engines render the identical scene, and dumps
  `render_monitor` RGBA → `native_scene.rgba`. Verified the centre pixel is `255,0,0,255`
  (a guard so two blank frames can't fake a match).
- **Web: blocked.** `scene-harness.ts` wraps the web editor's canonical golden path
  (`createExportSnapshot` + `renderSnapshotFrameToRgba`, CanvasRenderer — no WebGL needed),
  bundled with esbuild and driven by headless Edge. The bundle builds (511 KB) but fails to
  initialise in the page; `window.renderSceneRef` never appears. Debugging a large
  React-adjacent bundle in headless Edge is open-ended, and the immediate payoff is one
  solid-colour frame, so I stopped rather than spend the remaining effort here.

**Not scored.** This is NOT RUN, not PASS. Note `playwright` is not a dependency of
`apps/editor-ui` — I installed it into an isolated workspace
(`~/.workbuddy-ai/binaries/node/workspace`) specifically so the web app's dependencies stay
untouched. Resuming needs: fix module init in the bundle, then diff `preview_scene.rgba`
against `native_scene.rgba` with the existing MSE≤4 threshold.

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

## Next

1. Decide the byte-identical vs semantic-equality question above.
2. Close the NOT-RUN rows that can be automated (export file comparison via ffprobe is the
   cheapest; render parity can reuse `verify/engine-harness.ts`).
3. Only then start Step 14.
