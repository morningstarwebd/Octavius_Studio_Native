# EO10.5 - Final Architecture Decision Evidence Package

- **Date:** 2026-12-19
- **Mode:** read-only investigation. No source modified, no dependency added, no Git operation performed.
- **Companion evidence:** `docs/EO10_5_PREBAKE_ARCHITECTURE_INVESTIGATION.md` and
  `docs/EO10_5_MEDIA_ARCHITECTURE_AUDIT_2026-12-19.md` (not repeated here).

Labels: **PROVEN**, **PARTIALLY PROVEN**, **UNPROVEN**, **CONTRADICTED**, **MISSING**, **UNNECESSARY**.

## 1. Exact baseline

| Item | Value | Evidence |
|---|---|---|
| Branch | `production-readiness` | `git branch` |
| HEAD | `55862c6bb97c53a12a995bbd117d3742565d9480` | `git rev-parse` |
| Recorded checkpoint | `5bb50971255d5b194d75606b65a9f843d71b9d8f` | earlier recovery report |
| Relationship | checkpoint **is an ancestor** of HEAD; 41 commits between | `git merge-base --is-ancestor` |
| Working tree | clean apart from untracked build artifacts and audit media | `git status` |
| Preview-cache source across revisions | **0 files changed** (`octavius-preview-cache`); `preview_render` only `worker.rs` (+21 diagnostic lines) | `git diff --name-only 5bb..HEAD -- …` |

**Reconciliation:** the 41 commits are the checked-in working tree ("Update <file>" commits) plus documentation commits made by the owner. The EO08 5b recovery examined the *uncommitted* working tree of `5bb509712`; the EO10.5 reports examined `55862c6bb`. Because the preview-cache crate is byte-identical between them and the preview_render difference is diagnostic-only, **the cache and media findings in the reports apply to the same source state** [PROVEN]. Findings about the native-surface contract are dated to the EO08 5b checkpoint and are not mixed into the cache conclusions.

Active implementations confirmed: GStreamer for live preview windows; FFmpeg for probes, stills, audio fallback and export; symphonia fast path for audio; `ner-renderer` + `ner-gpu` for rendering; `PreviewRing` + delivery for presentation; `preview_render` + `octavius-preview-cache` for pre-baking.

## 2. Execution flow (authoritative path)

```
Import:      formats.rs registry -> ffmpeg/ffprobe probe -> MediaAsset (asset_ref, fingerprint)
Decode:      GStreamer window (live) | FFmpeg (stills/export/audio) -> VideoFrame RGBA8 pts_ms
Bridge:      decoder/frame.rs -> CanonicalFrame (Rgba8 transport, source colour record)
Eval:        ProjectState + FrameContext -> EvaluationEngine -> scene layers
Compose:     ner-renderer graph -> ner-gpu executor (GPU textures)
Output:      final raster -> PreviewRing (live) OR bake worker -> encoder -> store
Cache:       key.rs (content projection) -> store.rs index -> reader.rs -> PreviewRing
Present:     delivery.rs -> native child surface | ORPV/WebView
Export:      rust/export runtime -> same renderer -> encode_canonical_frame (no preview reuse)
```

Sources: `formats.rs`, `decoder/src/frame.rs`, `color/src/frame.rs`, `preview_loop/render.rs`,
`preview_render/{service,worker,reader,resolver}.rs`, `octavius-preview-cache/src/*`,
`preview_loop/delivery.rs`, `encoder/src/lib.rs:112-136`.

Threading/ownership (from the companion report): one live render worker, one bake worker,
one reader worker; store reads are lock-free immutable snapshots; bake holds no live cursor
state (`isolate.rs:1-18`); ring slots carry generation/revision.

## 3. Strengths and defects

**Strengths [PROVEN]:** content-addressed keys with a completeness argument; unrelated edits do
not invalidate; undo reuses; commit-only-if-current; index-authoritative store with reconcile,
LRU, 10 GiB cap; one resolver for both delivery channels; bake defers to playback; In/Out uses
the same marks as export with NLE-correct frame math; the format registry treats extensions as
hints and ffmpeg as arbiter.

**Defects [PROVEN/PARTIALLY]:**
1. No automatic/playhead-prioritised bake producers - priority enum declared, unused.
2. Export cannot reuse previews.
3. Decoder transport is RGBA8 - high-bit-depth precision is lost before the canonical layer.
4. No RAW development stage; no image-sequence import; no proxy/optimized media.
5. Cache manifest stores no colour interpretation; profile hardcodes `rgba8`/`srgb`.
6. Temporal footprint is frame-local (conservative hold) - temporal effects can reuse invalid chunks.
7. Warm-cache playback is not qualified; dropped-frame UI missing.
8. VFR/drop-frame timecode unproven; rational time base exists only at canonical boundaries.

## 4. Runtime qualification results

Session 2026-12-19 16:29-16:31 (log `app-20261219-162935.log`, 2.4 min):

| Metric | Measured |
|---|---|
| Presented frames | 1716 |
| Present elapsed p50 / p95 / max | 4.26 / 8.30 / 14.68 ms |
| Audio underruns / dropped frames | 0 / 0 |
| Waveform generation | 11.21 s first full window; 10.3 ms cached |
| Audio session create | 2.38 - 3.53 s, dominated by window prep 2.37 - 3.50 s |
| A/V realigns | -1880.6 ms (startup), -1751.4, -1349.2 (rapid drag) |
| Still acquisitions | 1 ok (5.0 s), 2 timeouts (6.07 s), 1 cancelled |
| Still timeout cause | request 0 ms, buffered frames 40-320 ms, `miss=no-frame` |
| Memory pressure | 1 Elevated transition, 0 Critical; app 276 MiB working set |

| Scenario | Status |
|---|---|
| Cold-cache playback | **PARTIALLY PROVEN** - sustained session, but not a controlled cold test |
| Warm-cache playback | **NOT VERIFIED** - no preview_render/reader line in the session; store's newest access is 12/18 (644 ready segments exist on disk) |
| Repeated playback | **PARTIALLY** |
| Seeking / rapid seeking / scrubbing | **PARTIALLY** - drift corrections observed |
| Multilayer, effects, transitions, masks, text, grading | **MISSING** - not exercised |
| Cache miss during playback | **NOT VERIFIED** |
| Concurrent background work | **PARTIALLY** - bake deferred by design; not exercised |

The on-disk store proves the cache has been used in earlier sessions (644 `ready` segments,
two sequences, frame span 0..16575, 320x240 and 1280x720 profiles, accesses 2026-12-11..12-18).

## 5. Media compatibility (this machine, FFmpeg 8.1.2 essentials)

| Format | Demux | Decode | End-to-end professional status |
|---|---|---|---|
| H.264 / HEVC / AV1 | yes | yes | Supported; high bit depth not preserved past decode |
| ProRes / DNxHD / CineForm / SpeedHQ | via mov/mxf | yes (`prores`, `dnxhd`, `cfhd`, `speedhq`) | Architecturally supported; unqualified |
| EXR / DPX / TIFF / PNG | image2 | yes | Stills work; **sequence import missing** |
| R3D | **yes** | **no** decoder in this build | Not usable for RAW |
| BRAW | **no** | **no** | **MISSING** (needs Blackmagic SDK) |
| ARRIRAW | no | no | **MISSING** |
| CinemaDNG | DNG via image path | still decode only | No RAW development |
| PCM / AAC / TrueHD | yes | yes | Decode supported; DTS check needs the `dca` decoder name (not a gap) |

## 6. Frame representation and timing contract

- Canonical contract: working `Rgba16Float` linear Rec.709 premultiplied; compatibility
  encoding `Rgba8` sRGB straight; descriptor carries colour info, HDR metadata (currently
  defaulted), rational timestamp, frame id. [PROVEN]
- Decoder transport: RGBA8 full-range opaque; **precision loss here** for 10/12/16-bit sources. [PROVEN]
- Timing: authoritative display time is f64 ms with `frame_index_at = floor` and
  `time_at_frame` (`octavius-playback/src/scene/projection.rs:103-107`); cache identity uses
  half-open integer `FrameRange`. Rational `TimeBase` exists at canonical boundaries and in
  mask-intel only. [PROVEN]
- Preview profile records `pixel_format="rgba8"`, `color_space="srgb"`; the manifest records
  no colour fields. [PROVEN]
- Colour metadata is carried with explicit assumptions; HDR static metadata is not probed;
  HDR tone mapping is EO12. [PROVEN]

## 7. Target architecture (final recommendation)

**One renderer, three modes, one cache.** Do not build a second renderer for baking or export.

```
                    ┌──────────── PreviewRenderContext / EvaluationEngine ────────────┐
                    │            (single pixel authority: ner-renderer + ner-gpu)     │
                    └───────┬───────────────────┬───────────────────┬──────────────┘
   live playback ───────────┤                   │                   ├────────── export
   (deadline-driven,        │                   │                   │   (exclusive,
    PreviewRing)           │                   │                   │    re-render default)
                    ┌───────▼──────┐   ┌────────▼────────┐   ┌──────▼───────┐
                    │ bake worker  │   │ reader worker   │   │ export path  │
                    │ (idle only)  │   │ (cached frames) │   │ (runtime)    │
                    └───────┬──────┘   └────────┬────────┘   └──────────────┘
                            │                   │
                    ┌───────▼───────────────────▼────────┐
                    │   octavius-preview-cache store      │
                    │   content-addressed, index-authoritative │
                    └────────────────────────────────────┘
```

Responsibilities that share infrastructure: live, bake and export all use the same evaluator,
renderer and canonical frame contract. Responsibilities that stay separate: scheduling
(deadline vs background vs exclusive), storage (preview store vs export output), presentation
(ring vs file).

**Sources of truth:** current time = transport/playback clock; desired frame =
`frame_index_at(playhead, fps)`; pixels = renderer; cache identity = `expected_segment_key`;
cache authority = store index; presentation identity = ring generation/revision.

**Concurrency:** live render and reader may both publish (newest wins); bake runs only when
paused and yields; export runs exclusively. Store writes happen outside playback locks.

**Staleness:** a bake commits only if the fresh projection still yields the queued key; the
reader stamps queued frames with decode-time generation/revision and flushes on mismatch.

**Determinism:** content key + renderer build id; chunk-vs-continuous equality is **UNPROVEN**
and is an acceptance requirement (see §10).

## 8. Decision matrix

| Component | Current implementation | Decision | Required change | Dependency |
|---|---|---|---|---|
| Live renderer | `ner-renderer` + `ner-gpu` | **KEEP** | none proven | - |
| Pre-bake service | `preview_render` + workers | **KEEP / IMPROVE** | add priority producers, pressure-aware admission | WP1 |
| Cache key and invalidation | `key.rs` + `deps.rs` | **KEEP / IMPROVE** | temporal footprint registry; record colour in manifest | WP4 |
| Cache store | `store.rs` index + LRU | **KEEP** | none proven | - |
| Cache codec | H.264 crf18 default, FFV1 option | **IMPROVE** | expose quality profiles; alpha-preserving option | WP3 |
| Playback resolver | `resolver.rs` + ring | **KEEP** | add warm-cache metrics | WP5 |
| Scheduling | queue priorities, no producers | **IMPROVE** | PlayheadMiss > UserRequested > RenderAhead > Background; bake paused at Elevated | WP1 |
| Frame representation | `CanonicalFrame` | **IMPROVE** | >8-bit decoder transport | WP6 |
| Decoder architecture | GStreamer + FFmpeg split, dynamic caps | **KEEP / IMPROVE** | formal capability registry (replace stub) | WP7 |
| RAW development | none | **IMPLEMENT (separate phase) / DEFER SDKs** | source-development stage | WP8 |
| Proxy/optimised media | none | **IMPLEMENT (separate phase)** | proxy linkage in project model | WP9 |
| Export integration | independent render | **IMPLEMENT** | reuse only lossless, full-resolution, key-matched artifacts | WP2 |
| Resource management | governor + admission | **IMPROVE** | qualification on target hardware | WP5 |

Every change above is incremental: none replaces the renderer, the cache store or the frame
contract.

### Export reuse decision (final)

Reuse a preview artifact during export **only if all** hold: (a) codec profile is lossless
(FFV1), (b) artifact resolution equals export resolution, (c) the artifact key equals the key
computed with the export dependency projection and export profile, (d) alpha requirements are
satisfied. Default is re-render. The H.264 crf18 8-bit 4:2:0 proxy must never feed final export
silently.

## 9. Dependency-aware implementation sequence

| WP | Objective | Acceptance criteria |
|---|---|---|
| 1 | Scheduling: playhead-miss and render-ahead producers; idle auto-bake; pause at Elevated | Unit tests for priority order; bake never runs while playing; no new memory growth in a 5-min session |
| 2 | Export reuse (opt-in, lossless-only) | Export with a matching FFV1 artifact is bit-identical to direct render; proxy artifacts are refused |
| 3 | Quality profiles and codec controls | Profile hash changes with policy; a proxy artifact is never served for a lossless request |
| 4 | Manifest colour record + temporal footprint | A colour-setting change invalidates; a declared temporal effect's neighbours invalidate |
| 5 | Warm-cache playback qualification + dropped-frame surface | Acceptance matrix in the companion report §9 passes on the target machine |
| 6 | High-bit-depth decoder transport | 10-bit source round-trips without banding; canonical frame carries the source precision |
| 7 | Capability registry | Hardware selection is capability-driven; `capabilities` stub replaced |
| 8 | Source-development stage (RAW) | Deferred until RAW scope + vendor SDK licensing are decided |
| 9 | Proxy/optimised media | Separate design; project model gains a proxy linkage |

## 10. Unresolved questions (cannot be answered from available evidence)

1. Does an independently rendered chunk produce exactly the same pixels as continuous rendering? Requires a chunk-vs-continuous comparison test.
2. Is GPU rendering bit-deterministic across runs on this GTX 1650? Requires repeated identical renders with hash comparison.
3. Does warm-cache playback sustain sequence frame rate? Requires a baked range and the qualification harness.
4. Is the 2-second chunk optimal for expensive effects? Requires invalidation-waste measurements.
5. VFR mapping correctness - requires a VFR fixture.
6. Actual ProRes/DNxHR/EXR-sequence import -> export qualification on this machine.
7. Whether export can share the renderer's snapshot without disturbing playback caches (design for WP2).
8. WebView2 process memory attribution (not a child process of the app).

## 11. Final verdict

The existing architecture is the correct foundation: one renderer, one canonical frame
contract, one content-addressed cache, layered media backends. The required work is
incremental - scheduling producers, export reuse with a strict quality gate, capability
formalisation, precision at the decoder boundary, and runtime qualification - not a rewrite.

VERDICT: PASS - decision package complete; no architectural replacement is justified by evidence.
