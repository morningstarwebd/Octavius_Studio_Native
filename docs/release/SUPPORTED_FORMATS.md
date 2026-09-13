# Octavius Studio Native — Supported Formats (0.2.0)

## Project

| Format | Extension | Notes |
|--------|-----------|-------|
| Octavius Project | `.octproj` | JSON, `OCTPROJ_VERSION = 2` / `SNAPSHOT_VERSION = 2`. Portable across future clients. Validated on load (duplicate ids, zero canvas, bad fps rejected). Migrations V1→V2 included. |

## Media import (native probe via `ffprobe` JSON, fallback to pure-Rust sniff + `image` crate)

| Category | Extensions (probe) | Video codec | Audio codec | Container | Capability |
|----------|--------------------|-------------|-------------|-----------|------------|
| Video | `.mp4`, `.mov`, `.avi`, `.mkv`, `.webm`, `.m4v`, `ftyp` | h264, h265, vp9, av1 (via ffprobe) | aac, mp3, opus | mp4, mov, matroska, webm | Full |
| Image | `.jpg`, `.jpeg`, `.png`, `.gif`, `.webp`, `.bmp`, `.svg` | — | — | — | Full (via `image` crate; SVG raster pending) |
| Audio | `.mp3`, `.wav`, `.ogg`, `.flac`, `.aac`, `.m4a` | — | mp3, pcm, vorbis, flac, aac | — | Full (symphonia) |
| Color matte | (generated) | — | — | — | Full |
| Motion graphic | `.json` preset | — | — | — | **Unsupported in this version** (non-destructive badge, project preserved) |

## Export presets (in-process, no localhost HTTP)

| Preset | Container | Video codec | Audio codec | Resolution | Notes |
|--------|-----------|-------------|-------------|------------|-------|
| H.264 1080p | mp4 | h264 | aac | 1920×1080 | Default |
| H.264 720p | mp4 | h264 | aac | 1280×720 | |
| ProRes 4444 | mov | prores | pcm | 1920×1080 | Alpha-capable (connector bake) |

Custom width/height/fps via UI or API.

## Fonts

- System fonts via `font-kit` enumeration + bundled `ab_glyph`
- Google Fonts catalog (100+ families) fetched at runtime; fallback to system sans
- Complex-script shaping (Bengali/Indic) via HarfBuzz path in `cosmic-text` (M5 final)

## Limitations (0.2.0 preview)

- Motion presets: not rendered (badge)
- Scope rendering: placeholder (wgpu surfaces wiring in M5)
- Proxy generation: ffmpeg CLI path (M2 final) — software decode path is default; HW accel deferred until stable
- FFmpeg dev libs not required at build time (`ffmpeg-next` is feature-gated)
