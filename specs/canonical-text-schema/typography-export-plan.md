# Typography Export — Technology Pipeline Plan

Status: APPROVED (with Export Forensics addition)
Scope: native text/caption export parity with editor preview

## Architecture rule

> Every editor typography property must belong to a rendering technology,
> every technology must have a canonical evaluator, and every evaluator must
> produce a renderer-independent intermediate state.

Chain: EDITOR PROPERTY → TECHNOLOGY → CANONICAL FIELD → EVALUATOR →
EVALUATED TYPOGRAPHY → RENDER TECHNOLOGY → PARITY TEST

## Technology categories

1. Content (text/words/timing) — mode = StaticText | Caption
2. Layout (lines, positions, wrapping, alignment, spacing)
3. Paint (fill, gradient, stroke, shadow, glow, boxes)
4. Geometry (position/scale/rotate/flip of the typography block)
5. Animation (gallery in/out/loop, caption karaoke, stagger) → produces
   `TypographyDynamicState`, never paint
6. Reveal/Mask (typewriter wipe; future clip-path reveals)
7. Handwriting (StrokePath render technology — deferred with explicit
   capability diagnostic)
8. Compositing (opacity/blend/masks — downstream of typography surface)

## Current state (verified anchors)

- Snapshot L0–L1: `video-editor/src/features/editor/render/native-export-adapter.ts:531`,
  `native-export-runtime/crates/snapshot/src/project_state.rs`
- Clip dispatch + typography assembly: `evaluation/src/clip_eval.rs:10`,
  `evaluate_typography` at `clip_eval.rs:612`
- Caption layout TS parity: `evaluation/src/typography_eval.rs:1310`;
  TS twin `render/shared/caption-layout.ts:170`
- Word overrides: `evaluation/src/word_resolve.rs`; registry
  `feature_registry.rs:22` (~100 keys)
- Caption word animation port pattern: `word_animation.rs:376`
- Static paint stack: `text_render_ir.rs:531` → `text_renderer.rs:314`
  → `render_word_with_font:1030`
- Geometry split: `renderer/src/lib.rs:332` identity-vs-transform branch
- Canonical layer: `canonical.rs:330`, schemas in this directory

## Gaps

1. Gallery clip animations (in/out/loop): only TS math in
   `player/animated/css-keyframes.ts:405` + phase selector
   `AnimationOverlay.tsx:46`. Zero Rust counterpart.
2. Per-word gallery entry: `player/items/text.tsx:53-84`.
3. Typewriter reveal (`clipPath inset`).
4. Handwriting: per-char SVG stroke draw (`HandwritingText.tsx`) — no native
   technology. DEFERRED with capability diagnostic.
5. Registry lacks parity dimension.
6. Animation state is caption-only; renderer receives no generic dynamic state.

## Phases

### Phase 0 — Baseline audit
Export representative text + caption clip with NER_DUMP_SNAPSHOT=1 EXPORT_DIAG=1;
record lost_properties()/feature_coverage() → gap-audit.md.

### Phase 0.5 — Export Forensics foundation (cross-cutting, BEFORE feature work)

Formal subsystem observing L0–L6 without becoming rendering logic:

| # | Deliverable |
|---|---|
| 1 | export_id correlation |
| 2 | frame_id/timestamp correlation |
| 3 | L0–L6 stage events |
| 4 | Property lineage (detail key → technology → canonical field → evaluator → IR field → renderer → parity status) |
| 5 | Typed failures (SNAPSHOT_INVALID, PROPERTY_UNKNOWN, PROPERTY_DEFAULTED, EVALUATION_FAILED, RASTERIZATION_FAILED, RENDER_NODE_FAILED, GPU_EXECUTION_FAILED, SOURCE_FRAME_MISSING, ENCODER_FAILED, MUX_FAILED, PARITY_MISMATCH, ...) with severity INFO/WARNING/ERROR/FATAL |
| 6 | Stage timing (per-stage duration_us; aggregates p50/p95/p99/max) |
| 7 | First-divergence detector (expected-state chain comparison) |
| 8 | Verbosity modes NORMAL / DIAGNOSTIC / FORENSIC + frame/clip filters |
| 9 | Machine-readable JSON trace |
| 10 | Human-readable export summary |

Existing infra to build on: `ner_forensic` (stage capture), `export_diag`,
`diag.rs`, `feature_coverage`, `lost_properties`.

### Phase 1 — Module boundary refactor (zero behavior change)

New tree `crates/evaluation/src/typography/`:
mod.rs (re-exports), content.rs, layout.rs, paint.rs, geometry.rs,
animation/{mod.rs, word_state.rs, gallery.rs}, reveal.rs.
All existing tests stay green after this phase.

### Phase 2 + Phase 5 — Canonical dynamic IR + consumption (ATOMIC)

`types.rs`: add `WordRenderState {visible, opacity, scale, translate_x/y,
rotation_deg, reveal_x}` and `TypographyDynamicState {container_*,
words[]}`; `EvaluatedTypography.dynamic: Option<...>` (None = static).

Single insertion point: end of `evaluate_typography` (clip_eval.rs).
Renderer (`text_renderer.rs::render_text`): skip invisible words, multiply
opacity, scale/translate about block pivot, mask glyph columns by reveal_x.
Container state feeds existing temp-buffer transform branch.

### Phase 3 — Gallery animation engine

`typography/animation/gallery.rs`:
- Spec table: 14 names → ~8 parameterized Modes (alias map = exact port of
  resolveGalleryAnimation).
- Line-for-line easing ports: spring/impact/flow/variableMotion/lerp from
  css-keyframes.ts.
- Phase selector port from AnimationOverlay (in ≤50% clip → loop → out ≥50%).
- Parity goldens: Node script dumps {name × progress × impact × variability}
  grid to JSON; Rust test compares.

### Phase 4 — Per-word entry + Reveal technology

`typography/reveal.rs`: RevealKind::{None, HorizontalWipe}.
evaluate_dynamic() merges two producers into TypographyDynamicState:
caption karaoke (word_animation.rs) + gallery container/per-word entry
(text.tsx:53-84 math: idx * perWordStaggerMs stagger, out reverse progress).

### Phase 5 — (merged into Phase 2)

### Phase 6 — Registry upgrade

Coverage gains ParityVerified. New keys: animations, animatedWordIndices,
animDurationMs, perWordStaggerMs, impactIntensity, motionVariability.
Capability matrix lives in gap-audit.md.

### Phase 7 — Handwriting decision gate

DEFERRED with explicit capability diagnostic (PROPERTY_UNSUPPORTED +
handwriting-deferred warning). No knowingly-wrong approximation.

## Verification strategy

- cargo test per phase (existing tests must never regress)
- TS↔Rust golden JSON for gallery math
- Frame-diff preview vs exported MP4 frames at validation milestones
