# **Octavius Studio — professional NLE quality and engineering assessment**

Your observations point to genuine problems. More importantly, they do not all have the same cause. Some are defects in Octavius's implementation, some are architectural limitations, and some are performance limits of the current 8 GB machine when working with original 4K media.

**The central finding is that Octavius has substantial editing and rendering infrastructure, but several parts of the application are not yet connected into a consistently professional workflow.** The most consequential examples are:

- Original 4K media is still too expensive to play reliably in the measured software-decoding configuration.
- Preview rendering can become stale, and its visual progress representation does not accurately express the requested In/Out range.
- The Export Workspace does not preserve In/Out selection.
- Text presets do not reliably replace all existing style properties, and the preview and final renderer disagree.
- Keyframe and mask capabilities exist at the engine level, but important direct-manipulation workflows are incomplete.
- The underlying video frame pipeline has an 8-bit precision ceiling, despite the existence of a more sophisticated colour-science library.

I will separate what the supplied runtime measurements demonstrate from what the earlier source audit establishes and what professional editors document. I also need to be precise about one limitation: I could not open the exact `SUBSYSTEM_SOURCE_AUDIT_DOSSIER.md` from Antigravity's local brain directory, and the live workspace connection was unavailable. I did retrieve and inspect the related December 16 source audit, media baseline and quality-test matrix in the available file library. That source audit was performed at HEAD `838c75a0f`, was static-only, and explicitly did not run tests or benchmarks. It is useful architectural evidence, but it is not proof that every finding remains unchanged in the newer working tree.&#x20;

Pasted text (2)(20261216-174306).txt

Pasted text(20261216-174258).txt



## **1. 4K playback: the biggest practical performance problem**

Confirmed performance problem in the reported run

### **What the measurements actually say**

Your task-1193 and task-1259 reports contain two different sets of playback evidence. They must not be combined as though they were one benchmark.

| Measurement                  | Task 1193                                                       | Task 1259 |
| ---------------------------- | --------------------------------------------------------------- | --------- |
| Preview frames published     | 362                                                             | 1,656     |
| Frames streamed to WebView   | 202                                                             | 1,220     |
| Difference                   | 160                                                             | 436       |
| Difference as % of published | 44.2%                                                           | 26.3%     |
| Decoder restarts             | Not reported in this comparison                                 | 60        |
| Peek misses                  | 697 in its separate GPU-peek measurement                        | 156       |
| Underruns                    | 34 held-underrun outcomes in its separate transport measurement | 60        |
| Overruns                     | Not directly comparable                                         | 562       |

The differences in published and streamed counts are significant, but I would not label them exact dropped-frame percentages yet. A latest-wins presentation pipeline may deliberately coalesce obsolete frames. We need frame IDs and timestamps to distinguish intentional coalescing from frames that should have reached the screen but did not.

The stronger evidence is the combination of decoder restarts, peek misses, underruns and overruns. The preview system is repeatedly unable to supply frames at the required playback cadence.

For your 25 fps footage:

\\[ \text{Frame budget} = \frac{1000}{25}=40\text{ ms} \\]

The older task-1193 measurements reported rendering costs of approximately 70–170 ms per frame. That represents:

- 1.75–4.25 times the available frame budget.
- Approximately 5.9–14.3 frames per second if that cost is sustained serially.

The other historical playback investigation measured around 12.4 fps on the same 4K class of material. These measurements are consistent with the user-visible stutter, although they were not collected under identical builds or conditions.

### **Why the image size matters**

For uncompressed RGBA8 frames:

| Frame size  | Bytes per frame | Raw frame payload at 25 fps |
| ----------- | --------------- | --------------------------- |
| 3840 × 2160 | 33.18 MB        | 829.44 MB/s                 |
| 1920 × 1080 | 8.29 MB         | 207.36 MB/s                 |
| 1280 × 720  | 3.69 MB         | 92.16 MB/s                  |
| 960 × 540   | 2.07 MB         | 51.84 MB/s                  |

These are raw frame-payload calculations, not measured storage or GPU bandwidth. They show how much more data downstream processing has to handle at higher resolutions.

An important distinction: **downscaling the preview to 960 × 540 does not necessarily make decoding the original 4K H.264 stream inexpensive.** The decoder may still have to decode the original compressed stream before scaling the result.

Your task-1259 run explicitly used `OCTAVIUS_HWACCEL=none`. It therefore tells us about software decoding under that configuration. It does not prove that the GTX 1650's available hardware decode path is inadequate, because that path was not being used in the reported run.

The 8 GB machine was also reporting critical memory pressure, with only approximately 475–520 MiB available. This makes the situation worse: decoder buffers, render targets, WebView memory, caches and other application allocations are competing for very little remaining physical memory.

### **Exact solution**

The correct solution is not to keep increasing the number of queued frames. That can make memory pressure worse.

Octavius needs three separate media representations:

**Original media**

Authoritative

Full-resolution camera or source media. Always retained and used for final-quality export.

**Proxy media**

Interactive editing

A lower-resolution, editing-friendly representation used for decode, timeline playback and scrubbing.

**Rendered preview cache**

Computed result

Frames or chunks with expensive effects, compositing, text, transitions and other processing already evaluated.

These are different systems and must not be treated as interchangeable.

**For this machine, the practical proxy policy should be:**

| Original footage                         | Suggested editing representation                           |
| ---------------------------------------- | ---------------------------------------------------------- |
| 4K 25/30 fps                             | 1080p proxy                                                |
| 4K with heavy effects or multiple layers | 720p proxy, with a reduced preview mode                    |
| 1080p media                              | Original first; proxy only when required                   |
| 720p media                               | Original unless a measured bottleneck justifies conversion |

A 1080p proxy has one-quarter the pixel count of 4K. A 720p proxy has one-ninth. That reduces the amount of image data the decoder and downstream effects pipeline have to process.

This is the established approach in Premiere Pro, DaVinci Resolve and Final Cut Pro. Adobe describes proxies as low-resolution editing copies; Apple offers ProRes Proxy or HEVC proxies at resolutions ranging from 12.5% to 100% of the original. Resolve separately supports proxies, optimized media and render caching.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://helpx.adobe.com\&sz=32)

helpx.adobe.com+2



The other necessary improvement is to stop unnecessary decoder restarts. The decoder should maintain a persistent streaming session, use indexed seek points and only create a new decode generation for a genuine seek or source change. It should not repeatedly abandon a valid stream just because one non-blocking frame peek missed its target.

The playback telemetry should separately report:

- Unique frames decoded.
- Unique frames published.
- Unique frames received by the presentation layer.
- Unique frames actually presented.
- Frames intentionally coalesced.
- Frames dropped because they missed their presentation deadline.
- Decoder restart reason and count.
- P50, P95 and maximum decode, render and presentation latency.

That will tell us whether the bottleneck is decoding, rendering, delivery, or a combination.

**My conclusion:** EO09's proxy and relinking capability is not merely a convenient feature. It is part of making Octavius usable on the target hardware with demanding 4K footage. Hardware acceleration should also be qualified, but it should not replace the proxy workflow.

## **2. Pre-bake rendering: the cache and its UI are not behaving as one coherent system**

Confirmed user-facing problem; exact invalidation cause still needs source-level proof

### **What the logs demonstrate**

Your report identifies four chunks:

- 200–250
- 250–300
- 300–350
- 350–400

At 25 fps, each 50-frame chunk represents two seconds.

Each chunk took approximately 9.5 seconds to bake.

# **5.26**

Frames rendered per second

# **0.21×**

Real-time rendering speed

This is approximately 4.75 times slower than real time.

Four chunks therefore require roughly 38 seconds of wall time to bake eight seconds of timeline content.

That is slow for interactive pre-rendering, but it does not automatically mean that the renderer is broken. Background rendering is allowed to take longer than real time. Its purpose is to prepare frames so that subsequent playback can be smooth.

The actual failures are that the bar does not accurately represent the selected range and that the bake can be invalidated before it becomes reusable.

### **A. Why the bar crosses the In/Out boundaries**

The renderer uses fixed-size canonical chunks. If the In point is inside a chunk, the selected range intersects that chunk, and the full chunk may be rendered.

For example:

**Example: 25 fps, 50-frame cache chunks**

Chunk 0–50

Chunk 50–100

Chunk 100–150

In: frame 15

Out: frame 135

The cache can use whole chunks internally, while the visible selected-range indicator should stop exactly at In and Out.

The correct solution is **not necessarily to abandon fixed-size chunks**.

Use two independent ranges:

1. **Cache range:** canonical, fixed frame chunks, suitable for cache reuse.
2. **Display range:** the exact visible intersection of the selected In/Out range and each chunk.

That allows the engine to reuse whole chunks without drawing the progress bar outside the user's selected range.

### **B. Why the bar never reaches green**

The reported log contains:

`dependency hash moved during bake`

That tells us that the dependency identity changed while the chunk was being baked.

This is the correct place to investigate. A stale-protection mechanism is necessary, but the hash must describe the content that affects the rendered frames, not every piece of project state.

A frame chunk's identity should depend on:

- Media content hashes and source time ranges.
- Clip placement, trim and speed.
- Track order, compositing and opacity.
- Effects and their animated parameters.
- Transitions affecting the chunk.
- Text, font and caption assets.
- Masks and matte dependencies.
- Frame dimensions, pixel format, colour pipeline and renderer version.
- Any adjacent-frame dependencies needed by temporal effects.

It should not become stale merely because of:

- Playhead movement.
- Timeline zoom or scroll.
- Selection changes.
- Panel visibility.
- Unrelated edits outside the chunk's dependency interval.
- In/Out marker movement when those markers only define the requested range and do not alter the pixels in the baked chunk.

If a relevant content dependency changes during rendering, the bake must be marked stale. If only an unrelated UI or range-selection value changes, the existing result should remain reusable.

This is the difference between a **content-addressed render cache** and a cache invalidated by global project revision.

### **C. What professional software does**

Premiere uses green for rendered-ready sections, yellow for sections that may still play in real time, and red for unrendered sections likely to struggle. Its rendering commands can target an In/Out interval.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://helpx.adobe.com\&sz=32)

helpx.adobe.com



Resolve has Smart Cache and User Cache, and explicitly invalidates cached material when the relevant clips are modified. Its manual also warns that background rendering consumes significant system resources and allows background work to pause during foreground activity.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://documents.blackmagicdesign.com\&sz=32)

documents.blackmagicdesign.com



Final Cut Pro starts background rendering after a default 0.3 seconds of inactivity, with a configurable delay.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://support.apple.com\&sz=32)

Apple Support (AE)+1



### **Exact solution**

Octavius's pre-bake system should have:

| State      | Meaning                                    | Display             |
| ---------- | ------------------------------------------ | ------------------- |
| Missing    | No valid cached artifact                   | Unrendered          |
| Queued     | Waiting for a worker                       | Queued              |
| Rendering  | Actively processing                        | Progress percentage |
| Validating | Checking frames, metadata and dependencies | Validation state    |
| Ready      | Valid and committed to cache storage       | Green               |
| Stale      | Relevant dependency changed                | Stale               |
| Failed     | Render or validation failed                | Error               |
| Cancelled  | Explicitly cancelled                       | Cancelled           |

The bar should only turn green after all of these are true:

1. The expected output artifact exists.
2. It passes media/frame validation.
3. Its frame interval matches the canonical chunk.
4. Its dependency hash is still valid.
5. Its cache commit has completed.

For this 8 GB computer, background rendering also needs resource-aware scheduling. Start with one background render worker, pause or reduce its priority during playback and active editing, and resume after a configurable period of inactivity. Do not increase concurrency until memory and throughput measurements justify it.

**My conclusion:** the cache chunk model is viable. The important defects are inaccurate range visualization, potentially over-broad invalidation, and insufficiently clear cache-state transitions.

## **3. In/Out export: there is a definite range-selection defect**

Confirmed defect in the reported Export Workspace code

Your report traces two distinct export pathways.

| Export route                   | Reported behavior                                           |
| ------------------------------ | ----------------------------------------------------------- |
| Quick Export / Timeline Export | Uses `snapshot.startFrame` and `snapshot.endFrame`          |
| Export Workspace               | Supplies `rangeInMs: 0` and `rangeOutMs: source.durationMs` |

The native export command uses an optional-value fallback:

```
range_in_ms.or(project.ui.mark_in)
range_out_ms.or(project.ui.mark_out)
```

The Export Workspace sends actual values rather than leaving the range unspecified. Consequently, the native fallback never gets a chance to use the saved In/Out markers.

That explains why the user can select an In/Out range and still get a full-timeline export through that route.

This is not a rendering-performance problem. It is an export-range contract problem.

### **Exact solution**

The export API should stop relying on `Option<f64>` to represent multiple meanings.

Use an explicit range selection type:

```
enum ExportRange {
    EntireSequence,
    SequenceInOut,
    WorkArea {
        start_frame: u64,
        end_frame_exclusive: u64,
    },
    Custom {
        start_frame: u64,
        end_frame_exclusive: u64,
    },
}
```

The frontend and native export pipeline should resolve that selection into one canonical frame range before export starts.

All export paths must use that same resolver:

- Quick Export.
- Export Workspace.
- Timeline context-menu export.
- Any future batch export.

Use integer frame indices and the sequence's rational frame rate. Convert to milliseconds only at presentation or external API boundaries.

The expected tests are concrete:

- In = frame 15, Out = frame 135.
- Exported sequence must start at frame 15.
- Exactly 120 frames should be rendered for the half-open interval `[15, 135)`.
- The final output must be checked with `ffprobe`.
- The result must be the same regardless of which export route initiated it.

Professional applications expose range selection explicitly. Resolve's Deliver page distinguishes Entire Timeline from In/Out Range; Final Cut Pro requires a range selection to share a portion of a project; Premiere provides explicit In/Out rendering commands.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://documents.blackmagicdesign.com\&sz=32)

documents.blackmagicdesign.com+2



There is also a broader product-design point: **In/Out selection, playback looping and export range are related but distinct concepts.** They should not be silently coupled. A user may mark a region for export without wanting the playhead to snap back every time they press Play or Step Forward. Use an explicit loop or Play In-to-Out mode for that behavior.

## **4. Media import and audio extraction: these are two different operations**

Measured bottlenecks; optimisation strategy can be defined

### **A. Import timing**

Your reported values:

| Stage         | Cold run, task 1193 | Warm run, task 1259     |
| ------------- | ------------------- | ----------------------- |
| Total import  | 5.47 s              | 2.51 s                  |
| Probe         | 4.26 s              | 0.43 s                  |
| Copy and hash | 1.19 s              | 1.10 s                  |
| Commit        | 0.019 s             | Not separately reported |

The warm run was approximately 2.18 times faster overall.

The probe stage was approximately 9.9 times faster in the warm run, whereas copy/hash remained relatively similar.

This suggests that cold probing or associated file/cache effects matter substantially. It does not establish that the entire probe delay is simply process startup; the reports do not isolate FFmpeg process startup from actual probing and cold I/O.

The main conclusion is that **copying the file is not the only or dominant cost in the cold import.**

The exact solution is:

- Cache probe metadata by media content identity.
- Avoid repeating a full probe when the same unchanged media has already been identified.
- Ask the probe only for the required streams and metadata, rather than retrieving unnecessary information.
- Separate import registration from background extraction tasks.
- Record time spent in file open, probe process startup, actual probe, hash, copy, registration and asset synchronization separately.

Do not remove content hashing just to make import appear faster. It is important for reliable media identity and cache correctness.

### **B. Audio extraction timing**

The reported WAV was about 8 MB and completed registration 5.55 seconds after import.

That file size is not inherently suspicious. At 48 kHz, stereo, 16-bit PCM:

\\[ 48{,}000 \times 2 \times 2 = 192{,}000\text{ bytes/second} \\]

For 43 seconds:

\\[ 192{,}000 \times 43 = 8{,}256{,}000\text{ bytes} \\]

That is approximately 7.87 MiB. So an 8 MB extracted file is consistent with ordinary 48 kHz stereo 16-bit PCM.

The problem is the extraction workflow:

- It uses a serialized native extraction lane.
- It takes several seconds.
- The browser fallback can fetch the entire video and call `decodeAudioData`, which is particularly unsuitable for large source video.
- It needs to compete carefully with the preview decoder and renderer for CPU and memory.

### **Exact solution**

Use a native background audio-conform pipeline, not a browser-side full-file audio decode.

It should:

1. Identify the audio stream and its properties.
2. Extract or conform only when necessary.
3. Generate waveform peak files separately from the conformed audio.
4. Cache both by content hash, audio stream index and processing format.
5. Reuse the assets across timelines and project reopen.
6. Make partially processed waveform data available as soon as it is safe.
7. Report progress without blocking timeline placement or playback.

Premiere documents an audio-conform system that processes audio as 32-bit float at the sequence sample rate, stores conformed audio in CFA files and waveform peaks separately in PEK files. It reuses conform files and displays progress while work proceeds.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://helpx.adobe.com\&sz=32)

helpx.adobe.com+1



Octavius does not need to copy Adobe's file format. The important design is the separation of source media, audio conform, waveform peaks and playback.

For Octavius, I would preserve the original source audio as authoritative, use native streaming decode when no conform is needed, and generate a reusable high-quality conform only for sources that benefit from it. Avoid unnecessary conversion of every asset into an uncompressed intermediate.

## **5. Caption and text presets: this is a style-state and rendering-parity defect**

Confirmed visual defect in the supplied screenshots

Your two examples reveal two separate problems.

**Problem A — stale style properties survive preset application.**

The `Majestic Pop` preset is reported to specify white text, a small black stroke and a drop shadow, without a background box. Yet the newly created text appears with a black rounded box and white border.

That strongly suggests that applying the preset is merging only the properties it specifies, leaving previous box settings in the clip's style state.

For example, the existing clip might contain:

```
boxBackgroundEnabled = true
boxColor = black
boxBorderWidth = 1
boxRadius = 12
```

The preset changes text fill and shadow but never resets those old values.

The first caption in the screenshot also has white text on a light box, making it unreadable. This is the same broader class of problem: the displayed result does not correspond to a complete, intentional style.

### **Exact solution: make preset application a complete replacement**

A preset must define a complete style state, including explicit values for properties that are disabled.

For example:

```
type TextStyle = {
  fill: Color;
  stroke: StrokeStyle;
  shadow: ShadowStyle;

  background: {
    enabled: boolean;
    color: Color;
    opacity: number;
    radius: number;
    paddingX: number;
    paddingY: number;
    border: BorderStyle;
  };

  typography: TypographyStyle;
  alignment: AlignmentStyle;
};
```

`Majestic Pop` should explicitly set:

```
background.enabled = false
background.opacity = 0
background.border.enabled = false
stroke.enabled = true
shadow.enabled = true
```

Applying it must replace the complete style object, not shallow-merge the properties it happens to contain.

There should also be a clear precedence rule:

1. Base preset.
2. Explicit clip-level style overrides.
3. Explicit word-level caption/highlight overrides.
4. Animation values at the current frame.

A word-level highlight should not accidentally inherit a previous caption box or override the overall clip's background state.

**Problem B — the preset preview and Program Monitor use different rendering paths.**

Your report says the preset cards use HTML/CSS, while the Program Monitor uses the Rust text renderer. That is a structural reason why a preset can look correct in a card and different on the actual video.

The solution is to make the actual rendering result authoritative:

- Use the same style data model everywhere.
- Use the same layout and shaping rules.
- Use the same colour, stroke, shadow, box and padding calculations.
- Generate preset preview images through the same renderer used by the Program Monitor.

HTML can still be used for panel controls and labels, but it should not be treated as proof of the final video appearance.

Adobe's current caption styling workflow exposes fill, multiple stroke types, shadows, text masking, alignment and transformation, and reusable caption styles. The important comparison is not that Octavius needs an identical panel; it is that all relevant style dimensions must be represented and consistently applied.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://helpx.adobe.com\&sz=32)

helpx.adobe.com



### **C. Slider latency**

Your reported sequence is:

`Slider drag → UPDATE_CLIP → Rust snapshot rebuild → full frame render → image transfer`

That is too much work for every tiny adjustment.

A slider should not force the entire project to be reconstructed and rendered for each pointer movement.

The exact solution is a two-stage editing model:

**During dragging:**

- Keep a temporary parameter draft.
- Update only the selected text layer's properties.
- Coalesce preview updates to a bounded refresh rate.
- Reuse cached glyph shaping and layout.
- Apply position, scale and rotation as GPU transforms where possible.

**When the user releases the slider:**

- Commit one editing command.
- Record one meaningful undo step.
- Rebuild the authoritative project state once.

The target should be responsive control feedback, not repeated full-project work.

A reasonable engineering target is to keep interactive property updates within one or two display frames in the normal case, with P95 latency recorded separately. That is a proposed Octavius acceptance target, not a published competitor benchmark.

## **6. Keyframes: the engine has useful foundations, but the interaction model is incomplete**

UI workflow limitation; underlying engine capability exists

The December 16 source audit describes an existing keyframe engine with:

- Typed keyframe tracks.
- Binary-search segment evaluation.
- Bézier handles.
- Easing presets.
- Typed values such as colour, vector, boolean, choice, text, curve and path.

That is a meaningful foundation. The user-facing problem you described is not evidence that all of this engine functionality is absent. It is a problem of how the functionality is exposed.

The current workflow forces users to move between Effect Controls and Keyframes/Curve tabs just to perform basic animation operations.

### **Exact solution**

A property should have its keyframe controls beside the property itself.

**Effect Controls — example interaction model**

**Position**

Animated

X

960.0

Y

540.0

**Position keyframes**

Previous keyframe

Current frame: 120

Next keyframe

Linear

Ease In

Ease Out

Bezier

This is a conceptual control layout, not a claim about the current Octavius UI.

The property panel should allow:

- Add, remove and move a keyframe without changing panels.
- Go to previous and next keyframe.
- See whether the current property is animated.
- Snap keyframes to sequence frames.
- See the value graph and velocity graph.
- Edit Bézier handles and interpolation.
- Copy and paste keyframes.
- Set interpolation modes directly.
- Keep keyframes visible in the timeline when the selected property is expanded.

Premiere supports keyframing in both Effect Controls and the Timeline, with Value and Velocity graphs and Bézier editing. Resolve 21.1 explicitly lists updates to its Keyframes and Curves Editor.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://helpx.adobe.com\&sz=32)

helpx.adobe.com+4



The appropriate direction for Octavius is not to copy either editor's complete interface. It is to remove the unnecessary panel switching while retaining a detailed curve-editing view for advanced work.

One additional engineering issue remains in the older source audit: keyframe time is represented as floating-point milliseconds, while sequence time and export frame calculation use rational time. That is not necessarily causing your current UX issue, but it should be accounted for when frame snapping and keyframe movement are verified.&#x20;

Pasted text (2)(20261216-174306).txt



## **7. Masking and object detection: three different capabilities need to be distinguished**

AI quality is not yet qualified

Your report identifies two user-facing limitations:

1. On-canvas Pen Mask creation and manipulation are incomplete.
2. Neural object detection is not available at the expected quality because the required checkpoint is missing.

These are different engineering problems.

### **A. Manual vector masking**

A manual Pen Mask is a geometry editor. It should not depend on a neural segmentation model.

It needs:

- On-canvas anchor-point creation.
- Bézier handles.
- Close and reopen path.
- Add/delete anchor point.
- Move points and handles.
- Direct path selection.
- Feather and mask expansion.
- Invert, add and subtract.
- Frame-based shape animation.
- Point and path editing in the Program Monitor.

The path should be stored in normalized source-frame coordinates, not screen pixels. That allows the path to remain associated with the source image when the preview size, monitor layout or zoom changes.

Hit-testing and dragging should use the same source-to-monitor transform used to draw the mask. Otherwise, the visible point and the actual edited point will drift apart when the image is scaled or letterboxed.

### **B. Neural object masking**

The current state from the EO13-Mask report is:

- Typed ONNX Runtime integration has been implemented.
- The fallback evaluation harness has been tested.
- Live SAM 2.1 Tiny segmentation quality has not been qualified because the ONNX checkpoint is absent.
- EfficientSAM-Ti, MobileSAM and Cutie remain manifest-only in the reported implementation.

That means Octavius has not yet demonstrated professional neural segmentation quality.

Do not treat a functioning ONNX runtime as proof that an object-mask system is complete.

The real feature needs:

1. Positive and negative prompts.
2. A rectangle or lasso prompt.
3. Scribble/paint inclusion and exclusion.
4. Forward and backward propagation.
5. Manual corrections on individual frames.
6. Mask-quality controls.
7. Matte refinement.
8. Clear model availability and error state.

### **C. What the competitors actually provide**

Premiere's current Object Mask workflow supports hover-to-highlight, click selection, rectangle and lasso selection, add/subtract correction and separate Sharp and Smooth edge modes. It also offers Faster and Better tracking quality choices.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://helpx.adobe.com\&sz=32)

helpx.adobe.com+1



Resolve's Magic Mask 2 supports click-based subject selection, paint corrections and matte refinement. Resolve 21 also adds a Render in Place feature for caching tracked masks as a travelling matte, reducing repeated neural processing during grading.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://documents.blackmagicdesign.com\&sz=32)

documents.blackmagicdesign.com+2



### **Exact solution**

Octavius needs two distinct masking engines with one common mask result format:

| System             | Purpose                        | Output               |
| ------------------ | ------------------------------ | -------------------- |
| Vector mask editor | Manual precise shape creation  | Animated Bézier path |
| Neural object mask | Automated subject segmentation | Per-frame matte      |
| Matte refinement   | Improve either output          | Refined alpha/matte  |

Both outputs should be consumable by the same compositor and export pipeline.

For the neural model, use a real labelled evaluation set. Measure:

- Per-frame IoU.
- Boundary F-score.
- Temporal mask-area change.
- Temporal flicker.
- Occlusion and reappearance failures.
- DirectML versus CPU agreement.

The existing project quality matrix proposes IoU above 0.90 and temporal flicker below 1% as targets. Those are Octavius acceptance targets, not independently established industry-wide guarantees.&#x20;

Pasted text (4)(10).txt



**Current verdict:** the vector-mask interaction is an incomplete editing feature; neural segmentation quality is unverified until real checkpoints and labelled footage are available. These cannot be declared solved by the typed ORT work alone.

## **8. A serious underlying quality ceiling: the video frame and colour pipeline**

Architectural quality limitation in the December 16 source audit

This is a larger issue than the individual timeline and UI defects.

The source audit found that the main render path uses:

- RGBA8 decoder output.
- `Vec<u8>` CPU render frames.
- `Rgba8UnormSrgb` GPU intermediate targets.
- 8-bit preview presentation.
- 8-bit source data feeding export, even where a 10-bit output profile is declared.

It also found that the colour library supports linear-light float processing, BT.601/709/2020, PQ, HLG and BT.2390 tone mapping, but that the primary grading path still operates on 8-bit display-referred data and does not receive source colour metadata.&#x20;

Pasted text (2)(20261216-174306).txt

Pasted text(20261216-174258).txt



### **Why this matters**

A pipeline that repeatedly converts between 8-bit intermediate images has a limited ability to preserve precision.

For example:

1. Decode an 8-bit image.
2. Apply an effect and quantize to 8-bit.
3. Composite another layer and quantize again.
4. Apply grading and clamp to 8-bit.
5. Encode into a declared 10-bit delivery format.

The 10-bit encoder cannot restore information that was already discarded earlier. A 10-bit container or pixel format does not by itself make the source processing 10-bit.

The colour library is not the problem. The problem is that the main renderer does not consistently use the capabilities of that library.

### **Exact solution**

The frame contract should carry colour metadata and higher precision end to end.

A frame should identify at least:

```
struct FrameColorInfo {
    primaries: ColorPrimaries,
    transfer: TransferFunction,
    matrix: MatrixCoefficients,
    range: ColorRange,
    bit_depth: u8,
    chroma_subsampling: ChromaSubsampling,
    alpha_mode: AlphaMode,
}
```

The processing architecture should be:

**Source media**

Original bit depth and colour metadata

**Decode and colour interpretation**

Preserve source metadata; convert into the working space

**Linear-light floating-point frame**

RGBA16F GPU intermediates and matching CPU contract

**Effects, compositing, grading, transitions**

No repeated 8-bit quantization between stages

**Output transform and encoding**

Explicit SDR/HDR output conversion and final quantization

`RGBA16F` uses eight bytes per pixel rather than four for RGBA8. At 3840 × 2160, that is about 66.36 MB per frame rather than 33.18 MB. So this must use pooled resources, explicit memory budgets, supported GPU formats and controlled lifetimes. Blindly converting every render target to half-float without measuring memory and performance would create another problem on the GTX 1650.

This is exactly the architectural issue covered by the existing EO08 FP16/ColorInfo frame-contract work. It is not a reason to bypass the roadmap.

## **9. Cross-editor comparison: what is actually professional practice?**

These are documented workflow comparisons, not claims that the three applications have published directly comparable performance figures.

| Area              | Premiere Pro                                            | DaVinci Resolve                                 | Final Cut Pro                                | Octavius implication                                |
| ----------------- | ------------------------------------------------------- | ----------------------------------------------- | -------------------------------------------- | --------------------------------------------------- |
| In/Out rendering  | Explicit render In/Out                                  | Deliver supports In/Out Range                   | Explicit range selection for partial sharing | One consistent range contract                       |
| Playback proxies  | Proxy creation and switching                            | Proxy, optimized media and timeline proxy modes | Proxy and optimized media                    | Proper original/proxy separation                    |
| Render cache      | Timeline render indicators and section rendering        | Smart and User Cache                            | Background rendering                         | Dependency-correct cache and clear readiness        |
| Audio preparation | CFA conform and PEK waveform files                      | Background conform and processing jobs          | Background media processing                  | Non-blocking native audio preparation               |
| Caption styling   | Fill, stroke, shadow, text masking, reusable styles     | Text and title tools across Edit/Fusion         | Title and caption controls                   | Complete style model and common renderer            |
| Keyframes         | Effect Controls and Timeline with value/velocity graphs | Keyframe and Curves Editors                     | Animation controls and keyframe workflows    | Inline keyframe access plus dedicated curve editing |
| Object masking    | Object Mask selection, refinement and tracking          | Magic Mask with tracking and matte refinement   | Object tracking/masking workflows            | Manual vector mask and neural object segmentation   |

Sources: Adobe's current documentation for render sections, proxies, caption styles, audio conform and keyframe graphs; Blackmagic's Resolve 21.1 Reference Manual and Magic Mask material; Apple's Final Cut Pro 12.4 guide.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://helpx.adobe.com\&sz=32)

helpx.adobe.com+9



### **An important benchmark limitation**

I could not find reliable published benchmarks that run Premiere, Resolve and Final Cut Pro on the exact same 8 GB / GTX 1650 / i5 Windows configuration, with the same footage, codec, effects, timeline and quality settings.

Final Cut Pro is also a macOS product, so it cannot provide a direct Windows hardware comparison.

Therefore, it would be misleading to claim, for example, that Premiere processes your 4K source at a certain number of frames per second while Octavius processes it at another, without actually running both on matching supported hardware.

The competitor evidence is strong for their **workflow and architectural behaviour**. It is not a controlled speed benchmark.

## **10. Consolidated diagnosis and exact solution register**

This is the combined engineering assessment of the issues in your reports.

| Problem                             | Root cause                                                      | Correct technical solution                                                                     | Evidence status                                         |
| ----------------------------------- | --------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- | ------------------------------------------------------- |
| Playhead sticks at In               | Multiple frontend/native boundary and snapping decisions        | One frame-based transport-range authority; explicit loop behaviour                             | Live log reports and code-path analysis                 |
| Export Workspace ignores In/Out     | Explicit full-source range overrides stored marks               | Explicit export-range enum and common resolver                                                 | Confirmed by reported source trace                      |
| Pre-bake bar exceeds markers        | Canonical cache chunks drawn without clipping to selected range | Keep fixed cache chunks; clip visible progress to range                                        | Confirmed by reported behaviour                         |
| Pre-bake turns stale                | Dependency identity changes during bake                         | Per-chunk content dependency fingerprints and atomic validation                                | Stale event observed; exact hash field still unverified |
| 4K playback stutters                | Decoder starvation, restarts, overruns and memory pressure      | Proxies, persistent decoder session, hardware decode qualification and measured frame delivery | Live telemetry                                          |
| Import feels slow                   | Cold probe and file operations; redundant work may be possible  | Hash-keyed metadata reuse, minimal probe and separate import stages                            | Two reported runs                                       |
| Audio takes seconds to extract      | Serialized native extraction work                               | Background conform and waveform queues with reusable assets                                    | Live timing and reported call path                      |
| Text boxes appear unexpectedly      | Presets do not reset unspecified style properties               | Full style replacement with explicit disabled/default values                                   | Screenshot and reported property trace                  |
| Preset preview differs from monitor | DOM preview and Rust renderer differ                            | Shared style model and authoritative renderer                                                  | Reported implementation trace                           |
| Text sliders feel delayed           | Full snapshot/render on each adjustment                         | Transient draft, targeted preview update, single commit                                        | Reported call path                                      |
| Keyframes require tab switching     | Interaction and navigation limitations                          | Inline property keyframes, timeline lanes, value/velocity editor                               | User-observed workflow                                  |
| Pen masking is incomplete           | No complete direct-manipulation Bézier editor                   | Native-coordinate on-canvas vector mask editor                                                 | User-observed functionality                             |
| AI object mask is unqualified       | Missing neural checkpoint and incomplete model workflow         | Real model, prompts, tracking, correction and labelled evaluation                              | EO13-Mask report                                        |
| HDR/colour fidelity is capped       | RGBA8 render contract and missing colour metadata propagation   | FP16 linear working frame and end-to-end ColorInfo                                             | Older source audit; reconcile against current tree      |

The following older audit findings should also remain visible in the overall quality picture:

- Preview and export have different video decoder implementations.
- The global grading path does not consistently use the linear-light colour pipeline.
- Some CPU/GPU effect capabilities differ.
- Caption transcription and word-boundary accuracy were not measured.
- The original audit did not establish A/V sync error on real footage.
- CI coverage of full Rust, TypeScript and desktop test suites was limited.

These are source-audit findings, not all newly reproduced runtime defects.&#x20;

Pasted text (2)(20261216-174306).txt

Pasted text (2)(20261216-174306).txt



Two important corrections to that older audit are already reflected in the newer implementation reports: EO14-A introduced the master true-peak limiter and seek-parity fix, while EO13-Mask replaced the raw ONNX FFI usage with typed `ort` integration. I am not counting those older findings as if they were still untouched.

## **11. What constitutes proof that these solutions worked?**

The existing Octavius quality matrix is a good starting point. It already defines PSNR, ΔE2000, WER, IoU, temporal flicker, audio null tests and frame-exact export verification. Those tests should be connected to real desktop measurements, not treated as a substitute for them.&#x20;

Pasted text (4)(10).txt



I would use the following common evidence standard.

| Subsystem              | Required measured result                                                   |
| ---------------------- | -------------------------------------------------------------------------- |
| 1080p30 preview        | Less than 1% genuine dropped frames                                        |
| 4K original playback   | Report decode mode, frame cadence, drops, restarts and RAM pressure        |
| 4K proxy playback      | Stable target-frame delivery without recurring decoder starvation          |
| Seeking                | P50/P95/max seek-to-present latency, with cold and warm runs               |
| Audio/video sync       | Click-and-flash measurement, with sustained drift below one frame          |
| Export range           | Exact start frame and frame count confirmed by `ffprobe`                   |
| Preview render cache   | Valid chunks reused after playback; unrelated edits do not invalidate them |
| Text rendering         | Same output from the preset renderer, Program Monitor and exported frame   |
| Colour                 | Reference patches, ΔE2000 and preview/export PSNR                          |
| Caption recognition    | WER/CER and word-boundary timing against human transcripts                 |
| AI masks               | Labelled-sequence IoU, boundary F-score and temporal flicker               |
| Long-session stability | Memory and resource telemetry during a multi-hour session                  |

These thresholds are proposed Octavius acceptance targets where appropriate, not claimed to be Adobe or Blackmagic's official pass/fail specifications.

The benchmark procedure must record the application build, commit, machine configuration, source media, frame rate, codecs, active decoder, proxy mode, effects and preview resolution. Run at least five comparable trials, report P50, P95 and maximum, and keep cold and warm tests separate.

**The most important change to the engineering process is to stop treating a successful test command as proof that the user workflow is good.** A feature needs three separate results: code correctness, operational reliability and actual desktop interaction quality.

## **Final assessment**

The problem is not that Octavius lacks engineering infrastructure. The reports show substantial native code, a serious renderer, a real audio system, a timeline engine, a cache system and several useful measurement tools.

The problem is that these capabilities currently have gaps between them.

The most significant examples are:

1. The decoder and playback system cannot consistently sustain the measured 4K workload in software-decoding mode.
2. The cache does not consistently produce an accurate, trustworthy user-facing ready state.
3. The export paths do not share a single authoritative In/Out contract.
4. The text system has inconsistencies between style data, preview and final rendering.
5. Keyframe and masking features are not yet as directly manipulable as their engine foundations suggest.
6. The colour system has a precision and metadata architecture limitation that individual UI improvements cannot solve.

I would not assign a new roadmap order from this review, and I would not treat every item here as permission to start implementation immediately. The proposed solutions are meant to establish what the defects actually require and prevent superficial fixes.

**The central product standard should be: a user performs an operation once, sees the correct result immediately, can trust that the preview and export agree, and never has to understand the internal machinery to get predictable results.**