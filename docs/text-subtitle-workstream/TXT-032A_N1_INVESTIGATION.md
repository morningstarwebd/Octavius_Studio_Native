# TXT-032A — N1 cross-surface layer-order investigation (root cause)

Investigation only: **no implementation**. No source, renderer, migration,
golden or contract changes. Correction requires separate authorisation.

## Intended contract (established from spec + consumers)

- `specs/canonical-text-schema/CONTRACT.md:46` — resolved stroke slot:
  `effects.stroke.layers[0]` when enabled, else `borderWidth/borderColor`.
  This governs the **materialised word slot**, not by itself the paint stack.
- Rust canonical slot: `word_resolve.rs:511-550` (`glyph_paint_from_details`)
  — `layers.first()` (:519). **Secondary nuance (source-proven):** the slot
  takes the literal first element without a per-layer `enabled:false` check,
  unlike TS/IR first-eligible selection (pixel impact NOT TESTED).
- TS browser resolvers (first **eligible**, authored order):
  `player/styles/part_01.ts:288-294` (break on first enabled) and
  `panels/caption-preview.tsx:350-354` (`buildWordStroke`). Single CSS
  `-webkit-text-stroke` slot (:377-381) — code comment (:373-376) explicitly
  prices this as *"Degraded vs native, which paints every stroke/outline
  layer — see consumption.rs classification"*.
- Rust render design intent (all-layer painting is deliberate, not drift):
  TXT-013 IR tests assert retention of all eligible layers in authored
  order (`text_render_ir/tests.rs:1344-1408`, widths `[1,3]`, `[1,4]`,
  `[1,3,4]`); stroke consumption verdict is `Degraded`
  (`text_render_ir/consumption.rs:262`) — a documented fidelity gap vs
  Preview, distinct from a layer-selection bug.

## Trace: saved state → pixels

| Stage | Location | Behaviour |
|---|---|---|
| Saved canonical state | `effects.stroke.layers[]` | Authored order preserved by panel list (`effects-section/part_02.tsx:325` map) |
| Load migration | `layout/legacy-effects-migration.ts:88-106` | Canonical layers mapped 1:1 in order; shorthand → single layer. No reordering |
| Canonical slot (eval) | `word_resolve.rs:519` | `layers.first()` → `typography.stroke` (word slot) |
| Per-word override | `typography_eval/words.rs:323` | First eligible layer → `word_stroke` (single) |
| Render IR | `text_render_ir/builder.rs:627-638` | **All** eligible layers, authored order → `stroke_layers`; border stroke appended **last** (:693-695) |
| Painter selection | `text_renderer/pipeline.rs:317-321` (also `layout.rs:125`) | Per-word → single; else **all** `stroke_layers`; else slot |
| Painter loop | `text_renderer/word_run.rs:399-415` | **Sequential**: each layer dilates silhouette by `width/2` and composites over previous, authored order |
| Browser dock/player | `part_01.ts:377`, `caption-preview.tsx:562` | Single slot = first eligible layer only |

## Proven root cause

**Paint-order occlusion in the shared Rust text painter**
(`word_run.rs:399-415`). Each stroke layer is composited in authored order
over the previous ones. A layer is visible outside the glyph fill only in
the band where its dilation exceeds every previously painted layer's
dilation. Therefore a narrower layer followed by a wider (or equal) layer
is **completely obscured** — for the TXT-029/030/031 fixture
`[blue 3px, yellow 6px]`: blue dilation 1.5px painted first, yellow 3px
painted over it, glyph fill on top → blue visible nowhere (0 px at every
threshold, TXT-030 + TXT-031).

### Discriminating experiment (this slice, red-first per hypothesis)

Reversed fixture `[yellow 6px, blue 3px]` rendered through the identical
native library path (probe extension, HD 1920×1080):

| Fixture | Blue px | Yellow px | Red core |
|---|---|---|---|
| Asc `[blue3, yellow6]` | **0** | 70 | 567 |
| Desc `[yellow6, blue3]` | **31** | 39 | 567 |

- First-layer-selection hypothesis predicts desc = yellow only → **refuted**.
- Last-layer-selection predicts desc = blue only → **refuted**.
- Sequential authored-order paint predicts asc = yellow only, desc = both
  rings (yellow outer, blue inner) → **confirmed**, visually verified
  (crop: blue inner ring + yellow outer corners).
- IR dump (same run): `stroke_layers` preserved authored order both ways
  (`grid-asc [(3,blue),(6,yellow)]`, `grid-desc [(6,yellow),(3,blue)]`),
  slot `None` — ordering originates upstream of paint, in authored order;
  no selection/reordering occurs before the painter.

Export surface: ascending case **proven** by TXT-031 decoded pixels
(yellow 57px, blue 0px) through the same painter (`run_export_job` →
evaluation text_renderer). Descending export NOT TESTED — same-painter
inference labelled hypothesis, not evidence.

### Adjacent hypotheses (labelled, not verdicted)

- Glow/shadow paint order vs CSS stack (CSS `text-shadow` first-on-top;
  Rust paints authored order bottom-up, `word_run.rs:360-393`): fixtures to
  date are single-layer; direction of any divergence unproven here.
- `word_resolve` slot `.first()` vs first-eligible (above): source-proven
  code difference, pixel impact untested.

## Affected-surface matrix

| Surface | [blue3, yellow6] | [yellow6, blue3] | Contract slot (first) |
|---|---|---|---|
| Browser dock/player | blue 3px (CSS slot) | yellow 6px (CSS slot) | Conforms (single-slot degradation, documented) |
| Native library | yellow only (blue 0px) | blue 31px + yellow 39px | Deviates when later layer ≥ earlier width |
| MP4 export | yellow only (blue 0px) | NOT TESTED (inferred same painter) | Deviates as native library |

## Minimal correction options (proposal only — no implementation)

- **A. Width-descending paint order** in `word_run.rs` stroke pass: sort
  `strokes` by width descending before the loop (widest first, narrowest
  last/on top) so every distinct-width layer shows as a concentric ring.
  Preserves TXT-013 IR retention tests and the all-layer design; one-loop
  change; browser unchanged. Equal-width layers still collapse (inherent).
  Border-stroke append (:694) becomes order-independent. **Recommended if
  multi-layer painting is the intended product semantics.**
- **B. Reverse authored paint order:** fixes ascending authoring only;
  descending authoring (this slice's desc fixture) would then hide blue.
  Visibility would remain authoring-order-dependent. **Rejected.**
- **C. First-eligible-only IR emission** (contract-literal paint): aligns
  paint with `CONTRACT.md:46` slot + browser, but breaks TXT-013 retention
  tests/design and the documented all-layer native intent. Only correct
  under an explicit product ruling that the paint stack itself is
  first-layer-only.

**Decision needed before implementation:** is intended multi-layer stroke
semantics "all layers painted" (→ option A) or "first layer only" (→
option C)? `CONTRACT.md:46` settles the resolved slot, not the paint stack;
TXT-013 + consumption classification treat all-layer painting as design.

## Approval record

- **Product ruling (user, post-investigation): Option A approved.** Intended
  behaviour: (1) preserve all eligible stroke layers; (2) composite in
  descending width order (widest first, narrowest last); (3) distinct-width
  layers remain visible as nested outline rings; (4) retain multi-layer IR
  design and TXT-013 retention semantics; (5) no first-layer-only or
  last-layer-only selection.
- TXT-032A investigation: **Closed** at identity `a6321bcd6a48`.
- Implementation: **not authorised** by this ruling (separate explicit
  authorisation required; baseline unchanged until then).
- TXT-032 lifecycle: **not started**.

## Regression plan (for the future implementation slice)

1. Rust painter unit tests: ascending `[3,6]` → both colours present;
   descending `[6,3]` unchanged; equal-width collapse documented; per-word
   override path unchanged (single).
2. IR retention tests (`txt013_*`): unchanged under A; must be updated
   under C. Golden suite contains no multi-layer stroke case (verified:
   no ≥2-layer stroke in `caption-template-suite.json`) → golden untouched
   under A or C (re-verify at implementation).
3. TS `txt032a-stroke-layers.test.ts` (this slice, 3/3 PASS) stays green.
4. Pixel re-runs: TXT-030 probe asc/desc + TXT-031 export asc (blue >0
   under A; blue-only under C); certification verify unchanged
   (single-layer legacy stroke fixture).
5. Full TS/Rust/golden/QC gates per slice protocol.

## Red-first reproductions (this slice)

- TS: `apps/editor-ui/tests/txt032a-stroke-layers.test.ts` — 3/3 PASS
  (browser conforms to first-eligible; pins behaviour before any fix).
- Rust/native: TXT-030 asc (blue 0px, hashed evidence) + TXT-031 export asc
  (blue 0px) as the failing repro; TXT-032A desc experiment (both rings)
  as discriminator. Probe outputs: `evidence/txt032a-native-out/`
  (manifest `80523C13…`, asc rgba `9BEA5BCA…`, desc rgba `176B0ED7…`).
- IR dump in probe log: authored order preserved, slot `None`.

## Gates

TS 43/43 (incl. new txt032a) PASS; tsc clean; golden ok + hash unchanged;
certification `final.mp4` hash unchanged (`FB9FA844…`); QC gate PASS;
`check` scope FAIL structural (B4, separate). Open items carried:
B1, B2, B3 (see close record), B4, N2, N3, N4; N1 now root-caused,
correction pending ruling + separate implementation authorisation.
