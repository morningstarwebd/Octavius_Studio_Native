# Inventory and manifest schema

## `02_FIXTURE/INVENTORY.md` row

| Column | Meaning |
|---|---|
| id | M01–M48 |
| path | absolute or repo-relative path under `07_RAW/<RUN>/media/` |
| sha256 | `Get-FileHash -Algorithm SHA256` |
| bytes | exact length |
| container | mp4/mov/webm/wav/m4a/mp3/flac/png/jpeg/tiff/srt/vtt |
| video_codec | h264/hevc/vp9/prores/mpeg4/none |
| audio_codec | aac/opus/pcm_s24le/mp3/flac/none |
| width×height | from ffprobe, or `n/a` |
| fps | avg_frame_rate from ffprobe, or `n/a` |
| duration_s | from ffprobe, or frame count for sequences |
| audio_layout | mono/stereo/5.1/none |
| decodable | yes/no + probe artifact path |
| generation_exit | exit code of ffmpeg |
| notes | deviations from spec |

## Evidence manifest (`05_CAPTURE/EVIDENCE_MANIFEST.md`)

One row per artifact in `07_RAW/`:

```
<relative path> | <bytes> | <sha256> | <captured_utc> | <step_id> | <lane> | <committed?>
```

Rules:
- Generated media rows have `committed = no (GitHub 100 MB limit)` but still a hash.
- A missing file between capture and manifest is a P0 finding, not a silent omission.
- The manifest is regenerated at teardown; it never lists a file that was deleted.
- Sidecar `.sha256` files accompany project snapshots and export outputs.

## Step record schema

Defined in `../00_CHARTER/DEFINITION_OF_DONE.md` §3. All step records are UTF-8 JSON,
one file per step, named `<PHASE>-<SEQ>-<ACTION>.json` under `07_RAW/<RUN>/steps/`.
Create the `steps/` directory at run start (it is created implicitly by the driver).

## Hash chain

```
CK0 -> CK1 -> CK2 -> CK3 -> CK4 -> CK5 -> CK6 -> CK7
```

Each snapshot is a canonical project dump plus `.sha256`. A change with no
corresponding logged intentional edit is a silent data-loss candidate (P0).

## Naming

Run id: `ULT-<YYYYMMDD>-<HHMMSS>-<lane>` where lane is `TAURI` or `WEBFALLBACK`.
Resume suffix `-R2`, `-R3`. Filenames: `<PHASE>-<STEP>-<ACTION>.<ext>`, uppercase
phase, zero-padded step, action in lower snake case. No spaces in artifact names.
