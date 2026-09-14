# Octavius Studio Native — Supported Formats (0.2.0 RC1)

Formats below are marked **Verified** only if an automated test in this repo proves the path (see `QUALIFICATION_REPORT.md`). Anything unverified is marked **Contract** (design supports it; not personally exercised) or **Deferred** (not in this build).

## Project

| Format | Extension | Status | Notes |
|--------|-----------|--------|-------|
| Octavius Project | `.octproj` | **Verified** | JSON, `OCTPROJ_VERSION = 2` / `SNAPSHOT_VERSION = 2`. Portable across future clients. Validated on load (duplicate ids, zero canvas, bad fps rejected). V1→V2 migration included. 10 tests in `crates/octavius-project/tests/roundtrip.rs`. |

## Media import

Native probe via bundled `ffprobe` (JSON) with pure-Rust fallback (image magic sniff + `image` crate). Tested against real ffmpeg-generated media (see `crates/octavius-media/tests/real_media.rs` 8 tests).

| Category | Extensions | Codec / Container | Status | Notes |
|----------|-----------|-------------------|--------|-------|
| Video | `.mp4`, `.mov`, `.avi`, `.mkv`, `.webm`, `.m4v` | h264, h265, vp9, av1 (via `ffprobe`); container mp4/mov/matroska/webm | **Verified** at 1080p / 720p / 4K / HFR | Decode is software (`ner-decoder`); HW accel DXVA2/D3D11 deferred per §10 of `KNOWN_LIMITATIONS.md`. |
| Image | `.jpg`, `.jpeg`, `.png`, `.gif`, `.webp`, `.bmp` | — | **Verified** | via `image` crate. `.svg` raster path exists but pending parity test. |
| Audio | `.mp3`, `.wav`, `.ogg`, `.flac`, `.aac`, `.m4a` | mp3 / pcm / vorbis / flac / aac | **Verified** | symphonia decode; WAV/MP3/OGG exercised. |
| Color matte / generated | (built-in) | — | **Verified** | used in parity + determinism tests. |
| Motion graphic preset | `.json` preset (Remotion) | — | **Deferred** (spec §19) | Preserved verbatim in `.octproj`, marked `Unsupported in this version` badge in UI. Data not lost. |
| Proxy | generated `.mp4` (320 wide, x264 veryfast, faststart) | — | **Verified** | `thumbnail::generate_proxy`, `real_media::proxy_generation`. |

## Export presets (in-process, no localhost HTTP)

| Preset | Container | Video codec | Audio codec | Resolution | Status |
|--------|-----------|-------------|-------------|-----------|--------|
| H.264 1080p | mp4 | libx264 | aac | 1920×1080 | **Verified** (`export_integration.rs` → ffprobe round-trip) |
| H.264 720p | mp4 | libx264 | aac | 1280×720 | Contract — same encoder path, untested preset |
| ProRes 4444 | mov | prores | pcm | 1920×1080 | Contract — connector-bake path, untested preset |

Custom width / height / fps supported via `ExportPreset` in `octavius-app::export_manager`.

Streaming export via `Mp4Muxer::begin_stream` (`-threads 1` when `deterministic: true`). 120 s / 2880-frame stress export runs in constant memory. Cancel mid-render cleans tmp files and is retryable.

## Fonts

- Bundled `Inter-Regular.ttf` (`include_bytes!`) is the deterministic fallback used by preview, export, and the certification golden — this file is the reason the forensic golden is portable across machines.
- Web-supplied font URLs in the snapshot are fetched and disk-cached with ETag/Last-Modified revalidation in `ner_renderer::fonts::build_font_store`. Preview and export share the exact same store builder.
- Weight/style inference normalizes separators (`"Extra Bold" ≡ "extrabold"`) and matches tokens most-specific-first (see fix in `QUALIFICATION_REPORT.md` §"What this session actually fixed" #4).
- Complex-script shaping (Bengali / Indic) via `cosmic-text` / HarfBuzz path — **Deferred** (M5+).

## Rendering parity

Preview and export use the **same** `octavius_playback::engine::evaluate_and_render` path (Rule D). Byte-for-byte parity is asserted in `crates/octavius-playback/tests/parity.rs` at 128×128 and 320×240 for both a blurred colormatte and a text-on-colormatte project. Repeated export determinism (identical SHA-256 across two runs) is asserted in `octavius-app/tests/export_integration.rs`.

## Transitions

71 of 106 gallery transitions implemented in GPU (see `native-export-runtime/transition-coverage-report.json`); 69 in preflight manifest. Parity asserted in `native-export-runtime/tests/transition_parity_native.rs`. Remaining gaps are documented in the coverage report, not silently unsupported.

## Not supported in this build (deferred / milestone-tracked)

- Motion presets (see `KNOWN_LIMITATIONS.md` #1).
- Scopes (waveform / parade / vectorscope / histogram) — placeholder panels; see #4.
- Color workspace node graph — see #5.
- Rotoscope — see #6.
- AI agent — see #7.
- Stock media browser — see #8.
- Automatic caption import — see #9.
- Hardware decode (DXVA2 / D3D11) — see #10.
