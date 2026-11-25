# Unified Timeline Preview Rendering Pipeline — Implementation Plan & State

> **Document version:** 2026-10-23 · Branch `feature/preview-render-pipeline`
> **Basis:** `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_FINAL_IMPLEMENTATION_SPEC.md` + `docs/30_PREVIEW_PERFORMANCE/preview-performance/NATIVE_PREVIEW_SESSION_HANDOFF.md`
> This document is the single authoritative map of WHAT was built, the MATH it is
> built on, FILE BY FILE, and exactly WHERE the work stands (stage 6 exit).

---

## 0. The mission in one paragraph

Octavius Studio's native preview (Rust/Tauri — the only desktop pixel authority)
currently re-runs the effect graph for every frame. This pipeline adds a
**persistent, content-addressed preview artifact cache**: "Render In-to-Out"
bakes the fully composited segment files for the marked range, validates them,
and commits them under a provable content key. During playback and scrubbing a
validated cached segment is preferred as a **second frame source beside the live
path** — playback never blocks on cache I/O, and the live renderer always exists
as the fallback. The green status bar means *content-key-validated, complete,
current* — never "file exists".

## 1. The seven load-bearing invariants

| # | Invariant | Enforced by |
|---|-----------|-------------|
| 1 | One renderer, one `PreviewRing`, one sink. Bakes go through `render_preview_cancellable_with_state`; no per-effect bakes. | `worker.rs` (only bake caller), `reader.rs` (publishes into the same `preview_delivery` ring) |
| 2 | A green chunk means its EXPECTED content key has a validated `Ready` artifact — provable from the render input set. | `rebuild_table` (service.rs) + `store.lookup` (manifests carry ffprobe-validated facts) |
| 3 | `pixel = f(ProjectState, frame_index, fps/geometry, fonts, external assets)` — every unordered map sorted at every canonicalization boundary. | `deps.rs` projection + `canonical.rs` + `key.rs` |
| 4 | Playback never blocks on bake/render/cache I/O. | Workers on own threads; channel A skip-marker; channel B best-effort non-blocking decode |
| 5 | Presentation identity ≠ bake identity: cached frames land in the ring stamped with CURRENT generation/revision at publish time. | `reader.rs::run` publish block |
| 6 | Encoder = all-intra H.264, argv vector only (never shell strings), manifests validated by ffprobe (count/pix_fmt/dims) before commit. | `codec.rs`, `encoder.rs`, worker finalize |
| 7 | Byte-bounded store with eviction; eviction respects pinned reader leases; corruption → quarantine; commit-only-if-current. | `store.rs` (policy, `pin`/`ReaderLease`, `quarantine`, `ensure_capacity`), worker finalize gate |

## 2. High-level architecture

```
 ┌──────────────────────────────────── AppState (lib.rs) ──────────────────────────────────┐
 │                                                                                        │
 │  AppState.preview_render : PreviewRenderHolder  (late-bound OnceLock — AppHandle not    │
 │                                                   available in AppState::new)          │
 │        │ bind() in run() setup after ffmpeg/locale checks succeed                      │
 │        ▼                                                                               │
 │  PreviewRenderService { shared: Arc<PreviewRenderShared> }                             │
 │        PreviewRenderShared:                                                            │
 │          queue: PreviewRenderQueue     store: PreviewArtifactStore (LOCALAPPDATA/…)     │
 │          status: StatusBroadcaster     table: StatusTableHolder (ChunkStatusTable)      │
 │          enabled/tier (atomics)        table_identity: (revision, profile_hash)         │
 │          gate: Gate (Condvar wake)     stop: AtomicBool                                 │
 │          last_cached_published_frame: AtomicU64   ← the live-skip signal                │
 │          ffmpeg: path                app: AppHandle                                    │
 │                                                                                        │
 │  ┌──────────── bake worker (worker.rs) ────────────┐  ┌──── reader worker (reader.rs) ─┐│
 │  │ queue.take_next() → isolate_chunk (1× snapshot  │  │ 200 ms beat → sync_context →   ││
 │  │ clone) → PreviewRenderContext::new_paused_      │  │ rebuild_table (green bar       ││
 │  │ preview(shared gpu device) → per-frame          │  │ authority) → resolve(desired)  ││
 │  │ render_preview_cancellable_with_state →         │  │ → pin(lease) → SegmentSequen…  ││
 │  │ encoder.write_frame → finish → ffprobe →        │  │ → decode frame_at(ordinal) →   ││
 │  │ commit-only-if-current (fresh projection        │  │ publish INTO preview_delivery  ││
 │  │ recompute)                                      │  │ stamp CURRENT gen/revision     ││
 │  └─────────────────────────────────────────────────┘  └────────────────────────────────┘│
 │                                                                        ▲               │
 │  live worker (existing, lib.rs ~:8795): desired_index → CACHE SKIP ────┘ (marker)       │
 │                                                                        ──────► ring     │
 │  still path (render_frame_png, lib.rs): CACHE FAST PATH ──► PNG out                    │
 │  5 commands (commands.rs) → UI; status stream `octavius://preview-render-status`        │
 └────────────────────────────────────────────────────────────────────────────────────────┘
                            pure crate below, no Tauri
 rust/engine/crates/octavius-preview-cache (61 tests)
   error · fps · canonical · time · codec · profile · deps · key · manifest ·
   store · table · encoder · reader · queue
```

## 3. The mathematics

### 3.1 `FpsKey` — bit-exact frame-rate identity

29.97 vs 30000/1001 produce different transport grids, so keys are the
**normalized IEEE-754 double bits** — never rounded, never micros:

```
FpsKey(fps) = u64(fps.to_bits())          valid ⟺ fps ∈ (0.0, 1000.0] ∧ finite
budget_us(fps)  = round(1_000_000 / fps)
frames_in(s)    = round(fps · s)
```

⇒ `FpsKey(29.97) ≠ FpsKey(30000/1001)` because `to_bits` differs. A rounded key
could serve one grid's artifact on the other grid's transport — off-by-one-jitter
playback for the whole segment.

### 3.2 Time mapping (parity-pinned to `scene::time_at_frame`)

```
time_of_frame(f, fps)      = (f / fps) · 1000.0                  [ms]
range_start_frame(ms, fps) = ⌊max(ms,0)/1000 · fps⌋              [closed start]
range_end_frame(ms, fps)   = ⌈max(ms,0)/1000 · fps⌉               [exclusive end — a
                             render range must COVER the marks, so it rounds UP]
chunk_frames(c_s, fps)     = max(1, round(c_s · fps))            c_s = 2.0 s
```

| fps | chunk frames (2 s) |
|-----|--------------------|
| 23.976 | 48 |
| 25.0 | 50 |
| 30.0 | 60 |
| 60.0 | 120 |

`plan_chunks(range, c)` = contiguous half-open `[i·c, min((i+1)·c, N))` ranges;
the last chunk is short; never padded past `end_exclusive`.

### 3.3 Content identity (the key math)

A chunk is valid **by content identity, not by project revision**. The key:

```
PreviewSegmentKey {
    schema_version: 1
    sequence_id: String             (project.root_sequence_id — cancels cross-sequence reuse)
    frames: FrameRange
    dependency_hash: SHA-256-dep    (WHAT the pixels depend on)
    profile_hash:    SHA-256-prof   (HOW they are rendered)
}
artifact_stem = dep[0..16] + "_" + start[8 digs] + "_" + end[8 digs]   (hex-only, path-safe)
```

`dependency_hash` = `SHA-256` over the `CanonicalWriter` byte stream:

```
u64(schema_version) str(renderer_build_id="preview-render-v1")
str(codec_id)       u64(codec_profile_version=1)
str(encoder_args_hash) str(pixel_format) str(color_space)
< ChunkProjection.canonical bytes >
```

`profile_hash` = `SHA-256` over `u64(w) u64(h) u64(fps.bits) u8(tier)
u64(max_edge) str(pixel_format) str(color_space) str(codec_id)
u64(codec_version) str(encoder_args_hash) str(renderer_build_id)
u32(bake_raster_scale_milli=1000)`.

**Tier scales:** Quarter = 0.25, Half = 0.5, Full = 1.0; canvas scaled by the
tier, aspect-preserving, clamped at `DEFAULT_PROFILE_MAX_EDGE = 1280` longest
edge. `bake_raster_scale_milli = 1000` always — a bake renders the profile's own
resolution, never a governor-degraded approximation.

### 3.4 The canonical byte stream & projection completeness

`CanonicalWriter` emits a deterministic type-tagged byte stream
(LE u64s, length-prefixed strings, sorted collections). `ChunkProjection` carries
exactly what the evaluator can see for the chunk's extended time window:

- `frames`, `time_window_ms` (extended by `TemporalFootprint{before,after}` —
  effects that read neighbouring frames; `sequence_scope()` = ±i64::MAX/4 as the
  conservative whole-sequence invalidation),
- `fps`, `width`, `height`, `background`,
- `tracks` / `clips` / `transitions` (sorted vecs),
- `keyframe_tracks: BTreeMap<clip, BTreeMap<prop, KeyframeProjection>>`
  (source was `HashMap<HashMap<..>>` — sorted at this boundary),
- `global_grading`,
- `fonts: Vec<Font>` from `state.fonts`, each `url` carrying
  `runtime://sha256:<hex>` — a replaced font file changes glyph rasterization
  without changing any project field, so the content hash must be in the key,
- `assets: BTreeMap<src, AssetFingerprint{import_sha256?, size_bytes,
  mtime_unix_ms}>` — import-time sha256 when content-addressed
  (`runtime://sha256:` prefix), else a `(size, mtime)` stat probe;
  non-fingerprintable sources (http/file URLs) are excluded (proven by test).

**Completeness argument:** the evaluator
`EvaluationEngine::evaluate(&ProjectState, &FrameContext)` is pure and
`FrameContext` derives from the fields above ⇒ identical canonical bytes ⇒
identical pixels (up to the codec's own fidelity, which the key also pins).

### 3.5 Byte budget & eviction math

```
frame_bytes(p)  = 4 · w · h                     // RGBA in the encode pipe
chunk_bytes(p)  = c · frame_bytes(p)            // e.g. 60 × (4·1280·720) ≈ 221 MB raw
max_bytes       = 10 GiB     reserved_bytes     = 2 GiB     max_pins = 8
```

`ensure_capacity(incoming)`: evict least-recently-`note_access`ed **unpinned,
servable** index entries (delete artifact file + index row) until
`used + incoming ≤ max_bytes`; additionally consult the shell's free-space probe
(`GetDiskFreeSpaceExW` on the cache root) and refuse when the volume free space
would dip under `reserved_bytes`. A `ReaderLease` from `store.pin(key)` survives
across eviction attempts — pinned segments are never deleted; the lease un-pins
on drop.

Sketch of the remaining-capacity condition at each eviction step:

```
repeat: if used + incoming ≤ max_bytes ∧ (probe.map_or(true, |free| free − incoming ≥ reserved)) break
        victim = argmin over unpinned Ready entries of note_access time
        remove(victim.key)          // file + index; pinned keys are skipped
until pinned-only or nothing candidate ⇒ Err(StoreFull)
```

Slab/fragmentation is deleted along with each eviction; commit replaces
`index.json` **atomically** (write-temp → rename — Windows-safe), and a corrupt
index at boot is a **hard failure** (`reconcile` returns Err → service refuse →
commands report `preview_render_not_ready`), so a wedged cache can never
silently mimic green. Orphans (files with no index row, rows with no file) are
pruned recursively by `remove_unreferenced_files`, empty directories included.

### 3.6 Status coalescing

```
FLUSH_INTERVAL = 125 ms  ⇒  steady-state update rate ≈ 8 Hz
TERMINAL_GAP   = 33 ms   ⇒  terminal states (ready / failed / cancelled /
                            stale / missing) bypass the throttle ≈ 30 Hz
```

The broadcaster keeps a `BTreeMap<(start, end_exclusive), SegmentStatusDto>`
(keyed by tuple — `FrameRange` is not `Ord`); `insert_if_changed` is the dedupe
gate (the DTO derives `PartialEq`), so an unchanged field set never wakes the UI.
`rebuild_table` refuses to downgrade a live `rendering`/`queued` entry: it
checks `status.current_state(range)` and skips those rows in its update vec —
the bake worker owns terminal publication for its chunk.

### 3.7 Reader cadence & the skip-marker protocol

```
reader beat    T_r = 200 ms
skip marker    M := last_cached_published_frame (AtomicU64, init u64::MAX)
publish P(N)   reads R: M ← N        (only after the ring ACCEPTS)
live-skip test L(N): M == N          (plus enabled ∧ service bound)
```

**Correctness of the skip protocol.** Let the marker satisfy the invariant

> `M == N` ⇒ the ring currently holds a cached frame for index N that was
> accepted at the CURRENT generation/revision.

Maintained by construction: the only `M ← N` write is post-accept
(`preview_delivery.publish` returned Ok, which validates generation and
revision). Every path where the cache question for N is answered "no" — Live
territory, spawn failure, decode failure, dimension mismatch — executes
`clear_skip_if(N)` (a compare-exchange `N → u64::MAX`), so a stale marker can
outlive its backing frame by at most one reader beat (200 ms) and never past a
table rebuild that moved the expected keys. An edit that changes content without
moving the playhead therefore reliquishes the skip within one beat and the live
worker re-renders; a playhead that moves re-resolves the same way.

### 3.8 Channel B (still) size gate

`render_frame_png(time, w, h)` serves cache only when
`cached.width == w ∧ cached.height == h` **exactly** — no silent rescale of a
validated artifact (that would hide a profile mismatch behind dual letterboxing).
Any other case falls through to the live render unchanged.

## 4. File-by-file — the pure crate
`rust/engine/crates/octavius-preview-cache` (commit `54c8dda0` + uncommitted
fonts change in `deps.rs`; **61 tests green**, re-verified on 2026-10-23)

| File | Owns | Key API (verified signatures) |
|------|------|-------------------------------|
| `error.rs` | typed errors | `PreviewError::{InvalidFps, PlanError, EncoderFailed, DecoderFailed, StoreFull, …}`, `.code() -> &'static str` |
| `fps.rs` | §3.1 | `FpsKey::from_fps(f64) -> Result<Self>`, `.as_f64()`, `.bits()`, `.frame_budget_us()`, `.frames_in_seconds()` |
| `canonical.rs` | deterministic bytes | `CanonicalWriter::{u64,str,opt_str,tag}`, `.as_slice()`; `sha256_hex(bytes) -> String` |
| `time.rs` | §3.2 | `FrameRange::new(start, end_exclusive)`, `.contains/.intersects/.intersect/.len`; `time_of_frame`, `range_start_frame`, `range_end_frame`, `chunk_frames_for`, `plan_chunks` |
| `codec.rs` | §3 coding policy | `PreviewCodecPolicy::{LosslessFfV1, ProxyH264{crf}}`, `Default = ProxyH264{crf:18}`; `encoder_argv(w,h,fps,out) -> Vec<OsString>`; `decoder_argv(path)`; `probe_segment` → `SegmentProbe.parse(ffprobe stdout)` |
| `profile.rs` | §3.3 HOW-hash | tiers (`scale()` 0.25/0.5/1.0), `PreviewRenderProfile`, `scaled_canvas`, `build_profile`, `.frame_bytes()`, `.chunk_bytes(c)`, `.profile_hash()` |
| `deps.rs` | §3.4 projection | `project_chunk(state, frames, fps, assets, footprint) -> Result<ChunkProjection>`; `AssetFingerprint`, `AssetIdentityIndex::from_pairs`, `TemporalFootprint`; **fonts are `Vec<Font>` from `state.fonts` (`runtime://sha256:` urls), no `FontIdentity` parameter**; `write_canonical(&mut w)` |
| `key.rs` | §3.3 key | `expected_segment_key(sequence_id, &projection, &profile, renderer_build_id) -> Result<PreviewSegmentKey>`; `.artifact_stem()`, `.short_hash()` (first 16 hex); `ExpectedKeyMemo` |
| `manifest.rs` | persisted facts | `PreviewSegmentManifest{key, artifact_relative_path, codec_id, w, h, fps: FpsKey, chunk_start/end, expected/encoded_frame_count, byte_length, content_sha256, renderer_build_id, status}`; `PersistedArtifactStatus::{Ready, Quarantined{reason}}` |
| `store.rs` | §3.5 | `PreviewArtifactStore::open(root, CachePolicy)` + `.with_free_space_probe(probe)`; `lookup`, `artifact_path`, `temp_path`, `commit(...)`, `ensure_capacity`, `quarantine`, `note_access`, `pin -> Result<ReaderLease>` (drop = unpin), `snapshot`, `reconcile -> ReconcileReport`; lexical `assert_contained` (component normalization — avoids `\\?\` canonicalize mismatches); recursive `remove_unreferenced_files` + empty-dir pruning |
| `table.rs` | green-bar rows | `ChunkStatus{key, state, provenance}`, `ChunkStatusTable{snapshot_revision, profile_hash, chunks}`, `StatusTableHolder::{load, store, clear}` |
| `encoder.rs` | segment write | `PreviewSegmentEncoder::open(ffmpeg, out, w, h, fps, codec)`, `.write_frame(rgba)`, `.finish() -> PathBuf`, `.abort()`; rawvideo rgba stdin; `-g 1` `-bf 0` `-fps_mode passthrough` |
| `reader.rs` | segment read | `SegmentSequentialReader::open(ffmpeg, path, w, h, codec)`, `.frame_at(ordinal) -> DecodedFrame{rgba,w,h}` (decodes forward sequentially; restarts internally on backward ordinal), `.next_ordinal()`, `.path()`, `.close()`; Drop kills child |
| `queue.rs` | job scheduling | `PreviewRenderQueue::{next_job_id, enqueue(PreviewJob)->EnqueueOutcome{job_id, queued_chunks, duplicate_chunks, total_chunks}, take_next()->Option<(PreviewJob, ChunkJob)>, set_state, cancel(id)->bool, cancel_sequence, jobs(), state()}`; `PreviewJobState` + `is_terminal()`; `PreviewJob.cancel_flag: Arc<AtomicBool>` |

## 5. File-by-file — the shell module
`apps/desktop/src-tauri/src/preview_render/` (commit `2f85a29e` + uncommitted
slice-3 changes below; **16 tests green**)

### 5.1 `mod.rs`
Module docs + `pub mod` declarations + re-exports:
`pub use commands::{octavius_preview_render_{set_enabled, generate, cancel, status, clear}}`,
`pub use service::{PreviewRenderHolder, PreviewRenderService}`, `pub use
commands::default_cache_root`, `pub use status::STATUS_EVENT`; registers
`still`.

### 5.2 `service.rs` — the orchestrator (largest file)

```rust
pub struct RenderContext {          // WHAT the cache is keyed against right now
    revision: u64, sequence_id: String, fps: f64, canvas: (u32, u32),
    profile: PreviewRenderProfile, chunks: Vec<FrameRange>,
}
pub struct PreviewRenderShared { queue, store, table, status, context: Mutex<Option<Arc<RenderContext>>>,
    enabled: AtomicBool, tier: AtomicU8, table_identity: Mutex<(u64, String)>,
    stop, last_cached_published_frame: AtomicU64, gate: Gate, ffmpeg, app, fonts/… }

pub struct PreviewRenderService { pub shared: Arc<PreviewRenderShared> }
// methods: set_enabled(bool) (clears table + marker + publishes empty + wakes),
//          set_tier, enabled(), enqueue_render(&AppState, from_ms, to_ms) -> Result<String>  (job_id)
//          cancel(Option<&str>), clear_cache(), resolve_cached(&AppState, u64) -> Option<CachedSegment>,
//          status_snapshot() -> Arc<ChunkStatusTable>, chunk_covering(u64), shutdown()

pub struct PreviewRenderHolder(OnceLock<Arc<PreviewRenderService>>);
//   new(), bind(service)->bool, get(), service()->Result<Arc,_>  ("preview_render_not_ready"),
//   shutdown(), cached_frame_published(frame_index) -> bool   ← live-skip test (§3.7)
```

Free functions (workers' entry points — callable with only `shared`):

```rust
pub(super) fn sync_context(shared, state) -> Option<Arc<RenderContext>>
//  snapshot → fps sanity (0<fps≤1000) → build_profile(tier, canvas, fps, codec, 1280, RENDERER_BUILD_ID)
//  → sequence_frame_count(&project.state) → plan_chunks(0..N, chunk_frames_for(2.0, fps))
//  → RenderContext{revision, sequence_id = store.project.root_sequence_id, …}
//  → shared.store_context + status.context(rev, profile_hash, enabled, w, h, budget_us)

pub(super) fn rebuild_table(shared, state)
//  gate: !enabled → clear + return;  identity (revision, profile_hash) unchanged → return
//  for each planned chunk: projection_for(...) Err → Absent | expected_segment_key(...)
//  → store.lookup: Ready→Row::Ready(+provenance) | Quarantined→Failed | None→Missing
//  live-status protection: skip rows whose current_state is rendering/queued
//  → table.store + status.publish(updates)
```

`resolve_cached` **borrows** the store in the resolver closure so the same
handle pins + notes access afterwards (moved-value bug fixed).

### 5.3 `worker.rs` — the bake worker

Loop: `stop?` → `gate.wait_for_work(...)` → `queue.take_next()` → cancelled
short-circuit → `if context missing: sync_context` → `bake_chunk`:

1. `isolate_chunk(snapshot, job.cancel_flag)` — ONE clone of
   `{state: Arc<ProjectState>, providers, font_store, cancel}` per chunk.
2. `PreviewRenderContext::new_paused_preview(app_state.shared_gpu_device.clone())`
   — Shared GPU policy, never cold wgpu acquisition.
3. Per frame `f ∈ chunk`: `render_preview_cancellable_with_state(ctx, state, f,
   &providers, &font_store, raster_scale=1.0)` → `RenderedFrame{rgba}` →
   `encoder.write_frame(rgba)` → status publish (broadcaster coalesces) →
   `cancelled = isolated.is_cancelled()` per frame.
4. `encoder.finish() → ffprobe count/pix_fmt/dims validate` →
   **commit-only-if-current**: recompute the expected key from a FRESH
   projection; equal ⇒ `store.commit` else delete temp (edit landed mid-bake).
5. Every failure/cancel path: `encoder.abort()`, temp file removed, terminal
   status (`cancelled_wire()` literal / `Failed{code,message}` → `failure_outcome`).

```rust
enum LoopBreak { Cancelled, Failed { code: String, message: String } }
```

### 5.4 `reader.rs` — the reader worker (channel A)

Per beat: close reader when disabled (marker ← u64::MAX) → `sync_context` if
missing → `rebuild_table` → `desired_index()` → marker dedupe
(`M == desired` ⇒ skip pass) → `resolve(desired, table, store.lookup)` →

- **Live** → `clear_skip_if(desired)`, continue (live must render);
- **Cached** → `pin` lease for the whole decode → open/switch the ONE persistent
  `SegmentSequentialReader` (keyed by segment start; reopen on error; switch =
  close old + open new) → `frame_at(hit.ordinal)` → decode error = close reader +
  `clear_skip_if`, serve live next tick → **dimension gate**
  (`decoded.w/h == preview config w/h`) → build `RenderedFrame { key:
  PreviewFrameKey::at_time(time_of_frame(N, fps), fps, w, h), …, encoded_png:
  None, skipped_sources: [] }` + `FrameControl::new(N, time_us, CURRENT
  generation, CURRENT snapshot_revision)` → `preview_delivery.publish` →
  **on Ok only**: `M ← N` (the live-skip signal; §3.7 invariant).

```
fps for time_of_frame = shared.render_context().fps (fallback 30.0 — mirroring scene::)
```

### 5.5 `resolver.rs` — the ONE decision both channels use (8 tests)

```rust
pub enum FrameSource { Live, Cached(CachedSegment) }
pub struct CachedSegment { key: PreviewSegmentKey, ordinal: u64, width: u32,
                           height: u32, artifact_relative_path: String }
pub fn resolve(frame_index: u64, table: &ChunkStatusTable,
               lookup_manifest: impl Fn(&PreviewSegmentKey) -> Option<PreviewSegmentManifest>)
    -> FrameSource
//   chunk_for(frame) → chunk.key expected → manifest lookup: Ready ⇒ Cached{ordinal = frame − start}
//   anything else (Quarantined, absent) ⇒ Live — never a best guess.
//   The lookup closure keeps this pure: callers inject store lookups; tests inject fixtures.
```

### 5.6 `isolate.rs` — the bake isolation boundary (8 tests)

- `CHUNK_SECONDS: f64 = 2.0` (single source of truth for §3.2 chunking).
- `projection_for(state, frames, fps, assets_base) -> Result<ChunkProjection>`
  — builds the REAL asset index (`AssetIdentityIndex::from_pairs`) from the
  store's assets (import sha256 / stat probe) and projects fonts from
  `state.fonts`.
- `isolate_chunk(snapshot, job_cancel) -> Option<IsolatedChunk>` — cancelled ⇒
  None; else
  `IsolatedChunk{state, providers, font_store, cancel: Arc<AtomicBool>}` with
  `is_cancelled()` per frame.
- `TemporalFootprint` defaults/distinctions; snapshot cloning rules; tests pin
  chunk ranges at 23.976/25/30/60 fps (48/50/60/120).

### 5.7 `status.rs` — coalesced UI stream

```rust
pub const STATUS_EVENT: &str = "octavius://preview-render-status";
pub struct StatusBroadcaster { /* Mutex<Inner> + Condvar flusher thread */ }
//   publish(impl IntoIterator<Item = (FrameRange, SegmentStatusDto)>)  — insert_if_changed
//   context(revision, profile_hash, enabled, w, h, frame_budget_us)
//   set_active_job(Option<String>);  current_state(&FrameRange) -> Option<String>
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all="camelCase")]
pub struct SegmentStatusDto { start_frame, end_frame_exclusive, state: String /* wire */,
    expected_key_hash, completed_frames, total_frames, failure_code, failure_message }
pub fn state_to_wire(PreviewSegmentState) -> &'static str   // ready|failed|stale|missing|rendering|queued
pub fn cancelled_wire() -> &'static str                     // literal "cancelled"
```

### 5.8 `commands.rs` — the 5 bridge commands (UI surface)

```rust
#[tauri::command] pub async fn octavius_preview_render_set_enabled(state, enabled: bool) -> Result<(), String>
#[tauri::command] pub async fn octavius_preview_render_generate(state, from_ms: Option<f64>, to_ms: Option<f64>, tier: Option<String>) -> Result<String, String> // job id
#[tauri::command] pub async fn octavius_preview_render_cancel(state, job_id: Option<String>) -> Result<(), String>            // None ⇒ cancel all
#[tauri::command] pub async fn octavius_preview_render_status(state) -> Result<PreviewRenderStatusWire, String>               // first paint + tests
#[tauri::command] pub async fn octavius_preview_render_clear(state) -> Result<(), String>
// wire DTOs: SegmentStatusWire{start/end/state/expectedKeyHash/totalFrames},
//            PreviewRenderStatusWire{enabled, snapshotRevision, profileHash, width, height, segments}
pub fn default_cache_root() -> Option<PathBuf>   // %LOCALAPPDATA%\OctaviusStudio\cache\preview-render\v1
pub fn windows_free_space_probe() -> FreeSpaceProbe // GetDiskFreeSpaceExW, `*mut u64` params (no ULARGE_INTEGER)
```

All five resolve through `holder.service()?` — **fail loudly** with
`preview_render_not_ready` when the service never bound (no ffmpeg /
LOCALAPPDATA). `status` triggers `rebuild_table` first so tests and first paint
see truth.

### 5.9 `still.rs` — channel B helper (committed `7ddedbf7`)

```rust
pub fn cached_still(shared, frame_index: u64, width: u32, height: u32) -> Option<DecodedFrame>
//   enabled ∧ resolver::resolve == Cached ∧ dims == requested EXACTLY
//   ⇒ pin(lease) for the WHOLE decode → SegmentSequentialReader → frame_at(ordinal)
//     → close; decode failure logs debug + falls through to live.
pub fn cached_still_for(app_state, frame_index, w, h)   // unbound holder ⇒ None (live path untouched)
```

## 6. The `lib.rs` weaves (slice 3 — **committed `7ddedbf7`**)

| Site | What it does |
|------|--------------|
| `mod preview_render;` + `use preview_render::commands::{…5 fns…}` | registration |
| `AppState.preview_render: PreviewRenderHolder` + ctor `PreviewRenderHolder::new()` | late binding field |
| `run()` setup block | service construction (`default_cache_root()` + free-space probe) → `bind()`; failure = `tracing::warn!` and commands report not-ready |
| `generate_handler![…]` | the 5 commands |
| `render_frame_png` (~:5930) — **channel B fast path** | after the superseded-pre-render gate: `frame_index = ⌊time_ms·fps/1000⌋` (fps `select_fps(&snapshot.project)`); `cached_still_for(self, …)` hit ⇒ `base64` PNG, `skipped_sources: []`, current `revision`, log `[NATIVE-PREVIEW][RENDER] … CACHE …` |
| live worker boundary 4 (~:8835) — **channel A skip** | `if state.preview_render.cached_frame_published(desired.frame_index) { tick line "cache-hit"; next_tick = +33 ms; continue; }` |
| `supersede_preview_for_edit` (~:514) — **wake hook** | `service.shared.gate.wake()` so the table rebuild + marker clear begin on the edit boundary instead of the next 200 ms beat |

`apps/desktop/src-tauri/Cargo.toml`: `octavius-preview-cache` path dep +
`Win32_Storage_FileSystem` windows feature.

## 7. Verification gates & current numbers

| Gate | Result |
|------|--------|
| `cargo test -p octavius-preview-cache` | **61 passed** (re-verified after the fonts/FpsKey work) |
| `cargo test preview_render` (shell) | **16 passed** (isolate + resolver) |
| `cargo check` (src-tauri) | clean; **zero warnings** from `preview_render/**` (44 pre-existing lib warnings untouched) |
| `cargo test --lib -- --test-threads=1` (serial, commit gate, log `%TEMP%\opencode\lib_tests_commit_gate.log`) | **1029 passed, 0 failed, process exits cleanly** |
| parent baseline (slice-3 stashed, same toolchain + tree dirt) `cargo test --lib` parallel ×2 | **1029 passed, clean exits, twice** (`parent_run1.log`/`parent_run2.log`) |
| modified tree `cargo test --lib` parallel ×3 | 1 green, 2 abort at **teardown** `STATUS_HEAP_CORRUPTION (0xc0000374)` after every assertion had passed |
| encoder argv contract | `-g 1`, `-bf 0`, `-fps_mode passthrough`, output path is exactly ONE argv element |

### 7.1 TRACKED ISSUE — parallel-mode teardown abort (unresolved, NOT pre-existing)

Extra full `cargo test --lib` run while resolved: serial reruns on the exact
committed content are deterministic clean; parallel-mode teardown abort remains
reproducible only in parallel mode. Evidence for the record:

- Crash signature: every test passes; binary aborts during process teardown
  (after `test result: ok`), exit `0xc0000374`. Flaky: first-ever parallel run
  was fully green; abort rate since ≈2-of-3.
- Parent controls: with this slice's diff stashed (shell at `2f85a29e` + the
  restored fonts `deps.rs`, so it compiles), two parallel runs finished clean.
  **The abort therefore does not reproduce on the parent and is NOT labelled
  pre-existing.** It stays unattributed among (a) the slice-3 runtime delta
  (code analysis says the hooks are inert during tests — service unbound,
  `render_frame_png` fast path resolves `holder.get() → None`), (b) build/link
  nondeterminism, (c) pre-existing teardown races that parallel-parent runs
  simply have not hit yet (2 samples).
- Gate policy per decision protocol: the serial full-suite run (deterministic,
  clean including process exit) is the commit gate, and it passed on the exact
  committed content. Also: intermediate HEAD was a broken checkout (isolate.rs
  5-arg call vs deps.rs 6-arg def) until this commit.
- Exit criterion to close: one clean full-suite parallel run on a build that
  includes this slice, without downgrading suites or retries.

## 8. Remaining work — the committed plan

1. ~~**Slice-3 commit**: commit
   `apps/desktop/{src/lib.rs, src/preview_render/**, Cargo.toml, Cargo.lock}` +
   `rust/engine/crates/octavius-preview-cache/src/deps.rs` (fonts projection) —
   **done: `7ddedbf7`**, never touching the user's transition-porting files.
2. **Frontend (stage 7)**: `native-preview-render-client.ts` over
   `apps/editor-ui/src/features/editor/bridge/native-invoke.ts` (5 wrappers);
   timeline bar tile under the ruler (canvas strip, `pixelsPerMs`; emerald =
   ready, amber = rendering/queued with progress, sky = stale, red =
   failed/cancelled, white/5 = missing); Render panel entries (Render In-to-Out,
   tier select, cancel, clear, job list); menu + Enter-key shortcut wiring; the
   `octavius://preview-render-status` listener (with the ~8 Hz coalescing the
   backend already guarantees).
3. **Allowlist (stage 7b)**: 5 command entries + the status event in
   `verify/bridge-wiring-allowlist.json` — `reason` + `ledger` + `contractTest`
   + `wiredOn` each.
4. **Stage 8 verification**: packaged app; real media; measured bake throughput
   vs live (the §3.2 chunking turn-over point); decide whether the
   profile-dims-mismatch publish gate needs loosening (or auto-rebake on
   dimension change).

## 9. WHERE YOU ARE RIGHT NOW (precise)

- **Stages 1–7 of 8 complete and committed** (`54c8dda0` crate core, `2f85a29e`
  shell module, `7ddedbf7` shell weaves, stage-7 commit = frontend + allowlist).
  The pipeline is user-visible: the emerald/amber strip under the timeline
  ruler, the control popover (enable / tier / Render In-to-Out / Cancel /
  Clear), Sequence menu items, and the guarded Enter shortcut — all funneling
  through ONE window event and ONE status stream.
- Stage 7 pieces: `bridge/native-preview-render-client.ts` (5 gate-visible
  legs + DTOs), `hooks/use-preview-render-status.ts` (single subscription +
  first pull + actions + funnel), `timeline/preview-render-bar.tsx`
  (ruler-pixel-locked canvas + popover), timeline.tsx mount + Enter shortcut,
  menu-bar.tsx Sequence items, `tests/native-preview-render-contract.test.ts`
  (11 contract tests, node:test), 6 allowlist entries, and the
  bridge-wiring-gate now understanding command definitions re-exported from
  shell modules (145 defined/145 registered, PASS).
- **Track A (open)**: parallel-mode teardown abort §7.1 — unresolved, closes
  only with a clean parallel full-suite run.
- **Stage 8 (remaining)**: packaged-app verification with real media —
  measured bake throughput vs live rendering (the §3.2 chunking turn-over
  point), the cached-playback feel, and the profile-dims-mismatch publish
  gate decision (§3.8) against real profile switches. Protocol below.

## 10. Stage 8 protocol — packaged verification (measured, not vibes)

Build: `cargo build --release` (shell) then the packaged run via
`pnpm tauri build` in `apps/desktop` (frontend bundle + installer). All
measurements on the packaged binary with REAL media, never the dev server.

### 10.1 Bake throughput vs live (the §3.2 turn-over point)

For each profile tier (quarter / half / full) on a representative project
(4K or heavy effects source):

1. Note the live render cost per frame: the preview-perf panel
   (`octavius_preview_perf_snapshot`) already reports per-stage timings —
   record `render` ms/frame while playing with the cache DISABLED.
2. Enable, Render In-to-Out over the full sequence, and read the bake
   worker throughput from the status stream + logs
   (`[NATIVE-PREVIEW][BAKE]` lines): frames/second while biscuits close.
3. The turn-over claim to verify: bake (all-intra, one big decoder, batched
   chunks) must be faster than the live per-frame render cost, or the green
   bar would never catch up. Threshold to record: bake_fps >= live_fps_k.
4. Record chunk miss cost too: with the cache cold, confirm playback stays
   smooth (channel A/B falls through to live without stalls>1 missed vsync).

### 10.2 Cached playback feel

1. With the bar fully ready, scrub and play across the range: the reader
   publishes at 5 Hz against the ring — confirm NO re-render of cached
   frames ([NATIVE-PREVIEW][RENDER] lines show `CACHE` for stills and the
   live worker prints `cache-hit` ticks on channel A).
2. Sub-second seeks must never block on cache I/O (contract §2 invariant 3):
   instrument via the preview-perf `deliver` stage p95, before/after.

### 10.3 The profile-dims-mismatch gate decision (§3.8)

Bake a range at quarter, then switch the preview profile to full:

- Current behavior: published chunks mismatch the profile dims → gate
  downstream (reader resolves NotCached; live path renders; bar goes stale).
- Measure: does the stale → re-bake loop recolor the bar to emerald without
  a manual re-render? If auto-rebake is excruciatingly slow on real media,
  record the argument for/against loosening the per-chunk rescale gate.

### 10.4 Exit criteria

- [ ] Release binary builds warning-clean for `preview_render/**`.
- [ ] Bake throughput number recorded per tier (§10.1.3).
- [ ] Cached playback: zero blocking frames on a warm cache (§10.2.2).
- [ ] §10.3 decision recorded (keep gate / loosen / auto-rebake).
- [ ] Clean full-suite PARALLEL run on the shipped commit (Track A §7.1).
