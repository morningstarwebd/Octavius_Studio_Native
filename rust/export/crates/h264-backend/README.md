# ner-h264-backend

Octavius-specific adapter that exposes the clean-room `ner-h264enc` codec
through the unified `ner-encoder::backend::VideoEncoderBackend` interface.

## Provenance

- Codec implementation: `filmcraft-main/crates/h264enc` and
  `filmcraft-main/crates/bitstream`, donor commit `d38586847`.
- License: MIT OR Apache-2.0. Copyright (c) 2026 ArtCraft Team and the
  FilmCraft contributors. Per-file `OCTAVIUS PROVENANCE` headers are present in
  all ported source files.
- This adapter crate is original Octavius code. It contains no donor
  implementation logic: only configuration mapping, capability description and
  validation.

## Supported (and nothing else)

- 4:2:0 8-bit, even dimensions, up to 4096x2160.
- Baseline / Main / High profiles, up to 3 B-frames.
- CQ mapped onto the encoder's 0..51 CRF scale; CBR and VBR with VBV; explicit
  first/second pass statistics that survive across processes.
- Annex-B (in-band SPS/PPS) for elementary-stream integration, and
  length-prefixed output with `avcC` extradata for future native muxing.
- Rejected: odd dimensions, non-`yuv420p` pixel formats, unknown profiles or
  presets, HDR, alpha, non-MP4 containers when selected from the canonical
  config.

## Default status

Opt-in via `video.backend = "native-h264"` in the canonical v1 config. FFmpeg
remains the default backend and the validation oracle. Capability evidence is
`Compiled` until a real one-frame trial encode promotes it to `Verified` in
`ner-muxer::capabilities::snapshot()`.

## Independence

No build-time or runtime reference to `filmcraft-main` exists here; the codec
source is local in `rust/export/crates/h264enc` and `rust/export/crates/bitstream`.
