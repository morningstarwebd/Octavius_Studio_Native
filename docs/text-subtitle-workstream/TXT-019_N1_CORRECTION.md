# TXT-019 — N1 correction: horizontal-bar patches preserve effect layers

Defect (TXT-018 N1, P1 data loss): `textStrokePatch`/`textShadowPatch` in
`control-item/clip-compat.ts` rebuilt `effects.stroke/shadow` as a single
layer from `layers[0]` display values, silently deleting every additional
authored layer on ordinary horizontal-bar edits
(`basic-text.tsx:113-125`, `basic-caption.tsx:144-156` dispatch these).

## Red-first
`tests/clip-compat-layers.test.ts` (11 tests) authored before the fix:
**4 pass / 7 fail** pre-fix (`evidence/TXT-019-red.log`) — preservation,
disabled-state, width-0-retention, zeroed-shadow-retention and persistence
fixtures fail (3 layers → 1, width 0 → 0 layers); legacy-conversion,
shorthand-shape and purity pins pass (behaviour TXT-019 must not change).

## Correction (clip-compat.ts only)
- `copiedLayers()` deep-copies an existing layers array (object entries
  spread-copied); patches edit a copy of `layers[0]` — the layer the bar
  displays (width/color for stroke; x/y/blur/color for shadow) — and
  retain every other layer verbatim (order, per-layer `enabled`, unknown
  fields). Kind-level unknown fields retained via spread.
- Kind `enabled` derives from resulting first-layer activity
  (width>0 / shadow nonzero); disabling the kind RETAINS layers
  (first layer zeroed) so re-enabling loses nothing.
- Absent-kind/legacy conversion and shorthand `{width,color}` shapes keep
  exact pre-fix synthesis behaviour (N4 untouched, pinned by test).
- Legacy neutralisers unchanged (`borderWidth:0`, `borderColor:"transparent"`,
  `boxShadow:undefined`); input details never mutated (purity test).

## Approved expectation updates (text-canonical-writers.test.ts)
Two TXT-002 expectations encoded the deleting behaviour (`width 0 →
{enabled:false,layers:[]}`): updated to retained-layers semantics with
in-test justification comments. All other pre-existing expectations pass
unchanged. Focused result: **19/19 PASS** (`evidence/TXT-019-focused.log`);
related suites (per-word-effects, preview-style-parity, template-layers,
padding, glow, animation-preview, preset-params, template-contract)
**59/59 PASS**.

## Verification
- Golden gate: **62/62 PASS unchanged** (`TXT-019-golden-gate.log`) — no Rust/spec change.
- Production build exit 0 (1536MB cap), BUILD_ID `LYN7oHOh9Qq6MzcaIE2Qz`.
- Browser (CDP, prod build): seeded caption with 3 stroke + 2 shadow
  layers → bottom-bar Stroke width edit 2→7 through the bar's own input →
  storage read-back: layers[0] width 7, layers[1] (enabled) and
  layers[2] (enabled:false) intact, shadow untouched; identical after
  reopen (`evidence/TXT-019-bar-probe.json`, captures hashed in index).
- Shadow bar edit in browser: not clicked (unit+persistence covered) — runtime PARTIAL on that sub-path; native NOT TESTED.
- Certification FAIL (N9), N4, N5 untouched by design.
