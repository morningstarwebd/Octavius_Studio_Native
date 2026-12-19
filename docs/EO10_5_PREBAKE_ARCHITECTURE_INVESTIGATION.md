# EO10.5 - Pre-Bake, Range Rendering and Playback Quality: Architecture Investigation

- **Date:** 2026-12-19
- **Branch / HEAD:** `production-readiness` / `55862c6bb` (working tree clean apart from untracked build artifacts)
- **Mode:** read-only investigation. No source modified, no Git operations, no builds run.
- **Benchmarks:** Adobe Premiere Pro (primary), DaVinci Resolve (secondary), as documented in the phase brief.

Labels used throughout: **[SRC]** source-backed fact, **[INF]** architectural inference,
**[RT]** unverified runtime assumption (a runtime test is named).

## 1. Executive finding

**The pre-bake foundation is fundamentally sound - this is a real, persistent,
content-addressed render cache, not "render a clip once and call it baked".** [SRC]

The existing subsystem already has: a chunk-scoped dependency projection with a
completeness argument, content-identity segment keys (not project revision),
a persistent artifact store with an authoritative index, LRU eviction and boot
reconciliation, a job queue with cancellation, an isolated bake worker, a reader
that publishes cached frames into the same `PreviewRing` as live rendering, and
a shared playback resolver with a live-render skip signal.

What is missing is **product integration and qualification**, not a new core:
automatic/background baking, playhead-prioritised work (the priority enum exists
but nothing produces those jobs), export reuse of previews, source-media
optimization/proxy, exposed quality controls, a dropped-frame indicator, and
runtime qualification of warm-cache playback. No evidence justifies a rewrite.

## 2. Current active architecture and rendering call graph

### 2.1 Cache and render pipeline (active)

```
UI (apps/editor-ui)
  menu-bar.tsx:502                      "Render In to Out" menu item -> window event
  hooks/use-preview-render-status.ts     status subscription + event bridge
  timeline/preview-render-bar.tsx       green-bar visualisation
  bridge/native-preview-render-client.ts  the 5 commands + octavius://preview-render-status
        |
        v  Tauri commands (preview_render/commands.rs:24,42,71,83, + clear)
PreviewRenderService (preview_render/service.rs)
  RenderContext  {revision, sequence_id, fps, canvas, profile, chunks}
  PreviewRenderShared { store, queue, table, status, enabled, tier, ... }
        |                       |
        |                       +--> octavius_preview_cache::queue  (job scheduling)
        |                       +--> octavius_preview_cache::store  (disk artifacts + index)
        |                       +--> octavius_preview_cache::table  (chunk status)
        v
Bake worker (preview_render/worker.rs)
  take_next -> isolate_chunk (isolate.rs) -> projection_for (deps.rs)
  -> expected_segment_key (key.rs) -> render through
     octavius_playback::scene::PreviewRenderContext  (worker.rs:49)
  -> PreviewSegmentEncoder (codec.rs, encoder.rs) -> probe_segment (validate)
  -> commit-only-if-current (worker.rs:279) -> store
        |
        v
Reader worker (preview_render/reader.rs)
  resolve (resolver.rs) -> SegmentSequentialReader (preview-cache/reader.rs)
  -> PreviewRing  (same ring as live)  stamped with CURRENT generation/revision
        |
        v
Delivery / presentation (preview_loop/delivery.rs)
```

Live path in parallel: `preview_loop/render.rs` renders through the evaluation
engine and `ner-renderer`/`ner-gpu` into the same `PreviewRing`. The live worker
skips a frame the reader already published: `preview_loop/render.rs:389`
(`cached_frame_published`). The resolver is shared by both channels
(`resolver.rs:1-10`).

Export path: `rust/export` runtime -> renderer -> encoder/muxer. A search for
`preview_render|preview_cache|PreviewArtifactStore` in `rust/export` returns no
matches [SRC] - **export does not reuse preview artifacts**.

### 2.2 Stage table

| Stage | Implementation | Representation | CPU/GPU | Cached? | Reused? |
|---|---|---|---|---|---|
| Source import/prep | shell media commands, decoder | decoded frames + metadata | CPU + hw decode | asset fingerprints only | n/a |
| Source decode | GStreamer provider (ner-decoder) | RGBA frames | CPU/hw | decoder memo/windows | window reuse |
| Timeline evaluation | octavius-playback evaluator | ProjectState -> scene | CPU | no | no |
| Composition/transform/effects/masks/text/colour | ner-renderer graph + kernels | GPU textures | GPU | **no intermediate cache** | no |
| Final frame | ner-gpu executor | RGBA/GPU texture | GPU | live stills/caches | yes (memo) |
| Preview presentation | PreviewRing + delivery | RGBA ring slots | CPU | ring | yes |
| Bake | preview_render worker | final composited raster | GPU render + CPU encode | **yes: persistent segment cache** | yes |
| Export | rust/export runtime | canonical frames -> encode | GPU + CPU | export-side job artifacts | not the preview cache |

## 3. Existing caching and pre-rendering capabilities (source evidence)

### 3.1 What is cached

- **The final composited raster per 2-second chunk** [SRC]. `CHUNK_SECONDS = 2.0`
  (`isolate.rs:31`). The cache is explicitly *not* a per-effect bake
  (`octavius-preview-cache/src/lib.rs:20-22`).
- **No intermediate-stage cache** [SRC]: the artifact is the FINAL composited
  raster. Stage-level reuse (e.g. keep mask output while colour changes) does
  not exist today.

### 3.2 Cache identity (strong)

`PreviewSegmentKey { schema_version, sequence_id, frames, dependency_hash, profile_hash }` (`key.rs:35-48`).
`dependency_hash` covers (`key.rs:75-105`, `deps.rs:1-49`):

- schema version + `RENDERER_BUILD_ID` (hand-bumped, `lib.rs:76-87`) + codec id/version + encoder args hash + pixel format + colour space;
- the chunk-scoped projection of `ProjectState`: **all tracks** (order/hidden/muted), clips intersecting the chunk extended by temporal footprint, transitions whose render window intersects plus both partner clips, global grading/background;
- external identities: asset fingerprints = import sha256 + current `(size, mtime)` (`deps.rs:60-94`), font faces + font file sha256 + fallback set hash (`deps.rs:96-129`).

The project revision is deliberately **not** in the key (`key.rs:1-10`).

### 3.3 Invalidation

- Content identity: an edit invalidates only touched chunks; undo restores the old key and reuses the old artifact [SRC] (`lib.rs:24-33`).
- Commit-only-if-current: the projection is recomputed from a fresh snapshot before commit (`worker.rs:279-298`).
- Profile move (tier/codec) makes queued chunks stale (`worker.rs:222-242`).
- A stale artifact can never be served: the resolver requires `PreviewSegmentState::Ready` + servable manifest (`resolver.rs:59-67`).

### 3.4 Scheduling

- One queue for all producers (`queue.rs:1-8`); priorities declared `UserRequested > PlayheadMiss > RenderAhead > Background` (`queue.rs:68-79`).
- **Only `UserRequested` is produced today** [SRC]: `enqueue_render` sets it (`service.rs:451`) and the only caller is the UI command (`commands.rs:66`).
- Bake defers entirely while transport plays or a preroll is armed (`worker.rs:68-77`, `164-167`).
- Cancellation is per-job (`queue.rs`, `commands.rs:71-78`).

### 3.5 Storage and lifecycle

- Root `%LOCALAPPDATA%\OctaviusStudio\cache\preview-render\v1` (`lib.rs:95-103`).
- `CachePolicy` default: **10 GiB max, 2 GiB reserved, 8 pins** (`store.rs:71-81`).
- Index is authoritative (`index.json`, `store.rs:51-57`); commit = write temp -> sync file -> bounded rename retry (`store.rs:28-31`, `54-57`); boot reconcile removes orphans/temps and reports dropped missing/corrupt (`service.rs:257-277`).
- LRU by `last_accessed_unix_ms` (`store.rs:89-99`).

### 3.6 Playback integration

- Reader decodes cached segments sequentially ahead (bounded 192 MiB queue, pre-open 20 frames, reposition thresholds) and publishes into the same ring only at the desired frame, stamped with current generation/revision (`reader.rs:9-40`, `59-66`).
- Live-skip marker: `preview_loop/render.rs:389`.
- Resolver used by both delivery channels (`resolver.rs`).

### 3.7 In/Out range rendering

- Marks come from `project.ui.mark_in` / `mark_out` (same marks export uses: `commands/export.rs:640-641`).
- Frame math: start `floor`, end `floor+1` (NLE Mark Out includes the current frame) (`time.rs:79-99`); chunk coverage by intersection (`service.rs:394-419`).
- Existing ready artifacts are skipped at enqueue (`service.rs:458-463`).
- UI: menu item, context menu, preview-render-bar, status stream.

### 3.8 Quality and format

- Quality tiers quarter/half/full scale the **sequence canvas**, not the monitor (`profile.rs:18-55`); bake always raster scale 1.0 (`profile.rs:83-88`).
- Codec policy: **production default all-intra H.264 crf 18** (`ProxyH264`, `codec.rs:51-62`), with lossless FFV1 (pixel-exact) available (`codec.rs:44-50`). H.264 all-intra uses `-g 1 -bf 0` and `-fps_mode passthrough` for exact ordinal mapping (`codec.rs:1-28`).
- Segment colour/alpha: profile records pixel format and colour space; the H.264 proxy is 8-bit 4:2:0 without alpha, so alpha and chroma precision are not preserved by that profile [SRC codec docs + INF on pixel format].

## 4. Comparison against Premiere Pro

| Capability | Premiere | Current Octavius | Gap |
|---|---|---|---|
| In/Out range rendering | Yes (Render In to Out / Effects) | Yes - menu + command + chunked service | Runtime qualification only |
| Background caching | Yes (background render) | Bake runs on a worker but only when explicitly requested; defers during playback | No idle/automatic trigger |
| Playhead-prioritised rendering | Yes | Priority enum exists, no producer | Missing wiring |
| Intermediate-stage caching | Preview files are timeline-range output; effect-stage cache not documented | Final raster only | Stage cache absent (deliberate) |
| Final clip-output caching | Render and Replace | Not present | Missing |
| Sequence/range output caching | Yes (preview files) | Yes (chunks under a range) | Comparable |
| Dependency-aware invalidation | Preserves unchanged preview sections | Yes - content-addressed chunk keys | Comparable (stronger key design) |
| Cache format and quality controls | Preview format/codec/size/max bit depth/max render quality | Tiers exposed; codec policy fixed (H.264 crf 18) | Controls not exposed |
| Alpha and colour preservation | Preview format dependent | FFV1 exact available; H.264 proxy no alpha | Default profile weak |
| Playback reuse of cached frames | Yes | Yes - reader into the ring + live skip | Runtime qualification |
| Export reuse of preview files | Yes (Use Previews) | **No** - no preview reference in export | Missing |
| Storage and eviction | Preview file management | 10 GiB LRU + reserve + reconcile | Comparable |
| Progress and render-status indicators | Red/yellow/green | Status stream + bar + per-chunk states | Comparable |
| Dropped-frame measurement | Dropped-frame indicator | `frames_dropped` field in perf transport only; no indicator found | Partial |
| Source-media optimization / proxy | Yes (proxies) | Not present | Missing |

## 5. Comparison against DaVinci Resolve

| Capability | Resolve | Current Octavius | Gap |
|---|---|---|---|
| Smart/User background cache | Yes | Manual job only | Auto-cache missing |
| Fusion output / node / colour output / sequence caches | Four documented stage levels | One level (final chunk raster) | No stage-aware reuse |
| Selective invalidation per stage | Yes by cache stage | Yes per chunk (content key) | Coarser than Resolve |
| Optimized media / proxy media | Yes, separate from render cache | Not present | Missing |
| Cache format/storage management | Yes | 10 GiB LRU, profile tiers | Codec policy not exposed |
| Playback of cached results | Yes | Yes (reader + resolver) | Runtime qualification |

## 6. Missing capabilities and architectural weaknesses

1. **No automatic or playhead-prioritised baking** - the priorities exist but only user jobs are enqueued; there is no idle trigger (Premiere/Resolve background cache).
2. **No export reuse** - preview artifacts are invisible to `rust/export`.
3. **No intermediate-stage cache** - a downstream edit (colour) discards upstream work (mask) inside the chunk. This is a documented design decision, not an accident.
4. **No source-media optimization / proxy system** - difficult codecs are always decoded from source.
5. **No Render and Replace equivalent.**
6. **Quality controls not exposed** - only tier; default proxy is lossy 8-bit 4:2:0 no-alpha.
7. **Dropped-frame measurement incomplete** - data field exists, no UI.
8. **No runtime qualification of warm-cache playback** - the green bar is not proof of sustained frame rate (the phase brief's core warning).
9. Minor: `frames_dropped` in `preview-perf-transport.ts:108` is the only trace; status stream is ~8 Hz (`status.rs`).

## 7. Recommended target architecture

Keep the existing one-authority design and add layers around it:

1. **Source-media optimization** (separate system, later): proxy/optimized-media generation tracked by asset identity. Does not share keys with the preview cache.
2. **Intermediate effect cache** (evaluate only after qualification): requires a renderer graph that can express stage boundaries. Do not build before the final-raster cache is qualified.
3. **Final chunk raster cache** (KEEP): already content-addressed, dependency-aware, persistent, LRU.
4. **Timeline-range preview render** (KEEP/IMPROVE): In/Out exists; add playhead-priority and auto-idle producers into the same queue.
5. **Export reuse** (IMPLEMENT): an explicit "Use Previews" option that consults the same store by key before rendering.
6. **Playback qualification harness** (IMPLEMENT): measure warm vs cold, jitter, drops, seek, multi-layer.

Scheduling: one queue (KEEP), add producers for `PlayheadMiss`/`RenderAhead`/`Background` with the existing priorities. Cache key: KEEP. Format: expose codec policy + alpha-preserving option. Store: KEEP.

## 8. Implementation work packages and dependencies

| WP | Work | Depends on |
|---|---|---|
| 1 | Idle/background auto-bake trigger + playhead-priority producers in the existing queue | none (queue priorities exist) |
| 2 | Render-ahead misses around the playhead | WP1 |
| 3 | Export "Use Previews" reuse of the store | store API (exists) |
| 4 | Expose quality/codec controls + alpha-preserving option | profile/codec (exists) |
| 5 | Dropped-frame indicator + playback stats surface | perf transport field (exists) |
| 6 | Source-media optimization/proxy system | separate design |
| 7 | Playback qualification harness and acceptance matrix | WP1-5 for full coverage |
| 8 | Stage-aware cache evaluation | WP7 evidence first |

## 9. Playback and visual-quality qualification plan (proposed, not measured)

Measure with a repeatable project: 1080p 30 fps sequence, 3 video tracks, one transition, one mask, animated text, a colour grade, mixed sources.

Metrics: actual FPS vs sequence FPS, dropped frames, presentation interval jitter (p50/p95/max), CPU/GPU/memory/disk, cache generation time per chunk, cache read throughput, seek/resume latency, cold vs warm playback, A/V drift.

Acceptance matrix (proposed thresholds):

| Criterion | Threshold |
|---|---|
| Warm-cache sustained FPS | >= 99% of sequence FPS over 60 s |
| Dropped frames (warm) | 0 over 60 s |
| Presentation jitter p95 | <= 1 frame interval |
| Seek to cached region | <= 300 ms to first correct frame |
| A/V drift during playback | within +/- 20 ms after correction |
| Cached vs live visual diff (FFV1) | bit-exact RGBA |
| Cached vs live visual diff (H.264 proxy) | bounded mean error; documented, not "exact" |
| Cold-cache FPS | recorded baseline only |

A lower-resolution tier must never be reported as successful full-quality pre-baking.

## 10. Runtime evidence still required

- Warm-cache playback FPS and dropped frames on the target machine (8 GB, GTX 1650). [RT]
- Whether the reader keeps up during scrubbing and rapid seeks. [RT]
- Whether the bake competes with live playback in practice (it defers while playing, but not during paused edits). [RT]
- Export reuse is untested because it does not exist.
- In/Out render end-to-end through the UI with real media. [RT]
- Disk LRU/eviction behaviour under the 10 GiB policy. [RT]
- Alpha/colour fidelity of H.264 proxy vs FFV1 on real frames. [RT]

## 11. Retain / Improve / Implement / Replace

| Subsystem | Verdict | Reason |
|---|---|---|
| `octavius-preview-cache` key/deps/canonical/manifest/time | **KEEP** | Content-addressed, completeness argument, tested. |
| `octavius-preview-cache` store | **KEEP** | Index-authoritative, atomic-ish commit, reconcile, LRU. |
| `octavius-preview-cache` queue | **IMPROVE** | Priorities exist; no producers. |
| `preview_render` service/worker/reader/resolver/status | **KEEP / IMPROVE** | Sound; add scheduling and metrics. |
| Playback ring integration + live skip | **KEEP** | Correct separation, current-gen stamping. |
| In/Out range rendering | **KEEP** | Present and NLE-correct frame math. |
| Codec/profile controls | **IMPROVE** | Expose policy; alpha-preserving option. |
| Export preview reuse | **IMPLEMENT** | Absent. |
| Source-media optimization/proxy | **IMPLEMENT (separate phase)** | Absent. |
| Stage-aware intermediate cache | **DEFER / EVALUATE** | Renderer graph limits; qualify first. |
| Dropped-frame indicator | **IMPLEMENT (small)** | Field exists, UI absent. |
| Any removal/replacement | **NONE** | No subsystem demonstrably prevents required behaviour. |

## 12. Go / no-go

**GO for a scoped implementation phase** on WP1-5 (scheduling, export reuse, controls, dropped-frame surface, qualification), with WP6 and WP8 requiring their own design/evidence. The core architecture does not need replacement.

VERDICT: PASS - investigation complete; pre-bake foundation sound, gaps identified and work-packaged. Runtime qualification remains outstanding.
