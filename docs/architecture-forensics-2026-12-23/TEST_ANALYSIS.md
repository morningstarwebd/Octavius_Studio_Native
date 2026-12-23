# **Octavius Studio — complete performance investigation analysis**

I've read all ten reports, including the test execution results, measurement baseline, individual root-cause reports, memory analysis, four-hour composition results, qualification verdicts and proposed improvement roadmap.

My conclusion is that **we have identified several real defects and substantial performance inefficiencies. The current implementation is not yet meeting the performance and reliability objectives of OAMR consistently.**

The most concerning problems are not simply that the GTX 1650 is relatively modest or that the machine has 8 GB RAM. Several bottlenecks come from how the software is structured:

- Some editing operations unnecessarily clone and serialize the entire project.
- The decoder concurrency policy allows far too much simultaneous CPU decoding for the target machine.
- Export processes frames sequentially, with expensive GPU synchronization and memory transfers.
- Some caches copy entire video or audio buffers when returning a hit.
- One important mask cache has no enforced byte budget.
- Higher-resolution exports are rejected by a validation-path defect even after the video has apparently been encoded at the requested resolution.

There is also an important distinction: Antigravity has now produced considerably better evidence than the previous architecture investigation, but it still hasn't qualified the complete application under real editing conditions.

I'll explain what is actually happening.

## **1. Overall status: where Octavius stands**

# **OAMR qualification assessment**

Not production-qualified

The subsystem implementations have made substantial progress, but integrated performance, resource safety and long-duration operation are not yet established.

**Project loading**

Qualified with caveats

Small benchmark projects load relatively quickly. Full desktop loading of the four-hour project has not been qualified.

**Timeline editing**

Conditional

Some operations are very fast; other ordinary editing operations create 56–152 ms median stalls, with longer spikes and correctness defects.

**Playback**

Not qualified

Decoder concurrency deteriorates severely. The actual Tauri/WebView2 preview session was not tested.

**GPU execution**

Subsystem tests pass

The GTX 1650 passed the GPU unit suite, but multilayer 720p rendering does not meet a 30 FPS frame-processing target.

**Audio**

Conditional

The live audio callback is well designed, but export contains duplicate decoding work.

**Export**

Failure above 1080p

1440p and 4K fail validation. 720p multilayer rendering is slower than 30 FPS.

**Four-hour operation**

Unqualified

The project structure was examined, but complete four-hour playback and export were not run.

**Memory stability**

Conditional

Several budgets work, but MatteCache is unbounded and some memory-copy costs are not adequately controlled.

OAMR_PRODUCTION_QUALIFICATION.md

This is the correct interpretation of the verdicts. Passing individual tests does not mean the complete editor is production-ready.

## **2. What the tests actually proved**

Antigravity successfully executed a substantial set of tests on the target machine.

# **2,184**

**Unit tests passed**

Production-code failures confirmed by these suites

**0**

Ignored tests

**3**

Parallel audio test failures

**3**

The three audio cache test failures passed when the relevant tests were serialized.

OAMR_TEST_EXECUTION_REPORT.md

The important tested subsystems included:

- 463 timeline evaluation tests.
- 492 renderer tests.
- 47 GPU tests on the actual GTX 1650.
- 190 decoder tests.
- 73 runtime tests.
- 347 core tests.
- 298 playback tests.

That is useful evidence that much of the underlying implementation is functioning.

The three `ner-audio` failures are a test-isolation problem: tests mutate a process-global cache concurrently. This is not evidence that production audio cache accounting is broken, but the default parallel test suite still fails and should be made reliable.

**What these tests did not prove:** actual desktop playback quality, smooth timeline interaction, complete four-hour operation or sustained application memory stability.

### **An important testing limitation**

The machine had 2.15 GiB of free RAM at the beginning, below the established 3 GiB threshold. Consequently, Antigravity could not run the full release workspace build.

It used pre-built release and debug benchmark executables. The live Tauri/WebView2 session was excluded, and complete four-hour export was blocked because the fixture's media references were not bound to real files.&#x20;

OAMR_TEST_EXECUTION_REPORT.md

OAMR_TEST_EXECUTION_REPORT.md



There is one additional verification requirement: the reports record repository HEAD `344eaf7564ac96c6d505cf8ae53c99f10cfe602a`, but do not establish the exact source commit and build configuration used to produce each pre-built executable.

We should obtain executable SHA-256 hashes, build timestamps, compiler flags and build-commit provenance before treating every benchmark as conclusively representative of that exact HEAD.

# **3. Timeline editing: one of the biggest problems**

This is a particularly important finding because it affects ordinary user interaction.

The investigation compared two approaches used by Octavius for recording editing history:

- Compact structural deltas.
- Full-project snapshots.

The difference is enormous.

## **Measured editing difference — 2,000 clips**

| Operation       | Compact delta | Snapshot fallback |
| --------------- | ------------- | ----------------- |
| Dispatch        | 4.345 ms      | 56.389 ms         |
| History storage | 2,494 bytes   | 866,240 bytes     |
| Undo p50        | 0.317 ms      | 79.745 ms         |

Dispatch latency

Split versus split+move history paths, 2,000-clip debug benchmark. Lower is better.

0 ms15 ms30 ms45 ms60 msCompact deltaSnapshot fallback

PERFORMANCE_MEASUREMENT_BASELINE.md

The four-hour editing stress results are even more revealing:

- `MOVE`, `SPLIT`, `DELETE`, `TRANSFORM` and `UPDATE_EFFECT`: approximately 0.99–1.41 ms median.
- `ADD_EFFECT`, `REMOVE_EFFECT`, `TOGGLE_EFFECT`, keyframe changes, `ROLL`, `SLIP` and `SLIDE`: approximately 96–152 ms median.
- Maximum observed latency: 292.6 ms.

PERFORMANCE_MEASUREMENT_BASELINE.md

### **Why this happens**

The responsible mechanism is in:

`rust/engine/crates/octavius-app/src/dispatch.rs`

and:

`rust/engine/crates/octavius-core/src/history.rs`

When an operation does not have a supported compact delta path, the system may:

1. Clone the entire `Project`.
2. Clone the original project again while processing a batch.
3. Validate the replayed project.
4. Fall back to a complete serialized JSON snapshot.
5. Deserialize that snapshot when undoing or restoring.

Your four-hour project is approximately 3.25 MB as JSON.

The system is effectively doing project-sized work for an operation that might only change one effect parameter or one keyframe.

That is the actual architectural mistake.

**The editing system is not consistently proportional to the size of the edit. It sometimes becomes proportional to the size of the entire project.**

That is not a desirable architecture for a professional timeline editor.

### **There is also a correctness defect**

The snapshot history path introduces one-unit-in-the-last-place floating-point drift during undo/redo.

This means the history system is not always restoring numerically identical project state.

The report attributes this to JSON serialization and deserialization without the required `float_roundtrip` behaviour.&#x20;

PERFORMANCE_ROOT_CAUSE_REGISTER.md



### **Another serious defect: rolling clips can panic**

The `roll_edit` implementation calculates minimum and maximum permitted edit deltas.

After particular short-clip splits, the calculated minimum can exceed the maximum.

It then calls:

`delta_ms.clamp(min_delta, max_delta)`

Rust panics because `min_delta > max_delta`.

A failure was previously observed during a timeline stress campaign at operation 757.&#x20;

PERFORMANCE_ROOT_CAUSE_REGISTER.md



The deeper issue is that clip-duration constraints are inconsistent across the reducer, splitting and rolling operations.

The correct correction is to establish one shared clip-duration invariant, validate it across all editing operations and handle impossible roll operations without a panic. A silent successful no-op should only be used if that is the intended editing contract.



My assessment

**Timeline editing is not yet reliable enough.** The delta path is good, but the fallback path and short-clip handling need correction.



# **4. Playback and decoding: the 4C/8T CPU bottleneck**

This is another major problem.

Your target CPU is an Intel i5-10300H with four physical cores and eight logical processors.

The existing decoder pipeline primarily uses software FFmpeg decoding. Each decoder process can use two decoding threads, alongside the reader thread, pixel conversion and associated processing.

The global stream ceiling in Normal pressure is 16.

That is too permissive for this hardware.

## **Actual multi-stream measurements**

| Simultaneous streams | Decode sequential p50 | Decode sequential p95 | Seek p50 |
| -------------------- | --------------------- | --------------------- | -------- |
| 1                    | 13.5 ms               | 18.5 ms               | 297 ms   |
| 4                    | 30.9 ms               | 64 ms                 | 959 ms   |
| 8                    | 39 ms                 | 142 ms                | 2,484 ms |
| 12                   | 85.1 ms               | **3,577 ms**          | 2,790 ms |

PERFORMANCE_MEASUREMENT_BASELINE.md

Decoder p95 latency under concurrency

720p30 long-GOP stress data. Debug-profile sequential decode measurements.

0 ms1K ms2K ms3K ms4K ms14812

Look at what happens.

At one stream, the p95 is 18.5 ms. That is reasonably close to a 30 FPS frame deadline.

At four streams, the p95 is 64 ms.

At eight streams, it is 142 ms.

At twelve streams, the p95 explodes to 3.577 seconds.

This is no longer normal performance degradation. It is a serious scheduling and resource-contention problem.

### **Why this happens**

The current architecture uses:

`StreamingVideoProvider` → child `ffmpeg.exe` → software decoding → YUV-to-RGBA conversion → raw RGBA pipe → Rust reader.

At twelve streams, the system can create:

- Twelve FFmpeg processes.
- At least 24 decoder threads.
- Twelve stdout reader threads.
- Twelve scaling/conversion contexts.
- Substantial inter-process data movement.

The CPU simply cannot service that volume predictably.

The root cause is a mismatch between the number of admitted streams and the CPU capacity available to process them.&#x20;

PLAYBACK_AND_DECODING_ROOT_CAUSE_REPORT.md

CPU_GPU_EXECUTION_ROOT_CAUSE_REPORT.md



### **Why simply turning on GPU decoding is not the answer**

The investigation states that the tested hardware-decoding route delivered only 0.21× the software-decoding performance because the decoded surfaces ultimately had to be transferred back into CPU memory.

That is an important finding.

The problem is not necessarily that GPU decoding is bad. It is that the architecture currently requires CPU-readable RGBA frames after decoding.

The proper long-term direction is to investigate a GPU-resident decode-to-render path, using compatible native surfaces and the existing `FrameProvider` / rendering infrastructure.

That would require much deeper integration than setting an FFmpeg hardware-acceleration flag.

### **Immediate policy correction**

We need an adaptive admission policy based on the total available decoding budget, not simply a global ceiling of 16.

The test results already show that even four and eight streams need careful attention.

The exact limit must be calibrated against:

- Codec.
- Resolution.
- Frame rate.
- GOP structure.
- Decoder thread count.
- Other CPU work.
- Available RAM.
- GPU decode availability.

Do not blindly replace 16 with eight and assume the problem is solved.



My assessment

**The current CPU decoding architecture does not scale sufficiently for complex multitrack timelines on your target hardware.** This is a demonstrated bottleneck.



# **5. GPU rendering and export: not yet meeting the 30 FPS target**

This is probably the most important result from the new performance measurements.

The investigation measured release-profile rendering at 720p.

## **Measured frame-processing times**

| Workload                                | Average render time | Equivalent render rate |
| --------------------------------------- | ------------------- | ---------------------- |
| 640×360 single                          | 11.28 ms            | 88.7 FPS               |
| 1280×720 single                         | 25.46 ms            | 39.3 FPS               |
| 1280×720 multilayer + effects + grading | **40.47 ms**        | **24.7 FPS**           |

PERFORMANCE_MEASUREMENT_BASELINE.md

For 30 FPS playback, the total frame budget is:

\\[ \frac{1000}{30}=33.33\text{ ms} \\]

For 60 FPS:

\\[ \frac{1000}{60}=16.67\text{ ms} \\]

**720p multilayer rendering**

# **40.47 ms**

Measured per-frame render processing

Required for 30 FPS: 33.33 ms

7.14 ms over budget

So under this particular 720p multilayer workload, the render stage cannot sustain 30 FPS.

That is a real performance deficiency for a 30 FPS real-time editing target.

But there is a further distinction: these are render-stage measurements, not actual live-preview presentation measurements.

## **Where the time is going**

For the multilayer test, the report attributes:

- Media fetch: 15.48 ms/frame.
- Media upload: 7.98 ms/frame.
- Composition: 8.86 ms/frame.
- Readback: 5.71 ms/frame.
- Other nodes: 5.65 ms/frame.
- Effects: 3.17 ms/frame on average.
- Grading: 1.17 ms/frame on average.

The upload plus readback figures are reported as 13.69 ms/frame, or 33.8% of render time.&#x20;

CPU_GPU_EXECUTION_ROOT_CAUSE_REPORT.md



This is where GPU execution becomes inefficient.

### **Problem A: CPU-to-GPU uploads**

Decoded frames arrive in CPU memory as RGBA buffers.

They are then uploaded into GPU textures.

This introduces a memory transfer and data preparation stage for every frame.

The report identifies `decode_and_upload` as the corresponding source path.

### **Problem B: GPU-to-CPU readback**

After rendering, the GPU output must be returned to CPU memory for the FFmpeg raw-video encoding pipeline.

The current `readback_texture` path:

1. Flushes the GPU command batch.
2. Submits a copy into a readback buffer.
3. Calls `map_async`.
4. Polls the GPU device.
5. Waits for the result.
6. Returns CPU-readable RGBA bytes.

That synchronous wait is especially important because it prevents the next frame from advancing through the complete pipeline independently.

### **Problem C: No overlapping frame pipeline**

The export loop effectively does:

Frame N decode → upload → render → readback → write to FFmpeg → Frame N+1.

This is the wrong execution pattern for maximising throughput across CPU, GPU and encoding stages.

Those stages should be overlapped where dependencies permit, with bounded in-flight resources and strict output ordering.

The proposed two-frame pipeline is directionally correct, but the claimed 1.5–2× improvement is still a target, not a demonstrated result.

### **Problem D: GPU initialization on every export**

The measured GPU pipeline initialization cost is 649–1,535 ms per export.

The export pipeline creates a new wgpu instance/adapter/device/render pipeline for each job, rather than reusing an appropriate existing device.

This makes short export jobs disproportionately expensive.&#x20;

CPU_GPU_EXECUTION_ROOT_CAUSE_REPORT.md



**Important:** the report measures the initialization interval, but does not separately establish the time consumed by adapter enumeration, device creation and shader/pipeline preparation. Sharing the device may remove a substantial part of that time, but we should not assume it eliminates the entire interval.



My assessment

**The current GPU architecture executes work correctly in the tested cases, but the export path does not exploit CPU/GPU concurrency efficiently. The 720p multilayer render workload already misses a 30 FPS target.**



# **6. Export: an actual high-resolution defect**

This is a concrete correctness issue, not just a performance problem.

P0 — Fix before claiming high-resolution export support

The report identifies that 1440p and 4K exports are rejected after muxing.

The important detail is that the encoded files appear to have the correct requested dimensions.

The failure occurs during post-export validation.

### **Exact root cause**

The validator:

`rust/export/crates/runtime/src/validate.rs`

opens the finished export using the ordinary preview decoder configuration.

That preview decoder has a maximum edge of 1920 pixels.

So the sequence is:

1. The renderer generates the requested 2560×1440 or 3840×2160 output.
2. FFmpeg muxes the output.
3. FFprobe reads the actual stream dimensions.
4. The validator checks the decoded frame.
5. It uses a decoder capped at 1920 pixels.
6. The decoder returns a 1920×1080 frame.
7. The validator expects a full 1440p or 4K RGBA frame.
8. The byte-length comparison fails.
9. The application rejects and removes the temporary output.

For 1440p, the validator receives 8,294,400 bytes but expects 14,745,600 bytes. For 4K, it expects 33,177,600 bytes.&#x20;

PERFORMANCE_ROOT_CAUSE_REGISTER.md



This means the renderer and encoder are not necessarily failing to produce a high-resolution video. The final validation path is using the wrong decode configuration.

That distinction matters: we should fix the validation contract, not reduce the render resolution or disable output validation.

The previous failure evidence is referenced by the report, but Antigravity did not rerun the 1440p/4K tests during this session.

# **7. Audio: the live path is good, the export path is wasteful**

There is some good news here.

The live `AudioSession` has a lock-free audio callback path using a bounded PCM ring. That is the right sort of design for preventing audio glitches caused by mutexes, allocation and DSP in the device callback.

But export has a significant inefficiency.

### **Duplicate export audio decoding**

The export pipeline creates a `ClipVoice`.

The voice:

1. Opens a decoder.
2. Decodes the entire clip.
3. Resamples it.
4. Calculates peak and loudness information.
5. Discards that decoder.
6. Opens another decoder.
7. Decodes and resamples the same source again while generating streaming output.

The report says this happens even when normalization effects are absent.&#x20;

PERFORMANCE_ROOT_CAUSE_REGISTER.md



This is unnecessary work.

For a 4-hour composition containing 768 audio clip entries, this design has the potential to cause substantial wasted decoding effort before the export has even begun streaming its output.

The right solution is to avoid the analysis pre-pass when the requested effects do not require peak/loudness analysis, or to retain and reuse the first decoded data where appropriate.

However, we must preserve:

- Exact sample counts.
- Trim boundaries.
- Playback-rate behaviour.
- EOF handling.
- Audio normalization.
- Audio failure reporting.
- Signal parity.

The actual 2× decode structure is source-confirmed, but the report does not show a full four-hour audio measurement demonstrating a 50% export-time penalty.

# **8. Memory management: OAMR has a real gap**

This is the most important resource-safety discovery.

The existing OAMR system is doing several things correctly.

It has a central resource-pressure authority, adaptive cache policies, GPU texture pool limits, decoder memo limits and audio cache limits.

But not every important resource uses those protections.

## **The MatteCache problem**

P0 resource-safety candidate

`MatteCache` in:

`rust/export/crates/mask-intel/src/cache.rs`

has a byte counter, but no enforced byte budget, no admission gate and no pressure-based eviction.

In practical terms:

- It can keep receiving matte frames.
- It tracks retained bytes.
- It does not enforce an upper bound internally.
- It does not respond to Elevated or Critical pressure through its own eviction policy.
- It retains entries until explicit invalidation or destruction.

The four-hour fixture contains 377 masks, making this particularly important for mask-heavy editing.

However, we do not yet have a runtime memory-growth curve proving that the cache actually exhausts RAM under a real workload. The missing byte budget is confirmed; the exhaustion scenario remains to be measured.&#x20;

MEMORY_AND_RESOURCE_ROOT_CAUSE_REPORT.md

MEMORY_AND_RESOURCE_ROOT_CAUSE_REPORT.md



This should not remain without an enforced memory policy.

## **The other memory inefficiencies**

There are three further issues.

**TemporalFrameCache**

A cache hit clones a full `VideoFrame` to move an entry through its LRU structure. The report describes this as two full-frame clones, although its explanation of the relevant `VecDeque` operation appears to show one unnecessary payload clone. The exact operation count should be checked against the source.

At 1080p, one RGBA8 frame is approximately 8.3 MB. At 4K, it is approximately 33.2 MB.

Repeated unnecessary copies become expensive.

**DecodedAudioCache**

This cache stores `Arc<DecodedAudioData>` but returns a deep clone of the underlying data on lookup.

That defeats much of the memory-sharing advantage of using an Arc.

**ReadbackRing**

The ring has four slots, but the resource report identifies an accounting gap: buffers that are checked out and currently in flight are not included in the same accounting as parked slots.

This does not mean the ring is unbounded. It means actual memory use may temporarily exceed the value reflected by its accounting.



MEMORY_AND_RESOURCE_ROOT_CAUSE_REPORT.md

MEMORY_AND_RESOURCE_ROOT_CAUSE_REPORT.md



### **Is Octavius leaking RAM?**

The current results do not establish a general memory leak.

That is an important distinction.

We have evidence of:

- An unbounded mask-cache policy.
- Deep-copy allocation overhead.
- Some memory-accounting gaps.
- Full-project clones and serialization.
- Multiple buffers and cache layers.

But we do not have a four-hour memory telemetry run showing progressive memory growth.

The export benchmark's standalone process only reached approximately 139–199 MB of sampled working set. That is not the complete Tauri application, WebView2, all workers, live media decoding, masks and GPU memory running together.

Therefore, **we cannot yet declare eight gigabytes sufficient for a real four-hour editing session.**

# **9. The four-hour project: what is actually qualified?**

This is where I want to be particularly careful.

Antigravity did correctly inspect the actual fixture and resolve the earlier counting discrepancy.

# **4 hours**

**Verified timeline duration**

# **2,640**

Clips

# **16**

Tracks

# **1,760**

Effect instances

# **377**

Masks

# **528**

Keyframe entries

# **960**

Caption clips

912 video clips · 768 audio clips · 15 transitions · 16 media references

FOUR_HOUR_COMPOSITION_ROOT_CAUSE_REPORT.md

The fixture identity and structure are now established. The problem is that its 16 media references have no actual `nativePath` or `sourceUrl` values.

This means the project is a valid and substantial timeline-structure workload, but it is not currently a self-contained real-media playback/export workload.

### **What has been demonstrated?**

**Project structure:** inspected and parsed.

**Timeline editing:** individual editing workloads have been measured using the project structure and associated stress harnesses.

**Evaluation:** the interval index is working, but there are still shell-level operations that scan all 2,640 clips and snapshot reconstruction that takes approximately 72 ms in the debug measurement.

**Playback:** not qualified on the actual four-hour project.

**Export:** not qualified on the actual four-hour project.

The report specifically marks the latter two as unqualified or blocked.&#x20;

FOUR_HOUR_COMPOSITION_ROOT_CAUSE_REPORT.md



### **What happens when we try to extrapolate export performance?**

The fixture has 432,000 output frames at 30 FPS.

Using the measured 40.47 ms/frame from the 720p multilayer render workload:

\\[ 432,000 \times 0.04047 =17,483.04\text{ seconds} \\]

That is approximately **4 hours 51 minutes of rendering-stage time**.

This is only an extrapolation from a 60-frame, two-layer benchmark. It is not a measurement of the four-hour project. The actual project has more complex structures, but we also do not know its maximum simultaneous video-layer concurrency from this report.

The actual export could be substantially different.

We must also remember that the benchmark was using `Rgba8Fast`, not a demonstrated full-quality FP16 export configuration.

So we cannot use this number as a final four-hour export forecast.

### **What is wrong with the preview path on the large project?**

Two concrete issues stand out:

1. `collect_skipped` scans all 2,640 clips on every live frame, even when the frame cache hits.
2. `project_to_state` rebuilds all 2,640 snapshot clips when a render-relevant edit occurs.

These operations are bypassing or failing to exploit the indexed and incremental architecture already available elsewhere.

This is exactly the type of engineering inefficiency we should eliminate: the system has an interval index, but another hot path still performs a full scan.

FOUR_HOUR_COMPOSITION_ROOT_CAUSE_REPORT.md

**My verdict:** the four-hour timeline data structure is established, but four-hour production editing, playback and export are not yet qualified.

# **10. Other unnecessary processing we should address**

There are several additional findings. They are not all equally serious, but collectively they indicate that some data paths are doing more work than necessary.

| Area                   | What is happening                                                    | Why it matters                                |
| ---------------------- | -------------------------------------------------------------------- | --------------------------------------------- |
| Media Panel            | Re-hashes and re-probes existing media after upload changes          | Repeated disk I/O and CPU work                |
| Media inventory        | `uploads` and `media_assets` both represent imported media           | Duplicate state and reconciliation            |
| Import history         | Import dispatches can create extra undo entries                      | Noisy history and unnecessary state mutations |
| Video audio extraction | Audio is extracted, then waveform and playback paths decode it again | Duplicate media processing                    |
| Waveforms              | Three caching layers exist                                           | Possible redundant retention                  |
| Export snapshot        | Two project representations are built for one export                 | Repeated project conversion                   |
| Text renderer          | Layout shaping and `TextBlob` construction recur                     | Potentially avoidable CPU work                |
| Keyframes              | TS and Rust have separate sampling implementations                   | Risk of semantic divergence                   |
| Export and bake        | Related render/encode/promotion logic is repeated                    | Maintenance and correctness risk              |
| Save                   | Project is serialized again only to calculate byte length            | Avoidable CPU and allocation                  |
| Export save            | Work file is copied again to the final destination                   | Additional storage I/O                        |

These findings are detailed in the architecture and performance reports.&#x20;

Pasted text(20261223-172850).txt

Pasted text(20261223-172850).txt



I would make one important distinction here.

Not every duplicate representation is a defect.

For example:

- The TS store is an optimistic UI mirror; the Rust Store is authoritative. That is a deliberate contract.
- The TypeScript keyframe sampler may serve interactive editor operations while Rust evaluates final rendering. What matters is semantic parity.
- The caption editor's DOM layout may serve the editing panel while Rust/Skia renders the actual monitor and export. These paths need visual consistency, not necessarily identical implementations.
- Export and bake have different purposes, even if they share processing stages.

We should consolidate duplicated *work*, not blindly remove components that serve distinct responsibilities.

## **11. One further problem: we haven't proved the full-quality rendering path**

This is important given the requirement not to compromise output quality.

The benchmark report states that the release-export workloads used:

- `Rgba8Fast`.
- H.264/AAC/MP4 output.

The multilayer workload includes 10-bit FFV1 footage, effects and grading, but the report does not establish that the export was tested using the full FP16 quality working path.

PERFORMANCE_MEASUREMENT_BASELINE.md

That means:

**The 24.7 FPS result is evidence of the measured fast-profile workload, not proof of the performance or quality of Octavius's full-quality rendering path.**

We still need to measure separately:

- RGBA8 Fast.
- FP16 Quality.
- 10-bit source decoding.
- 10-bit output encoding where supported.
- Linear-light processing.
- Alpha and compositing correctness.
- HDR/colour-space handling.
- Full-quality effects and masks.

The current report does not qualify those characteristics end to end.

I would not accept a speed increase obtained by changing the quality profile or reducing precision as an improvement.

# **12. The actual list of defects and bottlenecks**

Here is how I would classify the findings, rather than treating all eleven performance-register entries as equally important.

| Finding  | Actual problem                                                         | My classification                                                             |
| -------- | ---------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| PERF-001 | 1440p/4K rejected by incorrect validation decoder                      | Confirmed functional defect; runtime failure previously recorded              |
| PERF-002 | `roll_edit` can panic on short clips                                   | Confirmed correctness defect; recheck on current HEAD                         |
| PERF-003 | MatteCache lacks byte budget, admission and eviction                   | Confirmed resource-policy defect; runtime exhaustion unproven                 |
| PERF-004 | Export audio pre-pass decodes clips twice                              | Confirmed redundant processing; full-scale cost unmeasured                    |
| PERF-005 | Snapshot fallback clones and serializes the whole project; undo drifts | Confirmed, measured performance and correctness defects                       |
| PERF-006 | Too many software FFmpeg streams for the CPU                           | Confirmed measured scaling bottleneck                                         |
| PERF-007 | Synchronous export loop and costly transfer/readback                   | Confirmed serial architecture and measured render-time bottleneck             |
| PERF-008 | Full timeline scan and frame-cache cloning                             | Source-confirmed inefficiency; live cost not measured                         |
| PERF-009 | Deep copies on temporal-frame and audio-cache hits                     | Source-confirmed inefficiency; total runtime cost not measured                |
| PERF-010 | Repeated project serialization and native UI autosave                  | Source-confirmed redundant work; live UI impact unmeasured                    |
| PERF-011 | Parallel tests race on global audio cache                              | Confirmed test reliability defect, not a demonstrated production audio defect |

PERFORMANCE_ROOT_CAUSE_REGISTER.md

The most important point is that the top four categories are different:

- **Correctness defects:** the system produces a crash or rejects an otherwise valid output.
- **Performance bottlenecks:** it completes the operation but takes too long.
- **Resource-safety defects:** a mechanism lacks an enforced bound.
- **Architectural inefficiencies:** it performs unnecessary work that could be eliminated.

Fixing them requires different validation methods.

# **13. Is OAMR itself wrong?**

No. I would not replace OAMR.

In fact, the reports demonstrate that several fundamental OAMR decisions are working correctly:

- One resource-pressure authority.
- Bounded preview delivery.
- Generation and revision checks.
- Decoder admission and cancellation mechanisms.
- GPU texture pooling.
- Persistent preview artifacts with content identity.
- Streaming export audio.
- Lock-free audio callback delivery.
- A canonical rendering implementation.

The problem is that **the architecture's mechanisms are not yet integrated consistently across all the actual workloads.**

Three examples illustrate this.

**First:** the interval index exists, but the preview skip-check path still scans the complete project.

**Second:** memory accounting exists, but MatteCache does not enforce a budget.

**Third:** hardware adaptation exists, but the Normal stream ceiling still permits concurrency that overwhelms the target CPU.

Those are integration and implementation defects within the existing architecture.

There is no justification for introducing a second resource manager, second timeline scheduler or parallel rendering architecture.

My recommendation is to complete OAMR's existing responsibilities properly.

# **14. One important distinction: export FPS versus render FPS**

The performance report has two different measurements that should not be confused.

`render_eval` measures frame-processing work. `pipeline_total` measures the entire export operation, including initialization, provider preparation and validation.

For the three measured short exports:

| Workload        | Frames | Total job time | Actual short-job throughput |
| --------------- | ------ | -------------- | --------------------------- |
| 360p single     | 60     | 3.43 s         | 17.5 FPS                    |
| 720p single     | 120    | 5.29 s         | 22.7 FPS                    |
| 720p multilayer | 60     | 5.24 s         | 11.5 FPS                    |

These are calculated from the reported wall times. They are not steady-state frame rates: initialization and validation consume a large portion of these short jobs.

The pipeline initialization, provider-map construction and FFprobe validation together consume approximately 1.56–2.33 seconds per job. That overhead becomes less important as export duration increases.&#x20;

PERFORMANCE_MEASUREMENT_BASELINE.md



Therefore, we need two separate performance targets:

**Real-time preview:** can a frame be delivered within its sequence deadline, consistently?

**Offline export:** how many frames per second can the complete pipeline sustain after startup, at the requested output quality?

The reports demonstrate that the multilayer renderer misses a 30 FPS target. They do not yet establish a reliable steady-state export throughput for long jobs.

# **15. What the reports still cannot tell us**

Before accepting the complete performance diagnosis, there are several important missing measurements.

| Missing evidence                              | Why it matters                                                                                       |
| --------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| Live Tauri/WebView2 playback                  | The benchmark binaries do not qualify the actual desktop preview experience.                         |
| Actual presented/dropped frame counts         | We know some processing times, but not the complete frame-delivery result.                           |
| CPU per-core and per-thread measurements      | We have evidence of decoder oversubscription, but insufficient evidence about every CPU bottleneck.  |
| Actual GPU busy/utilisation and VRAM profiles | Stage timings do not tell us whether the GPU is saturated or waiting.                                |
| Four-hour memory trace                        | Cache budgets do not prove stable memory behaviour over four hours.                                  |
| Live MatteCache workload                      | Its missing budget is established, but real allocation growth is not measured.                       |
| Full-quality FP16 export                      | The reported export profiles use `Rgba8Fast`.                                                        |
| Current-HEAD 1440p/4K reproduction            | The root cause is clear, but this session did not rerun the failure.                                 |
| Four-hour real-media export                   | The fixture lacks bound media assets.                                                                |
| Sustained mixed preview and P-3 bake          | We do not know whether the bake and live preview remain well behaved under shared resource pressure. |

There is another detail worth investigating: the playback report says warming is disabled under Critical pressure. This is a reasonable protective response, but it can increase seek underruns. We need to establish whether this is the correct trade-off on an 8 GB machine or whether a smaller, carefully prioritised warming budget would produce better playback.

The available reports identify the mechanism, but do not establish its actual end-to-end impact.&#x20;

PLAYBACK_AND_DECODING_ROOT_CAUSE_REPORT.md



## **A measurement-quality caveat**

The 720p multilayer profile is described as 10-bit FFV1 footage with effects and grading, while the measurement baseline says the export used `Rgba8Fast` and H.264/AAC/MP4.

These statements can both be correct if FFV1 describes the input footage, but the report should explicitly distinguish input bit depth, working precision and output codec.

That is important because we need to know whether the 10-bit input is being processed in a full-precision quality pipeline or in the fast RGBA8 working profile.

Similarly, the claimed 1.5–2× export improvement from pipelining is a proposal, not an achieved result. The roadmap is sensible, but those gains need measurement after implementation.&#x20;

PERFORMANCE_IMPROVEMENT_ROADMAP.md



# **16. What I recommend correcting first**

I would not execute the roadmap exactly as an undifferentiated list. Some items need to be corrected immediately; others should be sequenced to avoid making the architecture more complicated.

## **Priority 0 — Correctness and resource safety**

Resolve before further qualification

**1. PERF-001 — High-resolution export validation**

Correct the validation decoder configuration and verify 1440p and 4K.

**2. PERF-002 — Roll-edit panic**

Establish a shared clip-duration invariant and ensure impossible edits cannot panic.

**3. PERF-003 — MatteCache**

Enforce byte budgeting, admission and pressure-aware eviction. Ensure actual retained memory is correctly represented in OAMR accounting. Test active-resource ownership before evicting anything.

**4. ReadbackRing accounting**

Account for buffers while in flight, not merely while parked.

## **Priority 1 — Major performance improvements**

Highest performance impact

**5. PERF-005 — Project history and editing**

Correct floating-point round-trip fidelity, remove unnecessary whole-project snapshots and expand compact delta support.

Address `begin_batch` and `end_batch` so that batches containing delta-supported operations do not eagerly clone the complete project.

**6. PERF-006 — Decoder concurrency**

Introduce a hardware-aware aggregate CPU decoding budget. Benchmark multiple concurrency levels. Do not assume a ceiling of eight is sufficient: the current eight-stream p95 is already 142 ms.

**7. PERF-007 — Export pipeline**

Introduce bounded overlapping execution of decoding, uploads, GPU work, readback and encoding. Reuse GPU resources safely between jobs where ownership and device-loss handling permit it.

**8. PERF-004 — Duplicate audio decoding**

Remove unnecessary full-sample analysis passes when the active effect configuration does not require them.

## **Priority 2 — Hot-path efficiency**

**9. PERF-008 — Preview scan and FrameCache**

Replace the full clip scan with an appropriate indexed query or precomputed data, and eliminate the redundant full-frame copy.

**10. PERF-009 — Cache copies**

Eliminate unnecessary video and PCM deep copies while preserving correct resource lifetime and accounting.

**11. PERF-010 — Persistence**

Remove duplicate serialization. Revisit synchronous full-project localStorage autosave in native mode, but only after preserving the required recovery and autosave guarantees.

**12. PERF-011 — Test isolation**

Make the global-cache tests reliable under the default parallel test runner.

This prioritisation mostly follows the coding agent's roadmap, with one important addition: the in-flight readback accounting gap should be resolved as part of resource-safety work.&#x20;

PERFORMANCE_IMPROVEMENT_ROADMAP.md



### **Two proposals that I would not implement blindly**

**The decoder limit:** reducing 16 to eight may eliminate the catastrophic twelve-stream cliff, but the eight-stream result is still poor. The solution must manage total CPU decoding work, including per-process thread counts and reader overhead. It should be workload-aware.

**The MatteCache eviction policy:** do not simply evict 50% whenever Critical pressure appears. Use byte-budget targets, resource priority and pin/ownership checks. The goal is to stay within the real memory budget without evicting resources actively in use.

# **17. The engineering target we should use**

I would establish measurable acceptance criteria before implementation.

These are proposed targets, not claims about the current application.

| Area                    | Suggested acceptance criterion                                               |
| ----------------------- | ---------------------------------------------------------------------------- |
| Common timeline editing | p50 below 5 ms; p95 below 16.7 ms on the 2,640-clip workload                 |
| Undo/redo               | Exact project equality, zero floating-point drift                            |
| Roll/split operations   | No panic or invalid clip state                                               |
| 30 FPS preview          | Frame-delivery p95 within 33.3 ms for the specified workload                 |
| 60 FPS preview          | Frame-delivery p95 within 16.7 ms for the specified workload                 |
| Decoder concurrency     | No catastrophic tail-latency cliff as stream count increases                 |
| Cache reuse             | No unnecessary full-payload copies on cache hits                             |
| Memory                  | Enforced subsystem budgets and bounded total resource consumption            |
| Export                  | Sustained throughput measured separately from job initialization             |
| High-resolution output  | 1440p and 4K render, validate and promote successfully                       |
| Quality                 | Full-quality output path preserves requested precision and effects           |
| Four-hour operation     | Actual media-backed project, with separate playback and export qualification |

The frame-delivery criteria need to be measured at the end of the preview pipeline, not just inside the renderer.

For memory, we must also distinguish RAM, dedicated VRAM, shared GPU memory, operating-system memory pressure and allocated-but-not-currently-used cache data.

# **18. My final engineering judgement**

There is a positive conclusion here: the coding agent has identified problems with real source-code locations and, in several important cases, supporting measurements.

I would not call this a failed architecture.

I would call it an architecture that has a solid foundation but still contains expensive and sometimes unsafe execution paths.

The most significant confirmed performance problems are:

1. **Timeline history:** snapshot fallback makes certain editing operations dramatically slower than compact-delta operations.
2. **Decoder concurrency:** the current software-decoding policy is not suitable for high simultaneous stream counts on the i5-10300H.
3. **Export execution:** sequential CPU/GPU/readback/mux processing prevents the pipeline from exploiting available overlap.
4. **Memory reuse:** deep-copy operations undermine the benefits of several caches.
5. **Resource management:** MatteCache does not enforce its own memory budget.
6. **Preview evaluation:** a full-project scan remains in a per-frame path despite the existence of indexed timeline evaluation.

And the major correctness defects are the high-resolution export validation failure and the short-clip roll-edit panic.

**Is Octavius reaching the performance where it should?**

For basic 720p single-layer rendering, the measured render stage is reasonably promising.

For modest 720p multilayer work with effects and grading, it is already below a 30 FPS rendering target.

For large multi-stream decoding, it degrades severely.

For certain long-project editing operations, latency is much too high.

And for 1440p/4K export, the current validation path is broken.

For a four-hour project, we still don't have the complete measurements necessary to claim that it works reliably.

So my recommendation is to accept this as a substantial root-cause investigation, not as final production qualification.

**The next engineering programme should correct the three P0 issues first, then tackle project-history performance, decoder admission and the export execution pipeline—measuring every correction against the same baseline without compromising rendering quality or creating another architecture.**