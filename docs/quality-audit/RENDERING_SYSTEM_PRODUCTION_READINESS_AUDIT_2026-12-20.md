# Rendering System Production Readiness Audit - Octavius Studio

| | |
|---|---|
| **Date** | 2026-12-20 |
| **Repository** | `D:\Octavius_Studio_Native` |
| **Branch / HEAD** | `production-readiness` / `e0e39ab8d` |
| **Mode** | Read-only. No source modified, no dependency changed, no Git operation, no build or test executed during the audit. |
| **Method** | Six independent read-only investigators (A-F) plus central integration, each grounded in source with file:line evidence and the existing engineering-control documents. |
| **Evidence labels** | `[static]` code-read · `[spot]` re-checked by the lead · `[doc]` repository document · `[session]` measured earlier in the same session at runtime · `[unverified]` no evidence. |
| **Limits** | Investigators read code and documents; they did not run the product. Runtime verdicts are reused from recorded evidence or marked UNVERIFIED. A green test suite is not treated as production integration. |

---

## 0. Executive verdict

The rendering system has a genuinely well-designed core contract (typed precision profile, canonical frame with explicit boundaries, content-addressed cache with validated commits, generation/revision fences, bounded transport). It is **not** production-ready. The blocking pattern is not "missing architecture" but **unproven or contradicted claims at subsystem boundaries**, plus a set of real renderer correctness defects.

| # | Gate | Verdict | One-line reason |
|---|---|---|---|
| 1 | Architectural integrity | **PARTIAL** | Clear profile/format ownership and explicit boundaries, but two independently evolved renderers, dead caches, and contradictory transport/format ownership. |
| 2 | Functional correctness | **FAIL** | Hidden tracks still render; FP16 adjustment layers fail; compound clips render blank on GPU; CPU/GPU disagree on effect order, text effects, adjustment masks and effect masks. |
| 3 | Playback reliability | **PARTIAL** | Real fences and tests, but no measured drop-rate or A/V sync against targets, plus confirmed preroll/ordering defects. |
| 4 | Cache reliability | **PARTIAL** | Validated, content-addressed, restart-safe core; key completeness, maintenance and indicator truthfulness are defective. |
| 5 | Performance | **PARTIAL** | Real measurements exist but are n=1-3, simple workloads, host-confounded; no controlled multilayer 1080p run for either profile; recorded preview gate already FAILs. |
| 6 | Media compatibility | **PARTIAL** | Broad real-fixture decode coverage and bounded errors; VFR, rotation, unknown duration, alpha and 16-bit transport gaps. |
| 7 | Export correctness | **PARTIAL** | Default H.264/AAC MP4 path is validated; sequence export is broken, audio duration/colour signalling are unvalidated, validation accepts wrong content. |
| 8 | User experience | **PARTIAL** | Monitor works but the indicator can lie, progress/failure is invisible, the In/Out bar is not mark-aligned, track controls do nothing. |

**Overall production readiness: FAIL.** Qualification requires every gate PASS; the result is one FAIL, six PARTIAL and one unproven performance gate.

---

## 1. Architecture and subsystem map

Seven planes over one project model:

```text
UI (Next.js/React, apps/editor-ui)
  └─ one write path: bridge/dispatch-facade.ts
Rust engine (rust/engine) ── sole writer in the shell: Store / reducer / undo
Desktop shell (apps/desktop/src-tauri) ── Tauri 2, 249 octavius_* commands, AppState
Export runtime (rust/export) ── snapshot → preflight → decode → evaluate
                                 → render-graph → GPU/CPU → encode → mux → validate → promote
```

### 1.1 Rendering lifecycle and owners

| Stage | Owner / code | Responsibility |
|---|---|---|
| Media acquisition | `rust/export/crates/decoder`, `apps/desktop/src-tauri/src/media_providers` | Probe, decode (GStreamer preview, FFmpeg export), stills, audio, per-clip cursors |
| Frame preparation | `ner-color`, `decoder/src/frame.rs`, `gpu/src/canonical.rs` | Canonical frame, descriptor, working FP16, colour metadata |
| Timeline evaluation | `rust/export/crates/evaluation`, `octavius-playback/src/scene` | Clip selection, effects, transitions, masks, keyframes, compositing |
| Rendering execution | `renderer`, `gpu` (wgpu/WGSL) + CPU renderer | Graph build, executor, shaders, textures, fallback |
| Preview delivery | `preview_loop`, `preview_pipeline`, `frame_stream`, `preview_surface`, `preview_scheduler` | Ring, generations, presentation, ORPV transport, readback tap |
| Pre-render / cache | `preview_render`, `octavius-preview-cache` | Chunk planning, bake, keys, storage, eviction, recovery, status |
| Playback / export | `octavius-playback`, `runtime` | Clock, audio session, transport; final encode/mux/validate |

The top level is coherent: one project model, one authoritative native writer in the shell, one typed rendering profile (AD-10/AD-16), and explicit RGBA8 delivery boundaries (AD-15). The contradictions are inside the rendering and delivery subgraphs (Section 4).

---

## 2. Subsystem findings

### 2.1 Media acquisition and decoder - Investigator A `[static]`

34 findings. **Strengths:** the format registry routes rather than gates; real fixture-backed decode tests exist for every writable format; missing/corrupt media produce typed errors; FFmpeg child execution and process-tree teardown are bounded; colour metadata is captured explicitly with assumptions recorded.

High-severity defects:

- **>8-bit GStreamer payload enters the RGBA8 transport.** `preview_format()` returns 16-bit for any source depth > 8 (`gstreamer_provider.rs:1676-1682`), while `VideoFrame` has no format field (`types.rs:11-25`) and the RGBA8 IPC send only `debug_assert`s length (`frame_stream.rs:487-491`). A 10-bit source fails in the default profile with a byte-count error. Independently found by B (B3).
- **Rotation is honored by FFmpeg/export but not by GStreamer/preview** (`gstreamer_provider.rs:1078-1103` vs FFmpeg autorotate) - portrait phone footage previews sideways.
- **Two decode stacks with different semantics** (GStreamer preview, FFmpeg export). GStreamer-as-authority remains `TQ-01 NOT ADOPTED`, so consolidation is not approved policy.
- **Unknown/zero duration silently serves frame 0 forever** (`ffmpeg.rs:630,688-693` tail clamp).
- **VFR is detected at import but no decoder honors it** - streaming assigns synthetic CFR PTS.
- **Audio decode is whole-file with no timeout/cancellation** on the export fallback (`audio_provider.rs:133-209`); unsupported sample formats are silently dropped.
- **Export can bypass a dead `nativePath` and open a different file** (`asset_store.rs:120-134` vs `:204-214`) while preview refuses the same clip.
- Stills: no EXIF orientation; alpha declared opaque; animated images decode frame 0 only.

Gate: **MEDIA COMPATIBILITY = PARTIAL**.

### 2.2 Frame pipeline, precision and colour - Investigator B `[static]`

23 findings. The contract itself is sound: `Rgba16` (integer u16) and `Rgba16Float` are distinct types (B14); `to_working` is idempotent so conversion happens once (B15); format is part of pool/readback identity (B16); source colour metadata survives separately (B17); RGBA8-compatible frames stay byte-identical (B18); quality mode fails explicitly rather than downgrading (B19).

Defects at the edges of the FP16 path:

- **B1/B11** (also C F-11): held-media VRAM budget assumes 4 B/px, undercounting FP16 by 2x.
- **B2** (also A F-20): stills with alpha are declared `Opaque`; `to_working` forces alpha 1.0, so transparent PNGs are opaque in quality mode but transparent in fast mode.
- **B3** (also A F-01): format is not part of transport identity.
- **B4/B5** (also C F-12, F P2): the FP16 preview cache is never populated - production inserts tag RGBA8 payloads under FP16 keys, so every insert is rejected as incompatible. Correctness is safe; the quality cache delivers nothing.
- **B6**: FP16 readback allocates a fresh full-size buffer per call instead of using the bounded readback ring.
- **B20**: 16-bit GStreamer range/transfer is unmeasured; the descriptor asserts Full.
- **B21/B22**: FP16 blend-mode parity and LUT bit-exactness are asserted, not pinned by tests.

Precision honesty: 10-bit is preserved through the qualified path; 12/16-bit is not (f16 spacing), and HDR highlights clip at the RGBA8 delivery boundary. This matches the documented "FP16 working precision is not high-bit-depth source preservation".

Gates: **FUNCTIONAL CORRECTNESS (precision) = PARTIAL**, **COLOUR = PARTIAL**.

### 2.3 Evaluation, render graph, GPU/CPU renderer - Investigator C `[static]`

31 findings. The graph model is clean (one evaluated frame per graph; single profile->format mapping; typed transition build errors), but the two renderers have diverged and the FP16 executor is incomplete.

- **F-01 Track `hidden`/`muted` never filter video clips** in native evaluation (preview or export). The fast path explicitly defers to the generic path, which does not implement it. This matches the lead's earlier repo-wide search and the user's report that the eye button does nothing.
- **F-02 FP16 cannot execute `Adjustment` nodes**: `__composite_accumulator` is materialized only in the RGBA8 executor (`core.rs:284-304,490-551`), never in `fp16.rs`.
- **F-03 Multiple adjustment layers share one stale accumulator** and run in `HashMap` order - one effect silently loses.
- **F-04 Compound/merged clips render transparent on GPU** while the capability registry claims support; CPU renders children.
- **F-05/F-06/F-07/F-08 CPU/GPU divergence**: effects after transform on GPU vs before on CPU; text-clip effects ignored by CPU; adjustment masks ignored by CPU; effect masks inside adjustments ignored by GPU.
- **F-14/F-15** dead `RenderGraphCache`/`TransitionCache` and a duplicate parallel compositor; **F-20** preview clip order nondeterministic; **F-21/F-22** the only parity CI gate does not compile and does not watch the executor.

Gates: **FUNCTIONAL CORRECTNESS (rendering) = FAIL**, **ARCHITECTURAL INTEGRITY = PARTIAL**.

### 2.4 Preview, playback, presentation - Investigator D `[static]`

19 findings plus strong KEEPs (one wire send site, bounded in-flight accounting, generation/revision fences, first-frame-never-dropped, lock-only readback).

- **D-01/D-10**: when the native surface activates, the WebView canvas (the only ORPV consumer) is unmounted (`scene/native-preview-surface.tsx:354-355`); texture-less and cache-hit frames cannot present natively, fall through (`delivery.rs:138-142`), and are dropped as `NotAttached`.
- **D-02**: present failure/skip never reconciles the UI activation state.
- **D-03**: the two-layer presentation identity check is tautological on the live path.
- **D-04**: "displaying" is recorded when the frame is *sent*, not uploaded; the ack then reports it as authoritative.
- **D-05/D-06**: the readback tap is the last *sent live* frame, not the presented one; it can be an empty GPU-only payload served as `rgba8`, and the still path never updates it. This fully explains the stale all-zero readback observed earlier.
- **D-07**: display order is publication order, not frame-time order - the monitor can jump backwards.
- **D-08**: preroll readiness races delivery and promotion's generation bump; Play can discard the frame it waited for.
- **D-12**: no worker supervision/restart; a panic leaves a frozen stage with no UI signal.
- **D-09**: the shared `[PRESENT]` throttle stamp conflates native and WebView sinks, so the 182 s interval in the recorded log cannot localize the stall.

Gates: **PLAYBACK RELIABILITY = PARTIAL**, **USER EXPERIENCE = PARTIAL**.

### 2.5 Cache, pre-rendering and indicators - Investigator E `[static]`

46 findings (18 FIX, 2 latent FIX, 8 CONSOLIDATE, 3 REMOVE, 8 UNVERIFIED). The durable core is good: canonical key serialization, commit only after ffprobe + SHA-256 + current-key re-check, restart persistence, crash reconciliation, pin leases, cancellation never commits partial chunks.

- **E-01**: the artifact cache profile hash omits `RenderingProfile` while the bake applies it (`profile.rs:106-126` vs `worker.rs:348-353`). Switching RGBA8<->FP16 can reuse artifacts baked under the other working precision.
- **E-02/E-03/E-04**: projection omits clip name (burn-ins), merged-clip interiors, and transition `reverse` - edits that change pixels but not the key.
- **E-13**: the bar paints whole chunks from the whole cache table, not the marks.
- **E-34**: the status map is append-only; after fps/profile changes old and new ranges coexist and totals double-count.
- **E-32/E-33**: disable->enable and clear/evict can leave the table identity stale while old green entries repaint.
- **E-16**: queue dedupe by `(sequence, frames)` silently drops a re-request after an edit.
- **E-23/E-24/E-25**: unlocked `index.json.tmp`, corrupt index is a fatal startup with no in-app recovery, no single-instance guard.
- **E-26/E-27/E-28**: quarantined artifacts never evicted; LRU access times never persisted; runtime artifact corruption is retried forever and never quarantined.
- **E-35**: idle status churn at ~5 Hz forever.
- **E-36/E-37**: `lastError`, progress, revision and failure reason are never displayed.

Gates: **CACHE RELIABILITY = PARTIAL**, **USER EXPERIENCE = PARTIAL**.

### 2.6 Export and end-to-end - Investigator F `[static]`

17 export findings + 7 preview boundary findings.

- **E1 Image-sequence export is structurally broken** in the Tauri path while the UI advertises PNG/EXR/DPX/JPEG/Targa.
- **E2** every encoder input is 8-bit RGBA; 10-bit codec defaults expand from 8-bit without warning (AD-15 accepted, enforcement absent).
- **E4** no audio-stream duration validation (historically 11.483 s audio for a 12 s export).
- **E5** colour signalling writes only `-color_range pc`, no matrix/primaries/transfer, and no measurement exists.
- **E6** acceleration/GPU/overwrite/bit-depth settings are accepted and ignored.
- **E7** encoder capability registry is empty in production while a disabled "Native H.264" UI remains.
- **E10** `total_frames` is trusted independently of the start/end window -> picture/sound desync risk.
- **E11** bake fallback writes a transparent placeholder and reports success when the real render fails.
- **E12** determinism flag never enabled in production.
- **E13** output artifact extension is always `.mp4`.
- **E14** post-mux validation decodes one frame and accepts any non-empty content - an all-black export passes.
- **E15** two different FP16->RGBA8 delivery conversions with no parity test.
- **E17** two export implementations coexist (`export_chain` unused in production).
- **P3** the FP16 bake likely fails its exact `w*h*4` size check (runtime confirmation needed).

Gate: **EXPORT CORRECTNESS = PARTIAL** (default path qualified only).

---

## 3. Confirmed defects with reproduction evidence

"Confirmed" = code path read and cited; `[spot]` = re-checked by the lead. None was runtime-reproduced during this audit unless marked `[session]`.

| Defect | Evidence | Corroboration | How to reproduce / verify |
|---|---|---|---|
| Track eye/mute does nothing to video preview | Evaluation iterates all clips; no track filter (`evaluation/src/lib.rs:113-123`, `clip_eval.rs:41,89,152-154`) | C F-01 + lead's earlier search | Hide V1, play: picture remains. Then check audio mute in export. |
| 16-bit GStreamer payload reaches RGBA8 consumers | `preview_format` Rgba16 (`:1676-1682`); no format field (`types.rs:11-25`); debug-only assert (`frame_stream.rs:487-491`) | A F-01, B B3 `[spot]` | 10-bit H.264 with GStreamer in Rgba8Fast: expect `LengthMismatch`/black. |
| FP16 adjustment layer fails | No `__composite_accumulator` in `fp16.rs`; only `core.rs:284-304,490-551` | C F-02 `[spot]` | Quality profile with one adjustment layer. |
| FP16 preview cache never stores | Inserts are `RgbaFrame::new` (RGBA8) under FP16 keys -> `Incompatible` (`preview_loop/render.rs:1442`, `frame_cache.rs:353-360`) | B B4, C F-12, F P2 | Quality playback, watch cache hit rate (expected 0). |
| Artifact cache ignores rendering profile | `profile.rs:106-126` has no profile; bake sets it (`worker.rs:348-353`) | E E-01 `[spot]` | Bake in RGBA8, switch to FP16, request same range: artifact can be reused. |
| Readback is not the presented frame | Tap written before send (`delivery.rs:337-342`); still path bypasses tap (`state/render.rs:694-737`); empty GPU payload served as rgba8 (`commands/preview.rs:632-649`) | D D-05/D-06, A F-33, F P1 `[session]` zeros observed while canvas showed video | Compare `octavius_preview_readback` with a CDP screenshot at the same instant. |
| Compound clip blank on GPU | Builder emits transparent solid for Merged (`builder.rs:1081-1094`); CPU renders children | C F-04 | Render a nested/compound clip in RGBA8 GPU and compare with CPU. |
| Effect order differs CPU vs GPU | GPU effects after transform (`builder.rs:676-686`); CPU effects on source (`clips.rs:323-362`) | C F-05 | Blur/vignette on a scaled clip, both backends. |
| Cold-start FP16 `t=0` still timeout | Still anchor 0 vs oldest buffered 40 ms; decision used anchor | This session `[session]`; fixed and the `t=0` render now completes | Re-open a project in FP16: previously every 5 s retry failed. |
| Header rows 11 px below lanes | Header viewport 13 px taller -> scroll clamped (headers 49.6 vs timeline 63.2) | This session `[session]` measured live | Scroll to bottom and compare header/lane tops. Fix committed, not yet verified in a rebuilt UI. |

---

## 4. Cross-subsystem integration defects

| Boundary | Verdict | Key evidence |
|---|---|---|
| Decoder -> CanonicalFrame | **PARTIAL** | 8-bit contract tested; >8-bit transport format-blind; GStreamer 16-bit range unmeasured; PTS approximate. |
| CanonicalFrame -> RenderGraph | **PARTIAL** | Precision validated against source bits; EO08 AC-9 preview/export agreement **not met**; 0-1 LSB only on tested kernels. |
| RenderGraph -> GPU executor | **PARTIAL** | 68 executor tests, 2 load-sensitive flakes; no FP16 pooling; adjustment accumulator missing; upload failures swallowed. |
| GPU executor -> PreviewRing | **PARTIAL (format FAIL)** | Generation/revision fences correct; no pixel-format field; 4 B/px stride assumed; FP16 not representable. |
| PreviewRing -> Monitor | **PARTIAL** | Stale fences before send; ORPV ack is upload, not scanout; identity predicate tautological; display order not time order. |
| Renderer -> preview cache | **PARTIAL** | Commit fenced and validated; quality-profile inserts refused; bake size mismatch likely. |
| Preview cache -> playback | **PASS (RGBA8) / PARTIAL (quality)** | Revision-stamped decode and exact cache compatibility; quality cache never populated. |
| Preview cache -> export | **UNVERIFIED** | No reuse exists at all; benefit unimplemented, compatibility risk absent by construction. |
| Timeline state -> render indicators | **PARTIAL** | Backend-driven and commit-gated, but can lag invalidation, overlaps, and cannot show progress/failure. |

The most dangerous cross-boundary defect is the **precision identity hole**: a 16-bit payload can cross the transport into an 8-bit consumer because format is not carried with the bytes (A F-01 + B B3), while the FP16 cache in the opposite direction refuses to store valid data (B B4). Both are the same missing invariant: *the consumer's requested precision must select/validate the delivered representation*, not the provider's source depth.

---

## 5. Performance bottleneck analysis

### 5.1 Existing measurements `[doc]`

| Measurement | Value | n / conditions | Sufficiency |
|---|---|---|---|
| 1080p30 300f H.264/AAC export | 91.3 s; `render_eval` 72.7 s (242.4 ms/f) | n=1, second run OOM | Insufficient |
| 720p30 150f simple | p50 15.6 s, p95 18.3 s; media_fetch 3.4-6.3 s | n=5 | Useful, simple only |
| 1080p30 300f | 34.1 / 30.7 s | n=2 | Insufficient |
| 720p60 repeated | p50 6.7 s, p95 14.3 s; WS 191-319 MB | n=10 one process | Bounded memory, not throughput |
| 720p120 TEPA baseline | 8.0-14.5 s; `render_eval` 43.9-86.7 ms/f | n=3, host variance | High variance |
| 720p120 instrumented | 5.69 s; 27.33 ms/f; media_fetch 1.04 s | n=1 | Insufficient |
| Full 697 s 1080p export | 1,112 s = 18.8 fps; byte-identical repeat | one project | Real workload, no percentile |
| Preview presentation | **8-11 fps** at 1280/720p vs 28 fps gate | recorded | **Gate FAIL** |

Session-measured, not in the repository `[session]`: multilayer 10-bit export `render_eval` 246 -> 181.6 ms/f with the persistent FFmpeg canonical stream and bit-identical output; single-clip FP16 wall p50 22.26 -> 10.58 s with the LUT fast path; FP16 editor session 318/552/744 frames presented, scrub 2 s -> 40 s in 1667 ms; preview bake ~25 s per 2 s chunk.

### 5.2 Bottleneck verdict

**The current bottleneck is not established by controlled measurement.** The historical 720p runs show media acquisition (`media_fetch` 3.4-6.3 s of 15.6 s) as a dominant cost, and the persistent-stream work was aimed there, but no post-change multilayer 1080p benchmark is recorded. The preview bake (~25 s per 60-frame chunk under load) and the preview presentation gate (8-11 fps) point at different stages (render+encode vs present), so they cannot be generalized into one bottleneck. Optimizing compositing before re-running the acquisition/render split would be guessing.

### 5.3 Required next measurements

Harness exists: `ner-runtime --example export_profile` with `OCTAVIUS_PROFILE_MULTILAYER`, `OCTAVIUS_PROFILE_RENDERING`, `OCTAVIUS_PROFILE_RUNS`.

- EPG-1: 1080p30 multilayer 300f, n>=5, both profiles, p50/p95 and all stage timers.
- EPG-2: FP16 vs RGBA8 at identical workload and host state.
- EPG-3: cold vs warm separated.
- EPG-4/5: 60 s real export; 4K peak memory.
- EPG-7: preview presentation re-measured against 24-28 fps.
- EPG-8: audio mix for a 1 h timeline with a late mark-in.

Record host free RAM, FFmpeg hash, GPU adapter and binary hash with every run.

---

## 6. User experience and rendering-status assessment

### 6.1 The four reported problems

1. **In/Out render bar shows more than the marks.** The bar is a cache-coverage map: it paints every chunk in the status table (including whole-sequence `missing` ghosts) at 2 s chunk granularity. In = `floor(ms*fps)`, Out = `floor(ms*fps)+1`, and the job bakes every intersecting chunk. A 10.010-12.020 s mark at 30 fps bakes and paints 10.0-14.0 s (~2x the marked span). 1 ms at a boundary changes a whole 2 s chunk. This is "correct cache semantics, wrong indicator semantics".
2. **Track header vs lane mismatch.** Measured live: every header row was 11 px below its lane because the header viewport is 13 px taller (no horizontal scrollbar) and starts 3 px higher, so it clamps at scrollTop 50 while the timeline reaches 63. A geometry-sync fix is committed (`e0e39ab8d`), but it is **not yet verified against a rebuilt UI bundle** - the running UI is served from a prebuilt bundle.
3. **Mute/hide not functional.** Confirmed for the eye button: the flags persist and map to the native snapshot, but no production evaluator reads them for video. Mute is honored in the exported audio mix, not proven in live preview.
4. **Rendering is too slow for a professional feel.** The evidence supports "too slow in the measured cases" (~25 s per 2 s preview chunk; 8-11 fps preview presentation; 18.8 fps on a 697 s export) but not a single proven cause. A Premiere/DaVinci-class feel requires the controlled measurements in Section 5 before optimization.

### 6.2 Indicator state model (summary)

- Five layers: durable store (L0) -> chunk status table at (revision, profile) (L1) -> append-only session status map (L2) -> status event (L3) -> UI (L4); the resolver (L5) is the actual authority.
- The bar reads **L2 only**. Consequences: green can survive clear/eviction/disable/profile changes; old chunk grids overlap new ones after fps changes; no revision check; no progress (`completedFrames` exists but is not drawn); no failure reason; `lastError` from rejected actions is never rendered.
- Ghost `missing` is painted for every planned chunk of the whole sequence, which is why the strip spans the whole timeline.

**Minimum indicator contract to implement:** the bar must display (a) the current marked range, (b) per-chunk durable state at the current revision/profile, (c) progress for active chunks, (d) a distinct failure state with reason, and (e) never a green segment the resolver would refuse. That requires L4 to read L1/L5 identity fields and a pruning/rebuild rule for L2.

---

## 7. Technology and engineering complexity assessment

Across the six reports there are roughly 150 findings; the distribution matters more than the count.

**KEEP (justified, retain).** Canonical frame contract and typed `Rgba16` vs `Rgba16Float`; idempotent working conversion; source colour metadata carried separately; profile->format single mapping; explicit preview/export RGBA8 boundaries; content-addressed cache key with canonical serialization; validated commit-only-if-current; bounded readback ring; generation/revision fences; one ORPV send site with sequence+sidecar atomic adjacency; bounded in-flight accounting; first-frame-never-dropped; pin leases; crash reconciliation; typed missing-media errors; bounded FFmpeg child execution.

**FIX (necessary, defective).** The dominant class, ~60+ items, including every P0 in Section 9.

**CONSOLIDATE (overlapping implementations/truths).** GStreamer vs FFmpeg decode semantics; `export_chain` vs runtime export; two FP16->RGBA8 conversion paths; two video projections; two status wire shapes; `PrefetchProvider` unwired; shared-device warm-up profile-blind; GStreamer vs FFmpeg unsupported-colour policy.

**REMOVE (proven dead).** `RenderGraphCache`/`TransitionCache` (unused), `renderer/src/parallel.rs` duplicate compositor, reference dumps in source, `ExpectedKeyMemo`, `resolve_cached`, unused `durationMs` prop, native H.264 remnants and empty crates, animated-image helper with no caller (or wire it).

**REPLACE (approach must change).** The format-blind `VideoFrame` transport should be replaced by a representation that carries format/descriptor identity - the enabling change for both the 16-bit consumer hole and FP16 cache correctness. The dual presentation consumer (native surface vs ORPV canvas mounted exclusively) needs one authoritative presentation path; register R-11 is only PROPOSED, so this is an audit recommendation, not policy.

**UNVERIFIED (no decision).** Track solo/effects in the cache key; temporal footprint; non-content-addressed asset fingerprints; HDR tone mapping; live audio mute; CPU vs GPU media-failure parity; CPU transition layer semantics; FP16 transition target sizing; loop A/V discontinuity; shader-layout tests.

No removal or replacement is authorized by this audit. Adopted third-party components (FilmCraft-derived code, RNNoise, cpal) are out of scope for deletion and must keep their attribution.

---

## 8. Production-readiness qualification matrix

| Gate | Verdict | Passing evidence | Blocking evidence |
|---|---|---|---|
| Architectural integrity | **PARTIAL** | One typed profile drives format/alpha/colour; explicit boundaries; canonical GPU frame with device-generation validation; bounded pools/readback; typed transition errors | CPU/GPU divergence with no shared oracle; dead caches and duplicate compositor; capability registry claims unsupported merged clips; CI parity gate broken |
| Functional correctness | **FAIL** | Default RGBA8 single-clip/single-adjustment path well tested; 27 blend modes implemented in both shaders; transitions unit-tested | Hidden tracks render; FP16 adjustment fails; multi-adjustment nondeterminism; merged clips blank; four CPU/GPU divergence classes |
| Playback reliability | **PARTIAL** | Real fences and unit coverage (72+50+20+13); a session presented 627 frames with no underruns; H1 regression test | Drop-rate and A/V sync targets unmeasured; preroll race; no worker restart; backward display order; false validity |
| Cache reliability | **PARTIAL** | Validated commit; restart persistence; stale refusal; targeted regen; channel-A identity; crash reconcile | Key completeness (profile/name/merged/reverse); append-only indicators; index concurrency; corrupt-index lockout; no single instance; quarantine/LRU dead |
| Performance | **PARTIAL** | Several real measurements; export harness exists; preview presentation measured | No controlled multilayer 1080p run for either profile; no 4K memory; A/V drift, export PSNR, determinism gate missing; preview presentation 8-11 fps vs 28 |
| Media compatibility | **PARTIAL** | Fixture-backed decode for every writable format; typed missing/corrupt; bounded children; explicit colour metadata | 16-bit into RGBA8 transport; VFR ignored; rotation mismatch; unknown duration -> frame 0; still alpha; dead nativePath bypass; unbounded audio decode |
| Export correctness | **PARTIAL** | Default H.264/AAC MP4 path validated (ffprobe, duration, frame count, one decoded frame); deterministic repeats observed | Sequence export broken; audio duration unvalidated; colour signalling unmeasured; settings silently ignored; validation accepts wrong content; 10-bit-from-8-bit defaults |
| User experience | **PARTIAL** | Bar exists, colour contract tested, live events; monitor paints; first frame never dropped | Indicator can lie/overlap/span whole sequence; no progress/failure; In/Out not represented; track controls inert; readback wrong; fallback can go black |

---

## 9. Prioritised implementation plan

Ordered by dependency, then severity. Each item names its validator.

### P0 - wrong pixels, data loss, or user-visible falsehood

1. **Carry representation identity through the transport** (`VideoFrame` format/descriptor or equivalent). Validator: 10-bit source through both profiles; RGBA8 byte-identical tests; release-mode length enforcement. Unblocks 2 and 3.
2. **Select 16-bit delivery by consumer request, not source depth.** Validator: 10-bit H.264 in `Rgba8Fast` renders (explicit 8-bit conversion), `Rgba16FloatQuality` renders 16-bit; no `LengthMismatch`.
3. **Make the FP16 preview cache actually store/serve** (tag payloads with their real format; format-check the delivery path). Validator: quality playback cache hit > 0 with pixel equality; RGBA8<->FP16 mismatch still a hard miss (AD-14).
4. **Honor track `hidden`/`muted` in evaluation for video and audio, preview and export.** Validator: hide V1 -> monitor black; mute A1 -> silence; export parity; TS snapshot keeps track order.
5. **Fix FP16 `Adjustment`** (materialize the accumulator) **and make multiple adjustments deterministic** (ordered chain, unique accumulator). Validator: one and two adjustment layers, FP16 vs CPU parity.
6. **Render merged/compound clips on GPU** or fail explicitly and stop claiming support. Validator: nested clip GPU vs CPU parity; capability registry agrees.
7. **One compositing order for CPU and GPU** (effects before/after transform, text effects, adjustment masks, effect masks). Validator: four parity cases, each with a visible effect on a transformed clip.
8. **Still alpha honesty** (declare alpha for image sources; preserve in FP16). Validator: transparent PNG identical alpha in both profiles.
9. **Fix byte accounting** for FP16 held media and ring retained bytes. Validator: budget unit test at 8 B/px.
10. **Readback contract**: never publish an unpaintable frame as real pixels; report pixel presence/format; update on stills or rename to "last live". Validator: readback vs presented screenshot in native, paused-still and playback modes.

### P1 - reliability and truthfulness

11. Native-surface fallback: keep a real ORPV consumer or make fallback impossible; reconcile activation on present failure. Validator: force present skip/error with fast-path frames; monitor must still paint.
12. Presentation identity: remove the tautology, record "displaying" at upload ack, enforce temporal monotonicity. Validator: unit tests that construct expected and candidate independently; backward-publication test.
13. Preroll race and worker supervision (restart or surface death). Validator: interleaving test; forced panic test.
14. Cache key completeness: rendering profile, clip name, merged interiors, transition reverse. Validator: A/B bake per field, decoded frame equality.
15. Indicator truthfulness: prune/rebuild the status map on identity changes; clip the bar to marks; show progress and failure reason. Validator: state-machine tests for stale/disable-enable/clear/overlap, plus mark arithmetic.
16. Cache maintenance: quarantine on decode failure, persisted LRU, evictable quarantines, single-instance lock, corrupt-index recovery, queue dedupe including the content key. Validator: crash/corruption/eviction integration tests.
17. Media: rotation in GStreamer, VFR handling, unknown duration no longer clamped to frame 0, bounded audio decode, export nativePath refusal parity, EXIF orientation, animated-image policy. Validator: one fixture per case.
18. Export: fix or remove sequence export UI; validate audio duration; emit full colour tags or measure the actual matrix; enforce settings that are exposed; validate more than one non-empty frame; gate determinism.

### P2 - performance (measure first, then optimize)

19. Run EPG-1..8 on a controlled host state, both profiles, n>=5, cold/warm separated, all stage timers and peak memory recorded. No optimization before this.
20. Optimize only the measured dominant stage. Known candidates with static evidence: FP16 no texture pooling (C F-10), FP16 readback per-call buffer (B B6), profile-blind warm-up (C F-31), per-frame graph rebuild (C 1.4), 16-bit queue churn.
21. Re-run the same benchmark and record before/after in the repository.

### P3 - consolidation, removal, documentation

22. Remove dead caches/compositor/reference dumps/memo/resolve_cached/unused prop and stale native-H.264 UI **after** a call-site proof (all are already call-site-proven dead in the reports).
23. Decide `export_chain` vs runtime export (CONSOLIDATE) with evidence; do not delete adopted third-party code.
24. Repair the CI parity gate and path filters; add a TS/Rust full-suite gate decision.
25. Update stale plan/README statements (Out rounding, `max_edge`, surface line numbers, native-surface description).

---

## 10. Unresolved risks and unsupported capabilities

### Unsupported or unproven capabilities

- HDR PQ/HLG tone mapping at delivery; 12/16-bit source preservation (documented FP16 limit).
- VFR correctness; rotated-media preview; image sequences; animated images; EXIF orientation.
- >8-bit GStreamer media in the default RGBA8 profile (currently rejected/mismatched).
- FP16 preview cache reuse; Compare View in FP16; FP16 transition coverage beyond 7 kinds; FP16 adjustment layers.
- Merged/compound clips on GPU; multiple adjustment layers.
- Image-sequence export in the desktop app; 10-bit final delivery; audio bit depth beyond 16-bit; acceleration/GPU/overwrite settings.
- Preview cache reuse by export (not implemented).
- Track hide for video; live-preview audio mute (unverified).
- Worker restart/recovery; cooperative shutdown during render.
- Preview/export pixel parity (EO08 AC-9 explicitly not met); A/V sync measurement; 4K export memory; sustained long-session memory.

### Unresolved risks needing runtime proof

- Whether the transport-format hole actually manifests as black (vs an out-of-band 8-bit path) for each codec.
- 16-bit GStreamer range/transfer correctness; if wrong, every 10-bit preview is colour-shifted.
- FP16 blend-mode and transition parity against the RGBA8/CPU reference.
- The >2-frame still start-offset loop (the 2-frame clamp fix is bounded; larger offsets still reposition until timeout).
- Whether track hidden/mute affects live audio.
- Index corruption under concurrent clear+bake; two-instance launchability.
- Backward frame jumps, preroll loss and the 182 s PRESENT gap at runtime.
- Audible A/V bias from consumed-audio clock vs device latency; loop discontinuity.
- Determinism across processes/thread counts and whether `-threads 1` is required.
- True peak/limiter and master audio ceiling behaviour on long timelines.

**What would change the overall verdict:** fixing the P0 set and re-running the eight gates with the validators above. The single highest-leverage architectural change is carrying representation identity through the transport; the single highest-leverage process change is defining and enforcing the performance and parity gates before claiming professional readiness.

---

## Appendix A - Investigator sign-off

| Investigator | Workstream | Proposed gate(s) | Headline |
|---|---|---|---|
| A | Media and decoder | Media compatibility **PARTIAL** | Broad real-format coverage and bounded failures; VFR/rotation/unknown-duration/16-bit-transport/audio-memory gaps. |
| B | Frame pipeline and precision | Functional correctness (precision) **PARTIAL**; Colour **PARTIAL** | Canonical contract sound; 10-bit preserved through the qualified path, 12/16-bit not; FP16 cache inert; transport format hole. |
| C | Evaluation, graph and renderer | Functional correctness (rendering) **FAIL**; Architectural integrity **PARTIAL** | Two diverged renderers, incomplete FP16 executor, track flags unread, merged clips blank. |
| D | Preview, playback and presentation | Playback reliability **PARTIAL**; User experience **PARTIAL** | Real fences and tests; native-surface fallback has no consumer, validity recorded too early, display order not time order. |
| E | Cache, pre-render and indicators | Cache reliability **PARTIAL**; User experience **PARTIAL** | Durable validated core; key-completeness, maintenance and indicator-truthfulness defects. |
| F | Export and end-to-end | Export correctness **PARTIAL**; Performance **not qualified** | Default MP4 path validated; sequence export broken; colour/audio/determinism unvalidated; performance evidence fragmented. |

## Appendix B - Evidence basis

- Six investigator reports produced read-only from the working tree at `e0e39ab8d`; each cites file:line evidence and classifies findings KEEP/FIX/CONSOLIDATE/REPLACE/REMOVE/UNVERIFIED.
- Engineering-control documents consulted: `PROJECT_MASTER_CONTEXT.md`, `CURRENT_PROJECT_STATE.md`, `ENGINEERING_DECISION_REGISTER.md` (AD-10..AD-16 binding; R/TQ/D entries PROPOSED and not treated as policy), `KNOWN_ISSUES_AND_BLOCKERS.md`, `MASTER_EXECUTION_ROADMAP.md`.
- Existing audit evidence reused: `docs/quality-audit/`, `docs/architecture-replacement-audit/`, `docs/build-performance-audit/`, `Readme.md`.
- Session runtime evidence reused where labeled `[session]`; it is not stored in the repository and cannot be independently re-derived from this document alone.
- No test, build, benchmark or media run was executed as part of this audit.

**VERDICT: FAIL - production readiness not established (functional correctness gate FAIL; six gates PARTIAL; performance unproven for production workloads).**
