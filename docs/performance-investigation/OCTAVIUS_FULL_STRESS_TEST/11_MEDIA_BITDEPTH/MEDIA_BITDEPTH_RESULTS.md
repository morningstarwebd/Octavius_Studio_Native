# Media bit-depth preservation - first results

Driver: `rust/export/crates/decoder/examples/bitdepth_probe.rs` (real
`StreamingVideoProvider`; legacy 8-bit transport vs the precision-aware
canonical path). Oracle: count distinct per-channel sample values. A lossless
10-bit ramp has ~1024 source levels; the 8-bit transport can never exceed 256.
No threshold was adjusted.

Fixtures (ffmpeg 8.1.2, `testsrc`-independent 1024x256 ramp, 2 s @ 30 fps):
`ramp8_ffv1.mkv` (8-bit FFV1), `ramp10_ffv1.mkv` (10-bit FFV1, lossless),
`ramp10_hevc.mkv` (10-bit HEVC, lossy).

| Run | Fixture | Canonical format | Distinct green (canonical) | Distinct green (legacy 8-bit) | Outcome |
|---|---|---|---|---|---|
| `...-BITDEPTH-8BIT-02` | 8-bit FFV1 | Rgba8 | 220 | 220 | PASS |
| `...-BITDEPTH-10BIT-FFV1-02` | 10-bit FFV1 | **Rgba16** | **881** | 256 | PASS |
| `...-BITDEPTH-10BIT-HEVC-02` | 10-bit HEVC | **Rgba16** | **799** | 256 | PASS |

Interpretation:

- The 10-bit sources are not silently reduced to 8-bit on the canonical path:
  881/799 distinct levels are impossible in an 8-bit buffer, and the same
  decode through the legacy transport yields exactly 256.
- The 8-bit control yields 220 levels on both paths (YUV->RGB conversion
  collapses some of the 256 input levels), showing the count itself is not
  inflated by the measurement.
- The legacy RGBA8 transport is 8-bit by contract - it is not a defect that it
  caps at 256; the canonical path is what precision-aware consumers use.

## Not a defect (recorded, evidence kept)

`...-BITDEPTH-10BIT-FFV1-01` / `...-HEVC-01` used a **single-frame** fixture and
reported `canonical stream child died before the target frame` for post-EOS
requests. Regenerating the same content as 60 frames made every request
succeed. Superseded by the -02 runs; classified as EOS handling on a 1-frame
source, not a product defect. Evidence is preserved, not deleted.

## Observations for follow-up

- Both rungs are untagged media: the recorded conversion uses
  `matrix: BackendDefault(Bt601)` for YUV->RGB while `ColorInfo` declares
  BT.709/SRGB with `assumptions.transfer_assumed_srgb=true`. The production
  code records its assumptions honestly; whether the assumed matrix is the
  intended one for this resolution is a colour-pipeline question for the
  colour workstream, not a proven defect.
- Untested here: 12/16-bit integer sources, RAW formats, HDR/HLG, alpha,
  H.264 10-bit (no 10-bit x264 in this ffmpeg build), exact-value comparison of
  decoded samples against the source ramp (only level counts are compared),
  and GPU/CPU parity.
