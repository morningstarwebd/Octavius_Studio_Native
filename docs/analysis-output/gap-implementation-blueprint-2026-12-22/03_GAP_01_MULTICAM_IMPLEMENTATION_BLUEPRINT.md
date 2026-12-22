# 03 · GAP-01 MULTICAM EDITING IMPLEMENTATION BLUEPRINT

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell), inspected 2026-12-22.
- **Mode:** read-only repo inspection. No builds, no tests, no source modification. The only writes are this document and blueprint 04.
- **Target hardware for budgets:** 8 GB RAM, GTX 1650-class GPU, Windows (baseline `i5-10300H/GTX 1650`,
  `analysis-output/forensic-2026-12-21/BENCHMARK_BASELINE.json`, cited by the companion proxy blueprint).
- **Companion inputs:** `analysis-output/competitive-intelligence/GAP_ANALYSIS_CODE_LEVEL.md` GAP-01,
  drafts 01 (`01-frontend-editor-ui.md`), 02 (`02-core-model-editing.md`) and 03
  (`03-app-dispatch-persistence.md`).
- **Anchor discipline:** every anchor below was re-opened in source in this session. Where an input
  draft anchor was stale or a claim could not be reproduced, it is corrected here and marked.

## Evidence legend

| Label | Meaning |
|---|---|
| **VERIFIED** | Read directly in source at the cited `path:line`. |
| **PARTIALLY VERIFIED** | Some anchors read; the rest of the area only sampled. |
| **INFERRED** | Conclusion reasoned from verified facts; not itself in source. |
| **NOT FOUND** | Absent from a stated search boundary; the boundary and method are recorded. |
| **NOT TESTED** | No runtime/build executed; behaviour unproven. |
| **BLOCKED** | Cannot be settled on this host (no runtime, no benchmark, no device). |

Everything proposed in E2–E8 is **PROPOSED** and **NOT TESTED**. No performance number is measured.
No multicam code exists today; this document designs it from the existing primitives.

---

## E1 · EXISTING IMPLEMENTATION MAP

### E1.1 The document model has no multicam concept (NOT FOUND; model itself VERIFIED)

The project is a flat, id-keyed document. `Project` owns the root sequence pointer plus typed maps
for sequences, tracks, clips and transitions, and opaque JSON maps for assets/effects/captions/
keyframes/markers:

```rust
// rust/engine/crates/octavius-core/src/model.rs:1170-1201 (abridged, field lines exact)
pub struct Project {
    pub id: String,                    // :1171
    pub name: String,                  // :1172
    pub version: u32,                  // :1174
    pub root_sequence_id: String,       // :1175
    pub sequences: HashMap<String, Sequence>,   // :1177
    pub tracks: HashMap<String, Track>,         // :1179
    pub clips: HashMap<String, Clip>,           // :1181
    pub assets: HashMap<String, serde_json::Value>,   // :1183
    pub effects: HashMap<String, serde_json::Value>,  // :1185
    pub transitions: HashMap<String, Transition>,     // :1187
    pub captions: HashMap<String, serde_json::Value>, // :1189
    pub keyframes: HashMap<String, serde_json::Value>,// :1191
    pub markers: HashMap<String, serde_json::Value>,  // :1193
    pub ui: UiState,                   // :1195
    pub uploads: Vec<UploadedFile>,     // :1197
    pub folders: Vec<ProjectFolder>,    // :1199
    pub media_assets: Vec<MediaAsset>,  // :1201
    // ... fonts, keyframes_by_clip, background, view_timeline, markers,
    //     source_markers, global_grading, master_volume (:1205-1222)
}
```

`Clip` carries timeline and source ranges but no angle/group/source-set field:

```rust
// model.rs:113-176 (field lines exact; comments removed)
pub struct Clip {
    pub id: String,                          // :114
    pub clip_type: ClipType,                 // :116
    pub track_id: String,                    // :117
    pub asset_id: Option<String>,            // :133
    pub name: String,                        // :135
    pub display: TimeRange,                  // :136
    pub trim: TimeRange,                     // :137
    pub transform: Transform,                // :139
    pub details: serde_json::Value,           // :141
    pub applied_effects: Vec<AppliedEffect>,  // :143
    pub effect_ids: Vec<String>,              // :145
    pub keyframe_ids: Vec<String>,            // :147
    pub metadata: Option<serde_json::Value>,  // :149
    pub link_group_id: Option<String>,        // :151
    // rotoscope fields :153-161, label :163, is_merged :165,
    // merged_clip_data :167, source_fps :169, source_duration :171,
    // insertion_in :173, insertion_out :175
}
```

`Track` is a lane, and `TrackGroup` is a lane *category* (video/audio/text/subtitle), not an edit
group entity:

```rust
// model.rs:209-231
pub enum TrackType { Video, Audio, Text, Caption, Overlay, MotionGraphic }
pub enum TrackGroup { Video, Audio, Text, Subtitle }   // :223-231
```

```rust
// model.rs:251-279 (abridged)
pub struct Track {
    pub id: String,                    // :252
    pub track_type: TrackType,         // :254
    pub group: TrackGroup,             // :255
    pub name: String,                  // :256
    pub order: i32,                    // :257
    pub locked: bool,                  // :259
    pub muted: bool,                   // :261
    pub hidden: bool,                  // :263
    pub clip_ids: Vec<String>,         // :265  authoritative membership
    pub paired_track_id: Option<String>, // :267
    pub format: Option<AudioTrackFormat>, // :270
    pub solo: bool,                    // :274
    pub applied_effects: Vec<AppliedEffect>, // :278
}
```

`Sequence` is the timeline container; only the root sequence is ever used (E1.3):

```rust
// model.rs:286-301
pub struct Sequence {
    pub id: String,                  // :287
    pub name: String,                // :288
    pub duration: f64,               // :290
    pub fps: f64,                    // :292
    pub canvas: CanvasSize,          // :293
    pub track_ids: Vec<String>,      // :294
    pub background: Background,      // :295
    pub timebase: Option<SequenceTimebase>, // :297
    pub pixel_aspect: Option<PixelAspect>,  // :300
}
```

**Absence claim (NOT FOUND).** Search method: repo-wide content search for
`multicam|multi_cam|multicamera` over all `*.rs`, `*.ts`, `*.tsx` under
`D:\Octavius_Studio_Native` (vendor/node_modules included by the search boundary) returned
**zero matches**. The Rust model and the TypeScript `Project` interface
(`apps/editor-ui/src/features/editor/engine/engine-core/types/part_01.ts:8-50`) contain no angle,
group, or multicam field. The 118-variant command surface (E1.8) contains no multicam command.

### E1.2 Grouping primitives that DO exist (VERIFIED, but not edit groups)

- **Link groups** are a string on each clip, not an entity:
  ```rust
  // model.rs:150-151
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub link_group_id: Option<String>,
  ```
  - `LINK_CLIPS` mints `link-<uuid>` and writes it to every listed clip; `UNLINK_CLIPS` sets
    `None`. Both return `true` unconditionally:
    ```rust
    // rust/engine/crates/octavius-core/src/reducer/reduce.rs:233-252
    EditorCommand::LinkClips { clipIds } => {
        if clipIds.len() < 2 { return false; }
        let group = format!("link-{}", uuid::Uuid::new_v4());
        for id in &clipIds {
            if let Some(c) = project.clips.get_mut(id) { c.link_group_id = Some(group.clone()); }
        }
        true
    }
    EditorCommand::UnlinkClips { clipIds } => {
        for id in &clipIds {
            if let Some(c) = project.clips.get_mut(id) { c.link_group_id = None; }
        }
        true
    }
    ```
  - Resolution is a linear scan every call (`octavius-core/src/reducer/clips.rs:194-207`), and a
    second copy exists in the ripple planner (`ripple_delete/scope.rs:145-160`).
  - Split mints **new** link groups for multi-clip groups (`reducer/clips.rs:431-433`);
    overwrite re-links a split tail (`timeline_ops.rs:586`).
  - There is no registry of groups, no reference count, no owner, and no way to enumerate groups
    except by scanning clips. **INFERRED consequence:** a multicam group must not be built on
    `link_group_id` alone; it needs its own owned record.
- **Track pairing** (`paired_track_id`, `model.rs:267`) pairs V↔A lanes, and is one-directional
  in the sense that both sides are set at creation (`model.rs:1253-1269`). `UPDATE_TRACK` cannot
  clear a pairing (`Option<String>` absent means "no change", `commands.rs:111-128`).
- **Track order** is duplicated: `Sequence.track_ids` is authoritative, and `Track.order` is a
  secondary sort key:
  ```rust
  // octavius-core/src/selectors.rs:30-48
  pub fn select_ordered_tracks(project: &Project) -> Vec<&Track> {
      let mut v: Vec<&Track> = project.sequences.get(&project.root_sequence_id)
          .map(|s| s.track_ids.iter().filter_map(|id| project.tracks.get(id)).collect())
          .unwrap_or_default();
      v.sort_by(|a, b| track_group_rank(&a.group).cmp(&track_group_rank(&b.group))
          .then_with(|| a.order.cmp(&b.order)));
      v
  }
  ```

### E1.3 Only the root sequence exists in practice (VERIFIED)

`Project.sequences` is a map, but every reducer and selector path uses the root:

- Reducer `ADD_TRACK` mutates `project.sequences.get_mut(&project.root_sequence_id)`
  (`reduce.rs:44`).
- Selectors read `root_sequence_id` for frame rate, duration, content end
  (`selectors.rs:35,66,94,258`).
- The project settings dialog states it explicitly:
  `apps/editor-ui/src/features/editor/settings/project-settings-dialog.tsx:272`:
  "Octavius currently maintains one root sequence. Independent additional sequences are not
  implemented."
- `octavius-core/src/selectors.rs:61-64` mentions nested-sequence clips in a comment
  ("Nested-sequence internal clips are not counted ... a nested sequence clip on a root track
  counts as one instance"), but no nested-sequence clip type or command exists.

**INFERRED:** a multicam design cannot rely on nested sequences unless sequence-scoped dispatch
and a sequence-clip type are added first. That is a much larger change than a multicam group record.

### E1.4 Compound-clip precedent: merged clips (VERIFIED, with two hard limits)

The only compound representation today is a merged clip: a clip with `is_merged: true` and a
recursive `merged_clip_data: Option<Vec<Clip>>` (`model.rs:164-167`).

- Merge requires exactly two adjacent clips of the same type on the same track
  (`reducer/clips.rs:537-557`), refuses video/audio with effects (`:558-562`), plans transition
  retargeting before mutation (`:592-610`), merges keyframe bags (`:611-616`), and builds the
  compound at `:617-650`.
- Unmerge restores children, retargets transitions, partitions keyframes
  (`reducer/clips.rs:33-74`).
- Evaluation understands merged clips (`rust/export/crates/snapshot/src/project_state.rs:240-319`;
  `rust/export/crates/evaluation/src/clip_eval.rs:130-144`).
- **Limit 1:** the audio snapshot writer deliberately drops child data:
  ```rust
  // rust/engine/crates/octavius-playback/src/audio_export.rs:199-200
  is_merged: Some(c.is_merged),
  merged_clip_data: None,
  ```
- **Limit 2:** a merged clip is a single source at a time; `merged_clip_data` has no selector,
  no angle ids, and no per-time choice. Merging all angles and choosing one would need new
  evaluation semantics.

**INFERRED:** `merged_clip_data` is a shape precedent for "compound clip" but not a usable
multicam container without a renderer and audio change.

### E1.5 Source-time mapping (VERIFIED)

The playback projection is the single preview-side resolver:

```rust
// rust/engine/crates/octavius-playback/src/scene/projection.rs:609-620
pub struct ActiveClipContext {
    pub clip_id: String,
    pub track_id: String,
    pub track_order: i32,
    pub local_ms: f64,   // timeMs - display.from
    pub source_ms: f64,  // trim.from + local * effectiveRate
    pub effective_rate: f64,
}
```

```rust
// projection.rs:624-656 (abridged)
pub fn effective_playback_rate(clip: &Clip) -> f64 {
    // details.playbackRate (default 1, floored 0.0625) * details.timeRemap / 100
}
pub fn clip_time_context(clip: &Clip, time_ms: f64) -> ActiveClipContext {
    let local_ms = (time_ms - clip.display.from).max(0.0);
    let rate = effective_playback_rate(clip);
    ActiveClipContext { clip_id: clip.id.clone(), track_id: clip.track_id.clone(),
        track_order: 0, local_ms, source_ms: clip.trim.from + local_ms * rate, effective_rate: rate }
}
```

`active_clips_at` filters `display.from <= t < display.to`, sorts by `display.from`, and attaches
track order (`projection.rs:658-688`). `evaluate_scene` converts the project to `ProjectState`,
evaluates, and returns a frame (`:690-707`).

There is a second, strongly typed three-domain mapping in the clipping crate
(`source media ms`, `visible source window`, `timeline ms`), which is the best existing contract
to reuse conceptually:

```rust
// rust/engine/crates/octavius-clipping/src/timebase.rs:67-75
pub struct SourceMapping {
    media_duration: SourceMediaTimeMs,
    visible_from: SourceMediaTimeMs,
    visible_to: SourceMediaTimeMs,
    display_from: TimelineTimeMs,
    display_to: TimelineTimeMs,
}
```

Its constructor rejects invalid or out-of-range values instead of clamping
(`timebase.rs:87-131`), and `candidate_is_visible` / `validate_render_range` gate ranges
(`:166-194`).

The exact rational clock and conversion utilities are `octavius-core/src/time.rs:10-12,
114-306`, `temporal.rs:32-54`, `time_convert.rs:249-348`, `wire_time.rs:56-88`.

### E1.6 Playback source selection at one instant (VERIFIED)

- Video preview evaluates **every** clip and marks visibility purely by display range and
  transition windows:
  ```rust
  // rust/export/crates/evaluation/src/clip_eval.rs:41
  let in_display_range = ctx.time_ms >= clip.display.from && ctx.time_ms < clip.display.to;
  // :89
  let visible = in_display_range || in_transition_window;
  ```
  Track `hidden` **is** honoured for visual clips by the evaluator
  (`rust/export/crates/evaluation/src/clip_eval.rs:153-154`: hidden visual tracks contribute no
  pixels) and by the playback fast path (`octavius-playback/src/fast_path.rs:324-330`), and by
  export validation (`snapshot/src/validate.rs:296-305`). It is **not** honoured for audio
  (`clip.clip_type != SnapshotClipType::Audio` is the guard), so a hidden angle lane would still
  play its audio.
- Layering is track order:
  ```rust
  // rust/export/crates/evaluation/src/clip_eval/compositing.rs:8-21
  pub fn compute_z_index(project: &ProjectState, clip: &Clip) -> i32 {
      let track_order = project.tracks.iter().find(|t| t.id == clip.track_id)
          .map(|t| t.order as i32).unwrap_or(0);
      let is_adjustment = clip.clip_type == SnapshotClipType::Adjustment;
      if is_adjustment { track_order * 1000 + 500 } else { track_order * 1000 }
  }
  ```
- Audio is prepared for **all** clips in the snapshot, sorted deterministically:
  ```rust
  // rust/engine/crates/octavius-playback/src/audio_session.rs:1934-1945
  // Deterministic clip order - the same ordering `render_audio` mixes in
  // (`display.from`, then `id`) ...
  let mut clips: Vec<&ExportClip> = snapshot.clips.iter().collect();
  clips.sort_by(|a, b| a.display.from.partial_cmp(&b.display.from)
      .unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.id.cmp(&b.id)));
  ```
  The session is created from `project_to_audio_snapshot(project)`
  (`audio_session.rs:1902-1918`; snapshot builder `audio_export.rs:208-282`).

**INFERRED:** if all angles exist as ordinary overlapping clips, preview and export composite/
mix every angle simultaneously. A multicam representation must resolve to one angle *before*
these projections, or materialize only the chosen angle.

### E1.7 Viewer surfaces (VERIFIED)

- The frame-delivery contract admits exactly one live stream per monitor:
  ```rust
  // apps/desktop/src-tauri/src/commands/preview_stream.rs:21-27
  /// Attaching replaces any previous channel: exactly one stream
  /// is ever live, and the newest attach wins.
  ```
  Monitor binding keys are `"program" | "source"` (`apps/editor-ui/src/features/editor/player/
  preview-context.ts:34-52`); context kinds are Live, PausedStill, CachedPreview, HistoricalVcs,
  SourceLive (`:13-22`).
- The Source Monitor is the existing multi-source surface: it keeps an `openSources` list in UI
  state but only one **active** native session, because `octavius_source_open` explicitly
  "Open (or replace) the active source session" (`apps/desktop/src-tauri/src/commands/
  source_monitor.rs:25-27`). The store polls the active session at 250 ms
  (`source-monitor-store.ts:101-131`), and keeps per-entry `sessionId`, duration, fps, in/out
  (`:41-54,166-205`).
- The Source Monitor stream is independent of the Program stream
  (`commands/source_stream.rs:1-6,67-100`).

**INFERRED:** an angle viewer can reuse the Source Monitor model (switch the active angle), but a
simultaneous N-up grid is not supported by the one-stream-per-monitor contract. A grid needs a
Rust-side composite or N still requests (E3.7).

### E1.8 Media metadata available for sync (VERIFIED)

`MediaAsset` and its probe have duration/width/height/fps/probe/paths but **no timecode**:

```rust
// octavius-core/src/model.rs:1067-1115 (abridged)
pub struct MediaAsset {
    pub id: String,                 // :1068
    pub name: String,               // :1069
    pub kind: String,               // :1070
    pub duration: Option<f64>,      // :1072
    pub width: Option<u32>,         // :1074
    pub height: Option<u32>,        // :1075
    pub fps: Option<f64>,           // :1078
    pub probe: Option<serde_json::Value>, // :1080
    // ... persist_status, asset_ref, decode_strategy, native_path, source_url,
    //     provenance, storage_mode :1099, content_hash :1105, size_bytes :1110,
    //     source_review :1114
}
```

```rust
// model.rs:1025-1039
pub struct StoredMediaProbeV1 {
    pub schema_version: u32,          // :1026
    pub duration_ms: Option<f64>,     // :1027
    pub width: Option<u32>,           // :1028
    pub height: Option<u32>,          // :1029
    pub fps: Option<f64>,             // :1030
    pub sample_rate: Option<u32>,     // :1031
    pub channels: Option<u16>,        // :1032
    pub format_name: Option<String>,  // :1033
    pub video_codec: Option<String>,  // :1034
    pub audio_codec: Option<String>,  // :1035
    pub rotation_deg: Option<f64>,    // :1036
    pub vfr: bool,                   // :1037
    #[serde(flatten)] pub extra: BTreeMap<String, serde_json::Value>, // :1038
}
```

The probe parser reads exactly those fields from ffprobe and has no timecode:

```rust
// rust/engine/crates/octavius-media/src/media_probe.rs:34-60
pub struct MediaProbe {
    pub duration_ms: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    pub format_name: Option<String>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub rotation_deg: Option<f64>,
    pub vfr: bool,
}
```

**Absence claim (NOT FOUND):** `timecode` over `rust/engine/**/*.rs` matches only the MXF I/O
in `craft-media/src/mxf/*` (writer/reader/timecode formatting). `octavius-media/src` has zero
matches; the ffprobe invocation at `media_probe.rs:84-95` requests
`-show_format -show_streams`, so the raw JSON may carry tags, but the parsed `MediaProbe` drops
them. Import path: `PreparedMediaImport` (`octavius-app/src/media_ops.rs:193-212`), probe at
`:312-350`, commit at `:364+`; asset registry record `AssetRecord` has duration/width/height/fps/
rotation/vfr only (`octavius-media/src/registry.rs:37-62`).

### E1.9 Waveform analysis already exists (VERIFIED) and is the sync building block

The audio analysis crate produces min/max/peak/RMS envelopes:

```rust
// rust/export/crates/audio/src/analysis/waveform.rs:15-23
pub struct PeakBucket { pub min: f32, pub max: f32, pub peak: f32, pub rms: f32 }
```

```rust
// waveform.rs:33-49 - energy-weighted merge
let energy = (a.rms as f64).powi(2) * frames_a as f64
    + (b.rms as f64).powi(2) * frames_b as f64;
let n = (frames_a + frames_b).max(1) as f64;
let rms = (energy / n).sqrt() as f32;
```

```rust
// waveform.rs:52-63
pub struct WaveformLevel {
    pub bucket_count: usize,
    pub frames_per_bucket: usize,
    pub frames: usize,
    pub buckets: Vec<PeakBucket>,
}
```

Windowed decode is bounded to 32 s windows and polls cancellation between windows:

```rust
// rust/export/crates/audio/src/analysis/mod.rs:451-459
pub fn decode_range_to_waveform(
    path: &std::path::Path, start_sec: f64, end_sec: f64,
    buckets_per_sec: usize, cancel: &dyn Fn() -> bool,
) -> anyhow::Result<(WaveformLevel, u32, f64)> {
    const MAX_WINDOW_MS: f64 = 32_000.0;
    const MAX_WINDOWS: usize = 4096;
```

The analysis version is part of cache identity (`analysis/mod.rs:39`: `ANALYSIS_VERSION: u32 = 1`).

The native shell already turns this into a zoom/scroll-window IPC command with a bounded cache:

```rust
// apps/desktop/src-tauri/src/commands/audio.rs:1094-1106
pub(crate) fn waveform_cache_key(canonical: &str, len: u64, mtime_ns: u128) -> String {
    format!("{}|{}|{}|{}|{}", canonical, len, mtime_ns,
        ner_audio::analysis::ANALYSIS_VERSION, WAVEFORM_FINE_BUCKETS_PER_SEC)
}
```

```rust
// commands/audio.rs:1116-1123
pub(crate) async fn octavius_audio_waveform_peaks(
    state: State<'_, AppState>, native_path: String, start_sec: f64,
    duration_sec: f64, buckets: usize, asset_id: Option<String>,
) -> Result<WaveformPeaksView, String>
```

Decode runs on `spawn_blocking` (`:1181-1207`); a superseded decode for the same window key
is cancelled through a generation counter (`:1163-1174,1183-1185`); the cache is budgeted
and evicts (`:1208-1221`); re-bucketing a cached fine level is `slice_and_merge`
(`:1229-1234`). Frontend client: `apps/editor-ui/src/features/editor/bridge/
native-waveform-client.ts:67-115` (`octavius_audio_waveform_bytes` / `..._peaks`).
Cache state lives on `AppState` (`apps/desktop/src-tauri/src/state/core.rs:103,479`).

**Absence claim (NOT FOUND):** no waveform **cross-correlation** exists.
Search method: `cross_correl|correlate|xcorr|cross-correl` over `rust/**/*.rs` returns 22
matches, all unrelated to media sync: stereo phase correlation
(`rust/export/crates/audio/src/analysis/stereo.rs:95-135`), codec LTP/normalised correlation
(`rust/engine/crates/craft-audio/src/gsm.rs:680`, `opus/encoder/silk/analysis.rs:174`), AAC
pair correlation (`aac/decoder.rs:592-598`), and log/doc text. `octavius-media` has zero
matches.

Markers that can serve as manual sync points already exist: `TimelineMarker`
(`model.rs:503-517`) and asset-scoped `SourceMarker` (`model.rs:522-537`), with
`ADD_MARKER/UPDATE_MARKER/MOVE_MARKER/ADD_SOURCE_MARKER/...` commands
(`commands.rs:501-514`) and reducer handling (`reduce.rs:952-1017`, arms verified at
`:952,961,980,990,994`).

### E1.10 Command surface, reducer, history (VERIFIED)

- `EditorCommand` has **118 variants** (`commands.rs:93-718`; measured: 118 variant-level
  `#[serde(rename = "...")]` attributes, plus 4 field-level renames at `:322-328`).
  Families: project lifecycle, track, clip edit, effects, transitions, transport/selection,
  marks/zoom/scroll, sequence/settings, clip metadata, UI/layout/crop/export/folder/tool,
  uploads/folders/assets/fonts, keyframes, masks, markers, segment cache, ripple delete,
  clipboard, shape. No multicam family.
- The reducer is the authoritative mutation boundary with a central lock guard before any arm:
  ```rust
  // octavius-core/src/reducer/reduce.rs:25-40
  pub fn reduce(project: &mut Project, cmd: EditorCommand) -> bool {
      let changed = reduce_inner(project, cmd);
      if changed { crate::reducer::helpers::grow_sequence_duration(project); }
      changed
  }
  fn reduce_inner(project: &mut Project, cmd: EditorCommand) -> bool {
      if locks::locked_content_target(project, &cmd).is_some() { return false; }
      match cmd { ... }
  }
  ```
  Lock policy and the deliberately unguarded list: `reducer/locks.rs:1-24,33+`.
- Every variant is classified exactly once in `command_registry.rs:19-31` (`OperationClass`)
  and `:35-44` (`Reachability`). Adding a variant without a registry entry is a compile error
  (`command_registry.rs:10-11`).
- `Store` owns the project, history, clipboards, batch bookkeeping, revision, epoch and receipts
  (`octavius-app/src/dispatch.rs:32-69`). Batches: `begin_batch` `:435-441`, `end_batch`
  `:446-558` (one history entry, one revision bump), `cancel_batch(restore)` `:563-582`.
- Undo/redo are refused while a batch is open (`dispatch.rs:596-620`).
- History limits: `MAX_DEPTH = 120` (`octavius-core/src/history.rs:45`), 64 MiB byte budget
  (`:52`). Exact-inverse capture exists only for 7 command variants
  (`history.rs:927-1156`); everything else falls back to a whole-project snapshot.

### E1.11 Persistence and VCS (VERIFIED)

- Envelope format and schema:
  ```rust
  // octavius-format/src/lib.rs:26-38
  pub const FORMAT_PROJECT: &str = "octavius.project";
  pub const CURRENT_SCHEMA_VERSION: u32 = 1;
  pub const OLDEST_SUPPORTED_SCHEMA: u32 = 1;
  pub const MIGRATIONS: &[MigrationFn] = &[];
  ```
  Newer schemas are rejected by name (`TooNew`, `lib.rs:40-70,172-189`), not partially parsed.
  Load repairs for sequence settings are reported to the UI (`lib.rs:72-84`).
- VCS owns project state per subsystem through a registry; the production factory registers 17
  adapters (`octavius-vcs/src/adapter/mod.rs:82-107`). `ProjectAdapter` owns project id/name/
  version/root sequence id/background/view timeline (`adapter/project.rs:20-93`). `CaptionAdapter`
  owns `project.captions` and explicitly preserves word timings, speaker names and sentence
  grouping verbatim (merge is per key; same-key divergence is a typed conflict)
  (`adapter/caption.rs:1-25,62-96`). Adding a new top-level Project field without an adapter
  leaves it outside the publication gate (module contract `adapter/mod.rs:1-11`).

### E1.12 Render graph and evaluation (VERIFIED)

The render graph is a fixed, programmatically built DAG per evaluated frame:

```rust
// rust/export/crates/render-graph/src/types.rs:75-88
pub struct RenderGraph {
    pub nodes: Vec<RenderNode>,
    pub output_node: String,
    pub frame_width: u32, pub frame_height: u32,
    pub background_color: [f32; 4],
    pub working_format: WorkingFormat,
    pub alpha_mode: AlphaMode,
    pub color_space: ColorSpace,
}
```

```rust
// types.rs:139-166 (first variant)
pub enum RenderNode {
    Media { node_id: String, src: String, provider_key: String,
            local_time_ms: f64, width: f32, height: f32,
            temporal_blend: Option<MediaTemporalBlend> },
    Copy { ... }, SolidColor { ... }, Shape { ... }, Transform { ... }, Crop { ... },
    EffectStack { ... }, Transition { ... }, Composite { ... }, Adjustment { ... },
    Text { ... }, MaskNode { ... }, GlobalGrading { ... }, Output { ... },  // :168-311
}
```

`RenderGraphBuilder::build` walks the evaluated clips and builds source→transform→crop→masks→
effects→composite chains (`builder.rs:56-78`); `build_clip_source` emits the `Media` node from the
evaluated clip's resolved media (`builder.rs:502-528`). There is no angle/provider node.

### E1.13 Tests that exist for adjacent behaviour (VERIFIED inventory, NOT TESTED)

- Merge/unmerge: `reducer/tests/edit_ops_tests.rs:264` (`unmerge_clip_restores_children_order_and_selection`),
  `:438` (`merge_clips_builds_compound_clip_and_rejects_gaps_like_ts`).
- Split/trim/overwrite/ripple: `reducer/tests/trim_tests.rs` (21), `timeline_ops_tests.rs` (18),
  `ripple_delete/tests.rs` (15), `transition_retarget_tests.rs` (10).
- Command wire shapes: `commands.rs:1719-1982`; integration `octavius-app/tests/bridge_wire_contract.rs`,
  `drop_wire_contract.rs`, `parity_replay.rs`, `settings_wire_contract.rs`,
  `transition_visual_guard.rs`.
- Multicam-specific tests: **NOT FOUND** (no test names or fixtures mention multicam; search
  boundary: repo-wide `multicam` = 0).

### E1.14 Capability classification (the honest starting point)

| Capability | State | Evidence |
|---|---|---|
| Angle/group data model | **NOT FOUND** | `model.rs:113-176,251-301,1170-1223`; repo-wide search 0 |
| Group creation / angle management commands | **NOT FOUND** | `commands.rs:93-718` has no multicam family |
| Media sync (timecode) | **NOT FOUND** | `media_probe.rs:34-60`; no timecode field |
| Media sync (waveform correlation) | **NOT FOUND** | waveform analysis exists (`analysis/waveform.rs`), correlation absent |
| Media sync (markers) | Partial primitives | `SourceMarker` `model.rs:519-537`; marker commands `commands.rs:500-514` |
| Angle viewer | **NOT FOUND** | one stream per monitor (`preview_stream.rs:21-27`); source monitor is single active session (`source_monitor.rs:25-27`) |
| Recorded angle cuts | **NOT FOUND** | no cut list type; no command |
| Nested/compound multicam | **NOT FOUND** usable | merged clips exist (`model.rs:164-167`) but audio drops children (`audio_export.rs:199-200`) and no selector exists |
| Flatten to timeline | **NOT FOUND** | no planner; overwrite/ripple primitives exist (`timeline_ops.rs:148-418`, `ripple_delete/planner.rs:37`) |
| Save/load of groups | **NOT FOUND** | `Project` has no field; schema additive rules exist (`octavius-format/lib.rs:26-38`) |
| Undo/redo of group edits | **NOT FOUND** | history captures only 7 clip variants exactly (`history.rs:927-1156`) |
| A/V linked sync during edits | Implemented primitive | `RippleDelete.preserveLinkedSync` (`commands.rs:537-543`; `ripple_delete/scope.rs:53-127`) |

---

## E2 · CHANGE INVENTORY

Actions are **PROPOSED**; nothing in this table exists yet. "Why" names the verified fact it
responds to. Line counts are estimates of the touched surface, not measured work.

| File | Current responsibility | Required action | Why | Dependencies |
|---|---|---|---|---|
| `rust/engine/crates/octavius-core/src/model.rs` | `Project`, `Clip`, `Track`, `Sequence` | **MODIFY** | Add one additive top-level field `multicam_groups: HashMap<String, MulticamGroup>` with `#[serde(default, skip_serializing_if = "HashMap::is_empty")]`, mirroring the existing optional-field discipline (`model.rs:118-131`) | E3.1 |
| `rust/engine/crates/octavius-core/src/multicam.rs` (new) | none | **CREATE** | Owns the whole model: group/angle/cut/sync types, validation, cut resolution, flatten planner, caption/transition policy helpers | E3.1–E3.5 |
| `rust/engine/crates/octavius-core/src/lib.rs` | crate exports | **MODIFY** | `pub mod multicam;` next to the other model modules (`lib.rs:1-47`) | multicam.rs |
| `rust/engine/crates/octavius-core/src/commands.rs` | 118 wire variants | **EXTEND** | Add the multicam command variants and factories; the TS/Rust union is 1:1 (`commands.rs:88-93`) | E3.4 |
| `rust/engine/crates/octavius-core/src/command_registry.rs` | exhaustive capability manifest | **EXTEND** | Every new variant needs a `CommandCapability`; omission is a compile error (`command_registry.rs:10-11`) | commands.rs |
| `rust/engine/crates/octavius-core/src/reducer/reduce.rs` | authoritative mutation match | **EXTEND** | New arms; `FLATTEN_MULTICAM` is a composite like `RIPPLE_DELETE` (`reduce.rs:1080-1091`) | E3.4 |
| `rust/engine/crates/octavius-core/src/reducer/multicam.rs` (new) | none | **CREATE** | Reducer arms kept out of the 1,427-line `reduce.rs`; validation before mutation | reduce.rs |
| `rust/engine/crates/octavius-core/src/reducer/mod.rs` | module list | **MODIFY** | Register `multicam` | multicam.rs |
| `rust/engine/crates/octavius-core/src/history.rs` | capture exact inverses for 7 variants | **MODIFY** | Add exact-inverse capture for group/cut edits (small deltas) or explicitly accept snapshot fallback; see E6 | commands.rs |
| `rust/engine/crates/octavius-core/src/reducer/locks.rs` | central lock guard | **MODIFY** | `FLATTEN_MULTICAM` must be guarded on target tracks; `SET_MULTICAM_ANGLE` must not be (`locks.rs:14-24`) | E3.4 |
| `rust/engine/crates/octavius-media/src/multicam_sync.rs` (new) | none | **CREATE** | Pure envelope cross-correlation + confidence, no decode, no Tauri | E3.3 |
| `rust/engine/crates/octavius-media/src/lib.rs` | crate exports | **MODIFY** | Export `multicam_sync` | sync.rs |
| `apps/desktop/src-tauri/src/commands/multicam.rs` (new) | none | **CREATE** | `octavius_multicam_sync`, `octavius_multicam_cancel`, `octavius_multicam_status`; decode via `ner_audio`, progress events, cancel token, no project writes | E3.6 |
| `apps/desktop/src-tauri/src/commands/mod.rs` | command modules | **MODIFY** | Register the module | multicam.rs |
| `apps/desktop/src-tauri/src/app.rs` | 274-command registration macro | **MODIFY** | Register the three commands (`app.rs:13-410`) | commands |
| `apps/desktop/src-tauri/src/state/core.rs` | `AppState` fields | **MODIFY** | Add `multicam_sync_jobs` / generation map, following `caption_jobs` / `waveform_generation` (`state/core.rs:103,479`) | E3.6 |
| `rust/engine/crates/octavius-app/src/changed_slices.rs` | exhaustive command → project-slice classifier | **EXTEND** | Every new command needs a slice mapping; under-reporting loses mirror data (`changed_slices.rs:80-101`) | commands.rs |
| `rust/engine/crates/octavius-vcs/src/adapter/multicam.rs` (new) | none | **CREATE** | Own `project.multicamGroups` in the shared publication gate | E3.8 |
| `rust/engine/crates/octavius-vcs/src/adapter/mod.rs` | production registry of 17 adapters | **MODIFY** | Register the new adapter in `create_core_subsystem_registry` (`adapter/mod.rs:82-107`) | multicam adapter |
| `rust/engine/crates/octavius-format/src/lib.rs` | envelope/schema/repair | **MODIFY** (small) | Additive field needs no migration, but load-time group validation/repair reporting must be defined; do not silently drop invalid groups | E5 |
| `apps/editor-ui/src/features/editor/engine/engine-core/types/part_01.ts` | TS `Project` interface | **MODIFY** | Mirror `multicamGroups?: Record<string, MulticamGroup>` (`part_01.ts:8-50`) | E3.7 |
| `apps/editor-ui/src/features/editor/engine/engine-core/types/multicam.ts` (new) | none | **CREATE** | TS mirror of every Rust serde shape | E3.7 |
| `apps/editor-ui/src/features/editor/engine/engine-core/commands.ts` | TS command union | **EXTEND** | Add the same variants (`commands.ts:10+`); the scope contract test derives both sides | E3.7 |
| `apps/editor-ui/src/features/editor/engine/commands/part_0X.ts` | command factories | **EXTEND** | Factories for the new variants | commands.ts |
| `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts` | 2,332-line TS reducer | **EXTEND** | Mirror arms; for `FLATTEN_MULTICAM` either full mirror or explicit native-authority no-op with reconcile (decision M-07) | E3.7 |
| `apps/editor-ui/src/features/editor/bridge/native-multicam-client.ts` (new) | none | **CREATE** | Typed IPC for the sync job; literal command names visible to the bridge-wiring gate | E3.6 |
| `apps/editor-ui/src/features/editor/multicam/` (new) | none | **CREATE** | Group panel, angle list, sync dialog, cut list editor, flatten dialog | E3.7 |
| `apps/editor-ui/src/features/editor/layout/sidebar-panels.tsx` / panel visibility | right sidebar tabs (`:59-79`) | **MODIFY** | Mount the multicam panel | UI |
| `apps/editor-ui/tests/multicam-*.test.ts` (new) | none | **CREATE** | TS unit + parity, see E8 | E8 |
| `rust/engine/crates/octavius-core/src/multicam_tests.rs` (new) | none | **CREATE** | Rust unit tests | E8 |

---

## E3 · PROPOSED CONTRACTS

**All items in E3 are PROPOSED and do not exist.** Names are suggestions; the invariants are the
contract. Every struct is `serde(rename_all = "camelCase")` to satisfy the TS-JSON parity rule
already used by `Clip`/`Track` (`model.rs:111-113,249-251`).

### E3.1 Persisted model (Rust, PROPOSED)

```rust
// PROPOSED - octavius-core/src/multicam.rs
pub const MULTICAM_SCHEMA_VERSION: u32 = 1;

/// A multicam group: a set of interchangeable angle sources that share one
/// timeline span. It is LIBRARY/EDIT state, not a track.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MulticamGroup {
    pub id: String,                       // UUID, stable identity
    pub schema_version: u32,             // MULTICAM_SCHEMA_VERSION
    pub name: String,
    /// Timeline anchor: group time 0. Moving the group rewrites this.
    pub start_ms: f64,
    /// Nominal span shown in the UI; cuts are clamped to it.
    pub duration_ms: f64,
    /// Ordered angles. Index 0 is the default unless `reference_angle_id` says otherwise.
    pub angles: Vec<MulticamAngle>,
    pub reference_angle_id: String,
    /// Sorted, non-overlapping, first cut at start_ms (E3.2 invariants).
    pub cuts: Vec<MulticamCut>,
    /// Last accepted sync solution. Never trusted blindly: validated on load.
    pub sync: Option<MulticamSyncSolution>,
    /// Informational provenance; never used for resolution.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub created_from_clip_ids: Vec<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

/// One interchangeable source. The source is an asset, not a timeline clip:
/// a clip can be deleted while the angle stays valid.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MulticamAngle {
    pub id: String,                       // UUID, stable; cut references this
    pub label: String,                    // "A", "B", camera name
    pub asset_id: String,                 // MediaAsset.id / UploadedFile.id
    /// Source time at group time `start_ms`: source(t) = offset + (t - start).
    /// This is the number sync solves for; manual adjustment is allowed.
    pub offset_ms: f64,
    /// Hard source window, if known (from the original clip trim).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_in_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_out_ms: Option<f64>,
    /// Preferred target lane when flattening video/audio for this angle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_track_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_track_id: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MulticamCut {
    pub at_ms: f64,                       // timeline ms, >= group.start_ms
    pub angle_id: String,
    #[serde(default)]
    pub origin: CutOrigin,                // Recorded | Imported | Normalized
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum CutOrigin {
    #[default]
    Recorded,
    Imported,
    /// Inserted by normalization (first cut at group start).
    Normalized,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MulticamSyncSolution {
    pub method: SyncMethod,
    pub reference_angle_id: String,
    /// Per-angle offset in ms, keyed by angle id (including the reference).
    pub offsets_ms: BTreeMap<String, f64>,
    /// Per-angle confidence 0..1. Never default to 1.0.
    pub confidence: BTreeMap<String, f32>,
    /// Envelope rate and analysis version the solution was computed at.
    pub envelope_hz: f64,
    pub audio_analysis_version: u32,
    pub computed_at_ms: i64,
    /// Digest of the angle source identity + windows; a changed source invalidates.
    pub source_digest: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SyncMethod {
    Waveform,
    Timecode,
    Markers,
    Manual,
    Mixed,
}
```

Project field (PROPOSED):

```rust
// PROPOSED - model.rs
pub struct Project {
    // ... existing fields unchanged ...
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub multicam_groups: HashMap<String, MulticamGroup>,
}
```

Compatibility: absent field deserializes to an empty map; empty map is not serialized, so every
existing project file round-trips byte-identically (same discipline as `Clip` optional fields,
`model.rs:118-131`). `Project.version`/`CURRENT_SCHEMA_VERSION` are unchanged (no migration
needed for an additive field; `MIGRATIONS` stays empty, `octavius-format/lib.rs:38`).

### E3.1b Nested/compound representation analysis (all anchors VERIFIED; verdicts PROPOSED)

| Option | Mechanism | Existing anchors | Advantages | Blockers | Verdict |
|---|---|---|---|---|---|
| **A. Group record + flat materialization** | `MulticamGroup` in `Project.multicamGroups`; `FLATTEN_MULTICAM` writes ordinary clips | `model.rs:1170-1223`; overwrite/split primitives `timeline_ops.rs:148-418`; ripple `planner.rs:37` | Renderer, audio session and export unchanged; fully undoable; testable in core | Timeline shows real clips, not a live multicam item; switching cuts requires re-flatten or an external viewer | **Recommended M1** |
| **B. Compound clip via `merged_clip_data`** | Reuse merged clip as a container of angles and add a selector | `model.rs:164-167`; `merge_clips` `clips.rs:537-655`; evaluator `project_state.rs:240-319` | No new model field; existing compound semantics | Merge requires 2 adjacent same-track clips (`clips.rs:547-557`); audio snapshot drops children (`audio_export.rs:199-200`); no angle selector or per-time resolution | **Rejected** for v1 |
| **C. Nested sequence** | A sequence clip referencing another sequence, one per angle or one group sequence | `Project.sequences` map `model.rs:1177`; reducer is root-only (`reduce.rs:44`); selectors root-only (`selectors.rs:35,66,94`); UI states one root sequence (`project-settings-dialog.tsx:272`) | Conceptually clean nesting | No sequence-clip type, no sequence-scoped commands, no UI, no nested render path | **Blocked** until sequencing work exists |
| **D. Projection-time multicam clip** | One clip with `details.multicamGroupId`; `active_clips_at`/`project_to_state`/audio snapshot resolve the active angle | Open `details` bag `model.rs:141`; projection `projection.rs:610-707`; audio snapshot `audio_export.rs:208-282`; session prep `audio_session.rs:1902-1945` | Timeline shows one live item; cuts visible without flatten | Requires coordinated changes to preview, audio session and export; hidden-track semantics are not honoured by the evaluator (`clip_eval.rs:41-92`) | **Long-term M3** after M1 proves the cut model |

Decision rule (PROPOSED): ship A, keep the persisted group/cut model identical for D so a later
projection resolver is a renderer change, not a data migration.

### E3.2 Pure validation and cut resolution (Rust, PROPOSED)

```rust
// PROPOSED
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MulticamError {
    #[error("multicam group {0} not found")]
    GroupNotFound(String),
    #[error("multicam group needs at least two angles")]
    TooFewAngles,
    #[error("duplicate angle id {0}")]
    DuplicateAngle(String),
    #[error("duplicate angle asset {0}")]
    DuplicateAsset(String),
    #[error("reference angle {0} is not an angle of this group")]
    UnknownReference(String),
    #[error("angle {0} is missing or disabled")]
    AngleUnavailable(String),
    #[error("cut at {at_ms} references unknown angle {angle_id}")]
    CutUnknownAngle { at_ms: f64, angle_id: String },
    #[error("cuts are not strictly increasing at {0} ms")]
    CutsNotMonotonic(f64),
    #[error("group span is empty or non-finite")]
    InvalidSpan,
    #[error("source range {from}..{to} ms is outside media {angle_id}")]
    SourceOutOfRange { angle_id: String, from: f64, to: f64 },
    #[error("target track {0} is locked")]
    LockedTrack(String),
    #[error("target track {0} has the wrong kind for {1}")]
    WrongTrackKind(String, String),
    #[error("flatten would remove a transition at {0} without an explicit policy")]
    TransitionConflict(String),
    #[error("no cuts inside the requested range")]
    EmptyRange,
}

/// Normalize on every write: sort, dedupe same-time (last wins), clamp to span,
/// ensure a cut at start_ms, drop cuts whose angle is gone.
pub fn normalize_cuts(group: &MulticamGroup) -> Vec<MulticamCut>;

/// Last cut at or before `t`; None before the first cut.
pub fn active_angle_at<'a>(group: &'a MulticamGroup, t: f64) -> Option<&'a MulticamCut>;

pub fn validate_group(group: &MulticamGroup) -> Result<(), MulticamError>;

/// Source time for an angle at group time t.
pub fn angle_source_time(angle: &MulticamAngle, group_start_ms: f64, t: f64) -> f64 {
    angle.offset_ms + (t - group_start_ms)
}
```

Cut invariants (PROPOSED):
1. `cuts` sorted by `at_ms`, strictly increasing.
2. First cut `at_ms == group.start_ms` after normalization; its angle is
   `reference_angle_id` unless a cut already exists.
3. Every `angle_id` exists and is `enabled`.
4. `group.start_ms <= cut.at_ms < group.start_ms + duration_ms`; a cut exactly at the end is
   dropped.
5. `active_angle_at` is half-open: a cut at `t` applies at `t`, the next cut ends it.

### E3.3 Sync contract and algorithm (Rust, PROPOSED)

```rust
// PROPOSED - octavius-media/src/multicam_sync.rs
pub struct SyncEnvelope {
    /// RMS per bucket, one value per bucket, starting at `start_ms`.
    pub rms: Vec<f32>,
    pub bucket_ms: f64,
    pub start_ms: f64,
    pub sample_rate: u32,
}

pub struct SyncParams {
    pub max_offset_ms: f64,      // search half-range, default 10_000
    pub min_overlap_ms: f64,     // default 2_000
    pub accept_confidence: f32,  // default 0.50
}

pub struct SyncEstimate {
    pub lag_ms: f64,       // add to the non-reference angle offset
    pub confidence: f32,   // 0..1
    pub peak: f32,         // normalized correlation at lag
    pub second_peak: f32,   // best outside +/- 100 ms of the peak
    pub overlap_ms: f64,
}

/// Pure; no I/O, no decode, no project access.
pub fn estimate_lag(reference: &SyncEnvelope, candidate: &SyncEnvelope, params: &SyncParams)
    -> Option<SyncEstimate>;
```

Algorithm (PROPOSED, deterministic):

1. **Input**: RMS envelope at `ENVELOPE_HZ = 100` (10 ms buckets), produced by
   `ner_audio::analysis::decode_range_to_waveform(path, start, end, 100, cancel)` and mapped to
   `PeakBucket.rms`. 10 ms is one whisper time unit (`inference/whisper.rs:25-26`) and well
   below typical A/V sync tolerance.
2. **Pre-normalize**: subtract the mean and divide by the standard deviation over the overlap;
   weight each bucket by `min(rms_a, rms_b)` so silence cannot dominate (silence matches
   everything). Correlation is indexed by **absolute source time** (`start_ms` of each
   envelope), never by array index, because angles are decoded from different source windows.
3. **Coarse search**: decimate by 4 (25 Hz); evaluate normalized cross-correlation (NCC) for
   every lag multiple of 4 within `±max_offset_ms`; keep the best 3 local maxima separated by
   ≥ 200 ms.
4. **Fine refine**: at full 100 Hz, search `±4` buckets around each coarse candidate; take the
   maximum.
5. **Score**:
   ```
   ncc(L) = Σ (a_i - μ_a)(b_{i+L} - μ_b) / sqrt(Σ (a_i - μ_a)^2 · Σ (b_{i+L} - μ_b)^2)
   prominence = (peak - second_peak) / max(1e-6, peak)
   overlap    = overlap_buckets * bucket_ms / min(duration_a, duration_b)
   confidence = clamp01(0.55 * peak + 0.30 * clamp01(prominence) + 0.15 * overlap)
   ```
   `confidence` is a **PROPOSED heuristic**, not calibrated; E8 requires calibration against
   synthetic lags and negative controls. `None` if overlap < `min_overlap_ms` or peak < 0.
6. **Offset**: `angle.offset_ms += estimate.lag_ms` for each non-reference angle. The lag is
   defined as "candidate source time minus reference source time for the same event", so adding
   it makes `angle_source_time(angle, start, t)` equal the reference source time of that event
   (E3.2). A positive lag means the candidate's copy of the event sits later in its file.

Timecode path (PROPOSED, gated on a probe change): add `start_timecode_frames: Option<i64>`,
`timecode_rate: Option<FrameRate>` and `drop_frame: Option<bool>` to `StoredMediaProbeV1.extra`
(the flatten bag, `model.rs:1038`) parsed from ffprobe tags in `media_probe.rs`. If every angle has
a timecode, `lag_ms = (tc_ref - tc_angle) * 1000 / rate` with drop-frame handled by the existing
rational time code (`time.rs:114-306`). Timecode is preferred over waveform when present and
consistent; disagreement is reported, never silently averaged.

Marker path (PROPOSED): pair `SourceMarker`s on the angle assets by label, then by ordinal;
require equal counts and unique labels. `lag_ms = marker_ref.position_ms - marker_angle.position_ms`.
This is manual and exact; it is the fallback when audio is missing.

### E3.4 Commands and reducer semantics (Rust, PROPOSED)

```rust
// PROPOSED - commands.rs additions
pub enum EditorCommand {
    // ...
    AddMulticamGroup { group: MulticamGroup },
    UpdateMulticamGroup { groupId: String, patch: MulticamGroupPatch },
    RemoveMulticamGroup { groupId: String },
    AddMulticamAngle { groupId: String, angle: MulticamAngle },
    RemoveMulticamAngle { groupId: String, angleId: String },
    SetMulticamSync { groupId: String, sync: MulticamSyncSolution },
    SetMulticamAngle { groupId: String, angleId: String, atMs: f64 },
    MoveMulticamCut { groupId: String, fromMs: f64, toMs: f64 },
    RemoveMulticamCut { groupId: String, atMs: f64 },
    FlattenMulticam {
        groupId: String,
        range: Option<TimeRange>,
        targetVideoTrackId: String,
        targetAudioTrackId: Option<String>,
        mode: MulticamFlattenMode,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MulticamFlattenMode {
    /// Delete/trim whatever the pieces cover on the target tracks.
    Replace,
    /// Shift later clips by the duration delta after materializing.
    Ripple,
}
```

Reducer rules (PROPOSED):

| Command | Rule | Returns false when |
|---|---|---|
| `AddMulticamGroup` | id unique, `validate_group`, all angle assets exist in `media_assets` or `uploads`, cuts normalized | duplicate id, invalid group, missing asset |
| `UpdateMulticamGroup` | rename/span only; span change clamps cuts | unknown id, invalid span |
| `RemoveMulticamGroup` | removes the record only; never touches media or clips | unknown id |
| `AddMulticamAngle` | unique angle id and asset id, offset finite | duplicates, unknown group |
| `RemoveMulticamAngle` | refuses if it is the reference or the active angle at any cut unless cuts are first remapped atomically | last angle, reference, bad remap |
| `SetMulticamSync` | offsets finite, all angles present, source digest matches current angles (else stale refusal) | stale digest, missing angle |
| `SetMulticamAngle` | normalize `atMs` into span; replace a cut within the same frame (using root sequence timebase); if the resulting active angle is unchanged, **return false** | outside span, unknown/disabled angle, no change |
| `MoveMulticamCut` | clamp between neighbours ± one frame; no-op false | unknown cut, no space |
| `RemoveMulticamCut` | never removes the first normalized cut; extends previous | first cut, unknown cut |
| `FlattenMulticam` | full plan first; mutate only on `Ok` (E3.5) | any validation failure |

All group commands are `OperationClass::Content` (undoable, revision bumping). `SetMulticamAngle`
during a recording session may be wrapped in a native batch so one "record" gesture is one undo
entry (decision M-05).

### E3.5 Flatten planner (Rust, PROPOSED)

```rust
// PROPOSED - multicam.rs
pub struct FlattenPiece {
    pub angle_id: String,
    pub timeline: TimeRange,     // half-open [from, to)
    pub source: TimeRange,       // angle source range
    pub video_track_id: String,
    pub audio_track_id: Option<String>,
}

pub struct FlattenPlan {
    pub group_id: String,
    pub pieces: Vec<FlattenPiece>,
    /// Existing clips fully covered on the target tracks (delete).
    pub deletions: Vec<String>,
    /// Existing clips partially covered (trim/ head-tail / split).
    pub partials: Vec<FlattenPartial>,
    /// Transitions that touch deleted/trimmed clips.
    pub transition_removals: Vec<String>,
    pub transition_retargets: Vec<(String, TransitionEndpoint)>,
    pub selection_after: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn plan_flatten(
    project: &Project, group: &MulticamGroup, range: Option<TimeRange>,
    target_video_track_id: &str, target_audio_track_id: Option<&str>,
    mode: MulticamFlattenMode,
) -> Result<FlattenPlan, MulticamError>;
```

Planning rules (PROPOSED):
1. Resolve cuts in `range` (default whole group); build pieces `[cut_i, cut_{i+1})`.
2. For each piece: `source = [angle_source_time(angle, start, t0), angle_source_time(..., t1)]`;
   reject non-finite, empty, or outside `source_in/out` (if set) or media duration (when known).
3. Target tracks must exist, be unlocked, and match clip kind (`clip_required_track_group`,
   `reducer/tracks.rs:5-16`). A video angle on a subtitle lane is a typed error.
4. Overlaps on target tracks are classified exactly like overwrite
   (`rust/engine/crates/octavius-core/src/timeline_ops.rs:148-418`): full cover delete,
   head/tail overlap trim, inside cover split. Linked companions with identical display ranges
   are cut together (`timeline_ops.rs:446-695`).
5. Transitions touching removed material are planned with `plan_transition_actions` before any
   mutation; ambiguity rejects the whole command (same policy as split/merge,
   `reducer/clips.rs:435-453,592-610`; `transition_retarget.rs:68-105`).
6. All new clips get explicit UUIDs at plan time (never rely on `SPLIT_CLIP.temporaryIds`,
   which is validated then ignored: `reducer/clips.rs:402-411,438-441`).
7. Ripple mode: after materialization, shift downstream clips by
   `new_span - replaced_span` on the affected tracks, honouring the same locked-track atomic
   decline as `compute_trim_edge` (`reducer/trim.rs:206-247`).
8. Selection = new piece ids. Playhead unchanged.

Applying: the reducer clones the plan's target state through the same helpers, and assigns
`*project = next` only when every step succeeded. A failure changes nothing.

### E3.4b Angle-switch semantics (explicit)

- **Active angle** at time `t` is the angle of the last cut `at_ms <= t`; before the first cut it
  is the reference angle (normalization guarantees a first cut).
- **Switch while paused**: `SET_MULTICAM_ANGLE { atMs: playhead }`.
- **Switch while playing**: the UI dispatches on key-down with the playhead sampled from the
  engine store; the cut is frame-snapped by the UI, then validated by the reducer.
- **Switch to the same angle**: reducer returns `false` (no history entry, no revision bump).
  This deliberately avoids the verified no-op-pollutes-history pattern
  (`history.rs` snapshot fallback + `reduce.rs:183-194`).
- **Cut at the same frame as an existing cut**: replace that cut (last write wins).
- **Angle disabled/deleted**: the cut is remapped to the reference angle by an atomic
  `RemoveMulticamAngle` plan, or the command is refused.

### E3.6 Native sync job IPC (PROPOSED)

```rust
// PROPOSED - apps/desktop/src-tauri/src/commands/multicam.rs
#[derive(Serialize)]
pub struct MulticamSyncView {
    pub job_id: String,
    pub group_id: String,
    pub offsets_ms: BTreeMap<String, f64>,
    pub confidence: BTreeMap<String, f32>,
    pub method: SyncMethod,
    pub warnings: Vec<String>,
}

#[tauri::command]
pub async fn octavius_multicam_sync(
    state: State<'_, AppState>, group_id: String,
    angle_asset_ids: Vec<String>, reference_angle_id: String,
    max_offset_ms: Option<f64>, method: Option<String>, job_id: String,
) -> Result<MulticamSyncView, String>;

#[tauri::command]
pub fn octavius_multicam_cancel(state: State<'_, AppState>, job_id: String) -> Result<(), String>;

#[tauri::command]
pub fn octavius_multicam_status(state: State<'_, AppState>, job_id: String)
    -> Result<serde_json::Value, String>;
```

Events (PROPOSED): `octavius://multicam-sync-progress { jobId, stage, percent }` and
`octavius://multicam-sync-done { jobId, ok, cancelled, error }`.
Contract: the job **never writes project state**. It resolves asset paths through the
project-scoped resolver (the same discipline as `octavius_audio_waveform_bytes`,
`commands/audio.rs:1046-1063`), decodes bounded windows, solves, and returns numbers. The UI
applies them with `SetMulticamSync`, which is undoable.

Job lifecycle mirrors captions (`commands/captions.rs:219-305`): a job map on `AppState`, a
cancel `AtomicBool`, `spawn_blocking`, a RAII token guard, and duplicate-job rejection.

### E3.7 TypeScript mirror (PROPOSED)

```ts
// PROPOSED - engine-core/types/multicam.ts
export interface MulticamGroup {
  id: string; schemaVersion: number; name: string;
  startMs: number; durationMs: number;
  angles: MulticamAngle[]; referenceAngleId: string;
  cuts: MulticamCut[]; sync?: MulticamSyncSolution;
  createdFromClipIds?: string[]; createdAtMs: number; updatedAtMs: number;
}
export interface MulticamAngle {
  id: string; label: string; assetId: string; offsetMs: number;
  sourceInMs?: number; sourceOutMs?: number;
  videoTrackId?: string; audioTrackId?: string; enabled: boolean;
}
export interface MulticamCut { atMs: number; angleId: string; origin: "recorded" | "imported" | "normalized" }
export interface MulticamSyncSolution {
  method: "waveform" | "timecode" | "markers" | "manual" | "mixed";
  referenceAngleId: string;
  offsetsMs: Record<string, number>;
  confidence: Record<string, number>;
  envelopeHz: number; audioAnalysisVersion: number;
  computedAtMs: number; sourceDigest: string;
}
export interface MulticamSyncView {
  jobId: string; groupId: string;
  offsetsMs: Record<string, number>; confidence: Record<string, number>;
  method: MulticamSyncSolution["method"]; warnings: string[];
}
```

TS command factories mirror the Rust payloads exactly; `native-command-scope.ts` needs no
exception entry because every new command has a Rust variant (the contract test
`tests/native-command-scope-contract.test.ts` derives both sides,
`bridge/native-command-scope.ts:37-49`).

### E3.8 VCS ownership (PROPOSED)

```rust
// PROPOSED - octavius-vcs/src/adapter/multicam.rs
// Owns exactly one schema path: project.multicamGroups
// Merge: keyed map presence merge (same matrix as project.captions)
// Dependencies: angle.asset_id -> media asset (dangling reference fails publication)
```

Register it in `create_core_subsystem_registry` (`adapter/mod.rs:82-107`). Without this, a
multicam group is silently outside the publication gate and can be lost on merge.

### E3.9 Persisted JSON shape (PROPOSED)

```json
{
  "multicamGroups": {
    "<uuid>": {
      "id": "<uuid>", "schemaVersion": 1, "name": "Cam A/B/C",
      "startMs": 12000, "durationMs": 45000,
      "referenceAngleId": "a1",
      "angles": [
        { "id": "a1", "label": "A", "assetId": "asset-1", "offsetMs": 4000, "enabled": true },
        { "id": "a2", "label": "B", "assetId": "asset-2", "offsetMs": 1832.5, "enabled": true }
      ],
      "cuts": [
        { "atMs": 12000, "angleId": "a1", "origin": "normalized" },
        { "atMs": 18500, "angleId": "a2", "origin": "recorded" }
      ],
      "sync": { "method": "waveform", "referenceAngleId": "a1",
                "offsetsMs": { "a1": 4000, "a2": 1832.5 },
                "confidence": { "a1": 1.0, "a2": 0.78 },
                "envelopeHz": 100, "audioAnalysisVersion": 1,
                "computedAtMs": 1766400000000, "sourceDigest": "sha256:..." },
      "createdAtMs": 1766400000000, "updatedAtMs": 1766400000000
    }
  }
}
```

---

## E4 · EXACT INTEGRATION PATH

### E4.1 Create a group

1. **User**: selects ≥ 2 video/audio clips (or media assets) in the timeline/project panel,
   chooses "Create Multicam Group".
2. **UI state**: `features/editor/multicam/` builds a `MulticamGroupDraft`:
   angle asset ids from each clip's `assetId`/`details.nativePath`, `source_in = clip.trim.from`,
   `offset = clip.trim.from`, `start = min(display.from)`, `duration = max(display.to) - start`.
   The UI does not mutate project state.
3. **Command construction**: `addMulticamGroup(group)` in `engine/commands/part_0X.ts`,
   payload identical to Rust `AddMulticamGroup { group }`.
4. **Bridge**: `dispatchEditorCommand` (`bridge/dispatch-facade.ts:391-393`) → local TS reducer
   (optimistic) → `nativeContentRouter.dispatch` (`native-content-driver.ts:446-464`) →
   `octavius_dispatch` (`apps/desktop/src-tauri/src/commands/dispatch.rs:164-262`).
5. **Rust dispatch**: deserialize to `EditorCommand` (`dispatch.rs:183-184`) → `Store::dispatch`
   (`octavius-app/src/dispatch.rs:115-244`) → `reduce` (`octavius-core/src/reducer/reduce.rs:25-31`)
   → lock guard (`:33-40`) → `AddMulticamGroup` arm (PROPOSED) → `validate_group` → insert →
   history push → revision bump → changed slice `project.multicamGroups`.
6. **Receipt/event**: `octavius://project-changed { revision, changed }` emitted after the store
   lock is released (`commands/dispatch.rs:258-260`). No receipt for the unfenced path; the
   fenced path (E4.3) returns `TransactionReceipt`.
7. **UI reconciliation**: `native-revision-mirror.ts` / `dispatch-facade` reads the envelope and
   hydrates on decline or resync (`dispatch-facade.ts:288-298,327-338`). The panel re-renders
   from the project.

### E4.2 Sync angles

1. **User**: clicks "Sync by waveform" in the sync dialog.
2. **UI**: invokes `octavius_multicam_sync` through `native-multicam-client.ts` (literal command
   name), with `groupId`, angle asset ids, reference angle, `maxOffsetMs`.
3. **Shell**: `AppState.store.lock()` → clone only the needed asset paths/trim windows → release.
   Enqueue job (duplicate job id rejected), `spawn_blocking`.
4. **Decode**: for each angle, resolve the path project-scoped (same as waveform bytes,
   `commands/audio.rs:1046-1063`), then `decode_range_to_waveform(path, window_start,
   window_end, 100, &cancel)` (`analysis/mod.rs:451-543`). The window per angle is
   `[offset_ms - maxOffsetMs, offset_ms + group.duration_ms + maxOffsetMs]` clamped to
   `[0, media duration]`, so every candidate lag has overlap. Serialize windows: 32 s each, so
   peak memory is one window per active angle (E6).
5. **Solve**: `estimate_lag(reference, candidate, params)` for each non-reference angle
   (`octavius-media/src/multicam_sync.rs`, PROPOSED). Aggregate: reference confidence 1.0;
   solution method = waveform, or mixed if some angles fail and the user keeps them manual.
6. **Return**: `MulticamSyncView { offsetsMs, confidence, warnings }`; progress events during
   decode. Nothing is written.
7. **Apply**: UI shows offsets/confidence; user accepts → `setMulticamSync(groupId, sync)` →
   same dispatch path as E4.1 → `SetMulticamSync` reducer validates the source digest and writes.

### E4.3 Record angle cuts through a fenced transaction

1. **Viewer**: the Source Monitor opens the first angle asset (`octavius_source_open`,
   `source_monitor.rs:25-120`); the angle list in the multicam panel switches the active source.
   Program monitor stays the timeline.
2. **User presses `1`..`9`** while playing/paused. UI reads `playheadTime` from the engine store,
   snaps to the root sequence frame (`timebase`, `Sequence::timebase`, `model.rs:330-344`),
   ignores a keypress mapping to the currently active angle.
3. **Command**: `setMulticamAngle(groupId, angleId, atMs)`.
4. **Bridge**: `dispatchEditorCommand` → `dispatchFenced` when the router supports it
   (`dispatch-facade.ts:284-341`; `native-content-driver.ts:475-518`). The transaction UUID is
   minted per gesture; the `RevisionFence { epoch, revision }` comes from the last
   `octavius_project_envelope` (`native-content-driver.ts:466-505`).
5. **Rust**: `octavius_dispatch_fenced` (`commands/dispatch.rs:782-866`) →
   `Store::dispatch_fenced` (`dispatch_fenced.rs:211+`) → fence check (`:231-235`) →
   `reduce` → `SetMulticamAngle` arm → receipt recorded (`TransactionReceipt`, `:64-73`).
6. **Receipt**: the Tauri wrapper returns `FencedDispatchResponse { applied, fence, receipt,
   changed }` to the caller (`commands/dispatch.rs:830-865`, return at `:860-865`;
   **VERIFIED** by reading the body) → UI logs/uses the receipt.
7. **Reconciliation**: on `applied` the UI trusts the new fence; on `noop`/`rejected` it reads the
   envelope and hydrates (`dispatch-facade.ts:300-340`). The local optimistic leg is non-undoable
   under authority (`dispatch-facade.ts:266`).

### E4.4 Flatten

1. **User**: chooses range (whole group / in-out), target video track, optional audio track, mode.
2. **UI**: `flattenMulticam(...)` command; the Rust reducer does the authoritative plan
   (E3.5); the TS reducer either mirrors it (M-07) or becomes a no-op under native authority.
3. **Rust**: `FlattenMulticam` arm → `plan_flatten` on live project → on `Err` return false with
   no mutation → on `Ok` apply deletions/trims/inserts/transition plan → one history entry
   (snapshot fallback, `history.rs:927-935`) → revision bump.
4. **Preview**: `note_preview_content_edit` invalidates the snapshot
   (`commands/dispatch.rs:243-256`); the next `render_frame` sees the new clips through
   `project_to_state` (`projection.rs:322`) → `evaluate_scene` (`:694-707`).
5. **Audio**: the next audio session snapshot includes only the flattened clips
   (`audio_export.rs:208-282`; `audio_session.rs:1902-1918`).
6. **Export**: the submitted snapshot is built from the same project
   (`commands/export.rs:1164` `project_to_audio_snapshot`), so export and preview agree by
   construction.

### E4.5 Save / load

1. **Save**: `octavius_project_save` → `save_project_to_path_async` (`commands/project.rs:126-207`)
   → `persistence_ops::save_project_to_file` (`persistence_ops.rs:61-83`) → `encode_project_file`
   (D-29 envelope) → `octavius-format::atomic_write`.
2. **Load**: `octavius_project_load` (`project.rs:215-285`) → `octavius_format::decode`
   (`persistence_ops.rs:170-181`) → publication gate (`project.rs:226-231`) → materialization →
   `Store::replace_project` (`project.rs:237-242`; `dispatch.rs:653-668`) → recovery session →
   `emit project-changed`.
3. **New field**: `multicamGroups` decodes through the same Project serde. Invalid groups are
   NOT silently repaired; `decode` should return a typed error naming the group id, or a
   `LoadRepair` record if the project policy is repair (decision M-09).

### E4.6 Mermaid

```mermaid
flowchart TD
  subgraph Authoring UI
    SEL[Select clips / assets] --> DRAFT[MulticamGroupDraft]
    DRAFT --> CMD1[ADD_MULTICAM_GROUP]
    SYNCBTN[Sync angles] --> JOBCMD[octavius_multicam_sync]
    JOBCMD --> REVIEW[Offsets + confidence review]
    REVIEW --> CMD2[SET_MULTICAM_SYNC]
    KEY[Angle key 1..9] --> CMD3[SET_MULTICAM_ANGLE<br/>fenced tx]
    FLAT[Flatten dialog] --> CMD4[FLATTEN_MULTICAM]
  end
  subgraph TS bridge
    CMD1 --> FAC[dispatch-facade<br/>local optimistic leg]
    CMD2 --> FAC
    CMD3 --> FAC
    CMD4 --> FAC
    FAC --> FENCE{dispatchFenced?}
    FENCE -- yes --> INV1[octavius_dispatch_fenced]
    FENCE -- no --> INV2[octavius_dispatch]
  end
  subgraph Rust authority - one Store lock
    INV1 --> STORE[Store::dispatch / dispatch_fenced]
    INV2 --> STORE
    STORE --> GUARD[locked_content_target guard]
    GUARD --> RED[reduce: multicam arms]
    RED --> HIST[History entry + revision bump]
    HIST --> EV[octavius://project-changed]
  end
  subgraph Sync job - writes nothing
    JOBCMD --> STATE[read asset paths under lock, release]
    STATE --> DEC[decode_range_to_waveform<br/>32 s windows, cancel]
    DEC --> CORR[estimate_lag NCC + confidence]
    CORR --> VIEW[MulticamSyncView]
  end
  subgraph Consumers
    EV --> HYDR[revision mirror / envelope hydrate]
    HYDR --> PREV[project_to_state -> evaluate_scene]
    HYDR --> AUD[project_to_audio_snapshot -> AudioSession]
    HYDR --> EXP[ExportSnapshot -> render-graph]
    HYDR --> PERSIST[project save envelope]
    PERSIST --> VCS[VCS publication gate<br/>MulticamAdapter]
  end
```

---

## E5 · STATE AND DATA LIFECYCLE

| Entity | Creation | Identity | Ownership | Serialization | Hydration | Mutation | Undo/redo | Copy | Relink | Deletion | Refcount | Recovery | GC |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `MulticamGroup` | "Create Multicam Group" from ≥2 angles | `id` UUID | `Project.multicamGroups` (reducer) | camelCase JSON, omitted when empty | serde default; `validate_group` | add/update/remove commands | Content class; exact-inverse PROPOSED, snapshot fallback | copied with project; ids re-minted only on explicit "duplicate group" (PROPOSED) | angle asset ids only | `RemoveMulticamGroup`; never deletes media/clips | none (no refcount needed) | project recovery snapshot includes it | explicit only; no silent orphan GC |
| `MulticamAngle` | group creation / "Add angle" | `id` UUID; `assetId` reference | inside group | same | validated against `media_assets`/`uploads` | add/remove/update offset | Content | with group | asset relink by id; dangling angle → `AngleUnavailable` | remove angle (not last, not reference) | media asset is referenced, not owned | with group | none |
| `MulticamCut` | angle key / import / normalization | `(group_id, at_ms)` | inside group | same | normalized (sorted, first at start) | set/move/remove | Content; no-op returns false | with group | n/a | remove cut; first cut never removed | n/a | with group | none |
| `SyncSolution` | sync job accepted | `sourceDigest` + group id | inside group | same | digest checked against current angles | `SetMulticamSync` | Content | with group | angles relinked → digest mismatch → stale refusal | cleared with group | n/a | with group | none |
| Sync job | "Sync" click | `jobId` UUID | `AppState.multicam_sync_jobs` (runtime) | not persisted | none | progress/cancel | none | none | none | on completion/cancel | cancel token | lost on restart (safe: writes nothing) | job map entry removed |
| Flattened clips | `FlattenMulticam` | new UUIDs minted in the plan | `Project.clips` + tracks | normal `Clip` JSON | normal | normal clip commands | one entry for the whole flatten | normal | normal | normal | normal | normal | normal |

Invariants (PROPOSED):

1. A group never owns media; it references `assetId`. Deleting a group never deletes media.
2. Deleting an angle never deletes media; it remaps or refuses cuts that reference it.
3. A cut always references an existing enabled angle; normalization is the only writer of the
   first cut.
4. A sync solution is advisory. Resolution uses `angle.offset_ms`; the solution is a record of
   how it was computed. Applying a solution copies its offsets into the angles atomically.
5. Flatten never deletes a clip outside its computed pieces; partial overlaps are trimmed/split
   by the same rules as overwrite.
6. Flatten is all-or-nothing at the reducer boundary.
7. `RemoveMulticamGroup` is metadata-only and undoable; flattened clips survive it.

Refcount note: `AssetRegistry::unreferenced_assets` exists (`registry.rs:216+`) but is not wired
to project deletion; a multicam group is another reference that a future GC must consider
(INFERRED from the dormant API).

---

## E6 · CONCURRENCY AND PERFORMANCE (8 GB RAM, GTX 1650 baseline)

Every number below is arithmetic from verified code constants or a stated budget (**INFERRED**);
none was measured in this session (**NOT TESTED**). The benchmarks that would settle them are E8
items 21–23.

**Locking**

- All project mutation happens under the single `AppState.store` mutex
  (`apps/desktop/src-tauri/src/state/core.rs:54`; `octavius-app/src/dispatch.rs:32-69`). Group
  commands are O(angles + cuts) under the lock: microseconds.
- The sync job must follow the established rule: read paths under the lock, release, decode
  outside it. `octavius_audio_waveform_peaks` does exactly this (`commands/audio.rs:1127-1138`).
- `store` and `playback` are never held together (`state/core.rs:54-60`); the sync job touches
  neither playback nor transport.

**Memory**

- Envelope storage: 100 Hz × 1 hour = 360,000 buckets. As `f32` RMS only: 1.44 MB per angle; as
  `PeakBucket` (16 bytes): 5.76 MB per angle. For 4 angles, 5.8–23 MB. Acceptable on 8 GB.
- Decode is windowed (32 s), so decoded PCM peak is one window at 48 kHz stereo f32
  (32 × 48000 × 2 × 4 ≈ 12.3 MB) plus the envelope, independent of file length
  (`analysis/mod.rs:451-543`).
- Correlation: coarse pass at 25 Hz over 1 hour = 90,000 buckets; ±10 s at 25 Hz = 500 lags
  → 45M multiply-adds per angle pair. Fine pass: 3 candidates × 9 lags × 360,000 buckets
  ≈ 10M. With 3 non-reference angles, < 170M MACs total, well under a second in optimized
  Rust (INFERRED, not measured). The direct (non-FFT) implementation is chosen for determinism
  and simplicity; if profiling shows otherwise, FFT is available (`rustfft` is already a
  captions dependency, `octavius-captions/Cargo.toml`).

**Lookup cost**

- `Project.media_assets` is a `Vec<MediaAsset>` (`model.rs:1201`) and consumers do a linear
  `.iter().find` (`commands/source_monitor.rs:37-41`). Resolve each angle's asset once per job,
  never per bucket. At a few hundred assets this is negligible (INFERRED).

**IPC**

- Sync request: asset ids + a few numbers (< 1 KB). Response: offsets/confidence (< 1 KB).
- No PCM crosses IPC for the sync path (the waveform peaks path already avoids full PCM,
  `commands/audio.rs:1108-1114`).
- The project envelope (full project) is only read on resync, not per cut.

**Cancellation / backpressure / scaling**

- One sync job per group at a time (duplicate job id rejected); a superseding job bumps a
  generation counter, and decode polls cancel between 32 s windows (same discipline as
  `commands/audio.rs:1163-1185`).
- Decode is serialized per job; do not run N angle decodes in parallel on a 4-core/8-thread CPU
  while playback is live. The job should yield to playback: use `spawn_blocking` and the
  existing memory-admission policy if the audio path exposes one (`resource_pressure` is used by
  the audio session, `audio_session.rs:1929`).
- Flatten on a long timeline: O(clips in range + pieces). Cuts are bounded by the group span /
  frame rate. A pathological cut list (one cut per frame for 1 hour at 30 fps = 108k cuts) must be
  rejected by a cap (PROPOSED `MAX_CUTS_PER_GROUP = 20_000`) to keep the reducer bounded.
- Low-memory (8 GB): the sync job refuses (typed error) if decoded window + envelope allocation
  cannot be reserved (`try_reserve` discipline already used at `analysis/mod.rs:415-417,515-517`).

**GPU**: not involved. Waveform decode is CPU; the render graph is unchanged in the flat design.

---

## E7 · FAILURE HANDLING (NO PARTIALLY MUTATED STATE)

| Failure | Detection | Result |
|---|---|---|
| Fewer than 2 angles | `validate_group` | `AddMulticamGroup` returns false; no state |
| Duplicate angle id/asset | `validate_group` | typed `MulticamError` in planner; reducer false |
| Unknown angle in cut | `normalize_cuts` / `validate_group` | cut dropped during normalize or command refused; never a dangling cut |
| Missing/offline media asset | asset lookup under lock | Sync returns `AngleUnavailable` warning; flatten refuses with typed error; group survives |
| No audio stream in one angle | decode fails / empty envelope | That angle stays manual; confidence `None`; others proceed (per-angle partial, explicit) |
| Unsupported audio format | `decode_range_to_waveform` error | Per-angle failure reported; no offsets written |
| Sync cancelled | generation counter | Worker bails; no project write; job `Cancelled` |
| App restart mid-sync | job is runtime-only | Nothing persisted; safe to re-run |
| Corrupt group in project JSON | serde error or `validate_group` on load | Load refuses by name (or a `LoadRepair` record if policy is repair); never silently drops |
| OOM during decode | allocation failure / `try_reserve` error | Job fails typed; no state; process not aborted (reserve discipline) |
| IPC timeout | `invokeNative` 60 s default (`native-invoke.ts:44`) | Sync command must set an explicit long timeout or `0` like caption generation (`native-captions-client.ts:148`); timeout is a reported failure, not a partial write |
| Angle deleted while a sync job runs | digest mismatch on apply | `SetMulticamSync` refuses; job result discarded |
| Cut recorded while another edit changed the timeline | fenced revision mismatch | `StateDiverged` receipt; UI hydrates; cut not applied |
| Locked target track on flatten | central lock guard / plan check | Whole flatten declined; no clips moved |
| Transition ambiguity on flatten | `plan_transition_actions` Err | Whole flatten declined (same as split/merge) |
| Flatten partial failure | plan is computed before mutation | Nothing applied; reducer false |
| Duplicate `ADD_CLIP` id during flatten | plan mints UUIDs and checks collisions | Refuse the plan, never double-append (the verified `ADD_CLIP` duplicate-id defect, `history.rs:943-950`) |
| Project switch during dispatch | `isProjectSwitchInProgress` | Command refused at the facade (`dispatch-facade.ts:252-258`) |

The commit point is the single reducer mutation. Everything before is a pure plan; everything
after is project state plus one history entry.

---

## E8 · MEASURABLE TESTS AND ACCEPTANCE CRITERIA

All tests below are **PROPOSED** and **NOT TESTED** in this session.

### Unit (Rust, `octavius-core/src/multicam_tests.rs`)

1. `validate_group` matrix: 0/1/2 angles, duplicate angle id, duplicate asset, unknown
   reference, non-finite offset, empty span, cut unknown angle, non-monotonic cuts.
2. `normalize_cuts`: unsorted input sorts; duplicate times keep the last; a cut before start is
   dropped; missing first cut is inserted at start with the reference angle; a cut at end is
   dropped.
3. `active_angle_at`: half-open boundary (cut at t applies at t); before first cut; after last.
4. `angle_source_time`: forward mapping for two angles with different offsets; reverse clip
   (`details.reverse`) is NOT applied here (it belongs to the clip mapping) - assert the
   function stays a pure offset map.
5. `plan_flatten`: full cover, head overlap, tail overlap, inside cover (split), empty gap,
   two tracks, linked companions, locked track, transition ambiguity, source outside media.
6. JSON round-trip: group present and absent; a legacy project without `multicamGroups`
   deserializes; an empty map is not serialized (byte-identical round-trip).

### Parity (TS ↔ Rust)

7. Every new command's wire payload deserializes into the Rust variant and produces the same
   project JSON as the TS reducer for a table of inputs (extend
   `octavius-app/tests/bridge_wire_contract.rs` and `parity_replay.rs`).
8. `native-command-scope-contract.test.ts` passes with the new commands (both sides declare
   them).
9. `command_registry` covers all new variants (compile-time by exhaustive match; runtime test
   asserts wire names unique).

### Integration (Rust)

10. Store-level: create group → record 3 cuts → flatten → assert exact clip set/trims on target
    tracks and one history entry. Undo → assert the pre-flatten project byte-equal. Redo →
    byte-equal to post-flatten.
11. Fenced: dispatch `SetMulticamAngle` with a stale fence → `StateDiverged`, project unchanged;
    replay the same transaction UUID with the same payload → same receipt (`dispatch_fenced.rs`
    idempotency); a different payload → `IdReused`.
12. Batch rollback: begin batch → valid cut → flatten with a locked target (fails) → cancel with
    restore → project byte-equal to baseline.
13. Persistence: save → load → group cuts/sync byte-equal; a project with a corrupt group is
    refused (or repaired with an explicit record), never silently dropped.
14. VCS: two branches edit different groups → merge keeps both; same group different cuts →
    typed conflict, publication blocked; an angle referencing a deleted media asset → dangling
    reference violation.

### Sync accuracy (Rust, deterministic fixtures)

15. Synthetic impulse/noise envelopes with a known lag of +1234 ms: `estimate_lag` returns
    within ±10 ms (one bucket) and confidence ≥ 0.8 for identical envelopes shifted.
16. Negative control: two independent white-noise envelopes → confidence < 0.5 (or `None`);
    never a confident wrong lag.
17. Silence control: a silent envelope → `None` (overlap/energy gate).
18. Partial overlap: 30 s shared of a 5 min reference, candidate starts 2 min later → correct
    lag, overlap fraction reported.
19. Envelope rate independence: the same signal at 50 Hz and 100 Hz yields the same lag within
    one bucket.
20. Confidence monotonicity: adding noise strictly lowers confidence on the same lag.

### Runtime / benchmark (BLOCKED on CI hardware, run on the 8 GB target)

21. Decode + solve a 10-minute 4-angle group: wall time budget **< 15 s** on the baseline CPU,
    peak RSS increase **< 150 MB** (envelope + one decode window). Measure with the existing
    telemetry boundary hooks (`resource_telemetry::log_memory_boundary`).
22. 1-hour group: peak RSS increase **< 400 MB**, cancellation within one 32 s window.
23. Flatten of a 10-minute group with 500 cuts: reducer time **< 50 ms**, history snapshot size
    reported.

### Golden fixtures

24. `multicam_group_v1.json` and `multicam_flattened_project_v1.json` under a new
    `octavius-core/tests/fixtures/`; tests assert exact JSON after normalize/flatten.
25. `multicam_sync_impulse_1234ms.json` (envelope + expected estimate) for the sync solver.

### Acceptance criteria (measurable)

- **A1**: Creating a 3-angle group, syncing by waveform, recording 5 cuts and flattening produces a timeline whose clips exactly match the cut list, with one undo entry for the flatten.
- **A2**: Undo after flatten restores the project byte-identically (serialize before/after compare).
- **A3**: A stale fenced cut is rejected and the project revision is unchanged.
- **A4**: Sync on two identical signals shifted by a known lag is within one 10 ms bucket on ≥ 95% of 100 randomized fixtures; negative controls never exceed 0.5 confidence.
- **A5**: A legacy project without `multicamGroups` loads and re-saves to byte-identical canonical JSON (round-trip equality; the empty map is omitted).
- **A6**: No new command returns `true` without mutating state (no-op history pollution guard, per the verified existing defect class).
- **A7**: The sync job never changes the project: assert project JSON hash before/after job invocation.
- **A8**: 8 GB budget: the 10-minute benchmark passes the RSS and time budgets above, or the feature is marked BLOCKED with the measured numbers.

---

## UNRESOLVED DECISIONS

| ID | Question | Options | Proposed default |
|---|---|---|---|
| M-01 | Where does the group live? | New `Project.multicamGroups` · inside `Project.assets` opaque map · inside `Sequence` | New typed map + VCS adapter (explicit ownership, mergeable) |
| M-02 | Angle source identity | `MediaAsset.id` · `UploadedFile.id` · clip id | `MediaAsset.id` (media identity, survives clip edits); validate against `uploads` mirror when needed |
| M-03 | Group model | Library group + flat materialization · nested multicam clip resolved in projection | Flat first (M1); projection-time nested clip later (M3) only after audio snapshot support |
| M-04 | Sync method priority | Timecode · waveform · markers · manual | Timecode if extracted and consistent, else waveform, markers/manual as fallback; never average silently |
| M-05 | Cut undo granularity | One entry per cut · one entry per record session | One per cut by default; optional session batch |
| M-06 | Angle viewer | Single active angle in Source Monitor · N-up grid | Single active angle for MVP; grid later via Rust composite or still requests |
| M-07 | TS mirror of `FlattenMulticam` | Full TS mirror · native-only with reconcile | Native-only + envelope reconcile for flatten; TS mirrors simple group/cut commands |
| M-08 | Flatten transition policy | Remove touching transitions · retarget · refuse if any | Retarget when unambiguous, else refuse; never silently drop |
| M-09 | Invalid group on load | Refuse project · repair with record · drop group | Refuse by name (fail-closed), consistent with `InvalidSequenceSettings` |
| M-10 | Caption/subtitle tracks during flatten | Leave untouched · ripple with A/V · include in replace range | Leave untouched unless explicitly targeted; document the desync risk |
| M-11 | Audio for an angle | Use angle's own audio · use reference audio · mute | Use the angle's audio when it has a stream, linked to its video piece |
| M-12 | Sync confidence threshold | 0.5 · 0.65 · user-adjustable | 0.5 accept with a warning below 0.65; UI shows the number |
| M-13 | Drift correction | None · linear drift fit | None in v1 (measure and report `driftPpm` later) |
| M-14 | Where the sync code lives | `octavius-media` (pure) · `octavius-playback` (has ner-audio) · shell | `octavius-media` pure solver + shell decode; keeps dependencies acyclic |
| M-15 | Group span edits | Fixed at creation · editable with cut clamping | Editable, clamping cuts, refusing if a cut would leave the span |

---

*End of blueprint 03. Repository source was not modified; this document and blueprint 04 are the only writes.*
