# TXT-020 — N4 correction: auto-caption header writes canonical layered effects

## Defect (proven by trace)
`timeline/header.tsx:312-316` wrote shorthand effects —
`glow:{radius:18,color,intensity}`, `stroke:{width:0.06,color}`,
`blur:{amount:2}` — plus legacy `borderWidth:2`/`borderColor:#000`.
Grep proves header.tsx is the ONLY shorthand writer in `src`.
Every live consumer reads only canonical `{enabled,layers[]}`:
TS player resolver (`part_01.ts:177-221,226-310`), dock
`CaptionPreview`, EffectsSection, Rust `read_effect_layers`
(kind gate: missing `enabled` ⇒ no layers, `builder.rs:390-394`).
Result pre-fix: authored glow invisible on every surface; stroke
visible only through the legacy carrier (TS else-if; Rust D13 append).

## Canonical forms (from existing consumers/writers, not invented)
- glow/stroke: `{enabled:true, layers:[{...}]}` per template-apply
  (`caption-template-apply.ts:214-215` layered effects), EffectsSection
  writers and clip-compat patches.
- blur amount: `details.blur` scalar per template-apply:229-231
  convention. Live readers of clip `effects.blur` kind: none; of
  `details.blur`: only dead `calculateContainerStyles`
  (`part_02.ts:17`). Inert today — preserved faithfully, recorded.
- Legacy stroke: neutralised `borderWidth:0`/`borderColor:"transparent"`
  per canonical-writer pattern (template-apply:221-222).

## Correction (writer only; readers untouched)
- New `captions/auto-caption-effects.ts`: `autoCaptionEffectsDetails()`
  returns the canonical fragment with authored values verbatim
  (glow #A0D83E blur18 intensity1 spread0 opacity1; stroke #000 width0.06
  opacity1; blur 2; neutralisers).
- `header.tsx`: imports fragment (fresh object per caption inside the
  map), removes shorthand literal and the `borderWidth:2`/`#000`
  overrides. Factory clips, D13 append, readers: untouched.
- **Visible consequence (recorded, not guessed):** auto-caption stroke
  is now the authored 0.06 in preview AND export (was legacy 2px).
  0.06≈2px-at-32px-font as a fraction is a hypothesis about intent;
  numeric faithfulness chosen. User decision may revisit the value.

## Red-first evidence
- TS `tests/header-shorthand.test.ts`: characterization (shorthand →
  no glow, legacy 2px stroke) passes pre/post (pins readers);
  writer contract + preview evaluation + persistence **RED pre-fix**
  (module absent): 2 pass / 4 fail (`evidence/TXT-020-red.log`).
- Rust `txt020_*` (2 tests, characterization/pins — readers already
  canonical): canonical fixture → IR glow [14, 5.6] + stroke 0.06;
  shorthand fixture → glow empty, stroke only via D13 append (2.0).
  Both PASS pre- and post-fix (`TXT-020-rust-pins-prefix.log`).
- Post-fix: TS focused **25/25** (header-shorthand + canonical-writers
  + clip-compat-layers), related **91/91**, `tsc --noEmit` exit 0
  (empty log), Rust evaluation **383 lib + 110 PASS**, golden
  **62/62 unchanged** (`TXT-020-*.log`).

## Browser evidence
Production build (BUILD_ID `xE6A6gyDi99TfuGj3qpBm`): seeded clip carrying
the exact canonical fragment → dock computed style
`rgb(160,216,62) 0px 0px 14px, … 5.6px` + stroke `0.06px rgb(0,0,0)`
(`evidence/TXT-020-dock-probe.json`, capture hashed in index).
**Generation path itself NOT TESTED** (needs native ASR/profile —
not drivable headless); **saved shorthand clips in existing projects
unchanged** (no reader change, no migration — noted limitation).

Dimension states: source PASS (writer canonical) · unit PASS ·
contract PASS (golden unchanged) · integration PARTIAL (IR+resolver
pinned; generation unexecuted) · browser PARTIAL (dock evaluation
proven; generation NOT TESTED) · native NOT TESTED · visual
not_verified · export NOT TESTED at pixel level for auto-captions
(IR emission pinned) · performance NOT TESTED (writer-only change).
Certification FAIL (N9) preserved untouched.
