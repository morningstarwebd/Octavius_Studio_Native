# TXT-018 — Prioritised correction backlog (NOT authorised; each item = separate slice)

Rule: red-first per item (failing test/repro recorded before fix), smallest
justified correction, focused + regression + gate + identity + ledger.
Severity: P1 user-visible wrong output or silent data loss; P2 divergence/
unsupported-without-decision; P3 hygiene/evidence gaps.

## P1
1. **N1 clip-compat destructive collapse** — horizontal-bar stroke/shadow edit deletes extra layers (`clip-compat.ts:92,113,182-184`). Data loss. Fix: read/write full layer stack. Tests: multi-layer patch round-trip unit + existing clip-compat suites.
2. **N4/D13 header shorthand invisible** — auto-captions write `{radius}`/`{width}` shorthand effects; TS resolver+EffectsSection see nothing (`header.tsx:312-316`). Fix: write canonical {enabled,layers} at generation (or resolver accepts shorthand — prefer writer canon). Tests: header-shaped details unit (glow/stroke emitted).
3. **N5 applier routing bypass** — preset corpus animations STATIC in native path (gallery precedence + alias None). Fix options: route applier shape to template evaluator when name is corpus-only, or extend gallery alias to corpus names with template semantics. Tests: applier-shaped clip mid-animation IR/runtime test (t=100/250ms) + export frame diff.
4. **N6 gallery double-apply** — anim_* × dynamic both fold (`pipeline.rs:157,190-192`), per-word twice for listed words. Fix: single fold point. Tests: spy/count folded factors per producer; pixel diff gallery clip pre/post.
5. **D2 TS stroke/outline single-slot** — preview≠export for multi-layer/outline clips. Fix: layered emulation (multi text-shadow dilation approximations) decided with pixel evidence. Tests: computed-stack unit (2-stroke+outline fixture) + dock/cards pixels.
6. **D12 canvas tiles** — hardcoded words, boxOpacity ignored, stroke ×100, glow overwritten by shadow, shorthand-only reads. Fix tile renderer to consume canonical layers+opacity. Tests: tile-vs-applied computed comparison per P-fixture.
7. **D9-A fontUrl transport** — export font supply name-rebuilt; clip fontUrl dead. Decide: carry url+ps in IR/clip→font-store OR validate snapshot rebuild (bytes hash per face). Tests: fontUrl-bearing clip exports with identical bytes (hash) in bundled/keyless case; stale-url case.
8. **N9 certification drift** — committed fixture≠manifest hash. Decide authoritative side; regenerate manifest or fixture via CERTIFICATION_WRITE=1 with diff review (never blind). Tests: certification green + provenance note.

## P2
9. **D10 TS corpus animations + dock static** — port 8 missing names to frame switch with Rust constants/easings; decide dock animation rendering (playhead-driven) or explicit Unsupported. Tests: mid-progress unit values vs Rust evaluator table.
10. **D9-B resolution defects** — normal/regular miss, oblique dead-end, style-blind closest, ExtraBold order bug (`part_01.ts:445-446`, `word_box.rs:386-389`). Tests: lookup-chain unit per defect.
11. **D9-C shaping** — structural: adopt shaping (harfbuzz-class) in Rust text path or explicitly document Unsupported-complex-scripts. Tests: kern-pair/ligature/bidi/emoji width+position fixtures TS↔Rust.
12. **N2 wordBehavior.mode overwrite** (`layout-section.tsx:48-50`); **N3 batch effects routing** (`subtitle-edit-panel.tsx:157-229`); **A3 dock overlay-as-global**; **A5 duplicate opacity owners** — ownership fixes with routing unit tests each.
13. **D5/D6/D7 decisions** — implement or record Unsupported: justify placement, per-word align placement, wordWordSpacings consumption, breakMode/isolatePower/balance/breakRowScale (TS+Rust). No silent fallbacks.
14. **D15 gradients** — unify/document TS↔Rust angle conventions + opacity fold; **D8 dock double padding** spread-order fix; **D13 Rust dedup** legacy append skip when effects.stroke present. Tests: per-defect unit + golden additions where numerical.

## P3
15. **N10 TS failures** — color-matte×2 (actual undefined: find dropping hop), K1 count 6≠5 (mirror leg drift), drag literal stale (proven DI at timeline-drag-session.ts:124,151 — test update only, needs authorisation like any expectation change).
16. **D11 WS fps rounding** (`native-export-adapter/part_02.ts:347`) — send fpsNum/fpsDen like Tauri adapter. **D14** mid-animation golden samples (t=100/250ms).
17. **D9-D tiles weight** preload true weights; **A8 stops[]** consumption; **A9 caption-review** canonical reads; **A10 NaN guards** consistent writers; **A11** per-layer enable + outline UI decisions; **A12** word-mode reset 8/4; **A15** dead locals; **N12** variableMotion endpoints + SoftFocus kind.
18. **Evidence gaps** — paired preview/export pixel harness (needs display/native session); OS-pointer verification (needs physical desktop); systematic export benchmark (export_profile release run); H2/H3/H4 verifications from Audit B.

## Explicitly NOT in backlog (decisions recorded elsewhere)
D3/D4 implemented (TXT-016/017). D1 residual legacy-boxShadow enabled check folds into P2-14 tests.
