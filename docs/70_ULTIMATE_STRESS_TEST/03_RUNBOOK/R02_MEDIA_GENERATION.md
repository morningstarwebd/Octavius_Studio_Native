# R02 — Media generation and verification

**Phase:** P2. **Input:** `../02_FIXTURE/MEDIA_MATRIX_SPEC.md`, `GENERATION_RECIPE.md`.

## Steps

1. Create `07_RAW/<RUN>/media/` and `media/probe/`, `media/failed/`, `media/corrupt/`.
2. Generate M01–M48 from the recipe. Each ffmpeg invocation is appended verbatim to `logs/02_generation.log` with exit code.
3. Immediately after each file: ffprobe → `media/probe/<id>.json`; SHA-256 and byte count → `INVENTORY.md` row.
4. Every 10 files: sum bytes, compare to 12–18 GB target and 20 GB cap.
5. Replace any file whose probe fails; keep the failed attempt in `media/failed/` and log both rows.
6. After all files, regenerate a summary table into `02_FIXTURE/INVENTORY.md` and copy it to `snapshots/CK1/media_inventory.md`.
7. **Do not** create the truncated M47 copy until P12 negative tests.

## Acceptance

- ≥40 real files; 48 expected.
- 0 files with `decodable: no` in the main set.
- All codecs/resolutions/FPS from the spec coverage invariant present.
- Total bytes recorded and under cap.

## Evidence

`logs/02_generation.log`, `07_RAW/<RUN>/media/**`, `media/probe/*.json`,
`02_FIXTURE/INVENTORY.md`, `steps/P02-media-inventory.json`.
