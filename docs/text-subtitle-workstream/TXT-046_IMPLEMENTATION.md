# TXT-046 — Control/default decoupling (implementation)

Baseline `c7c26c9af1c8` (ledger 370); freeze identity `115d272b62b0`.
Red-first: `tests/txt046-control-decoupling.test.ts` failing before
implementation (diff helper missing, dual-writes present, Elegant
apply mismatch).

## Change (only the two authorised files)

- `format-section.tsx`: new pure `diffStyleToggleWrites(prev,next)`
  exported; Bold/Italic `onValueChange` now writes **only changed**
  properties (toggling Bold preserves italic and vice versa).
- `text-section.tsx`: regular weight-face pick writes `fontWeight`
  only (no `fontStyle:"normal"` clearing italic); italic face entry
  unchanged (weight+style pair by design). `Elegant` preset apply
  now sets `fontStyle:"italic"` matching its preview (was `normal`).

## Evidence

- txt046 (5 tests) + `text-canonical-writers` + `header-shorthand`:
  **19/19 pass**; `tsc --noEmit` exit 0.
- Browser panel gate: **NOT TESTED** — production build predates
  this slice and panel tab switching is currently broken in the
  shared-tree build by the concurrent session's layout edits
  (TXT-045 environment note). Unit/source-scan proof covers the
  write-decoupling contract; live panel recheck belongs with
  whoever lands the layout work.
- Golden/Rust untouched.
