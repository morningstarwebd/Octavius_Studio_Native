# TXT-011 — Discrepancy Matrix (rendering fidelity)

No production code was changed for this investigation. Fixture definitions
were not modified after the golden run started; preset (P) and synthetic (S)
results are kept separate. `UNSUPPORTED` (code has no read path) is kept
distinct from `NOT TESTED` (support exists but no direct evidence was
obtained — no rebuild/native session in this investigation).

Golden-gate re-run: launched at investigation start
(`cargo test -p integration-tests --test caption_template_suite_resolves`,
background). Its output was not observable at writing time, so Export
verdicts below rest on the recorded TXT-006 gate (62/62, ledger) over the
**unchanged** spec/test files (verified byte-identical IDs/parity in
BASELINE_AUDIT.md) plus direct golden-field inspection. Pixel-level
equivalence (native monitor vs MP4 frame vs TS screenshot) is NOT TESTED
everywhere — no native session or rebuild was performed.

## Evidence index

| Code | Evidence |
|---|---|
| E1 | Golden `canonicalFrame` fields inspected in spec fixture (canonicalTypography + canonicalWords + layout; word0 of P1: glow `{amount .25, radius 40}`, `backgroundOpacity .8`, settled `animOutput`) |
| E2 | TXT-006 recorded gate verdict: 62/62 executed, 0 failed, no SKIP (ledger; spec/test unchanged since) |
| E3 | TXT-003 user verdicts (ledger): Q1 box dock PASS; Q2 glow/shadow dock INSUFFICIENT; Q3 outline dock PASS; Q4 per-word dock PASS; player/export INSUFFICIENT |
| E4 | TXT-002-Q3 persisted dumps: multi-layer glow×2+shadow×2 survive dock edit (data level) |
| E5 | Code traces in TXT-011_RENDERER_MAP.md (file:line per claim) |
| E6 | TXT-009/TXT-002 GUI persisted dumps: bar edits canonical (da3f73f9d01f) |
| E7 | TXT-008/TXT-010 dispatch logs + post-fix GUI sequence (428f35f24356) |

## Matrix A — Preset fixtures P1–P10

Stages: **Preset** = definition→applied details; **TS** = TS preview
surfaces (dock/cards/tiles — splits noted); **RustPrev** = native monitor;
**Export** = Rust pipeline numeric golden (pixels NOT TESTED everywhere).

| Fixture | Property | Preset | TS preview | RustPrev | Export | Evidence |
|---|---|---|---|---|---|---|
| P1 Bodoni | Font | PASS | DIFFERENT | NOT TESTED | PASS | E1 (typography fields), E5 (dock scale-to-panel; tiles load 400 only) |
| P1 | Layout | PASS | DIFFERENT | NOT TESTED | PASS | E1 (layout/anchors), E5 (dock wraps to panel width, fitScale) |
| P1 | Background | PASS | PASS | NOT TESTED | PASS | E5 (solid opacity fold identical formula), E1 (backgroundOpacity .8) |
| P1 | Stroke | PASS | PASS | NOT TESTED | PASS | E5 (0 corpus layers — vacuous), E1 (stroke field present) |
| P1 | Shadow | PASS | DIFFERENT | NOT TESTED | PASS | E5 (CSS text-shadow vs gaussian mask; opacity .5 parity E5) |
| P1 | Glow | PASS | DIFFERENT | NOT TESTED | PASS | E5 (dock clamp14×0.4 = Rust-caption; cards/player unclamped×0.5), E1 (word glow) |
| P1 | Word styling | PASS | DIFFERENT | NOT TESTED | PASS | E5 (dock maps ✓; cards/tiles ignore), E1 (isKeyword/isPower/highlight) |
| P1 | Animation | PASS | DIFFERENT | NOT TESTED | NOT TESTED | E5 (softFocus absent from TS frame/CSS switches; canvas linear), E1 (1000ms sample settled: animOutput identity) |
| P2 Sovereign-Focus | Font | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P2 | Layout | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P2 | Background | PASS | PASS | NOT TESTED | PASS | E5, E1 |
| P2 | Stroke | PASS | PASS | NOT TESTED | PASS | E5 (none configured) |
| P2 | Shadow | PASS | PASS | NOT TESTED | PASS | E5 (none configured) |
| P2 | Glow | PASS | PASS | NOT TESTED | PASS | E5 (none configured) |
| P2 | Word styling | PASS | DIFFERENT | NOT TESTED | PASS | E5 (cards ignore maps), E1 |
| P2 | Animation | PASS | DIFFERENT | NOT TESTED | NOT TESTED | E5 (wordReveal+stagger70: TS cards static; Rust covers name), E1 settled |
| P3 Chartreuse-Monarch | Font | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P3 | Layout | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P3 | Background | PASS | PASS | NOT TESTED | PASS | E5, E1 |
| P3 | Stroke | PASS | PASS | NOT TESTED | PASS | E5 (1 layer = TS first layer), E1 (stroke field) |
| P3 | Shadow | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 (shadow field) |
| P3 | Glow | PASS | PASS | NOT TESTED | PASS | E5 (none configured) |
| P3 | Word styling | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P3 | Animation | PASS | DIFFERENT | NOT TESTED | NOT TESTED | E5 (scalePop: TS frame switch missing; canvas linear .6→1 vs Rust easeOutBack) |
| P4 Imperial-Lime | Font | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P4 | Layout | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P4 | Background | PASS | PASS | NOT TESTED | PASS | E5, E1 |
| P4 | Stroke | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P4 | Shadow | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P4 | Glow | PASS | DIFFERENT | NOT TESTED | PASS | E5 (dock ✓ clamp; cards ✗), E1 |
| P4 | Word styling | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P4 | Animation | PASS | DIFFERENT | NOT TESTED | NOT TESTED | E5 (slideUpImpact missing TS switches; Rust has easeOutBack) |
| P5 Pearl-Glow | Font | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P5 | Layout | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P5 | Background | PASS | PASS | NOT TESTED | PASS | E5, E1 |
| P5 | Stroke | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P5 | Shadow | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P5 | Glow | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P5 | Word styling | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P5 | Animation | PASS | DIFFERENT | NOT TESTED | NOT TESTED | E5 (fadeIn covered by TS switch but easing impact()≠Rust fade; settled sample) |
| P6 Obsidian-Punch | Font | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P6 | Layout | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P6 | Background | PASS | PASS | NOT TESTED | PASS | E5, E1 |
| P6 | Stroke | PASS | PASS | NOT TESTED | PASS | E5 (1 layer), E1 |
| P6 | Shadow | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P6 | Glow | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P6 | Word styling | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P6 | Animation | PASS | DIFFERENT | NOT TESTED | NOT TESTED | E5 (scalePop as P3) |
| P7 Twin-Crown | Font | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P7 | Layout | PASS | DIFFERENT | NOT TESTED | PASS | E1 (padding 22/12 in layout), E5 |
| P7 | Background | PASS | PASS | NOT TESTED | PASS | E5, E1 |
| P7 | Stroke | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P7 | Shadow | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P7 | Glow | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P7 | Word styling | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P7 | Animation | PASS | DIFFERENT | NOT TESTED | NOT TESTED | E5 (staggeredLineReveal missing TS switches) |
| P8 Digital-Duchess | Font | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 (VT323 webfont vs TTF metrics) |
| P8 | Layout | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P8 | Background | PASS | PASS | NOT TESTED | PASS | E5, E1 |
| P8 | Stroke | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P8 | Shadow | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P8 | Glow | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P8 | Word styling | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P8 | Animation | PASS | DIFFERENT | NOT TESTED | NOT TESTED | E5 (typeIn: Rust=simple fade; TS switches lack name) |
| P9 Silver-Cinema | Font | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 (weight 300: preset loaders fetch 400 only) |
| P9 | Layout | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P9 | Background | PASS | PASS | NOT TESTED | PASS | E5, E1 |
| P9 | Stroke | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P9 | Shadow | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P9 | Glow | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P9 | Word styling | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P9 | Animation | PASS | DIFFERENT | NOT TESTED | NOT TESTED | E5 (fadeIn easing diff) |
| P10 Venetian-Glass | Font | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P10 | Layout | PASS | DIFFERENT | NOT TESTED | PASS | E1, E5 |
| P10 | Background | PASS | PASS | NOT TESTED | PASS | E5, E1 |
| P10 | Stroke | PASS | PASS | NOT TESTED | PASS | E5 (stroke-only), E1 |
| P10 | Shadow | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P10 | Glow | PASS | PASS | NOT TESTED | PASS | E5 (none) |
| P10 | Word styling | PASS | DIFFERENT | NOT TESTED | PASS | E5, E1 |
| P10 | Animation | PASS | DIFFERENT | NOT TESTED | NOT TESTED | E5 (fadeIn easing diff) |

Reading notes (apply to all P rows):

- **Preset PASS** rests on spec `details` being exactly the
  `buildTemplateDetailsPatch` output (TXT-006 regeneration sequence) with
  explicit values for every corpus template (E1/E2).
- **TS Font/Layout DIFFERENT** is structural: dock scales to panel
  (`min(1, containerWidth/800)` + fitScale), cards clamp to 11–20px,
  thumbnails fixed 13px/120px canvas — none renders at clip-space size;
  tile font loading fetches weight 400 only while presets use 300–700.
- **TS Background PASS** is scoped to solid fills (opacity fold identical
  in dock/resolver/Rust; E3 for dock box). Gradient-box opacity and glass
  heuristics differ per surface (map R1/R2) — no corpus fixture uses them.
- **Export PASS** = numeric golden fields present and gate-verified (E1/E2);
  encoded pixels additionally NOT TESTED (no MP4 produced/inspected).
- **RustPrev NOT TESTED** everywhere: no native session was run; code path
  is shared with export (map §4.8) but preview-specific parameters differ
  (raster scale 0.5 while playing, float fps, font superset — addendum).

## Matrix B — Synthetic fixtures S1–S5 (capability coverage only)

Synthetic results do **not** qualify any production preset.

| Fixture | Property | Preset | TS preview | RustPrev | Export | Evidence |
|---|---|---|---|---|---|---|
| S1 box #112233 pad24/12 r10 opacity unset | Background | N/A (synthetic) | PASS | NOT TESTED | NOT TESTED | E3 (TXT-003 Q1 dock PASS; opacity default 0.8 in all resolvers E5) |
| S2 glow28/1.5/.7 + shadow | Glow | N/A | NOT TESTED | NOT TESTED | NOT TESTED | E3 (TXT-003 Q2 dock INSUFFICIENT — not discernible at capture scale) |
| S2 | Shadow | N/A | NOT TESTED | NOT TESTED | NOT TESTED | E3 (as above) |
| S3 outline 3px #00ff00 | Stroke/Outline | N/A | PASS | NOT TESTED | NOT TESTED | E3 (TXT-003 Q3 dock PASS); E5 (resolver outline-only fallback works; stroke+outline combined loses outline in resolver → DIFFERENT for combined) |
| S4 per-word colours + blue word box | Word styling | N/A | PASS | NOT TESTED | NOT TESTED | E3 (TXT-003 Q4 dock PASS); E5 (Rust maps read — code only) |
| S5 glow×2 + shadow×2 | Stroke/Shadow/Glow (multi) | N/A | DIFFERENT | NOT TESTED | NOT TESTED | E4 (data survival PASS on dock path); E5 (TS stroke first-layer-only; Rust all-layers code) |

Unsupported (code-level, any fixture): TS frame-based/CSS animation
switches lack most corpus animIn names (map R3 — cards render them static);
Rust evaluation lacks `wordBehavior.breakMode/isolatePower/breakRowScale`,
consume of `wordWordSpacings`, per-layer `enabled:false`, `justify`
(→center), embedded `words[].fontSize/fontFamily`, `textGradient.stops[]`
(IR), local-filesystem `font.url` (HTTP only). These are recorded as
UNSUPPORTED in the map, distinct from the NOT TESTED pixel/verdict gaps above.

## Concrete rendering defects

1. **D1 — Rust IR ignores per-layer `enabled:false`.** `read_effect_layers`
   checks only the kind-level `enabled`; disabled layers still paint in
   native/export. TS previews skip disabled layers. (IR builder §2.)
2. **D2 — TS stroke/outline single-layer.** Player resolver + dock global +
   tiles render first enabled layer only, single CSS slot (stroke beats
   outline); Rust paints **all** layers. Multi-layer/outline+stroke clips
   preview differently from export. (R2a/R1 vs word_run passes 3–4.)
3. **D3 — Glow stack split.** Dock (captions): clamp 14, ×0.4 — matches Rust
   caption IR. Player resolver (cards): unclamped, ×0.5 — matches Rust
   *plain-text* IR only. Caption glow in animation cards ≠ dock ≠ caption
   export. Canvas tiles: single-pass `radius*intensity`, opacity dropped,
   shadow overwrites glow when both present.
4. **D4 — Padding model divergence.** Applied clips carry both
   `containerPadding*` (??0) and `boxPadding*` (??16/8). TS dock/resolver
   use boxPadding; Rust IR gap-field reads a **single scalar** (first of
   container/box keys, default 0) while renderer word-box resolver uses
   proper per-axis defaults (caption 16/8, plain 16/16, per-word 8/4) and
   canonical word-box defaults differ again (0). Plain-text Y padding
   differs TS (8) vs Rust renderer (16).
5. **D5 — Alignment/wrapping.** Rust: `justify`→center; caption path never
   width-wraps (manual breaks only); plain path greedy-wraps to
   `min(cssMaxWidth, boxWidth)−inset` (600 fallback). TS dock wraps by
   panel width with fitScale zoom; per-word `wordTextAligns` unused for
   placement in Rust (emitted canonically only); TS dock honours per-word
   align for row justification.
6. **D6 — wordSpacing dead in both.** TS dock ignores the value (gap
   heuristic 0/2px); Rust parses `wordWordSpacings` but neither layout
   consumes it. Global `wordSpacing` works in both.
7. **D7 — wordBehavior layout modes unsupported in Rust.**
   `breakMode` (splash/centre), `isolatePower`, `breakRowScale`, `balance`
   absent from Rust evaluation → splash layouts export as straight breaks.
   TS dock likewise lacks breakMode handling (line-level pill comment
   references a non-existent `caption-word-renderer.tsx`).
8. **D8 — Dock line-level double padding.** `stackedLines|doubleLine`
   reduces container box style, but spread order
   (`...effectiveTextStyle, ...containerBoxStyle`) retains resolver
   padding/background — container + row padding stack in dock preview.
9. **D9 — Font pipeline divergence.** TS: browser shaping/kerning/ligatures,
   FontFace webfonts, boot loads regular faces only, tiles load weight 400
   only (R5 tile default weight **700** vs applied 400). Rust: sum of
   `ab_glyph` advances (**no kerning/shaping**), faux-bold (offset stamp) /
   faux-italic (0.30 shear) synthesis, snapshot-fonts HTTP download+cache
   (local `font.url` paths unread → Inter fallback), preview-only `fontUrl`
   direct load. Line breaks/widths will differ between TS preview and export
   even with identical properties.
10. **D10 — Animation coverage/easing divergence.** TS frame-based switch
    and CSS-keyframe map lack most corpus names (`softFocus`, `wordReveal`,
    `scalePop`, `pulseGlow`, `karaoke`, `staggeredLineReveal`,
    `slideUpImpact`, `typeIn`) → cards static; Canvas switch covers 8/10
    with linear approximations (constants match Rust calibration for
    softFocus/karaoke/scalePop start values, easing does not). Rust covers
    all names (`easeOutBack`/`easeOutBounce` where applicable). Rust gallery
    path has **two divergent implementations** (container vs per-word:
    typewriter/flip differ) and a possible **double-application** of
    whole-text + per-word animation with no dedup guard found.
11. **D11 — Export frame-parameter drift.** TS adapter rounds fps
    (`23.976→24`, rational dropped at protocol); preview uses float
    sequence fps and 0.5× raster while playing; `evaluate_scene` preview
    call site passes `measurer:None` (0.6× heuristic). Frame-based template
    animation (frame-quantised) is fps-sensitive.
12. **D12 — Thumbnail surfaces misrepresent presets.** Canvas: hardcoded
    words, full-opacity canvas bg (boxOpacity ignored), stroke
    `width*100` bug, glow lost when shadow present, no transform/
    letterSpacing/lineHeight. R6 text tiles: two surfaces use different
    stroke constants (hardcoded 2px vs `min(2,bw/6)`). R5: opacity/
    intensity dropped.
13. **D13 — Legacy stroke append.** Rust appends top-level
    `borderWidth/borderColor` as an **extra** stroke layer after effects
    layers; TS resolver ignores legacy when effects.stroke enabled.
    Mitigated for applied clips (writers neutralise legacy), live for
    pre-consolidation projects.
14. **D14 — Golden animation blind spot.** Samples at 1000/1900 ms are
    settled for every corpus animation (durations ≤400 ms + stagger);
    `animOutput` is identity in goldens. Motion fidelity is unverified by
    the gate (settled-state only).
15. **D15 — Gradient conventions differ.** Rust box gradient direction
    `(cosθ,sinθ)` t from top-left vs text gradient `(sinθ,−cosθ)`
    t=0.5+proj/span; TS CSS `linear-gradient(angle)` semantics differ from
    both; gradient opacity ignored in TS box/resolver and dock helper.
    Pixel equivalence NOT TESTED.

### D3 addendum (TXT-014 — measured, evidence-only)

Full evidence: `TXT-014_D3_GLOW_EVIDENCE.md`. Same-fixture captures
(F-G1 blur30/int2/spread6/op0.7; F-G2 blur8/int1/spread0/op1) at fixed
1600×1000 DSF1 via CDP on the production build:

- **Applied stacks observed in DOM match predictions**: F-G1 dock
  34/13.6 vs cards 66/33; F-G2 dock 8/3.2 vs cards 8/4.0. The split is in
  painted styles, not unread code.
- **Pixels**: dock F-G1 tail d10=20px (peak +20) vs F-G2 d10=6px (peak
  +32) at 21px cap height — radius difference measurable in the tail.
  F-G2 cards: peak +28, d50=4px, d10=8px.
- **New measured finding**: F-G1 cards paint **no measurable glow**
  (peak +1) although the computed stack is 66/33 — a synthetic-span probe
  reproduces this: headless Edge/Chromium does not paint a 66px
  text-shadow on 13px text (cards render at 13px), while the same stack
  on 80px text paints broadly (d50=21px, d10=47px). Card invisibility at
  tile scale is therefore a browser-behaviour fact to decide explicitly
  in any parity fix, not a formula detail.
- F-G2 secondary split (×0.4 vs ×0.5) is stack-confirmed but below pixel
  resolution at measured glyph sizes — not pixel-claimed.
- Rust caption/plain radii remain source-level predictions; native
  preview/export pixels still **NOT TESTED**.

**Correction (TXT-017, implemented):** player resolver now branches by
rendering domain (caption clamp14 ×0.4 / plain unclamped ×0.5, legacy
aligned; explicit hint + `wordBehavior` fallback mirroring Rust), and
animation-preview tiles scale shadow radii by tileFont/clipFont so the
F-G1 caption glow paints at 13px (post-fix peak +15, d10 5px vs computed
5.53px; pre-fix +1 invisible). Dock unchanged (FG1 capture byte-identical).
See `TXT-017_D3_CORRECTION.md`. Native/export pixels still NOT TESTED.

### D4 addendum (TXT-015 — audit, no behaviour change)

Full audit: `TXT-015_D4_PADDING_AUDIT.md`. Three quantities (clip box A,
legacy scalar B, per-word pill C), one design-px space. Root cause is
**duplication + precedence**, not scaling: the apply builder writes
container `??0` beside box `??16/8` on every applied clip; TS reads box
only, Rust renderer (ii) reads box→container, but IR/canonical-typography
scalars are container-first so the written `0` shadows box on 26/31
presets (golden `typography.padding` 0.0 ×52 while layout uses 16/8).
Painted/layout behaviour already agrees TS↔Rust-(ii) on the corpus.
Canonical definition proposed: `boxPaddingX/Y` as the single source
(container kept as legacy fallback, scalar fields derived from resolved
padX, plain default unified to 16/8, per-word defaults 8/4 with no A→C
leak). Golden impact if implemented: `typography.padding` 0→16 on 52
samples only; layout unchanged. Characterization tests pin current
behaviour (`padding-canonical.test.ts`, Rust `txt015_*`); implementation
remains a separately authorised slice.

## Proposed minimal correction sequence (not implemented)

No new IR is proposed: the details bag + TextRenderIR already carry every
property at issue; all defects above are local formula/default/coverage
divergences. Sequence (each step gated: focused tests → cross-slice gate →
build/identity → GUI or golden evidence → ledger):

1. **Process:** rebuild + record new identity; record golden-gate re-run
   result; TXT-001 desktop multi-select spot re-verification (post-TXT-010).
2. **D1 (Rust IR):** honour per-layer `enabled:false` in
   `read_effect_layers` (all kinds) + unit tests. Smallest, highest-signal.
3. **D3/D2 (TS resolver parity):** make player resolver mirror Rust per-type
   glow rule (caption clamp×0.4 / text unclamped×0.5) so R1/R2/R3 agree;
   document or emulate multi-layer stroke/outline in TS single-slot CSS
   (e.g. layered text-shadow/dilation approximation) — decide with pixel
   evidence from step 7.
4. **D4 (padding):** single-source padding in apply builder (stop writing
   both systems or align defaults), align Rust gap-field + word-box +
   canonical resolvers to one default set; regenerate goldens via TXT-006
   sequence.
5. **D9 (fonts):** export font supply — embed/copy local font files at
   snapshot build (or resolve URLs to bytes TS-side) so export never falls
   back to Inter for local fonts; load actual preset weights in tiles
   (remove 400-only preload); fix R5 tile weight default to template weight.
6. **D10/D12 (animation + thumbnails):** port corpus animIn names into TS
   frame-based switch using Rust constants/easings (softFocus/scalePop/
   karaoke constants already agree); fix Canvas stroke `width*100` bug and
   glow/shadow precedence; unify R6 stroke constant; remove Rust gallery
   double-application (single fold point) and align its two implementations.
7. **Pixel evidence harness (before further formula work):** native session
   capturing, per P-fixture: TS dock screenshot, parked native preview
   frame (1.0×), and exported frame PNG — then re-verdict D2/D3/D5/D9/D15
   with pixel evidence. Add mid-animation golden samples (e.g. t=100/250 ms)
   to close D14.
8. **D5/D6/D7 decisions:** implement or explicitly document-Unsupported:
   `justify`, `wordWordSpacings`, `breakMode/isolatePower/breakRowScale`.
   No silent center/straight fallbacks without a recorded decision.
9. **D11/D13/D8/D15:** preserve rational fps through adapter/protocol;
   dedupe legacy border-stroke append (skip when effects.stroke present);
   fix dock line-level spread order; unify gradient angle convention
   (document CSS↔Rust mapping with a golden for each).

Revisit an IR/schema change only if step 7 evidence shows a property that
cannot be carried by the existing details bag/TextRenderIR — none was found
in this trace.
