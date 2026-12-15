# TXT-018 Audit C — Animation system (source-level, read-only)

Provenance: subagent `ses_d8dacf809ffe87hA8x0s1FNuFT`. No motion correctness claimed from reading.

## Registries (complete inventory)
- Gallery/clip namespace (12): `animation-gallery-panel/part_01.tsx:21-34` ANIMATIONS — slideUp, slideDown(reverse), slideLeft, slideRight, popUp, popDown(reverse), zoomIn, zoomOut(reverse), typewriter, spin(loop), flip(loop), rotation. Mirrors: `lib/animation/catalog.ts:67-80`, GPUI `subtitle_animation_model.rs:13-27`, `subtitle_patch.rs:26-40`.
- Caption-template namespace (12 incl none): `caption-template-types.ts:1-13` — none, fadeIn, slideUp, scalePop, bounce, pulseGlow, wordReveal, karaoke, typeIn, slideUpImpact, staggeredLineReveal, softFocus. Templates actually use 10 distinct (bounce/none unused). Validator KNOWN_ANIMATION_KINDS 13 (`snapshot-validator/part_01.ts:68-72`, +ocx-typewriter).
- Legacy preset namespace (61): `player/animated/presets.ts:5-68` PresetName union, record `:71-686`. `{property,from,to,durationInFrames,ease,previewUrl,name}`. Writers control-item/animations.tsx, animation-picker.tsx, animation-caption.tsx (forces durationInFrames:3).
- CSS keyframes: INOUT_PRESET_TO_KEYFRAME 37 keys, LOOP 7 keys, KEYFRAMES_CSS 19 @keyframes (`gallery-keyframes.ts:40-209`). lib presets KEYFRAME_FOR_PRESET 12 keys.
- FrameBasedAnimationName 14 (`gallery-keyframes.ts:381-395`); resolveGalleryAnimation alias map 32 keys (14 + 18 aliases) `frame-based-style.ts:136-157`.
- LEGACY_CAPTION_ALIASES 13 (`lib/animation/alias.ts:13-30`); stale ref to nonexistent subtitle-animation.tsx.
- Panel animations 2 (genie hide/show bezier, catalog.ts:83-98). Easing catalogues: 39 curve presets, 6 transition easings.
- Rust: AnimationKind enum 22 variants NO SoftFocus (`types/animation.rs:12-35`); template key table 23 (`word_animation.rs:287-391`); gallery alias 32 (`animation_eval/styles.rs:33-71`); gallery modes 40 keys→13 modes (`gallery.rs:183-205`).

## TS engines
- `computeFrameBasedStyle` (`frame-based-style.ts:16-129`) pure in (name,progress,isReverse,impact,variable). Cases: fadeIn impact-eased opacity; slides flow-eased ±60px; popUp/popDown identical arms (spring scale .8→1); zoomIn/Out identical (spring .85→1); typewriter clipPath; rotation spring; flipEntry rotateY spring; spin/flip raw t*360; loops raw t sine. **default {} static** (`:126-128`). Easings in gallery-keyframes: spring :323-327, impact :331-339 (cubic-out + bounce), flow :343-352, variableMotion :356-367 (**no endpoint guards; vt(1)>1 for v>0** — Rust guards t<=0/t>=1, divergence). Seek pure iff caller supplies progress from playhead; only callers are gallery tiles (wall-clock RAF). NO live TS monitor consumer; dock reads NO animation fields at all (static settled every animation).
- `computeAnimationStyle` CSS path (`gallery-keyframes.ts:240-312`): in-phase wall-clock-from-mount, playhead only gates out-phase; **no live caller** (dead/unwired). `getAnimations` legacy adapter likewise no caller.
- Clip-property keyframe engine separate: `engine/keyframe-engine/part_01.ts` sampleKeyValue pure in timeMs (:245-303), preset easing delegates WASM Rust authority (39 ids).
- lib/animation core evaluateEase contracts largely NOT wired to text (adapters pending per headers).
- Stagger: TS tiles per-word delay=i*stagger wall-clock; animatedWordIndices IGNORED by tile previews. Rust template: frame-quantised round(ms*fps), every word; Rust gallery per-word: listed indices only, delay=absolute word_index*stagger. staggeredLineReveal Rust = per-word opacity+translate_x (no line grouping); TS canvas mutates xPos cumulatively in word loop (defect, preset-gallery-panel.tsx:209).

## Tiles
- Animation cards ×2 duplicates (gallery passes caption hint true `part_01.tsx:222`; text section omits `animations-section/part_01.tsx:254` — glow-domain divergence post-TXT-017). RAF from mount, replay loop, all 12 gallery keys resolve → animate; corpus names never iterated. Initial paint settled until first RAF. animatedWordIndices ignored.
- Preset canvas tiles: unconditional RAF, linear progress no easing; 9 cases (fadeIn, slideUp, scalePop 0.6→1, bounce, pulseGlow scale-only, wordReveal=opacity-only, softFocus .87+blur9, karaoke .3/1, staggeredLineReveal). slideUpImpact/typeIn → static. Constants match Rust template constants; easing linear vs Rust easeOutBack. D12 canvas verified: hardcoded words :137, boxOpacity ignored :129-135, stroke width*100 :260, glow/shadow single-slot overwrite :247-270, shorthand-only :247-262, fonts 400-only :341-346. First paint settled flash via draw(now+10000) :294.
- Floating picker: CSS-keyframe live tiles only 12 keys w/ empty previewUrl; others static webp. Caption picker + control-item animations: static webp only.
- Dock: static for every animation (no anim/progress/RAF code).

## Rust routing (LOAD-BEARING corrections to D10)
1. Config parse `animation_eval/config.rs:51-113`: gallery from details.animations (only in.direction read); template legacy details.animation/animationDuration; animDurationMs vs animationDuration NEVER cross-read.
2. Precedence `typography_eval/builder.rs:713-716`: gallery Some (animations object exists even in:null) blocks template fallback.
3. Applier writes animations{in:{name:entry},out:null,loop:null}+animDurationMs, NOT legacy keys (`caption-template-apply.ts:244-253`). **Consequence: corpus names in applier-shaped clips → gallery branch → resolve_gallery_animation None → STATIC. Complete template evaluator (word_animation.rs:309-355, easeOutBack scalePop, easeOutBounce bounce, softFocus blur) reachable only via legacy details.animation shape.** Golden fixtures may carry both shapes (certification project.snapshot.json:93-94 grep) — runtime confirmation NOT TESTED in audit C.
4. Double production: (a) animation_eval → WordLayout.anim_* (builder.rs:796-800); (b) gallery::evaluate_dynamic → typo.dynamic (clip_eval/typography.rs:236-242). Renderer folds BOTH no dedup (pipeline.rs:157-192); per-word factor applied twice for listed words (gallery.rs:555-565). Structural, not merely possible. (Corroborates Audit B §5 D10 + pipeline.rs:172 dyn fold.)
5. Two gallery implementations diverge: typewriter (a) STATIC `styles.rs:138` vs (b) reveal cuts `gallery.rs:498-519`; flipEntry (a) 2D rotation vs (b) fade-degraded parity_verified:false; spin agrees.
6. Dropped: composition[]/durationInFrames/ease/previewUrl (config reads name only); complex legacy preset names → STATIC; out/loop.direction dropped; template easing authored `caption-template-types.ts:192` never written/read, canonical hardcodes "ease-out" (word_resolve.rs:892); impact/motion ignored in template path; animatedWordIndices ignored template path; gallery blur channel lost (FrameStyle no blur); template rotation hardcoded 0.0; **SoftFocus canonical kind collapses to fade-in** (no SoftFocus variant, animation_kind_for default); canonical meta reads legacy keys only, phase="loop" for inactive words (word_resolve.rs:890).
7. Seek: Rust evaluators pure in rel_ms / frame-quantised (3 rounding points) — deterministic per (time,fps).

## Test inventory (existing)
TS: css-keyframes.test.ts (23, gallery names only; unknown→{} pinned :153), animation-catalog-compat (6), animation-core-easing/time/interpolate (6/5/6), animation-adapters (5), animation-drivers (7), animation-gestures (5), animation-schedulers (8), animation-preview-style (6), globalization-animation-presets (3), degraded-transitions-parity (3), agent-harness animation subset, bodoni-radiance-template (`softFocus` applier patch assert :43-45).
Rust: animation_eval/tests.rs (35), tests_browser_ref (1 browser golden grid), word_animation inline (11), gallery inline (13), typography_eval caption_animation frame-based (:518), word_resolve canonical animation meta (3), GPUI model/patch tests.
GAPS: no TS test corpus names through computeFrameBasedStyle; no Rust integration test routing applier-shaped corpus clip mid-animation (settled goldens wouldn't catch).

## D10/D12 verdicts (animation scope)
- TS frame switch lacks corpus names: VERIFIED stronger — corpus names don't reach TS rendering at all (dock/resolver ignore animations).
- CSS map lacks corpus: VERIFIED (+dead path).
- Canvas 8/10 linear constants match: VERIFIED (slideUpImpact/typeIn static).
- Rust covers all names: QUALIFIED by routing (§4.3) — pixel/mid-anim runtime confirmation pending campaign probe.
- Two divergent Rust gallery impls: VERIFIED.
- Double-application: VERIFIED structural.
- D12 canvas items: VERIFIED. R5/R6 picker stroke items not inspected by C (covered by A).
