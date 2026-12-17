# OCTAVIUS QUALITY TEST MATRIX

Subsystem → test scenario → expected output → measurement → pass/fail criteria.

**Status legend:** `RUNNABLE NOW` (existing code/test infrastructure) · `NEEDS FIXTURE` (generated media/audio needed) · `NEEDS MODEL` (ONNX checkpoint) · `NEEDS HARDWARE` (GPU/audio device) · `MANUAL` (human/visual/screen-reader).

No row in this matrix was executed during this investigation; the matrix defines how each finding from `OCTAVIUS_PROFESSIONAL_QUALITY_AUDIT.md` becomes verifiable.

---

## 1. Typography and text rendering

| ID | Scenario | Expected output | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-TXT-01 | Render "Hello" with Inter 400/500/600/700 from one variable file | Four visually distinct weights matching static references | Glyph outline diff / stroke thickness | Each weight distinct; Δ ≤ 1 px from static reference | RUNNABLE NOW |
| QT-TXT-02 | Render "क्षत्रिय" with only Inter loaded | Conjuncts joined using a Devanagari fallback | Visual + glyph count | No `.notdef`; conjunct correct | NEEDS FIXTURE |
| QT-TXT-03 | Mixed "Hello क्षत्रिय world" | All scripts correct, no missing glyphs, sensible advances | Visual + bbox | 0 `.notdef`; word bbox = glyph bbox ± 0.01 px | NEEDS FIXTURE |
| QT-TXT-04 | Letter spacing 2 px, word spacing 8 px | Advances increase exactly | Advance delta | Exact expected delta | RUNNABLE NOW |
| T-05 | Font without italic face, italic requested | Synthetic shear applied (or explicit route) | Shear angle | 0.30 shear present, not silently ignored | RUNNABLE NOW |
| QT-TXT-06 | Word with kerning pair ("AV") | Painted advance equals measured advance | Advance | |paint − measure| ≤ 0.01 px | RUNNABLE NOW |
| QT-TXT-07 | Multiline caption at 600 px box | Wrap matches box; no clipping | Line box extents | No glyph outside box | RUNNABLE NOW |
| QT-TXT-08 | Long single-line caption with no width | Wrapped or clipped correctly, not cut at both edges | Visual | No edge clipping | RUNNABLE NOW |
| QT-TXT-09 | Underline across two words | Continuous line or documented per-word behavior | Visual | Matches specification | RUNNABLE NOW |
| QT-TXT-10 | Outline width 4 px | Visible outer ring matches legacy semantics | Pixel ring width | Ring = legacy ring ± 1 px | RUNNABLE NOW |
| QT-TXT-11 | Glow + shadow + gradient stack | Effect order and falloff match legacy within tolerance | PSNR vs legacy | ≥ 35 dB (documented differences allowed) | RUNNABLE NOW |
| QT-TXT-12 | Container scale/rotate animation | Words move with container | Position at frame N | Position delta ≤ 0.5 px vs authored transform | RUNNABLE NOW |
| QT-TXT-13 | Paused preview vs exported frame of the same text | Identical | PSNR | ≥ 40 dB | NEEDS HARDWARE |

## 2. Video decoding and ingestion

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-DEC-01 | Decode 1080p30 H.264 at 100 random seeks | Frame-accurate output | PSNR vs FFmpeg reference | ≥ 50 dB each; no wrong frame | NEEDS FIXTURE |
| QT-DEC-02 | Seek latency | < 100 ms to displayed frame | Timestamps | p95 < 100 ms | NEEDS HARDWARE |
| QT-DEC-03 | VFR source | Correct per-frame timestamps | Frame pts vs ffprobe | No repeated/skipped frames | NEEDS FIXTURE |
| QT-DEC-04 | Interlaced source | Documented handling (deinterlace or explicit rejection) | Visual | No field tearing | NEEDS FIXTURE |
| QT-DEC-05 | 10-bit / HDR PQ source | Correctly detected and colour-managed | ΔE per patch | ΔE ≤ 3 after R-P1-02 | NEEDS FIXTURE |
| QT-DEC-06 | Corrupt/truncated file | Explicit error, no silent black | Error surfaced | Named error | RUNNABLE NOW |
| QT-DEC-07 | Export decode throughput (FFmpeg CLI vs GStreamer pilot) | Identical frames; faster | Wall time, PSNR | PSNR ≥ 60 and ≥ 2× faster | NEEDS FIXTURE |
| QT-DEC-08 | Hardware decode on/off | Identical output | PSNR | ≥ 50 dB | NEEDS HARDWARE |

## 3. Audio engine

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-AUD-01 | 8 full-scale tones summed, 100 % master | No clipped delivered samples | Decoded sample peak / true peak | ≤ -1 dBTP after R-P0-05 | RUNNABLE NOW |
| QT-AUD-02 | Master volume 400 % | Limiter holds ceiling | True peak | ≤ -1 dBTP | RUNNABLE NOW |
| QT-AUD-03 | 44.1 → 48 kHz sine sweep | Low alias/THD | THD+N, alias FFT | Aliasing < -90 dB; THD+N professional threshold | RUNNABLE NOW |
| QT-AUD-04 | Preview session vs offline mixer, same project | Identical audio | Null residual | < -60 dBFS | NEEDS HARDWARE |
| QT-AUD-05 | Fade in/out, automation bezier | Matches curve exactly | Sample comparison | Exact per curve definition | RUNNABLE NOW |
| QT-AUD-06 | Loudness of -20 dBFS stereo tone | ≈ -20 LUFS | Integrated LUFS | ± 0.1 LU | RUNNABLE NOW |
| QT-AUD-07 | True peak inter-sample overshoot | Detected above sample peak | dBTP vs dBFS | dBTP > dBFS | RUNNABLE NOW |
| QT-AUD-08 | 60 s audio-video sync | No drift | Click/flash offset | < 1 sample drift in export | NEEDS FIXTURE |

## 4. Colour management and grading

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-COL-01 | Identity grade | Bit-exact input | Byte compare | 0 difference | RUNNABLE NOW |
| QT-COL-02 | Reference colour patches through BT.709→XYZ→709 | Round-trip ΔE ~ 0 | ΔE2000 | ≤ 0.5 | RUNNABLE NOW |
| QT-COL-03 | BT.2020/PQ source to SDR Rec.709 | Correct tone map, no hue shift | ΔE per patch | ≤ 3 | NEEDS FIXTURE |
| QT-COL-04 | Exposure +1 stop in linear | Exactly 2× light | Relative luminance | 2.0 ± 0.02× | RUNNABLE NOW |
| QT-COL-05 | Brightness/contrast/curves on gradient | Smooth, monotonic | Banding count, histogram | No banding; monotonic | RUNNABLE NOW |
| QT-COL-06 | White balance temperature shift | Neutral grey stays neutral at 6500 K | RGB balance | Δ ≤ 1 code value | RUNNABLE NOW |
| QT-COL-07 | 3D LUT identity | Unchanged image | Max channel delta | 0 | RUNNABLE NOW |
| QT-COL-08 | Export vs preview grade | Consistent | PSNR | ≥ 40 dB | NEEDS HARDWARE |
| QT-COL-09 | sRGB vs BT.709 transfer | Different and correct | Known value table | Matches reference | RUNNABLE NOW |

## 5. GPU effects engine

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-FX-01 | Every registered effect on GPU | Renders, no validation error | naga validation + output image | 100 % of kinds | RUNNABLE NOW |
| QT-FX-02 | Every registered effect on CPU | Renders or blocked at preflight | Preflight report | No "Preflight bug" reachable | RUNNABLE NOW |
| QT-FX-03 | GPU vs CPU output for the same effect | Same algorithm | PSNR | ≥ 35 dB (documented intent) | NEEDS HARDWARE |
| QT-FX-04 | Stack 10 effects | No overflow/clipping beyond source range | Histogram, NaN check | No NaN; ΔE ≤ 2 vs float reference | RUNNABLE NOW |
| QT-FX-05 | Blur radius 5 vs 100 | Cost constant, quality acceptable | Time, PSNR vs true Gaussian | σ error within documented bound | RUNNABLE NOW |
| QT-FX-06 | Effect at keyframed parameters | Parameter follows curve | Sample values | Matches curve exactly | RUNNABLE NOW |
| QT-FX-07 | Effect ordering A→B vs B→A | Different, deterministic results | Image hash | Deterministic across runs | RUNNABLE NOW |
| QT-FX-08 | Alpha edge composite | No halo / dark fringe | Edge analysis | No fringe beyond 1 code value | RUNNABLE NOW |

## 6. Transitions and temporal processing

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-TR-01 | All 96 supported kinds render | No unsupported-kind failure | Render each at t=0/0.5/1 | 100 % success | RUNNABLE NOW |
| QT-TR-02 | Unsupported kind in export | Rejected in preflight, named | Error text | Contains id and kind; no output file | RUNNABLE NOW |
| QT-TR-03 | Cross-dissolve at 50 % | Linear average | Pixel compare | Exact expected blend | RUNNABLE NOW |
| QT-TR-04 | Transition progress at frame boundaries | No jump/duplicate | Frame sequence | Monotonic, endpoints exact | RUNNABLE NOW |
| QT-TR-05 | Easing curve applied | Matches curve | Sample compare | Exact | RUNNABLE NOW |
| QT-TR-06 | Audio crossfade during transition | Equal-power or defined curve | Sum energy | Matches specification | RUNNABLE NOW |
| QT-TR-07 | Preview vs export transition | Same algorithm | PSNR | ≥ 40 dB | NEEDS HARDWARE |

## 7. Masking and rotoscoping

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-MSK-01 | Point prompt on a static object | Correct mask | IoU vs hand mask | ≥ 0.90 | NEEDS MODEL |
| QT-MSK-02 | Negative point | Region excluded | IoU | Improves vs no negative | NEEDS MODEL |
| QT-MSK-03 | Box prompt | Object bounded | IoU | ≥ 0.90 | NEEDS MODEL |
| QT-MSK-04 | 120-frame propagation of a moving object | Stable mask | Mean IoU, per-frame area delta | IoU ≥ 0.90; flicker < 1 % | NEEDS MODEL |
| QT-MSK-05 | Occlusion | State reports Occluded/Lost honestly | State sequence | No confident wrong mask | NEEDS MODEL |
| QT-MSK-06 | No checkpoint present | Clear error or documented analytical fallback | Behaviour | No silent fake neural output | RUNNABLE NOW |
| QT-MSK-07 | Feather/dilate/erode | SDF-accurate | Boundary distance | Expected ± 1 px | RUNNABLE NOW |
| QT-MSK-08 | Export consumes staged matte | Mask present in output | Visual | Applied, not ignored | NEEDS MODEL |
| QT-MSK-09 | DirectML vs CPU inference | Same mask | IoU | ≥ 0.99 agreement | NEEDS HARDWARE |

## 8. Compositing and layers

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-CMP-01 | Each blend mode vs W3C reference | Correct | ΔE | ≤ 1 | RUNNABLE NOW |
| QT-CMP-02 | Normal blend 50 % opacity | Linear-light source-over | Pixel compare | Exact formula | RUNNABLE NOW |
| QT-CMP-03 | 20 stacked semi-transparent layers | No visible banding | Band count | No banding above 1 code value | RUNNABLE NOW |
| QT-CMP-04 | Transform rotate 45°, scale 2× | Acceptable resampling | Aliasing metric | Defined threshold | RUNNABLE NOW |
| QT-CMP-05 | Anchor point correctness | Rotation about anchor | Geometry compare | ≤ 0.5 px error | RUNNABLE NOW |
| QT-CMP-06 | Alpha edge over checkerboard | No dark halo | Fringe analysis | ≤ 1 code value | RUNNABLE NOW |
| QT-CMP-07 | GPU vs CPU composite | Same result | PSNR | ≥ 40 dB | NEEDS HARDWARE |
| QT-CMP-08 | Z-order and order-rank | Correct stacking | Visual | Exact ordering | RUNNABLE NOW |

## 9. Timeline and keyframe evaluation

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-TL-01 | 120-step undo/redo on 20k clips | Byte-identical project | Serialized hash | Exact | RUNNABLE NOW |
| QT-TL-02 | History memory ceiling | ≤ 64 MiB accounted | Allocator accounting | ≤ 64 MiB | RUNNABLE NOW |
| QT-TL-03 | Split/trim/ripple/linked edits | Invariants hold | Project state assertions | Existing suite passes | RUNNABLE NOW |
| QT-TL-04 | Keyframe bezier with handles | Exact curve value | Sample compare | Exact | RUNNABLE NOW |
| QT-TL-05 | Typed keyframe (colour, path) | Typed sampling, no coercion | Values | Exact typed result | RUNNABLE NOW |
| QT-TL-06 | Unsupported typed domain | Explicit error, never default | Error variant | `TypedSampleError` | RUNNABLE NOW |
| QT-TL-07 | 23.976/29.97/59.94 fps frame timestamps | Exact rational, no accumulation | Computed vs closed-form | Exact integer ms at frame N | RUNNABLE NOW |
| QT-TL-08 | Mark-in export | Output starts at mark-in content | Visual/time compare | Exact | RUNNABLE NOW |
| QT-TL-09 | Locked track rejects edits | No mutation | State hash | Unchanged | RUNNABLE NOW |
| QT-TL-10 | TS reducer vs Rust reducer on command corpus | Same result | Project diff | Identical | RUNNABLE NOW |

## 10. Captions and subtitles

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-CAP-01 | English speech 10 min | Accurate transcript | WER | < 12 % | NEEDS FIXTURE |
| QT-CAP-02 | Hindi speech 10 min | Accurate Devanagari | WER/CER | Target defined after baseline | NEEDS FIXTURE |
| QT-CAP-03 | Hinglish speech | Correct script/language handling | Language decision + WER | No forced-English misclassification | NEEDS FIXTURE |
| QT-CAP-04 | Word boundary accuracy | Aligned words accurate | MAE vs human timing | < 100 ms | NEEDS FIXTURE |
| QT-CAP-05 | Repeated word ("very very good") | Evidence binds to correct occurrence | Timestamps | Monotonic, correct | NEEDS FIXTURE |
| QT-CAP-006 | Caption layout long line | No clipping | Visual | No edge clipping | RUNNABLE NOW |
| QT-CAP-07 | Power-word highlight | Deterministic, ≥ 1 per segment | Rule assertions | Deterministic | RUNNABLE NOW |
| QT-CAP-08 | Caption timing after clip trim/speed | Mapped correctly | Timeline positions | Exact mapping | RUNNABLE NOW |
| QT-CAP-09 | Devanagari caption render | Correct conjuncts | Visual | No `.notdef` | NEEDS FIXTURE |
| QT-CAP-10 | Export captions present | Burned into output | Frame check | Present on every caption frame | NEEDS FIXTURE |

## 11. Export, encoding, muxing

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-EXP-01 | Video + effect + caption + transition + audio | All present | Frame/audio inspection | Every element present | NEEDS FIXTURE |
| QT-EXP-02 | 60 s 1080p30 project | Frame-exact duration | ffprobe | Exactly 1800 frames; A/V duration equal | NEEDS FIXTURE |
| QT-EXP-03 | Mark-in/out bounded export | Exact range, exact length | ffprobe + visual | Exact | RUNNABLE NOW |
| QT-EXP-04 | Missing in-range source | Export blocked, named | Error text | No output file | RUNNABLE NOW |
| QT-EXP-05 | Cancel mid-export | No output, previous output intact | Filesystem | Temp removed; destination unchanged | RUNNABLE NOW |
| QT-EXP-06 | Crash mid-export | No corrupt destination | Filesystem | Destination intact | NEEDS HARDWARE |
| QT-EXP-07 | Audio-only clip failure | Export fails | Error | Named failure | RUNNABLE NOW |
| QT-EXP-08 | Zero audio frames with audio clips | Export fails | Error | Explicit error | RUNNABLE NOW |
| QT-EXP-09 | H.264/AAC MP4 | Playable everywhere | ffprobe + playback | Valid | RUNNABLE NOW |
| QT-EXP-10 | ProRes 4444 MOV with alpha | Valid alpha | ffprobe + alpha check | Correct | RUNNABLE NOW |
| QT-EXP-11 | 10-bit HEVC profile | Declared 10-bit with correct metadata | ffprobe | Profile and pix_fmt correct | RUNNABLE NOW |
| QT-EXP-12 | Two identical runs | Deterministic output | Hash (with same encoder settings) | Identical or documented variance | NEEDS FIXTURE |
| QT-EXP-13 | Export throughput at 1080p | Near realtime | Wall time | Target defined on reference hardware | NEEDS HARDWARE |
| QT-EXP-14 | Peak memory during 4K export | Bounded | RSS | Under configured budget | NEEDS HARDWARE |
| QT-EXP-15 | Colour metadata written | Range/primaries/transfer correct | ffprobe | Correct | RUNNABLE NOW |

## 12. Media assets and caching

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-AST-01 | Import same bytes twice | One content-addressed asset | Registry count | 1 | RUNNABLE NOW |
| QT-AST-02 | Unknown metadata | Stays unknown, never fabricated | DTO fields | `None`/0 as documented | RUNNABLE NOW |
| QT-AST-03 | Cache invalidation on project change | New key, old entry not served | Cache stats | Miss for changed deps | RUNNABLE NOW |
| QT-AST-04 | Preview cache eviction | Stays under capacity | Bytes | ≤ capacity | RUNNABLE NOW |
| QT-AST-05 | Thumbnail extraction for mp4/png/wav | Valid thumbnail | Image decode | Non-blank, correct aspect | RUNNABLE NOW |
| QT-AST-06 | Waveform peaks | Correct min/max envelope | Compare to PCM | Exact per bucket | RUNNABLE NOW |
| QT-AST-07 | Relink moved asset | Resolves or explicit error | Behaviour | No silent black | RUNNABLE NOW |
| QT-AST-08 | Proxy switch | Preview uses proxy, export original | File trace | Export never uses proxy | NEEDS FIXTURE |

## 13. Playback and preview

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-PB-01 | Play 60 s 1080p30 | No drift, < 1 % drops | Frame counters | Drop ≤ 1 % | NEEDS HARDWARE |
| QT-PB-02 | A/V sync over 60 s | Stable | Click/flash offset | < 33 ms | NEEDS HARDWARE |
| QT-PB-03 | Seek storm (100 random seeks) | Latest wins, no stale frame | Displayed frame identity | Always the requested frame | NEEDS HARDWARE |
| QT-PB-04 | Pause at frame N | Full-resolution still | Image | Full quality | NEEDS HARDWARE |
| QT-PB-05 | Preroll promotion | Play starts on the armed frame | Frame identity | Exact | NEEDS HARDWARE |
| QT-PB-06 | Loop wrap | No duplicate/skip at boundary | Frame sequence | Exact | NEEDS HARDWARE |
| QT-PB-07 | WebGPU absent | WebGL2 fallback paints | Capability forced | Identical image | NEEDS HARDWARE |
| QT-PB-08 | Transport at 2× rate | Correct time mapping | Timestamps | Exact | RUNNABLE NOW |

## 14. Project, persistence, history, VCS

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-PRJ-01 | Save/load round trip | Byte-identical project | Hash | Exact | RUNNABLE NOW |
| QT-PRJ-02 | Newer schema file | Rejected with clear error | Error | `TooNew` | RUNNABLE NOW |
| QT-PRJ-03 | Corrupt file | Rejected/repaired explicitly | Error | No silent data loss | RUNNABLE NOW |
| QT-PRJ-04 | Power-loss-style atomic write | Old or new complete file | Filesystem simulation | Never half | RUNNABLE NOW |
| QT-PRJ-05 | Autosave rotation | Bounded versions | File count | ≤ configured | RUNNABLE NOW |
| QT-PRJ-06 | Recovery candidate outside root | Rejected | Error | Rejected | RUNNABLE NOW |
| QT-PRJ-07 | VCS commit/branch/restore | Exact restore | Project hash | Exact | RUNNABLE NOW |
| QT-PRJ-08 | Ambiguous merge base | Rejected | Error | Fail closed | RUNNABLE NOW |
| QT-PRJ-09 | Unrelated histories | Rejected | Error | Fail closed | RUNNABLE NOW |
| QT-PRJ-10 | Combine with stale HEAD | Rejected | Error | `WouldBlock` surfaced to UI | RUNNABLE NOW |
| QT-PRJ-11 | Combine conflicts defaulted | Must require explicit resolution | UI behaviour | No silent "ours" | RUNNABLE NOW |
| QT-PRJ-12 | Historical preview | Live store untouched | Store hash before/after | Identical | RUNNABLE NOW |
| QT-PRJ-13 | Crash during VCS transaction | Recovery | Kill process; reopen | Consistent repository | RUNNABLE NOW |
| QT-PRJ-14 | Migration from older schema | Loads | Fixture project | Correct content | NEEDS FIXTURE |

## 15. Reliability, recovery, errors

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-REL-01 | Forced OOM in audio decode | Typed error, no abort | Process behaviour | No crash/abort | RUNNABLE NOW |
| QT-REL-02 | GPU device lost | CPU fallback, user-visible | Behaviour | Continues, logged | NEEDS HARDWARE |
| QT-REL-03 | Cancellation at every stage | Clean abort, no temp leak | Filesystem | No leftovers | RUNNABLE NOW |
| QT-REL-04 | 4-hour session | No leak/deadlock | RSS, hang detector | Growth < 5 % | NEEDS HARDWARE |
| QT-REL-05 | Concurrent save while export | No corruption | Project + output hashes | Both valid | NEEDS HARDWARE |

## 16. Application infrastructure and IPC

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-INF-01 | Every registered command has a handler | No missing command | IPC boundary test | All resolve | RUNNABLE NOW |
| QT-INF-02 | Command DTO round trip | Typed, no lossy field | Serde round trip | Exact | RUNNABLE NOW |
| QT-INF-03 | Path traversal attempt | Rejected | Error | Rejected | RUNNABLE NOW |
| QT-INF-04 | Junction escape | Rejected | Error | Rejected | RUNNABLE NOW |
| QT-INF-05 | Native command decline | Reconciled, no divergence | Store revision + UI state | Re-hydrated correctly | RUNNABLE NOW |
| QT-INF-06 | Preview stream backpressure | Bounded ring, no unbounded growth | Ring occupancy | ≤ capacity | NEEDS HARDWARE |
| QT-INF-07 | Resource pressure tier change | Reclamation only on change | Log + memory | Policy respected | NEEDS HARDWARE |
| QT-INF-08 | Startup stages | No hangs; probe reports each stage | Startup log | All stages complete | NEEDS HARDWARE |

## 17. Accessibility and input handling

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-A11Y-01 | Keyboard-only navigation of every dialog | Reachable, focus visible, no trap | Manual walkthrough | Complete | MANUAL |
| QT-A11Y-02 | Screen reader names on controls | Every interactive element named | NVDA inspection | No unlabeled control | MANUAL |
| QT-A11Y-03 | Shortcut conflicts | None | Bindings table | Unique | RUNNABLE NOW |
| QT-A11Y-04 | Shortcut dispatch scoped to surface | No action while editing text | Manual | Correct | MANUAL |

## 18. Delivery and maintainability

| ID | Scenario | Expected | Measurement | Pass/fail | Status |
|---|---|---|---|---|---|
| QT-DLV-01 | Clean build from scratch | Succeeds | Build log | Success |
| QT-DLV-02 | CI runs all suites | Enforced | Workflow run | Rust + TS green required | (currently absent) |
| QT-DLV-03 | Installer on clean Windows | Installs and runs | VM test | Success | NEEDS HARDWARE |
| QT-DLV-04 | Line-limit report | No new violations | Checker | No new > 400-line files | RUNNABLE NOW |
| QT-DLV-05 | Dependency audit | No unlicensed dependencies | `cargo deny`/license scan | Clean | RUNNABLE NOW |
| QT-DLV-06 | Repo size | Reduced after cleanup | `git count-objects` | Documented target | RUNNABLE NOW |
