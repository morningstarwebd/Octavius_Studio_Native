# TXT-032C — Browser multi-layer stroke parity investigation

Investigation only: **no source/CSS/DOM/golden changes**; TXT-032B untouched.
Question: why does the browser render only the first eligible stroke layer,
and how could it faithfully render all layers (Option A semantics) without
disturbing native/export?

## Trace: persisted data → DOM

| Stage | Location | Behaviour |
|---|---|---|
| Persisted | `details.effects.stroke.layers[]` (canonical), legacy `borderWidth/borderColor`, shorthand single-object | Authored order; panel edits list in order (`effects-section/part_02.tsx:325`), add appends (:119) |
| Load migration | `legacy-effects-migration.ts:88-106` | Canonical layers preserved 1:1; shorthand → one layer |
| Bar/editing reader | `clip-compat.ts:89-108` (`readStroke`) | **Literal `layers[0]`** (no per-layer enabled skip) when kind enabled; else border fallback. `textStrokePatch` (:188) edits a copy of layer[0], preserves all layers (TXT-019) |
| Dock resolver | `caption-preview.tsx:340-357` (`buildWordStroke`) | Per-word override else clip-level: **first eligible** (`enabled !== false`) layer → `{width, color}` |
| Player/animation resolver | `player/styles/part_01.ts:288-298` (`calculateTextStyles`) | **First eligible** layer; else borderWidth>0 fallback. Outline: stroke slot wins over outline (:377-381) |
| CSS emission | `caption-preview.tsx:562-565`, `part_01.ts:377-382` | Single `WebkitTextStroke: "<w>px <color>"`, `paintOrder: "stroke fill"` |
| DOM | Per-word inline-block spans with click selection (`caption-preview.tsx:522+`); outline already uses a transparent-fill wrapper span (:615-620) | One text node per word; copies would need wrapper discipline |
| Measurement | `utils/text.ts:103` | Off-DOM clone with single stroke string for height measurement (stroke does not affect line height/advance) |

## Why first-eligible only (root cause, proven)

CSS `-webkit-text-stroke` accepts exactly **one** width+colour pair — there
is no multi-stroke property. Both browser resolvers therefore compress the
layer list to the first eligible entry at the CSS boundary. This is
acknowledged in-source as a known degradation, not an oversight:
`part_01.ts:373-376` — *"CSS has a single text-stroke slot … (Degraded vs
native, which paints every stroke/outline layer — see consumption.rs
classification)"*; Rust consumption verdict for stroke is `Degraded`
(`text_render_ir/consumption.rs:262`). **Proven** by code inspection,
unit tests, and dock computed styles (below). Hypotheses about intent
beyond this (e.g. product acceptance) are not established by evidence.

Secondary resolver divergences (source-proven, pixel impact minor):
- `clip-compat.readStroke` takes literal `layers[0]` even if that layer is
  `enabled:false` (bar editing values), while dock/player skip disabled.
- Rust canonical slot `word_resolve.rs:519` also literal `.first()`.
  Three resolvers, two tie/selection rules — any correction slice should
  align selection to first-**eligible** everywhere it surfaces values.

## Variant matrix (browser vs approved Option A)

Player resolver unit tests (`txt032c-stroke-variants.test.ts`, 9 cases,
all PASS pinning current behaviour) agree with dock CDP computed styles
(build `pV_xUTIB_ZIUWzPg3GrrM`, evidence `TXT-032C-variants.json`):

| Case | Browser (dock computed) | Player resolver | Option A native/export |
|---|---|---|---|
| asc [blue3, yellow6] | `3px rgb(0,0,255)` | 3px blue | blue ring + yellow ring |
| desc [yellow6, blue3] | `6px rgb(255,255,0)` | 6px yellow | blue ring + yellow ring (identical frame) |
| equal [blue4, yellow4] | `4px blue` (first authored) | 4px blue | last authored on top (stable tie) |
| single [blue6] | `6px blue` | 6px blue | same |
| disabled-first [blue3✗, yellow6] | `6px yellow` | 6px yellow | yellow (IR filters disabled) |
| border-only (5px red) | `5px rgb(255,0,0)` | 5px #FF0000 | border layer appended, sorted by width |
| both-present (canon blue3 + border5) | `3px blue` (border ignored) | 3px blue | **both paint** (border appended as extra layer, width-sorted) |
| kind-disabled + border | (unit) border fallback 5px | 5px red | border paints (IR append) |

Notable divergences beyond first-vs-all:
1. **Both-present:** browser ignores the legacy border carrier when
   canonical stroke exists; Rust IR appends it as an additional layer
   (`builder.rs:693-695`) and Option A paints it width-sorted. Migration
   D3 usually neutralises the carrier (`borderWidth:0`) in migrated clips,
   so impact is confined to non-migrated/saved mixed state.
2. **Equal-width tie:** browser first-authored visible; Option A native
   last-authored visible (stable authored order, painted last). Opposite
   winners under identical authored data.

## Faithful multi-ring representation options

### A. Layered spans (generalise the existing outline-wrapper pattern) — RECOMMENDED
Per word: one wrapper span (keeps existing click/selection handlers,
transforms, animation classes); inside, one stroke-only copy per eligible
layer sorted widest-first (`color: transparent` +
`-webkit-text-stroke`, `paintOrder: stroke fill`, `pointer-events:none`,
`aria-hidden`), then the fill copy on top with no stroke. Each copy uses
the same CSS property the browser already rasterises, so per-layer pixels
match native dilation closely (AA at glyph edges identical mechanism).
Precedent: outline wrapper at `caption-preview.tsx:615-620`.
Costs/risks: DOM nodes ×(layers+1) per word (dock is interactive preview,
word counts are caption-scale); text copy/selection must select wrapper
text once (copies `aria-hidden` + `user-select:none`); per-word animation
transforms must live on the wrapper so copies move together; gradient fill
(`background-clip:text`) interaction needs care (fill copy retains it,
stroke copies transparent). Player path (`calculateTextStyles` consumers:
caption-preview container, animation-preview-style) needs the component
layering in each consumer — a style-object-only change cannot express
multiple strokes.

### B. text-shadow directional rings — NOT RECOMMENDED
Many offset `text-shadow` stamps per ring approximate dilation; corner
geometry and AA differ from `-webkit-text-stroke`/native mask dilation;
string length explodes per word. Unfaithful by construction.

### C. SVG text per word — NOT RECOMMENDED
`paint-order: stroke` with multiple `<text>` copies is faithful in
isolation, but breaks DOM text layout, selection, and the measurement
clone (`utils/text.ts`), and risks font-metric divergence. Highest risk.

### D. Status quo single-slot — zero risk, permanent degradation
Browser remains first-layer-only vs approved Option A semantics; dock
would keep lying about exported/native output for multi-layer strokes.

## Impact assessment for a future Option A browser slice

- **Selection/editing:** wrapper retains handlers (`onClick` word select,
  shift-range logic at `caption-preview.tsx:626+`); copies inert. Editing
  values (panel layer list, per-word panel, bar `textStrokePatch`) operate
  on persisted layers — untouched if the change is render-only. The
  `readStroke` literal-first quirk should be aligned to first-eligible in
  the same slice or explicitly preserved with a note (decision point).
- **Persistence/templates:** no data-model change; preset cards use
  single-stroke shortcuts (unaffected). Both-present border divergence
  needs a ruling: render border as extra sorted layer (native parity) or
  keep canonical-wins (browser simplicity) — flag for product decision.
- **Animation:** gallery/player animations target word element
  transform/opacity/clip — wrapper grouping preserves this; per-copy
  animation would be a defect (test for it).
- **Performance:** dock word counts are small; player monitor in browser
  build renders no text today (B2), so player-path cost is latent until
  B2 is addressed. No perf qualification attempted here.
- **Regression plan:** txt032a/txt032c variant tests updated to Option A
  expectations (all layers present in resolver output); CDP dock probe
  re-run (computed styles per copy + screenshot pixel counts asc/desc/
  equal/disabled/both-present); selection click + keyboard flows; golden
  (TS spec generation unaffected — paint-only, verify hash); TXT-029 dock
  grid re-check (single-slot expectations change only for multi-layer
  fixtures).

## Semantic decisions — APPROVED (user ruling)

User rulings recorded after repeated explicit approval instructions
(final instruction set: "Approve D1, D2 and D3 exactly as recommended",
with the approval record below). Implementation (TXT-032D) still requires
its own separate authorisation; none is implied by this ruling.

- **D1 — Equal-width tie-breaking (recommended: native/export parity).**
  Wider strokes paint first, narrower last; equal widths preserve authored
  relative order, so the last-authored equal-width stroke is visually on
  top (TXT-032B rule). Browser should not retain first-authored winner if
  cross-renderer parity is the objective.
- **D2 — Both-present canonical + border stroke (recommended:
  native/export parity with migration safeguards).** Include the border
  stroke in browser rendering under the same eligibility/width-ordering
  rules as native/export — but preserve TXT-027/TXT-028 migration
  decisions: an identified legacy border carrier neutralised during
  migration must not be reintroduced as an active stroke. Distinguish a
  genuine active border stroke from a legacy carrier.
- **D3 — readStroke resolver consistency (recommended: first-eligible
  enabled layer).** Align dock/player and compatibility resolvers around
  one documented selection rule (compatibility-read rule; paint order
  remains all-eligible width-descending). Do **not** silently change the
  Rust canonical slot (`word_resolve` literal `layers[0]`) or unrelated
  consumers without proving dependencies and testing impact.

**Approval record (APPROVED by user ruling):** D1 APPROVED — native/export
tie-breaking semantics (equal widths preserve authored order, last-authored
on top); D2 APPROVED — native/export border parity with migration
safeguards (neutralised legacy carrier never reactivated); D3 APPROVED —
TypeScript resolver alignment only (first eligible enabled layer), Rust
canonical slot excluded; TXT-032B painter immutable; golden expected
values unchanged, no regeneration; TXT-032D implementation requires
separate explicit authorisation.

Proposed TXT-032D qualification requirements (for the future slice):
identical glyph geometry/positioning across copies; nested-stroke
appearance at fractional and equal widths; no measurement/wrapping/layout
change; no duplicate accessibility announcements; selection/hit-testing/
pointer behaviour; animation transform/opacity/clip interaction; no
performance regression from multiplied text layers (before/after
measurements). Correction must not modify the accepted TXT-032B painter
or regenerate golden expectations.

## Gates and evidence

TS: txt032a+txt032c 12/12 PASS (pinning current behaviour); tsc clean;
golden/certification untouched (hash-verified at close); QC gate PASS;
`check` scope FAIL structural (B4, separate). CDP evidence:
`evidence/TXT-032C-variants.json` + `TXT-032C-dock-asc.png`.
Carried forward: B1, B2, N2, N3, N4; N1 browser half now root-caused with
correction boundary defined — implementation requires separate
authorisation (proposed TXT-032D).
