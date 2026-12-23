# **Octavius Studio — architectural investigation review**

I've reviewed the complete 1,301-line report, including its findings register, resource-management analysis, diagrams, export pipeline, repository analyzer and unverified items.

My assessment is that this is a **strong architectural reconstruction, but not yet a performance diagnosis**. It gives us a much better understanding of how Octavius is connected internally. More importantly, it exposes several potentially expensive processing paths that deserve targeted testing.

However, we must distinguish three things:

- A processing operation exists in the source code.
- That operation introduces an actual performance cost.
- That cost is responsible for a particular problem experienced by the user.

The report establishes the first quite extensively. It does not establish the latter two because no test suite or performance benchmark was executed.&#x20;

Pasted text(20261223-172850).txt



I would use this document as the foundation for our next investigation, but I would not begin deleting or rewriting components based on its findings yet.

## **1. What the investigation has successfully established**

There are several genuinely valuable findings.

### **A. We now have a reasonably clear picture of the actual architecture**

The report traces the main application through:

- Next.js and React.
- TypeScript editor state.
- Tauri commands and IPC.
- Rust application state and reducers.
- Media ingestion and storage.
- Playback clock and preview workers.
- Timeline evaluation.
- Render graph construction.
- wgpu execution.
- Audio processing.
- P-3 persistent preview baking.
- Export and muxing.

This is particularly useful because it identifies actual function call chains and the files responsible for them, rather than merely listing crates. The playback, media ingestion and export investigations are the strongest sections.&#x20;

Pasted text(20261223-172850).txt

Pasted text(20261223-172850).txt

Pasted text(20261223-172850).txt



### **B. OAMR is already a collection of connected mechanisms**

An important discovery is that OAMR is not a separate Rust crate. It is the integration of existing subsystems.

The report identifies:

- `resource_pressure` as the common resource-pressure authority.
- `resource_governor` as the machine-observation mechanism.
- Existing adaptive decoder limits.
- GPU texture-pool budgets.
- Adaptive export audio windows.
- Renderer frame-cache budgets.
- Preview workers and persistent baking.
- Existing performance telemetry.
- Process lifecycle and shutdown management.

This is fundamentally the right direction. We do not need to build another memory manager or scheduler simply because the existing implementation is spread across several components.&#x20;

Pasted text(20261223-172850).txt



### **C. Several architectural decisions are already good**

These should be preserved unless later measurements prove otherwise.

**The preview pipeline has a common delivery mechanism.** Live rendering and baked-segment playback ultimately publish to the same `PreviewRing`. Generation and revision checks prevent obsolete frames from becoming the newest presented frame.

**The renderer already batches GPU work.** The investigated executor records compatible passes and submits them together rather than necessarily submitting every individual graph node.

**Persistent preview artifacts use content identity.** The preview cache uses a canonical content key, and an edit invalidates the affected chunks rather than automatically invalidating everything.

**Streaming export is a real architectural improvement.** The production audio export uses bounded windows, and the video pipeline processes frames incrementally rather than accumulating the entire video timeline in memory.

**The Rust Store is the authoritative state owner.** The TypeScript store functions as an optimistic mirror. This is not automatically an accidental duplicate architecture.

These are important foundations. We should optimise their integration, not discard them.&#x20;

Pasted text(20261223-172850).txt

Pasted text(20261223-172850).txt

Pasted text(20261223-172850).txt



# **2. The most important performance risks discovered**

I would concentrate our next investigation on the following areas.

These are ranked by their potential impact on Octavius, not by a claim that the report has already measured their impact.

## **Priority 1 — Media Panel repeatedly hashes and probes imported media**

Highest investigation priority

The report identifies this path:

`project-panel.tsx` → `findMissingUploads` → `octavius_probe_media` → SHA-256 + FFprobe.

It says that every upload-set change triggers a check across the existing uploads and that each probe re-hashes the entire file, even though the import process has already calculated and stored its content hash.

The hash result is then discarded by the panel's caller.&#x20;

Pasted text(20261223-172850).txt



This is a particularly concerning design.

Imagine importing a new file into a project containing 100 existing media assets.

If the panel really rechecks all 100 files, it may repeatedly perform:

- Full-file disk reads.
- SHA-256 calculations.
- FFprobe operations.
- Additional asynchronous command calls.
- Result reconciliation.

For large video files, this could produce substantial I/O and CPU overhead.

It could also make importing one additional file increasingly expensive as the media library grows.

**The underlying architectural concern:** media existence validation appears to be coupled to a repeated, expensive integrity-checking operation.

The more sensible design may be to reuse known metadata and hashes and perform full integrity verification only when genuinely necessary.

But before changing anything, we need to measure:

1. One imported file.
2. Ten imported files.
3. Fifty imported files.
4. One hundred imported files.
5. Importing one additional file into each project.
6. Reopening a project with all assets already available.

Record total hash bytes read, FFprobe calls, import duration, CPU time and disk throughput.

This should be our first controlled investigation.

## **Priority 2 — GPU → CPU → JavaScript → GPU preview transfer**

Potentially major rendering bottleneck

This is one of the most important findings in the report.

It identifies two preview presentation paths.

The native surface path can keep the rendered result as a GPU texture and present it without CPU readback.

The WebGPU canvas path requires:

1. GPU renders a texture.
2. The texture is read back into CPU memory.
3. The bytes are transferred through the Tauri channel.
4. JavaScript receives the frame.
5. The frontend uploads it into WebGPU.
6. The GPU receives the data again.

Pasted text(20261223-172850).txt

That is a potentially expensive round trip.

For perspective, an RGBA8 3840 × 2160 frame contains approximately 31.64 MiB of pixel data.

At 30 FPS, the raw frame payload alone is approximately 949 MiB/s in each direction when transferred once per frame. This is an illustrative bandwidth calculation, not a measured Octavius result.

With multiple copies and synchronization, the actual cost may be larger.

The report also says that the application currently defaults to `NativeOnly`, but the native-preview parity proof is not recorded.&#x20;

Pasted text(20261223-172850).txt



This gives us two separate questions:

- Is Octavius actually using the native presentation path in the relevant workload?
- When it uses the canvas path, how much latency and bandwidth does the round trip consume?

I would not change this subsystem before measuring both paths. The native path itself needs qualification, including presentation correctness, stability and resource lifecycle.

## **Priority 3 — Render graph rebuilt for every frame**

Potential major CPU bottleneck

The report identifies that `RenderPipeline::render_frame_timed` constructs a new `RenderGraph` for each frame.

The GPU executor then validates and topologically orders that graph before executing its nodes.&#x20;

Pasted text(20261223-172850).txt



This creates an important question.

How much of the graph actually changes from one frame to the next?

Consider a clip with:

- One colour adjustment.
- One blur.
- One mask.
- One transform.
- A text layer.

The clip's parameters may change every frame, but the overall processing structure may remain identical.

If that is the case, repeatedly rebuilding and sorting an equivalent graph could waste CPU time.

A better architecture might retain a compiled graph structure and update only the time-dependent values and resource bindings.

However, not every graph is structurally identical. Transitions, track visibility, effects and clip boundaries can change topology.

**What must be measured:**

Separate the time spent in:

- Timeline evaluation.
- Graph construction.
- Graph validation.
- Topological sorting.
- Resource allocation and binding.
- GPU command encoding.
- Submission.
- Actual GPU execution.
- Readback.

Then compare a simple composition against a complex composition.

This is especially important on the i5-10300H because unnecessary CPU-side rendering preparation could starve the GPU.

I consider this one of the strongest candidates for a future high-impact optimisation, provided graph construction is shown to consume a material portion of frame time.

## **Priority 4 — Text and subtitle processing repeats expensive operations**

Potentially significant CPU/GPU inefficiency

The report traces text rendering through:

`TextRenderIR` → typography evaluation → Rustybuzz shaping → Skia → `TextBlob` creation → raster surface → compositing.

It identifies repeated text shaping and `TextBlob` construction, and it found no dedicated content-keyed shaped-run or glyph-mask cache in the investigated paths.&#x20;

Pasted text(20261223-172850).txt



This is particularly relevant to a professional editor with animated captions and many text layers.

Imagine a 30-second video with animated captions, where only the position of a caption changes.

The glyph shapes, font, text content and layout might remain identical.

Recalculating everything on every frame would be unnecessary.

We should investigate reuse at several levels:

- Shaped glyph runs.
- Text layout.
- Glyph masks.
- Rasterized text surfaces.
- Text textures used by compositing.

But there is an important distinction: a raster surface cache already exists. We must establish whether that cache is effective, what its key contains, and whether shaping occurs before its lookup.

I would test:

1. Static text across consecutive frames.
2. Text with position-only animation.
3. Text with scale and rotation animation.
4. Text with changing content.
5. Hundreds of captions.
6. Different fonts and styles.

Measure CPU time spent in shaping, layout, `TextBlob` creation and rasterization separately.

This could be a particularly valuable improvement because the same text renderer is shared by preview and export.

## **Priority 5 — Audio processing has several apparent duplicate operations**

The report identifies three important concerns.

**Repeated window decoding:** long audio clips are divided into approximately five-second windows with 250 ms of padding on each side. Adjacent windows therefore decode overlapping source regions.

For continuous processing, that means approximately 500 ms of redundant source coverage per five-second internal window boundary.

**Decoded PCM copying:** the report identifies a deep clone on cache lookup followed by another clone inside the legacy render path.

**Live audio rack processing:** the report identifies an offline processing stage during session preparation and a streaming rack-processing path for live-safe clips.&#x20;

Pasted text(20261223-172850).txt



The last item needs particular attention.

We need to determine whether the same audio effect work is genuinely performed twice for the same samples, or whether the two paths process different data representations as part of the intended fallback architecture.

Do not remove one based on source inspection alone.

An incorrect change could introduce audio quality differences.

I would prioritise an audio-specific comparison using identical source material and settings. Measure CPU consumption, decoding work, cache copying, output amplitude and signal-level parity.

# **3. Problems in resource management that need deeper investigation**

This is the most important architectural question for OAMR itself.

The report identifies a single resource-pressure authority, which is good.

However, **having one authority does not automatically mean every important resource is properly accounted for and controlled by it.**

The report explicitly acknowledges that cache budgets were only partially traced.&#x20;

Pasted text(20261223-172850).txt



Look at the cache inventory:

- `FrameCache`
- `AudioClipReuseCache`
- `MediaProviderCache`
- `SnapshotCache`
- `FastPathCache`
- `PreviewRing`
- `ShaderCache`
- `MatteCache`
- `TemporalFrameCache`
- `WaveformCache`
- `ContentCache`
- `DecodedAudioCache`
- `ModelCache`

Some have explicit limits in the report. Others do not have their budgets, admission policies or pressure behaviour established.&#x20;

Pasted text(20261223-172850).txt



This is a major gap for a system whose central objective is predictable resource consumption.

### **What we still need to establish**

For every cache, determine:

- Maximum bytes.
- Actual allocated capacity.
- Whether accounting uses logical length or allocated capacity.
- Whether entries are evictable.
- Whether active consumers can pin resources.
- What happens when the budget is full.
- Whether the cache responds to Elevated and Critical pressure.
- Whether it releases resources immediately or after a delay.
- Whether the GPU allocator and CPU allocator are both accounted for.
- Whether the budget is shared across multiple instances.

I would give special attention to `MatteCache` and the process-global `AudioClipReuseCache`.

We have previous evidence that some resource categories were not fully covered by earlier accounting work. This investigation does not establish that those gaps have disappeared.

### **P-3 bake may be isolated from resource adaptation**

Another important observation is that the bake system operates using an isolated snapshot.

That is good for preventing bake operations from interfering with the correctness of the live preview.

But the report also observes that governor step-down cannot reach this isolated bake operation.&#x20;

Pasted text(20261223-172850).txt



This raises a serious question:

What happens if a large bake is running while a complex timeline is playing on an 8 GB machine?

The live preview may receive adaptive resource management, while the bake continues consuming GPU memory, CPU and decoder resources.

That could undermine OAMR's resource guarantees.

This does not prove a defect, but it deserves a controlled concurrent workload:

- Start playback.
- Start a P-3 bake.
- Increase composition complexity.
- Introduce resource pressure.
- Record CPU and GPU use.
- Record cache occupancy.
- Observe whether bake work is throttled or deferred.
- Observe whether playback remains responsive.

We need to establish whether baking is correctly integrated into the same resource-admission policy.

### **Telemetry retention is insufficient for a complete four-hour investigation**

The resource telemetry described in the report is an opt-in ring with 2,048 samples at 500 ms intervals.

That represents approximately 17 minutes of retained observations.&#x20;

Pasted text(20261223-172850).txt



That is not enough by itself to reconstruct a four-hour memory-growth pattern.

For long-duration qualification, we need an external measurement recorder or periodic aggregation that preserves the complete timeline of resource behaviour.

Otherwise, we might observe high memory at the end without knowing exactly when it started growing or which workload caused the increase.

# **4. Media ingestion has more potential inefficiencies than it first appears**

Beyond the repeated panel probe, I found four things worth keeping in our investigation register.

**First: video imports create companion WAV assets.**

The video is initially placed on the timeline, muted, and its audio is separately extracted into a WAV file. That creates another asset and another import operation.

This may be intentional, but we need to quantify extraction time, temporary storage, permanent storage and subsequent decoding work.&#x20;

Pasted text(20261223-172850).txt



**Second: browser-file ingestion uses base64 chunks.**

The report identifies 1 MiB chunks encoded as base64 and transferred through native commands.

This is functional, but base64 increases payload size and introduces encoding, decoding and memory-copy work.

We should measure this path for large files separately from native direct-path imports.

**Third: duplicate media inventories exist.**

`Project.uploads` and `Project.media_assets` both contain representations of imported media.

This can increase project serialization and require reconciliation. But they have different consumers, so we should determine whether one can become a canonical entity with derived UI views rather than deleting one structure.

**Fourth: audio metadata is overwritten after extraction.**

The extraction code reportedly replaces the previous structured probe metadata with an `extracted_from` object.

That is a data-integrity issue rather than a performance problem, but it deserves correction after its impact and consumers are understood.&#x20;

Pasted text(20261223-172850).txt



# **5. Export architecture: where I would concentrate**

The export path is considerably more complete in the report than many other subsystems.

There are nevertheless several important findings.

### **A. Two projections are constructed from one project**

The worker freezes a project and creates:

- `ProjectState` for rendering.
- `ExportSnapshot` for audio and preflight.

This represents repeated conversion work.

However, these may have intentionally different semantics. The audio snapshot omits transitions, for example.

I would not combine them until we understand which fields and semantics each consumer requires.&#x20;

Pasted text(20261223-172850).txt



### **B. Export and bake duplicate execution logic**

The report identifies separate evaluation → render → encode → promotion paths.

The right engineering direction may be to consolidate shared frame-processing, validation and promotion primitives.

But the job lifecycles are different: export creates a final user deliverable, while P-3 bake creates reusable preview artifacts.

We should not force the entire workflows into one loop merely to eliminate duplicated code.&#x20;

Pasted text(20261223-172850).txt



### **C. Mid-frame cancellation is potentially incomplete**

The report says that export cancellation is checked at frame boundaries, but the frame evaluation context receives a newly created cancellation token that is not connected to the job's token.

This suggests that a long-running frame cannot be interrupted immediately when the user cancels export.

The same report says that the bake implementation has no cancellation token.

Both need controlled cancellation-latency testing.&#x20;

Pasted text(20261223-172850).txt



### **D. Export saves through another full-file copy**

The pipeline promotes the temporary output to a work file and then copies the work file to the final destination.

This is unnecessary data movement if the paths are on the same filesystem and a safe atomic promotion is possible.

However, that depends on the actual temporary-file location, destination volume and backup/promotion guarantees.

We should measure the copy duration and bytes transferred before deciding how to redesign it.&#x20;

Pasted text(20261223-172850).txt



### **E. There is a potential non-MP4 save-path defect**

The report identifies a suspected mismatch between an export artifact lookup that assumes `.mp4` and the actual output extension selected by the worker.

This is classified as inferred, not confirmed.

Test MOV, WebM and MKV export through the complete save operation before treating it as a defect.&#x20;

Pasted text(20261223-172850).txt



# **6. Findings I would not accept at face value**

The investigation has several conclusions that need correction or more precise classification.

| Report finding                       | My assessment                                                                                          |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------ |
| VCS is disabled                      | Genuine feature integration issue if built-in VCS is intended in this build.                           |
| Store history and recovery are inert | Overstated. Rust Store history and `RecoverySession` are separate from the disabled VCS subsystem.     |
| Two TS/Rust stores                   | Intentional mirroring is described; do not automatically eliminate it.                                 |
| Three decode paths                   | Separate instances are confirmed, simultaneous use is inferred. Measure actual contention.             |
| Two caption layouts                  | Could be intentional editor-panel preview versus canonical monitor/export layout. Check visual parity. |
| Two keyframe samplers                | They serve different environments; enforce numerical parity rather than automatically removing one.    |
| 619 files exceed 400 lines           | Maintainability finding, not evidence of slow execution.                                               |
| 991 `console.log` calls              | Audit hot paths and production logging overhead, not the raw count.                                    |
| 683 orphan-candidate TS files        | Static graph candidates, not proof that these files are safe to delete.                                |
| 647 MiB of duplicate files           | Verify whether they are accidental duplicates, vendor copies or required packaging assets.             |

There is also a significant numerical inconsistency in the Tauri command count: the report lists 274, while the analyzer and bridge gate report several different totals. The report acknowledges the parser limitation, but the final architecture inventory should use one reconciled, reproducible count.&#x20;

Pasted text(20261223-172850).txt



### **The analyzer's 59/100 score**

Do not interpret this as Octavius achieving 59% of production quality.

The score includes weighted judgements about feature parity, maintainability, architecture and release packaging. It is not a performance benchmark, runtime test or measured production-readiness percentage.

For our engineering decisions, the individual evidence and findings are much more useful than the headline score.&#x20;

Pasted text(20261223-172850).txt



# **7. Important gaps in the architecture reconstruction**

The report is detailed, but it is not fully complete.

It explicitly leaves these areas unresolved:

- Source Monitor internals beyond its command surface.
- The full state machines for individual timeline tools.
- The React-side ORPV v2 admission gate.
- Actual dropped-frame and latency measurements.
- The exact RGB-to-YUV colour-matrix behaviour.
- External technical reference research.

The report also acknowledges that the resource budgets are only partially traced.&#x20;

Pasted text(20261223-172850).txt

Pasted text(20261223-172850).txt



Therefore, I would describe the current result as a strong architectural baseline, not the final complete architecture map.

There is also a need to distinguish evidence types more strictly:

- `SOURCE-CONFIRMED`: the code contains the mechanism.
- `TEST-CONFIRMED`: a test asserts the behaviour, but the test was not executed.
- `INFERRED`: a possible consequence of the code.
- `RUNTIME-CONFIRMED`: demonstrated while the application actually runs.
- `MEASURED`: a quantified result from a defined workload.

The report has source evidence, but it has no actual performance benchmark results.

# **8. My recommended order of investigation**

I would not ask the coding agent to remove 40 findings in one pass.

That would produce a large, risky change without proving which problems matter.

Instead, I would establish the following sequence:

## **Next investigation priorities**

1. **Media Panel repeated probing**

   Establish the actual cost of hashing and probing all existing files after upload changes.

   Very high priority
2. **Native versus canvas preview**

   Measure readback, transfer, upload and presentation costs for each actual path.

   Very high priority
3. **Per-frame evaluation and render graph**

   Separate timeline evaluation, graph build, sorting, CPU encoding and GPU execution.

   Very high priority
4. **Memory-accounting coverage**

   Establish actual memory budgets, ownership, eviction and pressure integration for every major cache and pool.

   Very high priority
5. **Text rendering reuse**

   Quantify repeated shaping, layout and rasterisation with static and animated captions.

   High priority
6. **Audio duplicate processing**

   Establish whether audio is unnecessarily decoded, copied or processed more than once.

   High priority
7. **P-3 bake under pressure**

   Test simultaneous playback and baking, including resource-pressure transitions and cancellation.

   High priority
8. **Export processing and file movement**

   Measure graph construction, per-frame execution, audio, encoding, muxing and final copying independently.

   High priority

## **9. What I would preserve and what I would investigate for consolidation**

I would preserve the Rust Store authority, existing resource-pressure authority, common preview delivery ring, canonical renderer, bounded queues and content-addressed preview cache.

I would investigate consolidation of:

- Repeated media probing.
- Duplicate media inventory representations.
- Redundant import dispatch/history entries.
- Audio preprocessing and reuse.
- Repeated text shaping.
- Render graph construction.
- Export and bake shared execution primitives.
- Duplicate output promotion logic.
- Duplicate UI export adapters.
- Unnecessary project serialization and file copying.

The distinction is important: **we should remove redundant work, not necessarily remove distinct components that happen to have similar names.**

For example, the TS and Rust stores have different responsibilities. Their existence is not enough reason to remove one. Likewise, export and bake have related rendering stages but different output and lifecycle requirements.

# **10. My overall conclusion**

Useful architectural foundation

I consider this a good return from the coding agent. It has exposed real engineering questions that are much more specific than a generic code-quality audit.

The most important discoveries are:

1. The Media Panel may be repeatedly reading and hashing existing media unnecessarily.
2. One preview route performs a GPU-to-CPU-to-GPU round trip.
3. The renderer rebuilds its graph for every frame.
4. Text layout and shaping may be repeated unnecessarily.
5. Audio processing has potentially duplicated decode, copy and rack work.
6. OAMR's central pressure authority has not yet been demonstrated to cover every important cache and resource.
7. P-3 baking may not adapt to the same resource-pressure changes as live preview.
8. Export and bake share substantial implementation logic that warrants consolidation analysis.

But the most important missing thing is still measurement.

**We do not yet know which of these is responsible for the most lost performance, how much time or memory it costs, or which one should be implemented first.**

I would therefore keep this architecture report as the baseline and use the next investigation strictly for controlled root-cause testing of the eight priorities above. Do not start a general rewrite, mass code deletion or another architecture phase.

The next deliverable should be a small set of verified findings where every one has the exact reproduction conditions, measurements, source-code cause and a proposed correction with an acceptance test.

That will give us a defensible basis for improving Octavius rather than spending more time optimising things that might not actually be bottlenecks.

I would make the next Antigravity assignment a **targeted root-cause validation programme for these eight findings**, retaining the current architecture investigation as its reference rather than starting over.