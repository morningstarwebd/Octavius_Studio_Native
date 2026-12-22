# W3 - Representative Export Validation (interim record)

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **Status: IN PROGRESS - W3 NOT YET ACCEPTED**

This record covers what has actually been executed so far. It is not the final W3
report: the representative multi-track matrix (masks, grading, speed, captions,
audio mixing, source selection) is still outstanding.

## 1. Harness found and reconciled

`rust/export/tests/tests/e2e_export_test.rs` is the real end-to-end harness: it
builds `ExportSnapshot`s, runs the production render pipeline (preflight →
`ProjectState` → `RenderPipeline` → per-frame evaluation), muxes RGBA frames to
MP4 through `ner_muxer`, probes the file with ffprobe, decodes it back through
`ner_decoder::VideoProvider`, and compares decoded against rendered frames
(MSE + SSIM). It is exactly the "decode the output, do not trust the return
code" shape W3 requires.

It did not compile: two `ExportSnapshot` literals predate the `pixel_aspect`
field added to the snapshot contract. Fixed by adding `pixel_aspect: None` to
`make_colormatte_snapshot` and `make_torture_snapshot` (no behaviour change -
both are square-pixel synthetic scenes).

## 2. Executed matrix (real run on this host)

Command:

```
cargo test -q --manifest-path rust/export/Cargo.toml -p integration-tests --test e2e_export_test -- --test-threads=1
```

Result after the decoded-audio addition (see §4): **8 passed, 1 failed**
(the failure is the torture comparison below; every other test passes).

| Test | What it proves | Result |
|---|---|---|
| `e2e_cpu_renders_to_mp4` | CPU render → MP4 mux → ffprobe → decode → MSE vs rendered | PASS |
| `e2e_gpu_renders_to_mp4` | Same on the GPU backend (real adapter) | PASS |
| `e2e_torture_cpu_to_mp4` | Text + effects + transition, decoded comparison | **FAIL (marginal)** |
| `e2e_text_project_passes_preflight_on_both_backends` | Text clips + fade pass both backends; CPU renders | PASS |
| `e2e_unsupported_effect_rejected` | Unknown effect fails closed on both backends | PASS |
| `e2e_supported_project_both_backends` | Colormatte runs on CPU and GPU | PASS |
| `e2e_cpu_multi_frame` | 10-frame timeline, every frame correct RGBA size | PASS |
| `e2e_av_sync_fixture` | 60-frame fixture → mux with audio → probe: frame count, duration, fps, A/V duration within one frame | PASS |

## 3. The one failure - root cause established

`e2e_torture_cpu_to_mp4`: decoded-vs-rendered comparison
`MSE=341.72` against the test's threshold `300`, `SSIM=0.990`,
`max_diff=127`, only `312 of 4096` channels differ by more than 32.

### Investigation (executed)

1. Dumped the rendered RGBA frame (32x32) and the decoded frame from the app's
   own muxed MP4, then measured the per-channel signed error:
   red mean `-9.6`, green `-0.13`, blue `-0.66`, alpha `0`. The bias is
   concentrated in red/chroma, not a uniform shift.
2. Encoded the SAME rendered frame independently with ffmpeg using the muxer's
   codec configuration (`libx264 -pix_fmt yuv420p -crf 18`), decoded it, and
   computed RGB MSE: **385.3** - higher than the test's 341.7.
3. Control: the same frame encoded losslessly (`-crf 0` yuv420p and `-qp 0`
   yuv444p) reports `PSNR=inf` - the comparison method itself is sound.

### Conclusion

The residual is **inherent to the lossy codec configuration**, not an
implementation defect: an independent encode of the identical frame reproduces
(and exceeds) the error. 4:2:0 chroma subsampling at 32x32 destroys saturated
red edges around text - exactly the pathological content of this torture frame.
The renderer, muxer, decoder and colour conversion are not implicated.

### Disposition

The threshold is **preserved at 300** as instructed. It sits below the codec's
measured inherent loss (385) for this frame, so the test will keep failing until
the owner decides to recalibrate it against the measured codec behaviour or to
change the test's encode configuration. That decision is recorded here, not
silently taken. The failure message now also prints `max_diff` and the number
of channels over 32 so the next reader sees the shape of the error immediately.

## 4. Decoded audio validation (new, executed)

`e2e_decoded_audio_matches_the_muxed_signal` mixes a known signal into the
exported MP4 and decodes it back with ffmpeg:

- Input: 440 Hz sine, 48 kHz stereo, length = project duration; exported
  through the real render + `ner_muxer` path.
- Probe: the exported MP4 has an audio stream.
- Decoded (ffmpeg → f32le 48 kHz stereo), measured in the middle 80%:
  **16,000 samples/channel** (expected 16,000; 0% length error),
  **RMS 0.677** (unit sine 0.707), **438.8 Hz** dominant frequency
  (expected 440), **longest interior silence run: 1 sample**.

This is presence, duration, mixing, continuity and frequency evidence from the
actual exported file - not a duration-only check on silence.

## 5. Not yet executed (W3 not accepted)

- A representative fixture with multiple video and audio tracks, cuts/trims,
  keyframes, speed changes, effects, transitions, masks, captions, colour
  processing and audio mixing.
- Decoded AUDIO validation (the current A/V test muxes silence and checks
  duration only, not sample positions or continuity).
- Source selection (original vs proxy) at export.
- Composition fidelity: proving the output contains the intended composition
  rather than raw source video.

## 5. Evidence summary

- Compiler: `integration-tests` exports test target compiles after the
  `pixel_aspect` reconciliation.
- Runtime: 7/8 e2e tests pass with real ffmpeg/ffprobe encode/decode on this
  host; the failing one is recorded above with its measured values.

## 6. Representative multi-track export test (added and executed)

`e2e_representative_multitrack_export` in
`rust/export/tests/tests/e2e_export_test.rs` builds ONE `ExportSnapshot`
combining every W3 feature and validates the decoded output. It is a single
integrated project, not a set of isolated fixtures:

- **Multi-track video:** base matte lane (`track-base`, order 0) with two
  adjacent clips joined by a 100 ms centred `ocx-cross-dissolve` at the 400 ms
  cut, plus a caption overlay lane (`track-caption`, order 1).
- **Masks:** clip `details.masks` canonical bag on the red matte - a vector
  diamond (`type: "custom"`, `feather: 0.02`, `points` + `path.vertices`), the
  same wire shape as `e2e_keyframe_mask_export_test.rs`.
- **Colour grading:** `global_grading.enabled = true` with real nested params
  (`light.exposure = 0.6`, `light.contrast = 40`, `adjustments.saturation = 150`).
- **Speed:** `keyframes_by_clip["clip-red"]["timeRemap"]`, 100 % -> 200 % over
  400 ms, linear.
- **Opacity keyframes:** `keyframes_by_clip["clip-blue"]["opacity"]`, 1.0 ->
  0.25 over the clip's 400 ms span.
- **Audio track + clip:** `track-audio` (`type: "audio"`) carrying an `audio`
  clip with `details.audio` (volume 0.8, fades, rate 1.0).
- **Effect:** `brightness` (120 %) on the red matte.

Project: 64x64, 30 fps, 24 frames, 800 ms. Rendered with `Backend::Cpu`,
muxed with a known non-silent signal (440 Hz sine, 48 kHz stereo, 24,000
samples/channel), probed, and decoded back through `ner_decoder::VideoProvider`.

### Measured values (real run, this host)

| Measurement | Value |
|---|---|
| ffprobe video stream | width 64, height 64, fps 30.000, frame count 24 |
| ffprobe container duration | 800.0 ms (expected 800 ms, tolerance one frame) |
| ffprobe audio stream | present |
| Decoded audio RMS | 0.674 (unit sine 0.707) |
| Mask - decoded frame 0 centre (32,32) | `[254, 0, 0, 255]` |
| Mask - decoded frame 0 corner (2,2) | `[0, 0, 0, 255]` |
| Grading - mean abs RGB diff, graded vs disabled (frame 22) | 30.205 |
| Caption variance - rendered, caption vs hidden | 4397.9 vs 0.0 |
| Caption variance - decoded, caption vs hidden MP4 | 4335.1 vs 0.0 |
| Transition channel means - frame 0 (red only) | r 70.9, b 0.5 |
| Transition channel means - frame 12 @410 ms (mid-dissolve) | r 34.0, b 253.2 |
| Transition channel means - frame 22 (blue only) | r 9.3 |
| Opacity fade - ungraded blue mean, frame 12 vs frame 22 | 255.0 vs 167.7 |

Assertions enforced in the test: probe frame count/width/height/fps/duration;
masked centre painted and corner background; transition frame carries both the
outgoing red (`r_trans > r_end + 10`) and incoming blue (`b_trans > b0 + 10`);
opacity keyframes fade blue out (`b(f12) > b(f22) + 50`); caption adds variance
in both the rendered frame and the decoded MP4; decoded audio is non-silent.

### Fixture assumptions corrected during authoring (fixture only, no thresholds)

1. **Effect params are percentages.** `brightness: 20` resolved to 0.2x
   (measured centre 50/255), darkening the matte. Changed the fixture to
   `brightness: 120` (1.2x). The parameter semantics are a property of the
   effect resolver (`effects.rs` applies `params.brightness - 1.0`), not of
   this test.
2. **Opacity is asserted on the ungraded render.** The CPU compositor mixes in
   linear light, so an alpha of 0.375 reads back as 168 sRGB bytes, and global
   grading then clamps the saturated blue channel to ~252 - which would hide
   the fade in the graded decoded frame. The fade assertion therefore uses the
   same snapshot rendered with grading disabled; the per-frame ungraded curve
   is `0-10: r67/b0 · 11-12: r0/b255 · 13: r18/b248 · 14: b240 · 15: b234 ·
   16: b226 · 17: b217 · 18: b208 · 19: b200 · 20: b190 · 21: b179 · 22: b168 ·
   23: b155`.

### Limitations

- The audio stream is the known sine signal muxed by `ner_muxer`; the audio
  clip in the snapshot exercises snapshot validity but its media is not
  decoded by this harness (the existing decoded-audio test covers the mux path
  in depth).
- `timeRemap` is exercised through evaluation and preflight but a colormatte
  has no source media, so it has no observable pixel effect to assert.
- This test does not compare full frames decoded-vs-rendered with MSE/SSIM
  (the documented 32x32 codec limitation); it asserts region- and
  channel-level measurements instead.

### Full suite result after the addition

Command (same as §2):

```
cargo test -q --manifest-path rust/export/Cargo.toml -p integration-tests --test e2e_export_test -- --test-threads=1
```

Result: **9 passed, 1 failed** - the only failure remains
`e2e_torture_cpu_to_mp4` with `MSE=341.7233 SSIM=0.990002 max_diff=127
over32=312`, exactly the pre-existing documented failure (threshold preserved
at 300, assertions unchanged).

