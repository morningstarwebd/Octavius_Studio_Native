# P05 — independent audit (fresh session)

A separate general agent inspected the source without modifying files. Verdict was **FAIL** with
four high-severity defects, two medium and two informational findings. All code defects were
remediated and re-verified.

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | **high** | "None" animation card was inert; React clears animations to all-null. | **Fixed** — `animation_command(0)` writes `{in:null,out:null,loop:null}`. |
| 2 | **high** | Mode wrote native-only `wordLayoutMode`; React reads `wordBehavior.layoutMode/mode` (lowercase). | **Fixed** — `mode_command` merges into `wordBehavior`, writes both keys, preserves existing behaviour fields; DTO reads it back. |
| 3 | **high** | Case control always wrote `textTransform:'none'`; React offers four options. | **Fixed** — `commands_for_edit` cycles none→uppercase→lowercase→capitalize from current engine state. |
| 4 | **high** | Preset used the gallery card accent as `color`; React uses `colors.text` (24/30 mismatched). | **Fixed** — keyed `text_color_for_preset` table ported from `caption-templates.ts`; mutation `deep-glow → #FF00FF` RED, restored GREEN. |
| 5 | medium | Duplicate glyph element ids (`sub-glyph-2/3` from style and decor rows). | **Fixed** — ids now `sub-{style|decor|align}-{index}`. |
| 6 | medium | Tests sampled metadata and enshrined wrong behaviours. | **Fixed** — full 13×5 metadata comparison, card/defs index alignment, all 8 format targets, multi-selection/mode/cycle tests. |
| 7 | info | P05 process artifacts missing. | **Fixed** — check card, verify tails, ledger row, progress state added. |
| 8 | info | Dead `apply_gallery_command` helper. | **Fixed** — removed. |

## Confirmed by the audit (no defect)

- Animation metadata and payload shape match React exactly; multi-selection and Store path correct;
  font-size clamp/serialization correct; effect toggles preserve layers; format B/I/U/S and +2/+4
  offsets correct; Fill/Gradient inert; full-template expansion honestly Deferred; line limits
  compliant (260 / 226 / 309 / 1309).

## Carry-forward

Full caption-template expansion (per-word override maps, gradient/background), per-word selection UI,
textarea editing and native font loading remain Deferred. No GPUI click-driver E2E.
