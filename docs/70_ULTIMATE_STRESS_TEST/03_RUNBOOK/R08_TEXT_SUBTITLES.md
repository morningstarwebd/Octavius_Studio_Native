# R08 — Text layers and subtitle density

**Phase:** P5.

## Text

- Panel `panels/text-properties-panel.tsx`: empty `Select a text or caption clip`;
  sections `AnimationsSection`, `BackgroundSection`, `ColorsSection`, `EffectsSection`,
  `FormatSection`, `PresetsSection`, `TextSection`, `TransformSection` (`:17-24`);
  nested `effects` merged via `mergeEffects` (`:48-92`).
- Tool rail `control-list.tsx:58-120`: `basic-*`, `animation`, `smart`, `preset-*`;
  aria-labels `Toggle left|Toggle italic|Toggle strikethrough`, `Add to favorites`.
- Animation catalog `lib/animation/catalog.ts`, presets `lib/animation/presets.ts`,
  drivers css/waapi/framer under `lib/animation/drivers/`.

Actions: create 40 text layers across T1–T6; apply every animation preset family;
format (B/I/U/S, alignment — note 4th align glyph is inert per prior study); colors,
background, effects, transform; measure DOM/heap and animation frame rate at 1/10/40 layers.

## Subtitles

- Panel `panels/subtitle-panel.tsx`: `role=tab` `Edit|Animations|Presets`; empty
  `Select a caption clip to edit subtitles` (`:43-117`).
- Word hooks: `data-line-index`, `aria-label="Select line N"`, `data-word-index`,
  `data-row-index` (`panels/caption-preview.tsx:517-661`); per-word maps
  `wordColors/wordWeights/wordBackgrounds/…`.
- 12 animation cards, 24+ preset templates (prior study D:37-38); `caption-templates.ts`,
  `caption-template-apply.ts`.
- Auto captions: `Generate Captions`, `AutoCaptionModal` (`timeline/header.tsx:817-860`);
  route `/api/transcribe` and Python backend :8000 only if actually present.

Actions:
1. Generate/import the 600 cues from M37/M38 at 1 cue/s for minutes 0–10.
2. Add a 30 s burst of 300 cues at 100 ms spacing (millisecond-dense changes).
3. Apply all 12 animations and 24+ presets to representative cues.
4. Edit per-word colour/weight/background on 50 words.
5. Measure store size, DOM nodes, render cost at 0/100/600/900 cues; capture full timeline screenshot.

## Honest limits

Auto-caption generation via `/api/transcribe` and the Python uvicorn backend is an
**external dependency**. If it is missing, record `Blocked` with the exact failure;
do not fabricate caption text through the API and call it transcription.

## Evidence

`steps/P05-TEXT-*.json`, `steps/P05-SUB-*.json`, `captures/P05-text-subs-full.png`,
`traces/P05-subtitles.json`, `logs/06_renderer.console.log`.
