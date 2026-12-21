Rendering & Preview System Audit - Whole-Pipeline Analysis
Scope: code-level, read-only. Debug server is off. Every claim is tagged:
ESTABLISHED (code path conclusively read), STRONG (code + prior observed runtime evidence), HYPOTHESIS (needs a trace to confirm).
0. Verdict
This is not one disease. The evidence supports three interacting defect families plus one architectural boundary:
1. Acquisition is unsafe - the hardware H.264 decoder stayed selectable despite the software-fallback marker, then failed to allocate D3D11/D3D12 resources and timed out prerolls/seeks. (ESTABLISHED)
2. Memory is amplified - six independent bounded caches, each reasonable alone, jointly hold several hundred MB to ~1 GB at 1080p, and the FP16 path adds two full-frame CPU conversions per delivered frame. (ESTABLISHED for the bounds; STRONG for the pressure link)
3. Identity churn invalidates the cache - every play, pause, seek and edit bumps generation/revision, and the baked-segment reader refuses anything not stamped with the current values. The render-in/out cache therefore cannot help across exactly the moments where it is needed. (ESTABLISHED)
4. FP16 delivery is RGBA8 by contract - the FP16 benefit exists in the working/render stage, then the shell converts to RGBA8 for the IPC/cache path. This is AD-14 by design, but it is why "FP16" does not visibly behave like a different delivery class. (ESTABLISHED)
1. Pipeline map
                     ┌─────────────────── source files ───────────────────┐
                     │ GStreamer windows (2)  ·  FFmpeg still fallback     │
                     └──────────────┬──────────────────────────────────────┘
                                    │ decode / canonicalize
              ┌─────────────────────┴───────────────────────┐
              │  FrameProvider (`ner-decoder`)               │
              │  memo 64 MiB · window queues (8×RGBA8)       │
              └───────┬──────────────────────────┬───────────┘
                      │ live                     │ still (>8-bit canonical)
                      ▼                          ▼
        ┌────────────────────────┐     ┌──────────────────────────┐
        │ preview worker         │     │ still executor (1 worker)│
        │ render snapshot        │     │ 5 s decode · 30 s budget │
        │ RGBA8 or FP16          │     └──────────┬───────────────┘
        └───────┬────────────────┘                │
                │ shell_rgba8_bytes()             │
                │ FP16→canonical→RGBA8            │
                ▼                                ▼
        ┌──────────────────────────────────────────────────┐
        │ PreviewRing (4 slots, NEWEST-WINS, gen/rev gated) │
        └───────┬──────────────────────────────────────────┘
                │ take_latest()  (older ready frames discarded)
                ▼
        ┌────────────────────┐      ┌──────────────────────────────┐
        │ monitor presentation│◄────►│ PresentationSidecar          │
        │ domain fence + ack  │      │ (context, seq, gen, rev)     │
        └────────┬───────────┘      └──────────────────────────────┘
                 │ ORPV / native
                 ▼
        ┌────────────────────┐
        │ WebView upload      │
        │ canvas present/ack  │
        └────────────────────┘

   parallel second source for the SAME ring:
   baked segments ─► SegmentSequentialReader ─► ahead queue (192 MiB) ─► ring
2. Findings
F1 - Hardware decoder selection bypassed the safety policy. ESTABLISHED · critical
- Policy demoted only d3d11h264dec, d3d12h264dec, mfh264dec, dxvah264dec (decoder_policy.rs:38-43 before today).
- The runtime's actual factories are d3d12h264device1dec (rank 257), d3d11h264device1dec (256), nvh264dec (257), qsvh264dec (64); avdec_h264 is 256. decodebin therefore picked D3D12.
- Windows Error Reporting for both shell-suite crashes: Faulting module name: igd12dxva64.dll, 0xc0000005. The hardware-decode marker was present on disk the whole time.
- Downstream: 0x8007000e allocation failures → preroll timeouts → Failed to seek → prime/still failures. This is one causal chain, not four bugs.
- Fixed in source today: metadata-driven demotion (all H.264 decoders except a software allowlist), explicit error when no software decoder exists, and force-sw honored at GStreamer init. Runtime proof: the full shell suite completed under force-sw (1334 passed, 8 failed, no AV).
F2 - FP16 delivery performs two full-frame conversions and allocates per frame. ESTABLISHED · high
preview_pipeline/render.rs:14-22:
if rgba empty or !profile.is_quality() -> return rgba
canonical = rendered_frame_to_canonical(rendered)     // full FP16 CPU frame
return canonical.to_rgba8_srgb_straight()?.data        // full RGBA8 frame
called for every rendered frame at render.rs:229. At 1080p that is ~16.6 MB canonical + 16.6 MB conversion source + 8.3 MB result, per frame, plus the ring's own copy. At 30 fps this is >1 GB/s of allocation and copy churn, on an 8 GB machine, to hand the WebView the same RGBA8 it would have gotten from the fast profile. The FP16 working precision is real inside the GPU, but the delivery class is not.
F3 - The baked-segment reader is invalidated by every transition and every edit. ESTABLISHED · high
Evidence chain in preview_render/reader.rs:
- Ahead frames are stamped with generation + revision at decode time (456-459).
- At publish, any mismatch flushes the whole queue (243-257).
- The table must equal the live snapshot revision or the reader refuses to position (366-374); maintenance also flushes on mismatch (176-189).
- Dimensions must equal the current preview config (259-278).
Meanwhile:
- Play, pause, stop, seek, step, rate and loop all call bump_preview_generation (state/transport.rs:147, 243, 323, 373, 462, 550, 667).
- Every content edit bumps the revision through the publish gate.
So the cache is usable only in a steady interval with no transport change and no edit. The live-skip optimization is also an exact-index race: the live worker skips only if the reader has already published this exact frame index (preview_loop/render.rs:399-417); otherwise both render the same frame and the live result wins or duplicates work. That is why rendering the in/out range does not translate into a visibly faster playback.
F4 - In/out bar non-determinism is structural, not random. ESTABLISHED · high
- The status table identity is (snapshot_revision, profile_hash) (preview_render/service.rs:722); a change rebuilds the plan and re-marks chunks.
- The staleness gate refuses a lagging table (service.rs:547-551).
- Worker commits are gated on the same current context; a bake that loses the race returns Stale (worker.rs:239, 258, 314, 446).
- Bar colours (preview-render-bar.tsx:40-49): green ready, amber rendering/queued, sky stale, red failed/cancelled, faint white missing.
So a red half means the bake genuinely failed or was cancelled for that half - under a hardware-decoder/allocation failure storm, that is the expected outcome, not a UI glitch. Every slider tick also reshuffles the table, which is why the bar looks like it has a mind of its own.
F5 - Playhead is a multi-writer system with five suppression gates. STRONG for complexity · HYPOTHESIS for the exact snap
Writers/gates:
- Rust transport clock (anchor + rate) and store dispatches on pause/seek (transport.rs:300-303, 358, and seek).
- Browser rAF anchor extrapolation (native-playhead-anchor.ts:119-140), clamped by the last presented frame (147-164).
- 100 ms store throttle (live-playhead.ts:38, 57-71).
- 350 ms user-seek settle window (44-52).
- Native-authority latch and seek-session suppression (90-97, 156-159).
- Discontinuous anchor adoption ordered by transport sequence (native-playhead-anchor.ts:83-92).
Each rule is individually justified, but at a pause the anchor freezes at the engine position while the visible value may have been clamped to a lagging presented frame, and the store then receives a third value from the Rust pause dispatch. The "dancing" is consistent with these values disagreeing at transitions. Confirming which writer wins needs a transition trace; I will not call it established.
F6 - Newest-wins ring deliberately drops intermediate frames. ESTABLISHED · medium (design tradeoff)
preview_pipeline/ring.rs:230-233, 576-597: take_latest serves the newest ready frame and frees all older ones. This minimizes latency but is frame-skipping by construction whenever render bursts. Under load it reads as judder/"not smooth", even when every frame is correct.
F7 - Memory amplification across independent bounded caches. ESTABLISHED bounds · STRONG for pressure
Cache / buffer	Bound	1080p worst case
Decoder memo	64 MiB (gstreamer_provider.rs:65)	64 MB
Two decoder windows × queue	8 frames each RGBA8 (44), 64 MiB cap for 16-bit (50)	~133 MB (RGBA8) / ~100 MB (16-bit)
Appsink	2 buffers/window	+33 MB RGBA8
Reader ahead queue	192 MiB (reader.rs:60)	192 MB
Playback frame cache	60 frames / 128 MiB (frame_cache.rs:260, 277)	128 MB
Preview ring	4 slots (ring.rs:12)	33 MB RGBA8 / 66 MB FP16
FP16 delivery conversions	per frame, transient (F2)	~41 MB in flight
Baked-preview reader decoder	1 sequential ffmpeg child	+ its frames
Still memo	separate byte cap	+
Sum for preview alone: ~0.6-0.9 GB, before the GPU texture pool, the WebView, the Next server and the renderer. Every cap is individually defensible; nothing accounts for the total. Counter-intuitive detail: the RGBA8 decoder window retains more than the 16-bit one (8×8.3 MB vs 3×16.6 MB), so "RGB8 is lighter" is false at the decoder queue.
F8 - Blur was a non-separable 31×31 lattice. ESTABLISHED · fixed in source today
Up to 169 texture samples plus exp() per tap per pixel, with one target per pass. Measured earlier in the real pipeline: 82-97 ms GPU at 640×360 vs 4-5 ms without. Today's change splits both-axes blur into two single-axis passes (shared by RGBA8 and FP16 loops) and bounds the empty axis in the shader; the running exe you tested predates it, so your blur impression is of the old code. 83 UPDATE_EFFECT dispatches produced 31 full renders - the frontend coalescer is already rAF-batched, so that ratio is the render side, not missing coalescing.
F9 - High-bit-depth still acquisition blocks a single worker for up to 5 s. STRONG · medium-high
still_acquisition_types.rs:270: >8-bit goes through get_canonical_frame on the shared provider with STILL_CANONICAL_TIMEOUT = 5 s (gstreamer_provider.rs:2244), inside a single-worker executor with a 30 s render budget. A 4K 10-bit still can monopolize the worker while the live preview uses the same provider. Today's fix propagates the request's cancellation token, so a superseded still can stop - but a still that is not superseded still occupies the worker for its whole decode.
F10 - Test and production diverge on decoder policy. ESTABLISHED · medium
The full shell suite crashed in igd12dxva64.dll because only the Tauri startup applied the policy. force-sw is now applied at gstreamer_init, which made the suite complete. The default (hardware-eligible) suite still crashes - a qualification-environment gap, not a product claim.
3. Why FP16 "feels worse" - the combined mechanism
more bytes per frame  ─►  more memory per window / ring / conversion
        │
        ├─► hardware decoder allocates bigger D3D pools ─► 0x8007000e under pressure
        │                                                   └─► preroll timeout ─► seek fail
        ├─► FP16→canonical→RGBA8 conversion per delivered frame (F2)
        └─► profile switch changes profile_hash ─► full preview-cache rebake (F4)
RGB8 skips the conversion and the profile rebake, which is exactly the difference you observed: "RGB8 works, FP16 is unsatisfactory". It is not that FP16 rendering is wrong; it is that the 16-bit path pays memory, conversion and cache invalidation that the 8-bit path does not, and the decoder was already the weak link.
4. What is already fixed in source (this session) vs open
Fixed in source: metadata-driven decoder demotion + explicit error; force-sw at GStreamer init; high-bit-depth cancellation token; still-window seek recovery; bounded teardown of failed pipeline builds; separable blur with loop-bounds fix; transient presentation-failure recovery; cargo runner for the GStreamer DLL path.
Open, needs decisions or design: FP16 delivery conversion (F2); cache/live arbitration and generation churn (F3); in/out identity scheme (F4); playhead single-writer at transitions (F5); unified memory budget (F7); still-worker blocking (F9); default-path decoder enforcement (F10); golden fixture re-lock (pre-existing).
5. Priority if we want the biggest real-world gain first
1. Enforce the decoder policy everywhere and re-test 10-bit/FP16 acquisition (F1/F10) - largest crash/seek win.
2. Make the baked cache survive transitions or stop paying to bake it: identity should follow the projection/dependency hash, not the ephemeral snapshot revision; the reader's stamp check should be domain-based (F3/F4).
3. Remove the FP16→RGBA8 double conversion or fuse it into one pass with buffer reuse (F2).
4. One memory budget across the preview subsystems, profile-aware (F7).
5. Pin the playhead writer at transitions with a trace (F5).
No files were modified for this audit. The earlier remediation changes remain uncommitted and preserved.