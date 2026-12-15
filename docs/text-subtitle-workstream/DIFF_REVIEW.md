# Diff review — Text/Subtitle workstream (working tree vs HEAD 1b45ba323)

Qualification-phase review artifact. Feature scope is **frozen** (TXT-006
freeze record). Authored by the implementing session's source-level review of
the full `git diff` + untracked list; contract enforcement per slice is in
`ledger.jsonl` via `tools/text-subtitle-qc/text_qc.py check|gate`.

## Inventory

39 tracked files changed (+19,666 / −22,524 incl. generated spec), 7 new
source/test files, QC tooling + tracking docs untracked. No file outside the
approved areas: `apps/editor-ui/src/features/editor/{panels,control-item,player,render,data}`,
`apps/editor-ui/src/lib/animation/alias.ts`, editor-ui tests,
`rust/export/tests/tests/caption_template_suite_resolves.rs` (test harness
only), `specs/canonical-text-schema/caption-template-suite.json` (generated
fixture), `tools/text-subtitle-qc/`, `docs/text-subtitle-workstream/`.
Zero timeline/engine/bridge/native-store files changed. The untracked
`docs/audit-evidence-2026-12-13/` predates this workstream and is not part of it.

## Per-slice file attribution

| Slice | Files (summary) |
|---|---|
| TXT-001 | panels/{subtitle-panel,subtitle-edit-panel,preset-gallery-panel,text-properties-panel}.tsx, animation-gallery-panel/part_02.tsx, components/{presets-section,animations-section/part_01}.tsx, panels/utils/caption-targets.ts (new), tests/caption-selection-targets.test.ts (new) |
| TXT-002 | control-item/clip-compat.ts, basic-text.tsx, basic-caption.tsx, common/caption-words.tsx, animations.tsx, floating-controls/{animation-picker,text-preset-picker}.tsx, data/caption-template-apply.ts (animation part), lib/animation/alias.ts, tests/text-canonical-writers.test.ts (new); deleted 11 dead components (below) |
| TXT-003 | render/shared/caption-box-style.ts, player/styles/{part_01,index}.ts, panels/caption-preview.tsx, tests/preview-style-parity.test.ts (new) |
| TXT-004 | data/caption-template-{types,apply}.ts, floating-controls/caption-preset-picker.tsx (rewrite), common/preset-caption.tsx, deleted common/preset-picker.tsx, tests/caption-template-layers.test.ts (new), specs/.../caption-template-suite.json, tools/text-subtitle-qc/generate-template-spec.ts (new) |
| TXT-005 | panels/utils/animation-preview-style.ts (new), components/animations-section/part_01.tsx, animation-gallery-panel/{part_01,part_02}.tsx, tests/animation-preview-style.test.ts (new) |
| TXT-006 | rust/export/tests/tests/caption_template_suite_resolves.rs, specs/.../caption-template-suite.json (goldens), tests/bodoni-radiance-template.test.ts (canonical-shape assertions) |
| TXT-007 | control-item/clip-compat.ts (1-line default), tests/text-canonical-writers.test.ts (assertion) |

## Deleted components (11 + preset-picker)

Eight `control-item/common/subtitle-*.tsx` and three panel sections
(`appearance-section`, `caption-settings-section`, `caption-colors-section`),
plus `common/preset-picker.tsx` in TXT-004. Pre-deletion evidence:
`dead-component-audit.{md,json}` (static/dynamic/string/export references
across editor-ui src+tests and desktop src: 0 real references) and an
independent repo-wide `apps/` scan (0 real, 1 comment-only). `graft/` mirror
copies intentionally untouched.

## Critical-diff notes

- **clip-compat.ts (+162):** additive canonical readers/writers; legacy keys
  read as fallback, written only as neutralisers. Old projects keep their
  stored legacy values (readers prefer canonical when present).
- **caption-box-style.ts:** weak opacity helper replaced by the full
  Rust-fold semantics; at opacity ≥1 `#rrggbb` now serialises as
  `rgba(...,1)` — visually identical, string-different.
- **caption-template-apply.ts:** layered-effects expansion; single-object
  templates produce identical layers as before (unit-proven), declared
  opacities now honoured instead of forced 1.
- **caption-template-suite.json (38k lines):** generated fixture. Diff bulk
  is bodoni insertion at TS position 0, serde alphabetical key order, and
  refreshed values/goldens from the reviewed two-step regeneration — not
  hand edits. Do not hand-edit; regenerate via the documented sequence.
- **caption_template_suite_resolves.rs:** path fix (ancestors), panic on
  missing snapshot, opt-in `CAPTION_SUITE_WRITE=1` regeneration only.
- **Serialization/project loading:** no schema, DTO, or native-store changes.
  Only the shape of *new writes* to the existing free-form `details` bag
  changed (canonical keys), with legacy read fallbacks retained in TS and
  Rust. Existing project files load unchanged.

## Findings from this review

1. **TXT-007 (fixed, tracked):** `textBackgroundPatch` defaulted
   `boxOpacity` to 1.0 vs 0.8 everywhere else (panel/Rust/TXT-003 previews).
   Corrected to 0.8 with regression assertion; gate PASS.
2. **Observed, untouched (pre-existing):** `text-preset-picker` applyPreset
   writes `boxOpacity: 1` for text presets. Left as-is under freeze; include
   in TXT-004 visual qualification (decide deliberate vs defect with eyes on it).
3. **Retained, documented:** `caption-preset-plan.ts` (tested pure planner,
   now unwired by the TXT-004 picker rewrite) and floating pickers'
   same-`sourceUrl` group targeting (now scope-labelled). Both recorded in
   the TXT-004 ledger note; revisit only via a new tracked slice if
   qualification shows user-visible harm.
4. Line endings: `preset-caption.tsx` normalised to LF/no-BOM during review;
   `bodoni-radiance-template.test.ts` carries repo-standard CRLF (gitattributes
   normalises on commit).

## Verification state at freeze

Gates TXT-001…007 PASS with zero regressions (ledger). Full editor-ui TS
suite: 3999 pass, 4 remaining fails in untouched domains
(`color-matte-drop` ×2, `native-keyframe-mask-contract` ×1,
`timeline-native-authority-contract` ×1) — recorded as pre-existing.
Rust golden gate EXECUTES 62/62. Dev-server smoke at freeze: `GET / 200`,
clean compile. Runtime/visual GUI qualification remains open per slice
(`QUALIFICATION_CHECKLIST.md`).
