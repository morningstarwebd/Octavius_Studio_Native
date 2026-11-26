# Media matrix spec — 48 real files

Goal: ~12–18 GB of real, decodable media with deliberately mixed genre, size,
resolution, frame rate, codec, colour format and audio layout. This is the input to
the native ingest path; it must be actual bytes on disk, never a URL.

## Matrix (48 files)

IDs M01–M48. Each row is one file. Durations are chosen so total ≈ 3–5 minutes of
unique source material per group; the timeline repeats it to 4–5 hours.

| ID | Genre / visual | Container / codec | Resolution | FPS | Duration | Audio | Target size |
|---|---|---|---|---|---|---|---|
| M01 | Cinematic "movie" letterbox | MP4 / H.264 | 3840×2160 | 60 | 10 min | AAC 5.1 320k | ~900 MB |
| M02 | Cinematic B-roll | MP4 / H.264 | 3840×2160 | 30 | 8 min | AAC stereo | ~650 MB |
| M03 | Documentary grain | MP4 / HEVC | 3840×2160 | 24 | 6 min | AAC stereo | ~500 MB |
| M04 | Podcast talking head | MP4 / H.264 | 1920×1080 | 30 | 15 min | AAC mono | ~600 MB |
| M05 | Podcast 2-camera | MP4 / H.264 | 1920×1080 | 30 | 12 min | AAC stereo | ~500 MB |
| M06 | Interview close-up | MP4 / H.264 | 1920×1080 | 60 | 10 min | AAC stereo | ~700 MB |
| M07 | Screen recording grid | MP4 / H.264 | 2560×1440 | 30 | 9 min | none | ~450 MB |
| M08 | Screen recording terminal | WebM / VP9 | 1920×1080 | 60 | 8 min | Opus | ~350 MB |
| M09 | Music video strobe | MP4 / H.264 | 1920×1080 | 60 | 6 min | AAC 320k | ~500 MB |
| M10 | Music video slow-mo | MP4 / H.264 | 1920×1080 | 24 | 6 min | AAC stereo | ~350 MB |
| M11 | Drone / landscape | MP4 / HEVC | 3840×2160 | 50 | 5 min | AAC stereo | ~600 MB |
| M12 | Drone 10-bit-ish | MOV / ProRes 422 HQ | 1920×1080 | 25 | 5 min | PCM 24-bit | ~1.2 GB |
| M13 | Vertical social 9:16 | MP4 / H.264 | 1080×1920 | 30 | 8 min | AAC stereo | ~350 MB |
| M14 | Vertical 60 fps | MP4 / H.264 | 1080×1920 | 60 | 6 min | AAC stereo | ~350 MB |
| M15 | SD archival | MP4 / MPEG-4 Part 2 | 720×480 | 29.97 | 12 min | MP3 | ~250 MB |
| M16 | PAL archival | MP4 / H.264 | 720×576 | 25 | 12 min | AAC stereo | ~250 MB |
| M17 | HD broadcast 50i-like | MP4 / H.264 | 1920×1080 | 50 | 8 min | AAC stereo | ~500 MB |
| M18 | 1440p workstation | MP4 / H.264 | 2560×1440 | 60 | 7 min | AAC stereo | ~500 MB |
| M19 | Animation colour bars | MP4 / H.264 | 1920×1080 | 30 | 10 min | AAC stereo | ~300 MB |
| M20 | Animation motion test | WebM / VP9 | 1920×1080 | 60 | 8 min | Opus | ~300 MB |
| M21 | Low-light noise | MP4 / H.264 | 1920×1080 | 30 | 8 min | AAC stereo | ~450 MB |
| M22 | High-bitrate grain | MP4 / H.264 | 3840×2160 | 30 | 4 min | AAC stereo | ~700 MB |
| M23 | Talk radio waveform | MP4 / H.264 | 1280×720 | 30 | 20 min | AAC mono | ~250 MB |
| M24 | Audiobook still | MP4 / H.264 | 1280×720 | 24 | 20 min | AAC mono | ~200 MB |
| M25 | Standalone WAV 48 kHz 24-bit | WAV / PCM | n/a | n/a | 20 min | 2 ch 24-bit | ~350 MB |
| M26 | 5.1 surround bed | WAV / PCM | n/a | n/a | 12 min | 6 ch 24-bit | ~500 MB |
| M27 | AAC audio only | M4A / AAC | n/a | n/a | 15 min | AAC 256k | ~30 MB |
| M28 | MP3 audio only | MP3 | n/a | n/a | 15 min | MP3 320k | ~36 MB |
| M29 | FLAC archive master | FLAC | n/a | n/a | 10 min | 2 ch 24-bit | ~120 MB |
| M30 | Sound effect pack | WAV / PCM | n/a | n/a | 3 min | 2 ch 48k | ~30 MB |
| M31 | Still PNG alpha | PNG | 3840×2160 | n/a | 1 frame | none | ~20 MB |
| M32 | Still JPEG photo | JPEG | 6000×4000 | n/a | 1 frame | none | ~8 MB |
| M33 | Still TIFF | TIFF | 4096×3072 | n/a | 1 frame | none | ~40 MB |
| M34 | PNG image sequence | PNG ×120 | 1920×1080 | 30 | 4 s | none | ~250 MB |
| M35 | JPEG image sequence | JPEG ×120 | 1280×720 | 24 | 5 s | none | ~30 MB |
| M36 | Matte / alpha sequence | PNG ×60 | 1920×1080 | 30 | 2 s | none | ~120 MB |
| M37 | Subtitle source SRT | SRT | n/a | n/a | 8 min | none | ~50 KB |
| M38 | Subtitle source VTT | VTT | n/a | n/a | 8 min | none | ~60 KB |
| M39 | Mixed-FPS clip A | MP4 / H.264 | 1920×1080 | 23.976 | 6 min | AAC stereo | ~300 MB |
| M40 | Mixed-FPS clip B | MP4 / H.264 | 1920×1080 | 29.97 | 6 min | AAC stereo | ~300 MB |
| M41 | Mixed-FPS clip C | MP4 / H.264 | 1920×1080 | 59.94 | 6 min | AAC stereo | ~450 MB |
| M42 | Mixed-FPS clip D | MP4 / HEVC | 1280×720 | 120 | 3 min | AAC stereo | ~250 MB |
| M43 | Ultra-wide banner | MP4 / H.264 | 2560×1080 | 30 | 6 min | AAC stereo | ~350 MB |
| M44 | Square social | MP4 / H.264 | 1080×1080 | 30 | 6 min | AAC stereo | ~300 MB |
| M45 | Low-fps cinematic | MP4 / H.264 | 3840×2160 | 24 | 4 min | AAC stereo | ~400 MB |
| M46 | High-fps sport | MP4 / H.264 | 1920×1080 | 120 | 3 min | AAC stereo | ~450 MB |
| M47 | Corrupt-trailer candidate | MP4 / H.264 | 1920×1080 | 30 | 2 min | AAC stereo | ~100 MB |
| M48 | Large concatenation master | MP4 / H.264 | 1920×1080 | 30 | 20 min | AAC stereo | ~900 MB |

## Coverage invariants

- Resolutions: 3840×2160, 2560×1440, 2560×1080, 1920×1080, 1080×1920, 1080×1080,
  1280×720, 720×576, 720×480, 6000×4000, 4096×3072.
- FPS: 23.976, 24, 25, 29.97, 30, 50, 59.94, 60, 120, plus stills/audio.
- Containers/codecs: MP4(H.264, HEVC, MPEG-4 Part 2), MOV(ProRes), WebM(VP9),
  WAV, M4A, MP3, FLAC, PNG, JPEG, TIFF, SRT, VTT.
- Genres: movie, podcast, documentary, screen recording, music video, drone,
  vertical social, archival, animation, interview, low-light, sport, audiobook, SFX.
- Total bytes target 12–18 GB; hard cap 20 GB. If generation overshoots, reduce
  durations of M01/M02/M12/M48 first and record the change.

## M47 note

M47 is **not intentionally corrupt**. It is a normal file reserved for the negative
test where a truncated copy is made in `07_RAW/media/corrupt/` for `R12`. Never put a
broken file into the main import set — that would contaminate the ingest measurement.
