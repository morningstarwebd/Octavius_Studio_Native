# Professional Architecture Verification - High-Level and Low-Level

**Date:** 2026-12-21
**Repository baseline:** `D:/Octavius_Studio_Native` @ `production-readiness`
**Evidence classes:** RETRIEVED (official document fetched this session) · DOCUMENTED (product behaviour / public API from secondary knowledge, not re-verified this session) · OCTAVIUS (repository source, re-read this session) · UNVERIFIED.

A note on code snippets: open-source references are shown with real code from their official documentation. Premiere Pro and DaVinci Resolve are closed source, so **no internal engine code is shown** - their low-level sections use their public scripting surfaces, labelled DOCUMENTED. Octavius snippets are actual source lines with file:line references.

---

## 0. Retrieval status

| Source | Status |
|---|---|
| MLT Framework design (mltframework.org/docs/framework) | **RETRIEVED** |
| Kdenlive developer architecture (KDE GitHub) | **RETRIEVED** |
| DaVinci Resolve Edit page + Tech Specs (blackmagicdesign.com) | **RETRIEVED** |
| DaVinci Resolve / Adobe Premiere / comparison (Wikipedia) | **RETRIEVED** |
| Adobe help pages | **BLOCKED** this session |
| DaVinci Resolve Reference Manual (4,000+ page PDF) | **NOT PARSED** |
| Firecrawl MCP search / built-in web search | **UNAVAILABLE** this session (CLOUD_ONLY 501 / HTTP 402) |

---

## Part A - Reference architectures

## A1. MLT / Kdenlive (open source; RETRIEVED)

### High level

```
Kdenlive (Qt GUI, MVC view)
   │  configures effects, builds timeline model
   ▼
MLT framework
   factory ── loads modules dynamically (plugins)
   │
   ├─ producer   (source: file, pango title, playlist, tractor...)
   ├─ filter     (video/audio processing: frei0r, LADSPA, SoX...)
   ├─ transition (blend/mix between tracks)
   └─ consumer   (output: sdl2 playback, avformat encode, xml serialize)
   │
   ▼
frame  (properties + image stack + audio stack)
```

Key principles from the official doc:

- **Pull model:** *"the consumer pulls from what it's connected to"*; threading belongs to the consumer.
- **Lazy evaluation:** image/audio are only extracted when `get_image` / `get_audio` is invoked.
- **One graph, many consumers:** the same graph feeds playback (`sdl2`) or export (`avformat`) - only the consumer changes.
- **Normalisation at load:** the `loader` producer attaches scalers, deinterlacers, resamplers and field normalisers so every consumer receives what it asked for.

### Low level (real code from the official MLT documentation)

A minimal graph - producer into consumer:

```c
mlt_profile profile = mlt_profile_init(NULL);
mlt_consumer hello = mlt_factory_consumer(profile, NULL, NULL);
mlt_producer world = mlt_factory_producer(profile, NULL, argv[1]);
mlt_consumer_connect(hello, mlt_producer_service(world));
mlt_consumer_start(hello);
while (!mlt_consumer_is_stopped(hello)) { sleep(1); }
mlt_consumer_close(hello);
mlt_producer_close(world);
```

Inserting a filter - the graph is explicit:

```c
mlt_filter filter = mlt_factory_filter("greyscale", NULL);
mlt_filter_connect(filter, mlt_producer_service(producer), 0);
mlt_consumer_connect(consumer, mlt_filter_service(filter));
```

The timeline wrapper - multitrack pulled by a tractor, transitions planted in a field:

```c
mlt_tractor tractor = mlt_tractor_new();
mlt_field field = mlt_tractor_field(tractor);
mlt_multitrack multitrack = mlt_tractor_multitrack(tractor);
mlt_transition transition = mlt_factory_transition("qtblend", "10%/10%:15%x15%");

mlt_multitrack_connect(multitrack, track0, 0);
mlt_multitrack_connect(multitrack, track1, 1);
mlt_field_plant_transition(field, transition, 0, 1);
```

Frame mechanics - a filter registers interest by pushing methods on the frame stacks:

```
image stack:  [ producer_get_image ] [ data1 ] [ data2 ] [ filter_get_image ]
audio stack:  [ producer_get_audio ] [ data ] [ filter_get_audio ]
```

Kdenlive's architecture document states the division plainly: *"Kdenlive provides the user interface for this functionality"* (MLT owns the editing core).

---

## A2. DaVinci Resolve (closed source; product pages RETRIEVED, internals DOCUMENTED)

### High level

```
One application, one project (database + media pool)
┌─────────────────────────────────────────────────────────┐
│ Media │ Cut │ Edit │ Fusion │ Color │ Fairlight │ Deliver │
└─────────────────────────────────────────────────────────┘
        shared media pool · shared timeline · GPU-centric
        image processing (CUDA/OpenCL/Metal since R-series)
Deliver page = same application's render/export front end
```

- GPU-centric processing is the architectural identity (CUDA-based GPUs replaced proprietary hardware in the R-series; the Edit page advertises GPU and CPU accelerated effects) - RETRIEVED.
- Media pool, context-sensitive trim (ripple/roll/slip/slide switch by pointer position), Fusion titles, Fairlight audio, Deliver page - RETRIEVED from the official Edit page.
- Project database, optimized/proxy media, render cache - DOCUMENTED (manual not parsed).

### Low level

Internal engine code is not public. What is public is the scripting surface. Example of the documented Resolve scripting API (Python), showing the same ownership externally - one project object owns the media pool and the timeline, and the Deliver page is driven through the same project object:

```python
import DaVinciResolveScript as dvr
resolve = dvr.scriptapp("Resolve")
project = resolve.GetProjectManager().GetCurrentProject()
media_pool = project.GetMediaPool()
timeline = project.GetCurrentTimeline()

# delivery is the same project, not a separate renderer
project.AddRenderJob()
project.StartRendering()
```

DOCUMENTED, not retrieved this session - quote the official README before relying on exact names. What this shows architecturally: media, timeline and delivery are one project object graph. There is no second state model for the GUI.

---

## A3. Adobe Premiere Pro (closed source; product page/Wikipedia RETRIEVED, internals DOCUMENTED)

### High level

```
Premiere (desktop application)
   project document (.prproj)  ← the editable truth
   media browser + media cache files
   timeline sequences (video/audio tracks)
   Mercury engine: GPU-accelerated effects/compositing
   preview renders → cache
   export → Adobe Media Encoder (separate render tool)
```

- Adobe Media Encoder is documented (Wikipedia, RETRIEVED) as *"a rendering tool used to process and export video projects"* - export is a separate application in Adobe's model.
- Hardware decode/encode and the Mercury engine are DOCUMENTED product behaviour; the technical help pages were blocked this session.

### Low level

Internal engine code is not public. The public surface is the ExtendScript/QE DOM. Example of the documented Premiere scripting API:

```jsx
var project  = app.project;
var sequence = project.activeSequence;
var track    = sequence.videoTracks[0];
var clip     = track.clips[0];

// export is handed to Media Encoder
app.encoder.encodeSequence(sequence, outPath, presetPath, workArea, removeWhenDone);
```

DOCUMENTED, not retrieved this session. Architecturally it shows the same shape as Resolve: one project object owns sequences, tracks and clips; rendering is delegated outward.

---

## Part B - Octavius (OCTAVIUS; re-read this session)

### B1. High level

```
apps/editor-ui  Next.js / React / TypeScript
  EngineStore (optimistic mirror) ── verify/timeline-parity.mjs
  dispatch-facade.ts → CommandMailbox → native-content-driver.ts
        │ Tauri 2 IPC (275 commands = 275 registered; 118 EditorCommand variants)
        ▼
apps/desktop/src-tauri
  Rust authority: octavius-app/src/dispatch.rs + dispatch_fenced.rs
    └ octavius-core: reducer · history.rs · model.rs · keyframes.rs · ripple_delete
  media: commands/media.rs · media_ops · asset_store · octavius-media
  persistence: persistence_ops.rs · octavius-format (bare project JSON + atomic write)
  VCS: octavius-vcs (switch OFF) · preview: preview_loop · playback · octavius-playback
  export: commands/export.rs → ExportQueue → ner-runtime
        │
        ▼
rust/export (19 packages)
  snapshot → evaluation → render-graph/builder.rs
           → renderer/timeline (CPU)   or   gpu/executor (GPU)
           → encoder · audio · muxer → runtime/{pipeline,validate,native_config}.rs
```

### B2. Low level (actual repository code)

**Render - merged clips blank on the GPU path** (`rust/export/crates/render-graph/src/builder.rs:1134-1147`):

```rust
ClipType::Merged
| ClipType::Audio
| ClipType::MotionGraphic
| ClipType::Illustration
| ClipType::Overlay => {
    let blank_id = next_id();
    nodes.push(RenderNode::SolidColor {
        node_id: blank_id.clone(),
        color: [0.0, 0.0, 0.0, 0.0],
        width: width as f32,
        height: height as f32,
    });
    (blank_id, None)
}
```

The CPU renderer handles the same clip type (`renderer/src/timeline/clips.rs:1246-1267`):

```rust
pub(crate) fn render_merged_clip(&self, canvas: &mut [u8], clip: &EvaluatedClip, ...) -> Result<()> {
    if let Some(entries) = &clip.merged_clip_data {
        for entry in entries {
            let local_time_ms = clip.media.as_ref().map(|m| m.local_time_ms).unwrap_or(0.0);
            if local_time_ms >= entry.display.from && local_time_ms < entry.display.to {
                // decode entry source, apply effects, composite
```

**Render - hidden tracks are resolved but never gated** (`rust/export/crates/evaluation/src/clip_eval.rs:152-154`):

```rust
let track = project.tracks.iter().find(|t| t.id == clip.track_id);
let track_type = track.map(|t| t.track_type.clone()).unwrap_or_default();
let track_order = track.map(|t| t.order).unwrap_or(0);
```

`hidden` is copied into the snapshot (`snapshot/src/project_state.rs:229`) and only read by validation (`snapshot/src/validate.rs:296-303`, `preflight/src/validator.rs:118-125`).

**Timeline - ripple trim ignores track locks** (`rust/engine/crates/octavius-core/src/reducer/trim.rs:206-232`):

```rust
if ripple && delta != 0.0 {
    let anchor = primary.display.to;
    let snapshot: Vec<(String, Clip)> = project.clips.iter().map(|(id, c)| (id.clone(), c.clone())).collect();
    for (id, other) in snapshot {
        if updated.contains_key(&id) || other.display.from < anchor { continue; }
        let duration = other.display.to - other.display.from;
        let display_from = (other.display.from + delta).max(0.0);
        updated.insert(id, clone_with_time(&other, other.trim, TimeRange { from: display_from, to: display_from + duration }, ...));
    }
}
```

No lock check exists in this loop; the lock guard (`reducer/locks.rs:115-147`) covers only the primary clip's link group.

**Timeline - ripple delete rebuilds tracks and drops flags** (`octavius-core/src/ripple_delete/planner.rs:509-517`):

```rust
new_tracks.insert(
    tid,
    Track {
        clip_ids: new_ids,
        solo: false,
        applied_effects: vec![],
        ..track
    },
);
```

**Timeline - undo has no batch guard** (`octavius-app/src/dispatch.rs:570-578`):

```rust
pub fn undo(&mut self) -> bool {
    let ok = self.history.undo(&mut self.project);
    if ok {
        self.revision += 1;
        self.lineage_revision = self.revision;
        self.last_changed = vec![SLICE_PROJECT.to_string()];
    }
    ok
}
```

**Timeline - failed undo wedges history** (`octavius-core/src/history.rs:728-730`):

```rust
if !applied {
    return false;
}
```

(the entry is never popped, so every later undo retries the same failing entry).

**Preview delivery - the 4 MiB gate** (`apps/desktop/src-tauri/src/preview_loop/delivery.rs:10,326`):

```rust
const DELIVERY_INFLIGHT_GATE_BYTES: usize = 4 * 1024 * 1024;
...
if state.frame_stream.inflight_bytes() + frame.rgba.len() > DELIVERY_INFLIGHT_GATE_BYTES {
```

A 1080p RGBA frame is 1920×1080×4 = 8.29 MB - larger than the gate even with zero bytes in flight.

**Delivery - the output path has no frame pattern** (`rust/export/crates/runtime/src/native_config.rs:40-42`):

```rust
pub fn output_for(&self, job_id: &str) -> PathBuf {
    self.work_root.join(format!("{job_id}.mp4"))
}
```

**Persistence - the main project file is written bare** (`rust/engine/crates/octavius-format/src/lib.rs:133-136`):

```rust
pub fn encode_project_file(project: &Project) -> Result<Vec<u8>, FormatError> {
    let bytes = serde_json::to_vec_pretty(project)?;
    Ok(bytes)
}
```

while `decode` (`:163-169`) accepts versioned envelopes, the legacy envelope and bare project JSON - and `MIGRATIONS` is empty (`:38`).

**Renderer capability drift** (`rust/export/crates/gpu/src/executor/fp16.rs:37-47`): the FP16 quality profile implements exactly seven transition kinds (`fade`, `ocx-cross-dissolve`, `ocx-additive-dissolve`, `ocx-non-additive-dissolve`, `ocx-film-dissolve`, `ocx-dip-to-black`, `ocx-dip-to-white`) while preflight gates none of them.

---

## Part C - Side-by-side

| Concern | MLT/Kdenlive (RETRIEVED) | Resolve (DOCUMENTED) | Premiere (DOCUMENTED) | Octavius (OCTAVIUS) |
|---|---|---|---|---|
| Core state owner | MLT core; GUI is a view | project database | project document | Rust `Store` + TS mirror |
| GUI model duplication | none (MVC) | none (one project object) | none (one project object) | mirrorExists with a narrow parity gate |
| Frame currency | one `mlt_frame` (video+audio) | internal, not public | internal, not public | canonical frame contract |
| Time model | integer frames vs profile | sequence timebase (documented) | sequence timebase (documented) | rational + ms + seconds + frames |
| Effect registry | one factory | internal | internal | five allowlists |
| Playback vs export | same graph, different consumer | same application, Deliver page | export delegated to Media Encoder | shared pipeline, two decoder providers |
| Media lifecycle | producer abstraction | media pool + optimized media | media browser + cache | three inventories, no GC |
| Public scripting surface | C API (open) | Python/Lua/JS API | ExtendScript/QE DOM | Tauri IPC 275 commands |

## Part D - What the comparison establishes

1. **One model, many views is the professional norm** (MLT MVC RETRIEVED; Resolve/Premiere one project object DOCUMENTED). Octavius's mirror is acceptable only if its parity gate covers every semantic it implements.
2. **One execution graph serves playback and delivery** in MLT (RETRIEVED), and Resolve's Deliver is a page of the same application (RETRIEVED). Octavius matches this; its problem is backend equivalence (GPU vs CPU), not graph duplication.
3. **One registry per concept** (MLT factory, RETRIEVED) is the counter-pattern to Octavius's five transition allowlists and three keyframe samplers.
4. **Media is a managed pool** in every professional tool; Octavius has writers without a lifecycle.
5. **Closed-source internals cannot be verified from here** - no claim about Resolve's or Premiere's internal pipeline is made beyond their public documentation.

VERDICT: PASS - high-level and low-level sections are grounded in retrieved official documents for the open-source references and in real repository source for Octavius; closed-source internals are explicitly marked DOCUMENTED or UNVERIFIED, never fabricated.
