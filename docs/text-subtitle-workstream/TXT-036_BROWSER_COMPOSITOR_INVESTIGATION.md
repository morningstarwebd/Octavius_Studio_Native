# TXT-036 — Browser preview monitor (B2) architecture investigation

INVESTIGATION ONLY. No implementation, no source changes. Browser
support is an approved product configuration (D1, TXT-035 record), so
the browser monitor gap is an **architectural gap**, not by-design.

**Slice record.** Baseline `5ea140288adc` (ledger 298, BUILD_ID
`nWT_lcJBA7sdkj8EZ5D5-`). All file:line traces below were verified
against source at this baseline (cited player/scene/evaluation files
are unchanged by concurrent edits; the only concurrent diffs were
editor layout files, not cited here except `scene.tsx` mount lines,
re-verified). Runtime corroboration carried (not rerun): TXT-029 B2
browser evidence (black monitor at proven mid-clip timecode) and
TXT-035 GUI legs (native monitor live on `localhost` origin with
decoded video + native text; preview gate `off` on non-dev origin —
directly evidencing R1/R6 seam sensitivity). The DOM-overlay-first
recommendation in §4 is a candidate architecture for a separate
implementation authorisation, not an accepted design.

## 1. Native preview path today (shipping desktop)

```
TS engine store (clips/tracks/canvas/playhead)
  -> invoke octavius_preview_config / octavius_render_frame   [player/native-preview-driver.ts:143,175]
     + octavius_preview_surface_* (status/bounds/attach)        [player/native-preview-surface-host.ts:52,122,144]
     + octavius_preview_attach_stream / ack / fetched           [player/webgpu-preview-canvas.tsx:292,368,443]
  -> Tauri shell (apps/desktop/src-tauri/src/lib.rs:64-66 registers
     octavius_preview_render_*; preview loop in preview_loop/)
  -> octavius_playback::scene::evaluate_scene(project, time_ms) [rust/engine/crates/octavius-playback/src/scene/projection.rs:686]
     bridge owns live-project -> ProjectState; evaluation in ner-evaluation;
     pixels in ner-renderer                                    [scene.rs:30-33 module contract]
  -> decoded media frames (ner-decoder) + text render IR/painter (word_run)
  -> push events octavius://preview-frame (PNG/scalars) + ORPV2 stream frames
  -> TS player/native-preview.ts store -> WebGPU canvas upload  [webgpu-preview-canvas.tsx:31-47]
```

- Transport clock is Rust-authoritative per frame; TS engine
  `SET_PLAYHEAD` is the UI projection (`scene.rs:7-9`).
- Presentation contract is pinned both sides (payload fields in
  `native-preview.ts:40-43`, Rust tests + TS contract test).
- Shell commands are the ONLY frame source: `getPreviewSurfaceState`
  returns `"no-shell"` immediately when `!isNativeShell()`
  (`native-preview.ts:411-412`; `isNativeShell` from
  `bridge/native-event-bridge.ts:79`, checks Tauri internals).

## 2. Browser path today (the gap, precisely)

- `scene/scene.tsx:40,72,112-125` mounts **only**
  `NativePreviewSurface` as the monitor pixel surface; chrome (grid,
  guides, transport) is browser-live around it.
- Outside Tauri, surface state is `no-shell`; banner is honest:
  "Preview is available in the desktop app"
  (`scene/native-preview-surface.tsx:15,78-79`). No pixels are faked.
- There is **no browser media compositor**: no program-monitor
  `<video>`/canvas frame source exists in the editor tree (only
  project-panel thumbnails, `project-panel.tsx:546`). Historical
  Remotion/WebGL2/shared-buffer paths are retired stubs
  (`native-preview.ts:69-70,88-111` return false/null/no-op).
- There is **no TS timed text evaluation for the monitor**: dock
  `caption-preview.tsx` is selection-static (panel-scaled,
  `caption-preview.tsx:82-83`, word style :566-589). The timed
  word-colour/opacity ladder exists only as the Rust port
  (`rust/export/.../word_resolve.rs:1-6` — "Rust port of the caption
  color/opacity resolution", ports of TS `parseColor` /
  `resolve_word_color` whose TS originals left with the retired
  Remotion player). Template data still carries the timed fields
  (`data/caption-templates.ts`, `caption-template-types.ts:167-169`).
- Browser media are `blob:`/object URLs, which the **native** renderer
  cannot open (shell diagnostics say so verbatim,
  `native-preview-surface.tsx:107-110`) — but a browser compositor
  **can** decode them (`<video>`/VideoFrame). This asymmetry is an
  opportunity, not just a gap.

## 3. Missing responsibilities (browser compositor must own)

| # | Responsibility | Native owner today | Browser inputs available |
|---|---|---|---|
| R1 | Frame clock: playhead time for monitor | Rust transport (push events) | TS `selectPlayheadTime` (`engine/selectors/part_01.ts:453`) + playback store; scrub immediate, play needs rAF clock |
| R2 | Scene evaluation at time t: active clips window `[from,to)`, track order, transitions | `evaluate_scene` (projection.rs:686) | Engine store project snapshot (same TS project the shell receives); active-window semantics documented in `scene.rs:14-21` from frozen TS spec |
| R3 | Media decode + per-track layer composition (transform/opacity/blend) | ner-decoder + ner-renderer | blob URL media via HTMLVideoElement/VideoFrame; seek latency on scrub is the hard part |
| R4 | Text timed evaluation: per-word color/opacity/animation state at t | ner-evaluation `word_resolve` + animation_eval | **Must be newly ported TS-side from Rust** (canonical source now Rust); golden fixture `specs/canonical-text-schema/caption-template-suite.json` provides timed expectations |
| R5 | Text layout/style at monitor scale: box, word wrap, stroke layers (TXT-032D resolver), glow/shadow, fonts | text_render_ir + word_run painter | `calculateTextStyles` + `resolveStrokePaintLayers` (`player/styles/part_01.ts:159,188`) and dock wordStyle logic — panel-scaled today, needs monitor-rect scaling + clip transform |
| R6 | Presentation surface + lifecycle: mount/resize/dispose, coalescing latest-wins, visibility | WebGPU canvas + ORPV2 mailbox (`webgpu-preview-canvas.tsx:15-19`) | Existing `NativePreviewSurface` chrome/states; a `browser-live` state beside `no-shell` |
| R7 | Skipped-source honesty (blob/media unavailable) | shell diagnostics surface | DOM media elements fail visibly; keep badge semantics |

## 4. Options compared

**A. DOM overlay compositor (recommended phase 1).**
Media layer: per-active-video-clip `<video>` (muted, seeked to
playhead) stacked in track order with CSS transforms/opacity;
text layer: absolutely positioned word spans reusing dock resolution
refactored to a pure `(clip, timeMs, rect) -> layers` function.
Pros: reuses CSS font/stroke rendering exactly as dock (TXT-032D/034
evidence transfers), blob media works natively, no new rasterizer.
Cons: multi-track video sync cost/drift; blend modes approximate.

**B. Canvas2D compositor.** One canvas: drawImage(video) +
fillText/strokeText per layer widest-first + shadowBlur glow.
Pros: single surface, screenshot-trivial. Cons: text layout parity
(wrap/box/fit) must be reimplemented; strokeText joins differ from
CSS/Rust painter.

**C. WebGPU texture compositor.** VideoFrame -> copyExternalImageToTexture
+ GPU text atlas. Pros: performance ceiling. Cons: largest build,
text atlas parity furthest from both dock and Rust; unjustified
before A proves the semantic layer.

**Recommendation:** A for phase 1 (text + single-media-track),
behind the existing surface-state seam: `scene.tsx` mounts
`BrowserPreviewSurface` when `!isNativeShell()` instead of the
`no-shell` banner (banner retained for media-failure states).
Phase 2: multi-track media + transitions. Phase 3: parity harness
(see §5). B/C only if A hits measured walls (TXT-038 protocol).

## 5. Parity definition (what "browser/native visual parity" can mean)

Pixel-identical output vs Rust painter is **not** attainable across
rasterizers (font hinting/AA differ) and must not be claimed. Parity
gates instead, per fixture (reuse TXT-031 export frames + TXT-035 GUI
captures as references):
- Geometry: word box position/size within ±2px at 1920×1080 canvas,
  ±1% relative.
- Colour: computed fill/stroke colours exact (CSS values); sampled
  screenshot dominant-colour match within tolerance ΔE < 6.
- Timed semantics: per-word colour/opacity at timestamps equals
  golden suite expectations (shared fixture, both implementations).
- Stroke layering: asc/desc/equal fixtures (TXT-032B/D set) — all
  layer colours present in sampled pixels, widest-first order DOM.
- Negative: no caption text when playhead outside clip window.

## 6. Implementation proposal (separate authorisation; exact files)

New module `player/browser-preview/` (siblings of native-preview*):
`browser-preview-driver.ts` implementing the existing router seam
(`native-preview-driver.ts:100-182` — config/renderFrame interface,
browser impl returns DOM layers instead of invoking shell),
`browser-preview-surface.tsx` (state machine mirroring
`PreviewSurfaceState` + `browser-live`), `timed-word-resolve.ts`
(TS port of `word_resolve.rs` ladder, fixture-pinned),
`browser-media-layer.tsx` (video elements + seek sync).
Touch points: `scene/scene.tsx` mount switch;
`player/native-preview.ts` state union (+`browser-live`, gate on
`isNativeShell()` unchanged for shell path);
`panels/caption-preview.tsx` resolution extracted to shared pure
function (dock behaviour pinned by TXT-034 probe + unit tests first).
Tests: unit (timed ladder vs golden fixture JSON; layout scaling),
contract (driver interface both impls), CDP qualification (TXT-034
method + §5 gates vs TXT-031 frames). Native path regression gate:
TXT-035 GUI probe re-run must stay green.

Risks: video seek latency on scrub (mitigate: poster/keep-last-frame),
font-load FOUT (document fonts ready gate), multi-track cost (cap +
measure per TXT-038), colour management (force sRGB canvas/DOM),
Tauri regression (seam is additive; shell branch untouched).
