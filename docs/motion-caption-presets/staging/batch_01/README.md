# Motion caption presets — batch 01 (staging)

Generated from `D:\motioncaption_presets.zip` (455 MP4 demos, 500×310, 24 fps,
91 frames). This batch covers the first 47 source videos in numeric order:
`0..22, 26..49`. Video numbers `23, 24, 25` do not exist in the ZIP.

## Files

| File | Purpose |
|---|---|
| `presets.json` | 47 `CaptionTemplate`-shaped objects, ready to append to the editor data array |
| `evidence.json` | Per-preset extracted observations, confidence and known limitations |
| `preview.png` | Source frame used for each mapping, with assigned ID/mode/entry/highlight |
| `README.md` | This note |

## Method

1. Decode each MP4 with ffmpeg at half resolution; detect the canvas background
   from corner pixels.
2. Select a settled, high-contrast frame (avoid fade-in/transition frames).
3. Extract: text bbox/line count, dominant text colour, dominant saturated
   highlight colour, panel colour, halo ratio, underline bars, highlight span,
   first-appearance frame and entry ramp.
4. Map deterministically to the closed vocabularies in
   `apps/editor-ui/src/features/editor/data/caption-template-types.ts`:
   8 categories, 11 animation entries, 12 word-behaviour modes.
5. Validate every object against those vocabularies and required fields
   (`0` schema errors in this batch).

## Accuracy — important

These are **closest-match approximations, not exact source reconstructions**.
A rendered 500×310 demo does not contain the source preset parameters. In
particular:

- `fontFamily` is a low-confidence classification (condensed/rounded/neutral)
  mapped to fonts the schema already uses: Bebas Neue, Luckiest Guy, Poppins,
  Inter. It is not the original font.
- `fontSize` is a relative estimate from the demo thumbnail, not the source size.
- `durationMs`/`perWordStaggerMs` are estimated from the first appearance ramp
  at 24 fps, not the source timeline values.
- `entry` is inferred from gross motion (width growth, vertical movement, word
  colour timing); subtle easing differences are not recoverable.
- Underline accent bars, 3-D perspective tilts and gradient fills visible in
  some demos are **not representable** in the current schema and are recorded
  in `evidence.json → limitations`.

Do not describe these presets as pixel-exact copies of the source pack.

## Review / next step

Approve this batch's mapping quality, then the remaining batches (002–010,
covering all 455 videos) will be generated with the same rules and integrated
by regenerating `caption-templates.ts`, the Rust registry, the inventory JSON
and the parity fixtures.
