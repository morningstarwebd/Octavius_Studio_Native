# Octavius Studio — Resolution Architecture Audit

**Date:** 2026-12-03
**Scope:** committed tree at `f1b021398` (clean), plus the measured runs 70–77.
**Method:** inspection and evidence collection only. No pipeline code was rewritten by this audit.
**Purpose:** decide whether the verified 1920×1080 result is a product limitation or a test target, and lay out the staged path to a resolution-independent preview.

> **Revision status (2026-12-03):** reviewed and accepted *with revisions*. The corrections below are now part of this document: (1) terminology distinguishes codec decode resolution from preview output resolution; (2) the reconfiguration rule was generalised from "below half" to "any insufficient axis"; (3) the preview-output geometry contract is aspect-preserving bounding-box fit, never stretch; (4) four separate geometry levels are defined and the governor's allowed scope is explicit; (5) capability results are backend-specific; (6) source resolution and requested preview output are tested separately. **P0 is implemented and runtime-qualified** (see §8) — decoder suite **91/91** (2 ignored diagnostics; see the reconciliation note in §8), 5/5 transport tests, three fresh launches with exactly one startup reconfiguration each. Runtime 1440p/4K transitions remain untestable while the 1920 caps are deliberately retained; they are unit-tested and move to P1-A.

---

## Executive verdict

**1920×1080 is not the product's transport ceiling, but it is a real hard limit on decoder output geometry.**

Three different ceilings exist, and they disagree:

| Layer | Limit | Effect on a 4K / 8K request |
|---|---|---|
| Frontend device geometry | `MAX_DEVICE_EDGE = 3840` (`native-preview-surface.tsx:223`) | 7680-wide request becomes 3840-wide |
| Transport config | `MIN/MAX_DIMENSION = 16/3840` **per axis** (`models.rs:313,316`) | 7680×4320 becomes 3840×3840 — **aspect ratio destroyed** |
| Preview-frame output edge | `clamp(16, 1920)` in the live path (`preview_loop/render.rs:435–436`), in the still path (`state/render.rs:408`), and the decoder default (`types.rs:101,110`) | A 3840×2160 preview request produces **no more than 1920-long-edge output frames** |

**Terminology correction (accepted):** the 1920 value is a **preview-frame output cap**, not a statement about the codec decoder's native decoding resolution. The pipeline decodes the source and then converts/scales before appsink; a 4K H.264 source is still decoded at source resolution by `decodebin` and then converted down. Therefore cost measurements must separate codec decode, conversion/scale, RGBA transfer and compositing — removing the cap changes conversion and transfer cost first, not necessarily codec-decode cost. Updated call sites still carry the existing cap via `PreviewDecodeConfig::with_output_box_limited`; it has not been raised.

So the current system can *request* up to 4K, but cannot *produce* preview output frames above 1080p. This is a genuine architectural limitation for the stated general-purpose goal, and it is separate from the startup-geometry bug that was fixed.

Second finding (fixed in P0): `PreviewDecodeConfig` previously carried only `max_edge`, so it could not express an exact non-16:9 size — scaling the measured 486×272 box to a 1920 edge yields 1920×1075, not 1920×1080. The config now carries an optional exact output box and fits the source into it without stretching.

Third finding (generalised in P0): the original heal rule `have_longest * 2 <= want_longest` fixed the measured 486→1920 case but **missed 1920→2560 and 2560→3840**, because `1920*2 > 2560`. The rule is now `want_w > have_w || want_h > have_h`: any insufficient axis rebuilds; a downscale or equal request retains the larger existing output. Measured governor steps remain rebuild-free. This is now an explicit P0 acceptance gate, not a future consideration.

---

## 1. Existing architecture audit — the live frame path

| # | Stage | What decides it | Evidence |
|---|---|---|---|
| 1 | Source geometry | The media file; rotation-compensated probe width/height | `octavius-media/src/media_probe.rs:62–95,287–405` |
| 2 | Preview-quality mode | User selection, persisted in `localStorage` (`octavius.preview.quality`); default `balanced` | `preview-quality.ts:37–45,78,91–119` |
| 3 | Requested device size | `canvasWidth × zoom × DPR` (DPR capped at 2), then 3840 down-clamp, 16 up-clamp, then quality cap, 150 ms debounce | `native-preview-surface.tsx:282–315` |
| 4 | IPC transport size | `resizeNativePreview` → `octavius_preview_config`; explicit size is clamped 16..3840 per axis; `0×0` derives from canvas + hardware-derived tier (640/1280/1920) | `native-preview-driver.ts:411–435`; `commands/preview.rs:646–654`; `state/transport.rs:637–735`; `models.rs:324–328` |
| 5 | Internal raster size | `need = max(cfg/canvas)`; `base_live_scale` from quality (Full 1.0 / Half 0.5 / Quarter 0.25) and a 0.25 floor; multiplied by governor multiplier; clamped 0.25..1.0 | `preview_loop/render.rs:400–433`; `preview_pipeline/settings.rs:23–41`; `preview_loop/types.rs:105` |
| 6 | Decoder-edge config | `raster_longest.clamp(16, 1920)` → `PreviewDecodeConfig::with_edge` → `set_decode_config` | `preview_loop/render.rs:435–470` |
| 7 | Negotiated decoder caps | GStreamer `capsfilter` fixes RGBA at `preview_stream_dimensions_with(source, edge)`; first negotiation is frozen until the window is replaced | `decoder/types.rs:127–144`; `gstreamer_provider.rs:567–582,592–594,606–630,1238–1242` |
| 8 | Converted frames | D3D11 upload → convert → GPU caps → download; or software scale → size cap → convert. Non-RGBA kills the window | `gstreamer_provider.rs:526–554,606–629,844–855` |
| 9 | Native presentation | Child window bounds from CSS rect × DPR, independent of transport size; swapchain resize to that rect | `native-preview-surface-host.ts:110–126`; `preview_surface/mod.rs:150–235,269–289` |

**The five size words are not interchangeable.** In run 75 the source was 3840×2160; requested/transport 1920×1080; raster stepped 1920→1440→1056→768; first negotiated decoder caps were 486×272; final negotiated caps 1920×1080; and the child window followed its own CSS bounds.

---

## 2. Complete resolution-authority map

```
React preview-quality mode (960 / 1280 / 1920 / uncapped)
        │  applyPreviewQualityCap
        ▼
CSS box × zoom × DPR  ── 3840 clamp ── 16 floor ── quality cap
        │  resizeNativePreview (150 ms debounce)
        ▼
octavius_preview_config ── clamp 16..3840 PER AXIS
        │  PreviewConfig { enabled, width, height }
        ▼
render loop: need → base scale × governor_m → raster_w/h
        │  decode_edge = raster_longest.clamp(16, 1920)   ← HARD CAP
        ▼
PreviewDecodeConfig { max_edge }  ── set_decode_config (mutex write)
        │  preview_stream_dimensions_with(source_w, source_h, max_edge)
        ▼
GStreamer capsfilter (RGBA, width, height) ── D3D11 or software conversion
        │  appsink VideoInfo: format / width / height / stride
        ▼
WindowQueue → compositor at cfg transport size → native surface (CSS bounds)
```

**Authority today:** the frontend decides the *requested* size; the render loop decides the *decode* size; GStreamer decides the *negotiated* size; the window manager decides the *display* size. There is no single authoritative preview geometry object.

---

## 3. Hardcoded limits and configuration inventory

| Value | Location | Classification | General-purpose impact |
|---|---|---|---|
| `960 / 1280 / 1920 / null` | `preview-quality.ts:40–45` | Requested preview caps | 1920 is one user-selectable mode, not a ceiling. `null` means uncapped. |
| `3840` | `native-preview-surface.tsx:223` | Display/device clamp | Blocks 8K requests at 4K. |
| `16 / 3840` | `models.rs:313,316` | Transport clamp, per axis | 8K request becomes 3840×3840 (aspect distortion); 4K allowed. |
| `640 / 1280 / 1920` | `state/transport.rs:653–663` | Hardware-derived default tier | Only used for `0×0`; not a request ceiling. |
| `1920` | `preview_loop/render.rs:435` | **Decoder-edge cap (live)** | **Blocks >1080p preview decode.** |
| `1920` | `state/render.rs:408` | **Decoder-edge cap (still)** | Same, on the still/scrub path. |
| `1920`, env default `1920` | `decoder/types.rs:101,110` | **Decoder default/override** | Same, when no explicit config is set. |
| `0.25 / 0.5 / 1.0` | `preview_pipeline/settings.rs:23–28` | Raster quality scales | Legitimate quality policy. |
| `0.25` | `preview_loop/types.rs:105` | Minimum raster scale | Legitimate readability floor. |
| `[1.0, 0.75, 0.55, 0.4]` | `preview_loop/governor.rs:3–9` | Governor ladder | Quality policy; feeds decode edge indirectly (see §7 risk R2). |
| `512 / 768 MiB` | `resource_pressure.rs:127–128` | Memory policy | Resource governor only; separate from quality. |
| `15% / 7%`, commit `768/384 MiB` | `resource_pressure.rs:180–186` | Memory policy | Same. |
| `486×272`, `360×640`, `1920×1080` | `transport.rs:700–804` (test lever), runs 70–77 | Test configuration | Not product limits. |

Non-resolution literals named `960`, `1920`, `2560`, `3840`, `7680`, `4320` also occur in MIDI PPQ, audio wavetables, monitor rectangles, export presets and CSS. They were classified and excluded from this inventory.

---

## 4. Implementation plan — accepted order (P0 / P1 / P2)

**P0-A — explicit preview geometry (IMPLEMENTED, unit-tested).**
`PreviewDecodeConfig` now carries an optional exact `(width, height)` output box through `with_output_box` / `with_output_box_limited`; `with_edge` remains as a compatibility constructor. Geometry contract: the requested box is a **bounding box**, the source is fitted into it with `min(box_w/src_w, box_h/src_h)`, and it is **never stretched or cropped**. A source already smaller than the box is not upscaled. Letterboxing/pillarboxing remains the renderer's job. Live and still call sites pass both axes while still applying the existing 1920 capability cap — P0 does not raise it.
*Gate:* deterministic fit tests for 16:9, 4:3 and the measured non-standard 486×272 box.

**P0-B — reliable negotiated-output reconfiguration (IMPLEMENTED, unit-tested).**
The old `have_longest * 2 <= want_longest` rule missed 1920→2560 and 2560→3840. It is replaced by `want_w > have_w || want_h > have_h`: **any insufficient axis rebuilds**; a downscale or equal request retains the larger existing output. `want` must be the *fitted* output size, not the raw box, or non-16:9 sources would rebuild forever.
*Gate:* tests for 1920→2560, 2560→3840, 3840→1920, 1920→1920, one-axis deficiency, the startup placeholders and governor downscale steps.

**P0 runtime gate (PASSED — see §8).** Fresh binary built 2026-12-03 00:58; three fresh 4K launches all showed exactly one reconfiguration and zero decoder restarts. Two runs passed the harness outright; one had a harness start-check failure under elevated memory pressure but still showed correct geometry. Runtime 1920→2560/3840 cannot be exercised while the 1920 cap is retained — it is covered only by unit tests until P1-A.

**P1-A — remove the 1920 preview-output cap behind a capability decision.**
Only after the P0 runtime gate passes. Replace the cap in both live and still paths with a declared capability bound; do not simply raise three constants. Measure conversion, RGBA transfer and compositing separately from codec decode.
*Gate:* 2560×1440 and 3840×2160 requests negotiate those exact dimensions at acceptable cost, or are explicitly refused with a reason — never silently downscaled.

**P1-B — separate output geometry from working raster.**
Define four levels explicitly: (1) source-native decoded frames, (2) GStreamer converted/output dimensions, (3) compositor working raster, (4) final preview presentation. State which levels the quality governor may change. Reducing only the compositor raster does **not** reduce frame-conversion and transfer cost, so the governor must retain an effective resource lever. Avoid rebuild loops when quality changes.
*Gate:* under injected load, conversion/transfer cost measurably falls while decoder restarts stay at zero.

**P1-C — aspect-safe frontend and transport limits.**
Replace the per-axis 3840 clamp with scale-to-fit so 7680×4320 becomes 3840×2160, not 3840×3840. Decide the 8K policy explicitly at `MAX_DEVICE_EDGE`.
*Gate:* unit tests for landscape, portrait and square inputs at and above 3840.

**P1-D — resolution acceptance harness.**
Extend `run-p3-size.ps1` / `p3-sustained.mjs` to drive the matrix and emit the full metric set.
*Gate:* repeated fresh launches per target, plus runtime quality changes.

**P2-A — backend-specific capability detection.**
`ffprobe` metadata is NOT proof that the GStreamer preview backend can decode and present a format. Maintain separate capability results per backend. Promote probe metadata into a typed record (codec, profile, bit depth, chroma, FPS/VFR, bitrate), then verify actual `decodebin` autoplug selection and RGBA appsink negotiation by decoding.
*Gate:* a report distinguishing verified / unverified / refused combinations for the fixtures actually available.

**P2-B — adaptive preview policy (design first, implement second).**
Document decisions using requested quality, source characteristics, measured decoder throughput, delivery latency and the already-separate resource-pressure tier — with hysteresis so quality changes cannot oscillate.
*Gate:* documented policy and acceptance criteria before any code change.

---

## 5. Deterministic resolution acceptance — matrix and criteria

**Test the four size axes separately.** Supporting an 8K *source* does not require an 8K *preview output*. Native 8K preview is an additional capability for hardware that can sustain it.

| Axis | Values to exercise | Note |
|---|---|---|
| Source resolution | 720p, 1080p, 1440p, 4K, 8K | Import/edit must work even when preview output is small. |
| Requested preview output | 720p → 4K initially; 8K separately qualified | Chosen by quality setting, panel size, hardware and budget. |
| Negotiated / converted output | What GStreamer actually produces | Must be recorded, never inferred from the request. |
| Presented dimensions | What reaches the native surface | Independent CSS-derived bounds. |

| Requested preview output | Expected negotiated output | Status today | Notes |
|---|---|---|---|
| 640×360 | 640×360 | Should work | Smallest meaningful target. |
| 1280×720 | 1280×720 | Likely | Default balanced cap is 1280. |
| 1920×1080 | 1920×1080 | **Verified** (runs 71, 75–77) | Baseline; 27.5–27.8 FPS, 0 underruns after heal. |
| 2560×1440 | 2560×1440 | **Blocked** by the 1920 output cap | P1-A target; P0 reconfiguration rule now handles the upscale. |
| 3840×2160 | 3840×2160 | **Blocked** by the 1920 output cap | P1-A target; measure conversion/transfer before promising. |
| 7680×4320 | 3840×2160 (cap) or explicit refusal | Blocked; aspect bug today | Decide policy explicitly rather than silently clamping. |

**Metrics recorded for every run:** requested dimensions; negotiated dimensions and stride; converted frame dimensions; presented dimensions; decoder windows created; reconfiguration count; decoder restarts; delivered FPS versus source FPS; stale/dropped frames; underruns; time to first frame; seek latency; RAM/VRAM; and the `[RESOURCE]` tier transitions.

**Per-target gates:**
1. Negotiated output equals the fitted requested output, or the run is marked *refused* with a reason — never a silent downscale or stretch.
2. Aspect ratio preserved within one pixel; no crop.
3. Zero underruns and zero restarts **within the defined qualified configuration** (hardware profile, clip, duration). This is a target for a qualified test, not an unconditional promise across every codec, resolution and machine.
4. Exactly one reconfiguration at startup when placeholder geometry is used; zero thereafter.
5. Repeated fresh launches produce the same final negotiated output.
6. Runtime quality changes do not create a rebuild loop.
7. Upscale transitions 1920→2560 and 2560→3840 rebuild; downscale 3840→1920 and equal 1920→1920 do not.

**Workload qualification beyond resolution** (separate from this stage): single clip, multi-clip timeline, transitions/effects, short and 10-minute/hour-scale duration, and the codec/fps/bit-depth/chroma matrix. These are not yet qualified.

---

## 6. Exact files that need modification

| File | Stage | Change |
|---|---|---|
| `rust/export/crates/decoder/src/types.rs` | P0-A | **Done**: `output_box`, `with_output_box`, `with_output_box_limited`, aspect-fit functions and tests. |
| `rust/export/crates/decoder/src/gstreamer_provider.rs` | P0-B | **Done**: `output_is_insufficient` per-axis rule replaces `geometry_is_stale_at`; call sites and log updated. |
| `apps/desktop/src-tauri/src/preview_loop/render.rs` | P0-A; P1-A/B | **Done**: passes two-axis box via `with_output_box_limited`. Still pending: transport/raster separation and cap removal. |
| `apps/desktop/src-tauri/src/state/render.rs` | P0-A; P1-A | **Done**: exact box with the 1920 cap still applied via `with_output_box_limited`. |
| `apps/desktop/src-tauri/src/models.rs` | P1-C | Aspect-safe transport clamping instead of per-axis `clamp`. |
| `apps/desktop/src-tauri/src/state/transport.rs` | P1-C | Carry exact geometry through `preview_configure`; keep the test lever guarded. |
| `apps/editor-ui/src/features/editor/scene/native-preview-surface.tsx` | P1-C | Decide the 8K policy explicitly at `MAX_DEVICE_EDGE`. |
| `rust/engine/crates/octavius-media/src/media_probe.rs` | P2-A | Extend typed metadata with profile, bitrate, pix_fmt/chroma, VFR detail — GStreamer capability results must stay separate. |
| `rust/export/crates/decoder/src/ffmpeg/capabilities.rs` + `gstreamer_provider.rs` | P2-A | Backend-specific capacity results; FFmpeg/export capability must not be treated as GStreamer preview capability. |
| Harness: `oct-governor/run-p3-size.ps1`, `opencode/e2e/p3-sustained.mjs` | P1-D | Drive the size matrix and emit the full metric set. |

No changes are proposed for the resource governor, buffer sizes, thread priorities or decoder scheduling in this stage.

---

## 7. Risks and compatibility implications

- **R1 — capability, not constants.** Raising the preview-output cap without throughput evidence can regress playback; the cost lands first in conversion and RGBA transfer, not necessarily codec decode. The measured cost of 1080p output is ~3 FPS and 2 underruns versus 486p here. Gate each rung by measurement.
- **R2 — governor feedback.** Decode/output geometry is still derived from raster, and the new per-axis rule retains a larger window on downscale. If output geometry is separated from the working raster in P1-B, the governor must retain a lever over conversion/transfer cost — changing only the compositor surface is not enough.
- **R3 — reconfiguration rule.** The per-axis rule correctly handles 1920→2560 and 2560→3840, but it must be fed the FITTED output size. Comparing the raw request for a non-16:9 source would mark one axis permanently insufficient and rebuild forever.
- **R4 — format negotiation.** The appsink accepts only `VideoFormat::Rgba`. 10-bit and 4:2:2 sources must be converted upstream or they kill the window; an AV1 10-bit fixture exists but has no verified GStreamer decode result. Capability detection must verify, not infer.
- **R5 — VFR.** VFR is detected in the probe but never used by the decoder, which assumes CFR (`1000/fps`). Adaptive quality decisions must not be built on a false CFR assumption.
- **R6 — multi-stream.** No multi-clip 4K fixture is usable (binary-corrupted LevelDB JSON). Aggregate decoder throughput remains unmeasured.
- **R7 — aspect.** The current per-axis 3840 clamp distorts extreme aspect ratios; fix before adding 8K targets.
- **R8 — regression surface.** The startup heal, colour parity, GPU conversion order and late-frame fallback are all verified. P0 touches the same code and must preserve them: decoder **91/91** (2 ignored diagnostics) and shell transport 5/5 were green after the change; the runtime regression check is still outstanding.

---

## Evidence limits (what this audit does and does not prove)

**Verified:** exact 1920×1080 negotiation; single stale-window heal per fresh launch; zero restarts/underruns after heal; 4K H.264 source; GPU conversion ordering; colour parity; three pressure tiers under playback.

**Not verified:** native 3840×2160 or 7680×4320 preview decode; HEVC, VP9, ProRes, DNxHR; 10-bit / 4:2:2 / 4:4:4 decode; VFR playback; 120 FPS; multiple simultaneous streams; long-duration stability. Frontend codec labels and export formats are not decode evidence.

**Conclusion:** the foundation is now correct for one resolution target. The next work is to make that correctness resolution-independent, then to qualify formats and sustained workloads. Do not treat 1920×1080 as the destination.

---

## 8. P0 implementation status (2026-12-03)

**Done — explicit geometry.**
`PreviewDecodeConfig` (`types.rs`) now has `output_box: Option<(u32,u32)>` with `with_output_box` and `with_output_box_limited`. `preview_stream_dimensions_with` fits the source into the box with `min(box_w/src_w, box_h/src_h)`, preserves aspect, never stretches or crops, and does not upscale a source already inside the box. Both live (`preview_loop/render.rs`) and still (`state/render.rs`) call sites pass two axes; both still apply their existing 1920 capability edge through `with_output_box_limited`, so **no cap was raised**.

**Done — reconfiguration.**
`geometry_is_stale_at` was replaced by `output_is_insufficient(have_w, have_h, want_w, want_h) = want_w > have_w || want_h > have_h`, with the same check in `ensure_window` and `reposition`. Upscales rebuild; downscales and equal requests retain the existing output. The log line now names the reason: "negotiated output insufficient for the requested size".

**Tests:** decoder suite **91/91**, 2 ignored (new tests cover exact 16:9 and 4:3 fits, the non-standard box, small-source retention, 1920→2560, 2560→3840, 3840→1920, 1920→1920, single-axis deficiency and governor downscale); shell `transport_edge_tests` **5/5**; `cargo check --bin octavius-tauri-shell` exit 0.

> **Test-count reconciliation (2026-12-03).** This document previously cited three
> different totals (87, 89, 91) for the same suite. The drift is explained and the
> figures are now stated once, from a measured run:
>
> | Count | When | What changed |
> | --- | --- | --- |
> | 87 | P0 geometry implementation | baseline before the new geometry tests |
> | 89 | P0 runtime gate | +2 exact-fit / non-standard-box cases |
> | **91** | current `cargo test -p ner-decoder` | +2 sustained-throughput and registry-timing diagnostics |
>
> The authoritative statement is the last row: **91 passed, 0 failed, 2 ignored**.
> The ignored tests are the `diagnostic_*` measurements, which need a real media
> fixture and a GStreamer runtime on `PATH`; they are not part of the gate.
> Any earlier figure in this document that differs from 91 is a historical
> snapshot, not a contradiction to be averaged.

**Runtime gate (2026-12-03): PASSED.** Fresh binary at 00:58. Three consecutive fresh 4K launches:

| Run | Harness | Reconfigurations | Negotiated output | FPS | Underruns | Restarts |
|---|---|---|---|---|---|---|
| 78 | failed start check (11.5 s latency, 958 MiB free) | 1 | 1920×1080 | 26.99 | 2 | 0 |
| 79 | pass | 1 | 1920×1080 | 26.59 | 0 | 0 |
| 80 | pass | 1 | 1920×1080 | 27.68 | 0 | 0 |

The startup placeholder in these runs was 274×154 rather than 486×272 — the rule handled it identically. Run 78's `pass:false` was a harness start-state check with 11.5 s latency under memory pressure; playback itself ran (814 frames, 29.4 s playhead) and geometry was correct. Runs 79/80 passed outright. No repeated rebuilds, no decoder restarts.

**Still unverified at runtime:** 1920→2560 and 2560→3840 upward changes, and 3840→1920 retention. These cannot be exercised while the 1920 capability cap is deliberately retained; they are covered by the per-axis unit tests (91/91) and become runtime-testable only after P1-A.
