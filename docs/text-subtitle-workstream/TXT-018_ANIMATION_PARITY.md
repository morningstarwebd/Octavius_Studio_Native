# TXT-018 — Animation parity report

Evidence: Audit C (source), `evidence/TXT-018-anim-samples.json` +
`TXT-018-anim-gallery.png` (browser campaign identity), unit suites
(css-keyframes 23, word_animation 11, gallery 13, animation_eval 35).

## Registered inventory (complete)
- Gallery/clip 12: slideUp, slideDown, slideLeft, slideRight, popUp, popDown,
  zoomIn, zoomOut, typewriter, spin, flip, rotation
  (`animation-gallery-panel/part_01.tsx:21-34`).
- Caption-template 12 (10 used): none, fadeIn, slideUp, scalePop, bounce,
  pulseGlow, wordReveal, karaoke, typeIn, slideUpImpact,
  staggeredLineReveal, softFocus (`caption-template-types.ts:1-13`; bounce/none unused in corpus).
- Legacy presets 61 (`player/animated/presets.ts:5-68`) — config drops
  composition/from/to/ease/durationInFrames downstream (name only read).
- CSS maps: 37 in/out + 7 loop keys; 19 @keyframes.
- Rust: template evaluator 23 keys (`word_animation.rs:287-391`); gallery
  alias 32 keys; gallery modes 40→13.

## Browser over-time evidence (campaign identity, Animations tab, 5 samples/card)
8/12 gallery cards demonstrated temporal variation in computed style:
slideUp (translateY+opacity), slideDown, popDown (scale .8→.975),
zoomIn (scale .85↔1), typewriter (clipPath inset 0%→18%), spin (continuous
rotation), flip (matrix3d rotateY), rotation (epsilon — weak).
Not demonstrated in-window: slideLeft, slideRight, popUp, zoomOut
(frozen identity/start-state across ~1s). Confound: sequential sampling
(~1s/card) vs 220-250ms durations + 800ms restart pause — a card can be
sampled entirely in settled/pause phases. Unit tests pin popUp/zoomIn
formulas, so static-in-window ≠ proven-dead; classified PARTIAL.
Card→name mapping is DOM order (screenshot-corroborated), labels null in DOM dump.

## Per-surface verdicts
| Surface | Behaviour | Verdict |
|---|---|---|
| TS animation cards (12 gallery) | RAF wall-clock, replay loop; all 12 keys resolve | PARTIAL (8 demonstrated; animatedWordIndices ignored in preview; no zero-duration guard source-level) |
| TS text-section cards vs gallery cards | duplicate logic; text cards omit caption hint (glow domain divergence post-TXT-017) | FAIL (source, Audit C §3.1) |
| TS dock/player | reads NO animation fields — static settled for every animation | FAIL |
| TS CSS-keyframe path | computeAnimationStyle dead (no caller); in-phase wall-clock not playhead | FAIL/UNSUPPORTED-in-practice |
| TS canvas preset tiles | 9 linear cases; slideUpImpact+typeIn static; constants match Rust, easing linear vs easeOutBack | FAIL |
| Rust template evaluator | complete 23 keys, easeOutBack/Bounce, frame-quantised pure-in-time | PASS as function; FAIL reachability (below) |
| Rust routing for applier clips | gallery precedence (builder.rs:713-716) sends corpus names to gallery alias None → STATIC | FAIL (source-proven N5) |
| Rust gallery producers ×2 | both fold in renderer, no dedup; per-word factor twice for listed words | FAIL (source-proven N6, spot-verified) |
| Rust gallery impl divergence | typewriter STATIC vs reveal cuts; flipEntry 2D-rotation vs fade-degraded | FAIL |
| Seek/playback | Rust pure in (rel_ms|frame,fps); TS tiles wall-clock; dock static | PARTIAL |
| Stagger | TS i*stagger wall-clock; Rust template all-words frame-rounded; Rust gallery absolute index*stagger, listed-only | PARTIAL (three different semantics) |
| Loop | TS tiles modulo+restart; Rust gallery whole-text modulo (loop names ignored per-word); Rust template none | PARTIAL |

## Export motion evidence
typography_e2e.mp4 (campaign-produced): frames 5 vs 8 differ in 1372 px
(>25) — some motion reaches export. Which animation/timing fidelity vs
preview: NOT TESTED (no paired preview/export frame comparison; fixture
animation identity not established in campaign).

## Untested (explicit)
Mid-animation native preview frames; applier-shaped corpus clip exported
mid-animation (would directly prove N5 pixel impact); seek-scrub accuracy
in live player; per-word stagger visual timings; loop phase continuity.
Goldens (D14) remain settled-only — motion fidelity is unit-pinned at best.
