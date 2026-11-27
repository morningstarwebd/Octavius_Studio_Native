# ner-h264enc

## Provenance

Ported from `filmcraft-main/crates/h264enc` at donor git commit `d38586847`. Upstream: FilmCraft,
Copyright (c) 2026 ArtCraft Team and the FilmCraft contributors. All 16 source modules, the
`ffmpeg_oracle` integration test and the test helpers are verbatim in substance; the only changes
are the provenance headers, the crate/dependency rename (`filmcraft_bitstream` → `ner_bitstream`,
`filmcraft_h264enc` → `ner_h264enc`) and local ffmpeg/ffprobe/fixture helpers replacing
`filmcraft_testkit`.

## License

Dual licensed `MIT OR Apache-2.0`, matching the donor (`filmcraft-main/LICENSE-MIT` and
`LICENSE-APACHE`). The exports workspace manifest resolves the crate under the workspace license
field; the upstream dual-license notice is preserved in the source header.

## Clean-room rule

Implemented from the public ITU-T H.264 specification (04/2013 edition) and general encoder
literature. No GPL/LGPL/AGPL code (FFmpeg, x264, x265, MLT, etc.) is linked or copied here.
ffmpeg/ffprobe are used **only** as external test oracles; they are never linked, bundled or shipped.

Layer L0: this crate depends only on `ner-bitstream`, `thiserror` and (optionally, feature `threads`,
on by default) `rayon`. No `unsafe`; builds for `wasm32-unknown-unknown` with or without `threads`.

## Implemented capabilities (copied from the donor README)

| Area | Implemented |
|---|---|
| Profiles | Constrained Baseline (CAVLC, I/P), Main (CABAC, I/P/B), High (CABAC, 8x8 transform, I/P/B); 4:2:0 8-bit, frame coding |
| Parameter sets | SPS (level auto-selected from size/rate/DPB/bitrate, cropping, VUI: SAR, colour description + range, timing, bitstream restriction/reorder), PPS, AUD, user-data SEI, avcC |
| Intra | 16x16 (4 modes, SATD), 4x4 (9 modes, SATD + mode-cost, sequential reconstruction), 8x8 (9 modes with reference filtering, High), chroma (4 modes) |
| Inter P | hexagon integer search from predictors, half- then quarter-sample refinement (SATD) on precomputed 6-tap half-sample planes; 16x16/16x8/8x16/8x8 partitions (Balanced/Quality); P_Skip detection with the normative skip MV |
| Inter B | 1–3 non-reference B-frames, spatial direct / B_Skip, L0/L1/Bi 16x16 and (Balanced/Quality) 16x8/8x16 with a per-partition direction; all B-frames of a mini-GOP are encoded concurrently |
| Residual | 4x4 / 8x8 integer transforms, Intra16x16 and chroma DC Hadamards, deadzone quantisation (intra 1/3, inter 1/6), adaptive 4x4/8x8 inter transform choice, coefficient decimation for inter blocks |
| Entropy | CABAC (all I and cabac_init_idc 0 context tables, verified against the spec text) and CAVLC (all coeff_token/total_zeros/run_before tables, level escapes) |
| Loop filter | normative deblocking (bS 0–4 incl. bi-predicted rules, 8x8-transform edges, chroma QP mapping) in the reconstruction loop |
| Mode decision | SATD + λ·bits for Speed/Balanced; Quality adds RD-lite (SSD + λ·CABAC-estimated bits) between the best intra/inter/skip candidates |
| Rate control | `Qp`, `Crf` (constant quality with I/P/B offsets), 1-pass ABR with complexity model + VBV (`Cbr`, 1-pass `Vbr`), closed-loop 2-pass VBR; variance adaptive quantisation (`aq_strength`), lookahead scene-cut IDR insertion |
| Threading | slice-parallel encoding (MB-row slices, `disable_deblocking_filter_idc = 2` with >1 slice so each slice is also deblocked in parallel), parallel half-sample interpolation and lookahead |

Input: planar 4:2:0 8-bit (`YuvFrame` with strides); any even size, non-multiple-of-16 sizes are
cropped via the SPS frame cropping. `try_encode` returns an error instead of panicking on short
planes. Output: one `Packet` per picture in decoding order with `pts`, `dts` (reorder-delayed,
always `<= pts` and strictly increasing), `keyframe` (IDR), frame type and QP. Annex-B packets carry
an AUD, SPS/PPS on every IDR and an identification SEI on the first picture. Two-pass: encode once
with `cfg.pass = Pass::First`, take `enc.pass_stats()` (serialisable with `PassStats::to_text` /
`from_text`), then encode again with `Pass::Second(stats)`. `set_recon_capture(true)` plus
`take_recon()` expose the encoder's reconstructed pictures.

## Limitations / not yet implemented (from the donor README)

- Single reference frame per list; no B-pyramid, no weighted prediction, no interlaced/MBAFF, no 4:2:2/4:4:4 or high bit depth, no custom scaling matrices, no sub-8x8 partitions, no B_8x8.
- CAVLC is used only for Baseline (High/Main always use CABAC); 8x8 transform is therefore CABAC-only.
- No trellis quantisation, no psy-RD; no HRD/buffering-period SEI (VBV is enforced internally only).
- Threading is slice-based only (no frame-level pipelining); with many slices, slice edges are not deblocked.

## Verification

From the workspace root:

```text
cargo test --manifest-path rust/export/Cargo.toml -p ner-h264enc --lib
cargo test --manifest-path rust/export/Cargo.toml -p ner-h264enc --test ffmpeg_oracle -- --nocapture
```

The donor's oracle contract is unchanged: ffmpeg/ffprobe are used only as external decoders and the
tests skip when absent (with `SKIPPED` output). Every stream is decoded with
`-v warning -err_detect +crccheck+bitstream+buffer+explode -f rawvideo` and must print nothing,
produce exactly the number of frames encoded, and be **bit-identical to the encoder's
reconstruction**. B-frame display order is checked with ffprobe; a negative control drops and
truncates slices to confirm the oracle reports them. The oracle leaves ffmpeg's error concealment on
because with `-ec 0` ffmpeg 7.1/8.1 flag every multi-slice picture as corrupt; the bit-exact
comparison rules out concealment.

The donor reported these results on synthetic content (not re-measured in this port): 1080p High
Speed CRF 20 with 2 B-frames: mean luma PSNR 43.0 dB; 640x360 CBR 1500 kbit/s: 1518 kbit/s;
640x360 1-pass VBR 1000 kbit/s: 981 kbit/s; 640x360 2-pass VBR 800 kbit/s: 840 kbit/s.
