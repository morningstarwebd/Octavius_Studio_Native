# ner-bitstream

## Provenance

Ported verbatim (in substance) from `filmcraft-main/crates/bitstream` at donor git commit
`d38586847`. Upstream: FilmCraft, Copyright (c) 2026 ArtCraft Team and the FilmCraft contributors.

## License

Dual licensed `MIT OR Apache-2.0`, matching the donor (`filmcraft-main/LICENSE-MIT` and
`LICENSE-APACHE`). The exports workspace manifest resolves the crate under the workspace license
field; the upstream dual-license notice is preserved in the source header.

## Clean-room rule

This is a clean-room implementation derived from public bitstream specifications. No GPL/LGPL/AGPL
code (FFmpeg, x264, x265, and friends) may be linked or copied here.

## What this crate provides

Dependency-free, MSB-first bit-level primitives shared with the H.264 encoder:

- `BitWriter` / `BitReader`: `u(1)`/`u(8)`/`u(32)` fixed-width reads and writes, peeking, seeking,
  byte alignment, `rbsp_trailing_bits()`, and signed/unsigned Exp-Golomb `ue(v)` / `se(v)` /
  `te(v)` coding.
- `escape_rbsp` / `unescape_rbsp`: insertion and removal of H.264/HEVC emulation-prevention bytes.
- `annexb_nals` / `length_prefixed_nals`: splitting Annex-B streams and AVCC/HVCC length-prefixed
  samples into NAL units.
- `BitError` / `Result`: EOF and invalid-Exp-Golomb errors, with `std::error::Error` implementation.
- `crc32`: reflected IEEE CRC-32 (e.g. for container elements).

The donor's `proptest` property tests were replaced with equivalent deterministic, dependency-free
round-trip unit tests so that this crate retains the donor's "no dependencies" property in the
exports workspace. Encoder behaviour is unchanged.
