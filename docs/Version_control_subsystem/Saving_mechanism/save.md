I've completed the deep source-code analysis of both systems. The persistence_ops module lives at rust/engine/crates/octavius-app/src/persistence_ops.rs (re-exported via octavius_app::persistence_ops into the Tauri crate), and I've mapped FilmCraft's entire save stack. Here's the complete picture.
Part 1 — FilmCraft save mechanism (.fcproj)
1.1 End-to-end save flow (user view → code)
Ctrl+S  → engine/file.save     → write_project(s, path, adopt=true)
Ctrl+Shift+S → file.saveAs   → write_project(s, path, adopt=true)
Ctrl+Alt+S  → file.saveCopy   → write_project(s, path, adopt=false)

write_project:
  ├─ if adopt + name changed: rename project to file stem
  ├─ view = s.project_view()                       // open sequence tabs + zoom/scroll per tab
  ├─ bytes = filmcraft_format::encode_with_view(project, Some(&view), false)
  ├─ if schema older than current + adopt:
  │     backup old file → "{stem} (schema vN backup).fcproj"
  ├─ s.services.write_file(path, bytes)            // → atomic_write (below)
  └─ update s.path, s.saved_revision, s.loaded_schema

Open: open_project(path)
  ├─ bytes = read_file
  ├─ loaded = filmcraft_format::decode(bytes)
  │     ├─ probe_version()   (peek envelope / legacy `version` field)
  │     ├─ check_supported() → TooNew if newer, TooOld if older than v1
  │     ├─ if version == current: direct serde decode (fast path)
  │     └─ else: migrate_with(MIGRATIONS, doc, found)   // 11 single-step JSON doc migrations
  │          └─ validate_loaded()  ← only overflow bounds checks (structural rules like overlaps left to editor)
  └─ install_project(...)  // swap Arc<Project>, reset history to 200, pick active sequence

Auto-save (background thread, `Persistence` worker):
  ├─ journal: Recovery/<session>/snapshot.fcproj + session.json (crash recovery)
  └─ ring: <stem>-YYYY-MM-DD_HH-MM-SS.fcproj in <projdir>/Auto-Save/ (max 20, oldest pruned)

Recovery on next launch: scan_candidates(Recovery/) finds stale lock dirs with snapshots;
  file.recover loads one unsaved as the current project.
Commands live in crates/engine/src/commands.rs: file.save/saveAs/saveCopy, file.open, file.revert, file.recover, file.listAutoSaves, file.autoSaveStatus, plus export interchange (exportOtio, exportAaf, exportOmf).
1.2 File format & schema
On disk (UTF-8 JSON, pretty for the main file, compact for snapshots):
{
  "format": "filmcraft.project",
  "schema_version": 12,
  "generator": "FilmCraft 0.16.0",
  "project": { … bare Project object … },
  "view": { … open tabs state (outside schema guarantees) … }
}
- Envelope (format/src/lib.rs): EnvelopeOut on write {format, schema_version, generator, project, view?}; EnvelopeIn on read where view is held as raw JSON after the project deserializes, then dropped on failure. Project always loads even if view is corrupt.
- Versioning: current v12, OLDEST v1. MIGRATIONS[i] is fn(Value) -> Result<Value,String> operating on the JSON document, one function per bump: v1→v2 wraps the bare project in the envelope and drops Project.version; v2→v12 are all no-op steps (they exist so newer-schema data survives across builds that lack a feature). Migrations stamp schema_version after each step and fail-fast with FormatError::Migration.
- Refusal policy: newer files → FormatError::TooNew { found, supported } (refuse, never half-read and corrupt).
1.3 Document model (what actually gets serialized)
Project {
  name, settings { renderer, video_display{Timecode|Frames|Feet16|Feet35|AudioSamples|Seconds},
    audio_display_samples, default_still_duration=5s(Tick), default_transition_duration_frames=24,
    default_audio_transition_duration=1s(Tick), ingest{enabled,action,copy|transcode|createProxies,destination,preset},
    title_safe(20,20), action_safe(10,10), capture_format="DV",
    scratch{captured, video_previews, audio_previews, auto_save} },
  root: Bin { id, name, children: [BinEntry::Item|Bin(Bin)] }      // project-panel bin tree
  items: BTreeMap<ItemId, ProjectItem>                              // flat media/sequence/subclip/gfx map
  next_id: u64  (monotonic allocator; `created` == id of creator)
  luts: Vec<ProjectLut>,        // imported cube/3dl LUTs — text embedded in the file
  transcripts: BTreeMap<ItemId, Arc<Transcript>>,   // shared (undo snapshots don't copy)
  search_bins, source_graphics (v12)
}
- MediaItem: info (probe: name, kind, duration, video{w,h,frame_rate,rational num/den,par}, audio{sample_rate,channels}), identity {size: u64, hash: u64} = size + 64-bit hash of first + last 1 MiB (written hex so JS can read it), source_path (original) + asset_path (ingest destination). Media is not embedded; source_path is the reference.
- Sequence: settings {width,height, frame_rate{num,den}, par, sample_rate, drop_frame, preset, audio_master, preview_codec, working_space, color pipeline}, video_tracks, audio_tracks, caption_tracks, submix_tracks, markers, mark_in/out, work_area, start_timecode, master_volume_db, master_effects, master_mixer, multicam, merged, split.
- Track: id, kind(Video|Audio), name, items: [TrackItem], transitions: [Transition], locked, sync_lock, enabled, muted, solo, channels(Mono|Stereo|Surround51|Adaptive), volume_db, pan, effects: [EffectInstance] (track-level mixer inserts), mixer automation.
- TrackItem (clip instance): id, item(id of source), name, label, start: Tick, duration: Tick, source_in: Tick, speed, reverse, enabled, link(u64), group(u64), effects: [EffectInstance], markers, gain_db, frame_hold, scale_to_frame, essential, multicam, time_interpolation(FrameSampling|FrameBlending|OpticalFlow), hold_filters, field_options, source_channels, graphic.
- EffectInstance: {effect(id), enabled, params: BTreeMap<String,Param>, masks: Mask, post_fader, essential, layer}.
- Mask: per-effect Bézier mask; MaskPath { vertices: [MaskVertex{p, t_in, t_out}], closed } — ellipse = 4 smooth vertices with circular tangents (KAPPA), polygon = corners; keyframed vertex-wise.
- Multicam: MulticamSource { cameras: [Camera{name, video_track, audio_tracks, enabled, source}], audio: Camera1|All|Switch, sync }; clip-level MulticamSel { enabled, angle }; MergedClip { video, audio, sync }.
- ProjectView (saved beside the project, not part of schema): open_sequences, active_sequence, sequences: BTreeMap<id, SequenceView{pps, scroll, v_scroll, a_scroll, video_track_h, audio_track_h}>. SequenceView::checked() clamps hostile values on load.
1.4 Serialization math & special cases
Time base (crates/time): TICKS_PER_SECOND = 254_016_000_000 — divides every broadcast frame rate (23.976…120) and audio sample rate (8k…192k). Everything in the model is Tick(i64); frame rate is a rational FrameRate { num, den }.
fn tick_of(self, f: i64) -> Tick {
    let r = self.sane();  // zero/negative rate → default (hostile-input guard)
    Tick((f as i128 * TICKS_PER_SECOND as i128 * r.den as i128) / r.num as i128)
}
fn frame_at(self, t: Tick) -> i64 { (t.0 as i128 * r.num) / (TICKS_PER_SECOND * r.den) }
Bounds (the ONLY load-time validation) — bounded_time_range(start, duration): start/duration/end all in Tick::MIN..=Tick::MAX using checked add. Structural rules (overlapping clips, zero-duration) are not enforced on load — old bad files still open.
Keyframes: Param { value: ParamValue, keyframes: [Keyframe{time: Tick, value, interp, out_influence, in_influence}] }. ParamValue = Float | Vec2 | Color(f32;4) | Bool | Choice | Text | Curve | Path. Interpolation = Linear, Hold, Bezier, AutoBezier, ContinuousBezier, EaseIn, EaseOut. Evaluation: clip-relative binary search; between-keyframe value via temporal easing ease(a,b,u) with control points derived from out_influence/in_influence (default 1/3 each); cubic_bezier_y_for_x = Newton iteration (8 iters) + bisection (60 iters) guarantee.
The one NaN↔null exception (crates/project/src/keyframe.rs): Vec2 coordinates deserialize null → NaN ("auto" position/anchor) via a custom point_or_auto deserializer. JSON has no NaN, so this is the ONLY place null is valid; any other null (mask vertex, frame size) = FormatError::Corrupt.
Fingerprinting: MediaIdentity { size, hash } written hex-encoded via a hex_u64 serde module.
1.5 Architecture
- crates/engine — headless Session { Arc<Project>, history (200 snapshots), media pool, services, persistence worker }. All edits go through the command table (Session::execute); copy-on-write via Arc.
- crates/format — envelope, migrations, atomic write, auto-save naming/rotation.
- crates/project — document model, keyframes, effects, masks, multicam.
- crates/time — Tick/FrameRate/timecode (drop-frame uses df_params = (base/15, base) → 30→2, 60→4).
- Workspace-wide unsafe_code = "forbid" (except crates/platform for media APIs); dependency layering enforced by cargo xtask layers.
1.6 File locations
Path	Purpose
<project>.fcproj	main file, atomic write
<stem> (schema vN backup).fcproj	on-disk migration backup at save time
<projdir>/Auto-Save/<stem>-YYYY-MM-DD_HH-MM-SS.fcproj	auto-save ring
<data dir>/Recovery/<session>/snapshot.fcproj + session.json	crash journal; <session> = <unix>-{pid}{-seq} with lock file
<data dir> = %APPDATA%\FilmCraft / ~/Library/Application Support/FilmCraft / $XDG_DATA_HOME/filmcraft	prefs, recovery
Auto-save names use Howard–Hinnant civil date math: timestamp(unix, offset) → YYYY-MM-DD_HH-MM-SS.
Part 2 — Octavius current save system
2.1 Flow
octavius_project_save(path)
  └─ persistence_ops::save_project_to_file(&store.project, path)
        ├─ create parent dir
        └─ fs::write(path, serde_json::to_string_pretty(project)?)
      → returns { path, bytes }

octavius_project_load(path) / octavius_project_hydrate(value)
  └─ persistence_ops::load_project_from_file / load_project_from_value
        ├─ legacy envelope {schemaVersion, project} with SCHEMA_VERSION=1 check
        └─ bare TS-shaped Project parse
  └─ store.replace_project(project); reload assets/mattes/GPU; emit project-changed

Picker filter: ["octavius", "json"]
Finding: persistence_ops is at rust/engine/crates/octavius-app/src/persistence_ops.rs, exported from octavius_app (rust/engine/crates/octavius-app/src/lib.rs:24) and imported by the Tauri crate (apps/desktop/src-tauri/src/lib.rs:73).
2.2 What it currently does
It writes pure bare JSON — JSON.stringify(project) — byte-identical to the frozen web editor's localStorage (acs_project_v1), per an explicit campaign goal ("scripted edits → TS-identical project JSON"). An earlier revision invented a {schemaVersion, project} envelope and broke interchange, so it was reverted; the envelope is accepted on load but never written. So today: no envelope, no schema version written, no atomic write, no auto-save, no journal.
2.3 Our data model (the thing that hits the wire)
rust/engine/crates/octavius-core/src/model.rs is a TS-1:1 port of engine/engine-core.ts:
Project {
  id: uuid, name, version: 1, root_sequence_id,
  sequences: HashMap<id, Sequence>, tracks: HashMap<id, Track>, clips: HashMap<id, Clip>,
  assets/effects/captions/keyframes/markers: HashMap<id, Value>,   // opaque JSON blobs
  ui: UiState, uploads, folders, media_assets, fonts,
  keyframes_by_clip: HashMap<id, Value>, background, view_timeline,
  timeline_markers, global_grading
}
Key traits: time is f64 milliseconds (TimeRange { from, to }); clips/tracks/sequences keyed by uuid; details is an open JSON record (volume percent lives there); effects are open records; keyframes are JSON blobs (a parallel keyframes.rs defines Keyframe{time: f64, value, interpolation, handles{in/out}, preset_ref} + KeyframeTrack{property, keyframes, default_value}); transitions are top-level records ({outgoing_clip_id, incoming_clip_id, placement, duration_ms, alignment, easing, handles}); serialization has selective skip_serializing_if on 15 optional fields to mirror TS dropping undefined (that's how they fixed the "58 shape diffs").
Assets: content-addressed <base>/projects/project-<id>/assets/<hash16>.<ext> (SHA-256, sanitized id/name), original filename preserved in metadata.
Store: Store { project, history, clipboard, effect_clipboard, revision, last_changed }; history dropped on replace_project (File-Open semantics); revision is the per-file mutation counter (Lock 3).
Part 3 — Subsystem comparison
Subsystem	FilmCraft	Octavius	Gap
Container	{format, schema_version, generator, project, view} envelope (.fcproj)	Bare Project JSON (.octavius/.json)	Envelope layer to adopt
Versioning	v1→v12, migration table fn(Value)	None written (v1 constant only)	Port migration machinery; start empty
Atomic write	temp {name}.{pid}-{n}.tmp → write → sync_all → rename → sync_dir	fs::write	Torn-write exposure
Auto-save	<stem>-YYYY-MM-DD_HH-MM-SS ring, max 20	None	Ring naming + rotation
Crash journal	Recovery/<session>/ (pid/lock-based scan)	None	New subsystem
Time model	Tick(i64), 254_016_000_000, rational FrameRate, drop-frame timecode	f64 ms, no rational, no timecode	Full adoption = timeline rewrite (see scope note)
Data model	Bin-tree + flat items, rich Sequence/Track/TrackItem, EffectInstance+Mask, MulticamSource	TS maps, details open JSON, opaque keyframe blobs	Keep Octavius's model; wrap it
Effects	EffectDef schema registry + EffectInstance{params: BTreeMap<Param>, masks}	AppliedEffect{id,kind,params:Value,enabled} + JSON blobs	Model-level feature, not save
Masks	Clip-level per-effect Bézier (MaskPath vertexwise)	Rotoscope mattes subsystem only	Different feature
Transitions	On-track slots {effect, start: Tick, from, to, align}	Top-level records {placement, alignment, handles}	Placement-model mismatch
Media identity	MediaIdentity {size, hash} hex of first+last 1 MiB	Full SHA-256 in provenance; content-addressed	Optional port
UI state	Timeline view separate, dropped on parse failure	UiState embedded in project	FilmCraft's separation reduces schema churn
Undo	200 snapshots on Arc<Project>	History snapshots on Store	Comparable
Part 4 — Adoption plan (copy, not bridge)
4.1 New crate: rust/engine/crates/octavius-format
src/lib.rs    — envelope (generic over octavius_core::Project), migrations, encode/decode, FormatError, detect/check
src/atomic.rs — atomic_write
src/autosave.rs — naming/rotation/civil-date math
src/recovery.rs — journal/meta/candidate scan (from engine's autosave worker)
4.2 Phase 1 — Container & format layer
Port FilmCraft's format crate: atomic_write (same temp-file+rename+sync semantics; Windows sync_dir is already a documented no-op), the auto-save naming module, and the envelope/decode machinery. 
Envelope decision: I recommend Option B — wrap as { "format": "octavius.project", "schema_version": N, "generator": "Octavius <ver>", "project": { bare TS Project } }. Octavius already treats the TS editor as frozen authority, and JSON parsers ignore unknown top-level keys, so TS reading is unaffected. If strict parity is required, the envelope reader can first attempt to parse a bare Project (exactly FilmCraft does for v1) so old bare files load unchanged.
Decide the extension too: keep .octavius (current default) — the reader should accept it; FilmCraft's write_auto_save accepts an extension argument.
4.3 Phase 2 — Rewrite persistence_ops
rust/engine/crates/octavius-app/src/persistence_ops.rs → thin adapter using octavius-format: save_project_to_file calls atomic_write(encode(project)), returns (bytes). Keep the legacy-envelope acceptance path (it's a good example of FilmCraft-style compat). Update apps/desktop/src-tauri/src/commands/project.rs and Tauri exports.
4.4 Phase 3 — Auto-save + recovery
Port the Persistence worker (engine/src/autosave.rs: JobMeta, Candidate, scan_candidates, load_candidate, discard) → octavius-format/src/recovery.rs, plus an app-level service in octavius-app that pushes Dirty/Clean on revision bumps via channel (FilmCraft pattern). Start with journal-only (safer; auto-saving the main file over a corrupt edit is risky), enable alsoSaveProject only after QA. Octavius project identity is the internal uuid + project-<id> dir; auto-save name uses the project name as FilmCraft does.
4.5 Phase 4 — Time model: explicitly OUT OF SCOPE
FilmCraft's Tick/rational FrameRate/drop-frame model is a richer edit model, not just a save choice. Adopting it fully requires rewriting every clip/transition/keyframe timestamp in the timeline engine — that's a separate initiative. Adopt it only when/if the timeline engine is rewritten for other reasons. The save layer is agnostic to time representation.
4.6 Phase 5 — Schema & migrations
Start with MIGRATIONS = &[] and SCHEMA_VERSION = 1. First migration: wrap existing bare files on first open (FilmCraft does v1→v2 exactly this: wrap {project} and stamp v2) — optionally with a "upgraded" toast. Rule: never edit a shipped migration; append. Newer files → TooNew refusal.
4.7 Phase 6 — Serialization polish (optional)
- point_or_auto NaN↔null deserializer — port if Octavius ever needs "auto" point semantics.
- hex_u64 + 64-bit end-hash fingerprint (MediaIdentity) — port if ingest/proxy wants a cheap fingerprint (currently SHA-256 provenance exists).
4.8 Files to copy (exact mapping)
FilmCraft	Octavius
crates/format/src/atomic.rs	octavius-format/src/atomic.rs
crates/format/src/autosave.rs	octavius-format/src/autosave.rs
crates/format/src/lib.rs	octavius-format/src/lib.rs (envelope+migrations+decode, model-generic)
crates/engine/src/autosave.rs (worker/journal/candidates)	octavius-format/src/recovery.rs + octavius-app service
NOT copied (out of scope): crates/project, keyframe.rs, effect.rs, mask.rs, multicam.rs (feature-model differences), crates/time, UI code. Effects/keyframes/masks alignment stays a future feature effort.
4.9 Existing-file migration
Current .octavius/.json files are bare TS Project JSON → load via the unwrapped branch with synthesized schema_version: 1 — zero user-facing change. Next save rewrites with the envelope. Optionally run a v1→v2 wrap-migration on first open to upgrade all old files once.
4.10 Tests to write
saved_file_is_wrapped_correctly, bare_project_loads_for_backward_compatibility, legacy_envelope_loads, schema_version_too_new_refuses, atomic_write_leaves_no_temp, atomic_write_crash_simulation (port FilmCraft's), auto_save_naming_and_rotation (port), project_roundtrip (port existing octavius test, adapt to envelope), fingerprint_serializes_as_hex.
4.11 Landing checklist
cargo test in octavius-format, octavius-app, Tauri; real .octavius file loads unchanged; save round-trip preserves details.volume, transform, effects, keyframe blobs; mid-save kill → old file intact; auto-save rotation correct; recovery scan ignores running session; TS editor still opens files saved by the new writer; clippy clean; Tauri imports updated.
The key architectural insight: FilmCraft's persistence layer is framework-agnostic pure Rust (serde + std fs), sitting around its document model. For Octavius, that means we wrap our own TS-shaped Project model with FilmCraft's envelope/versioning/atomic-write/auto-save/journal machinery — no need to adopt FilmCraft's richer document model, effects, or keyframe structures, which live on a different axis (feature parity, not the save contract).