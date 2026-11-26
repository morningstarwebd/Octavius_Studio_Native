# Animated caption presets reconstructed from demo videos

> **Current output is v2.** The first pass (`staging/`) was coarse and has been
> superseded. The integrated presets now come from `staging_v2/`, which is
> derived from frame-by-frame, word-level measurements of every demo.

Source: `D:\motioncaption_presets.zip` — 455 MP4 files (`0.mp4`…`464.mp4`,
with 10 absent numbers: 23, 24, 25, 206, 401, 409, 410, 417, 457, 461).
Each clip is 500×310, 24 fps, 91 frames and cycles four sample caption lines.

## What was produced

- `frame_evidence/` — full-resolution, frame-by-frame measurements per video
  (segments, per-word boxes/colors, pill/underline highlights, panel geometry,
  shadow offset, halo, per-word entry timing).
- `staging_v2/batch_01` … `staging_v2/batch_10` — 455 generated presets in
  groups of at most 50. Each batch contains:
  - `presets.json` — `CaptionTemplate`-shaped objects;
  - `evidence.json` — observations extracted from the video, confidence and
    limitations;
  - `preview.png` — the exact frame used for mapping, labelled with ID, word
    mode, entry animation and highlight colour.
- `tools/analyze_frames.py`, `tools/generate_v2.py`,
  `tools/write_ts_modules_v2.py` — the v2 extraction and generation pipeline.
- `apps/editor-ui/src/features/editor/data/caption-templates-motion-01.ts` …
  `-10.ts` and `caption-templates-motion.ts` — compiled editor data.
- `caption-templates.ts` — original 30 curated presets kept as `baseTemplates`,
  with `templates` now exporting the combined 485-entry array.
- `rust/engine/docs/native/CAPTION_TEMPLATE_INVENTORY.json` and
  `rust/engine/crates/octavius-core/src/caption_templates_registry.rs` —
  regenerated from the same 485 templates by
  `rust/engine/tools/migration/extract-caption-template-inventory.cjs`.
- `preset-gallery-panel.tsx` — gallery previews now animate only when the card
  is near the viewport; 485 always-on canvas loops would be a performance bug.

## Accuracy statement

These are **closest-match reconstructions, not exact copies of source presets**.
The ZIP contains rendered demos, not project files. Font identity, exact easing
curves, exact millisecond timings and layered composition cannot be recovered
from a 500×310 MP4. The mapping uses only the closed vocabularies the system
supports; effects visible in the demos that the schema cannot express
(underline bars, 3-D perspective, gradients, pre-rendered motion blur) are
listed per preset in `evidence.json → limitations`.

Confidence is recorded per field: colours high, word behaviour medium,
entry animation medium, font family and font size low. Use `preview.png`
alongside `evidence.json` when reviewing any preset.

## Per-preset verification

`tools/verify_presets.py` re-opens every source MP4 and checks the fields that
are actually observable in the demo: text/highlight colour presence, panel,
highlight-word behaviour, glow/blur/shadow signature, and agreement between
the preset's animation fields and the frame-level word timings measured by
`analyze_frames.py`. Colour/effect checks sample several frames because a
style may be clearest in a different caption line. It writes `verification.json`
(one verdict per preset) and `proof.png` (four timeline frames per preset) in
each batch folder.

Final result: **455/455 presets PASS, 0 REVIEW** (per `tools/summarize_verification.py`).

This checks **field-to-source consistency**, not renderer equivalence. A demo
MP4 cannot tell us the source font, easing curve or exact millisecond timings,
and some visible effects are outside the schema. A `PASS` verdict means every
observable field agrees with the source frame; it does not mean the preset is
a pixel-exact reproduction. In particular, the entry-animation check confirms
the measured motion signature matches the chosen enum value; it is a
consistency guard, not independent evidence that the original easing was
recovered. Measured values remain in every `verification.json` so any verdict
can be inspected rather than silently accepted.

## Re-running verification / registry generation

1. Extract the source videos to
   `%TEMP%\opencode\motioncaption_presets\presets` from `D:\motioncaption_presets.zip`.
2. `python tools/verify_presets.py <batch>` for batches 01–10 (durable tooling
   in this folder).
3. `node rust/engine/tools/migration/extract-caption-template-inventory.cjs`
   to regenerate the native inventory and registry from the staged presets.

The staged `presets.json` files are the source of truth for the reconstructed
presets. The initial feature-extraction scripts were temporary tooling and are
not checked in; regenerating presets from scratch would require recreating
that analysis step.

Do not hand-edit the generated registry or inventory.
`caption-templates.ts` is a pre-existing 488-line grandfathered exception
(this change adds 7 lines to it); the new modules are all under 55 lines.
