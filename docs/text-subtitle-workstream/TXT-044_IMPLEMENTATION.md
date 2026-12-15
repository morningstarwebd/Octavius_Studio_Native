# TXT-044 — Caption content fidelity (implementation)

Baseline `2ad1bce58212` (ledger 356); freeze identity `c93b55eab556`.
Red-first: `tests/txt044-content-fidelity.test.ts` (6 tests) failing
before implementation; existing `caption-text.test.ts` pinned
expectations retained unmodified and passing throughout.

## Change

- `panels/utils/caption-text.ts`:
  - `deriveEffectiveWords(text, words)` — empty-words fallback now
    tokenizes the FULL text via retokenizer (all tokens + authored
    breaks), replacing first-token-only derivation.
  - `retokenizeCaptionText`: identity-matched timing via LCS —
    exact-match tokens keep their timing across insertions;
    unmatched tokens between matches interpolate within the gap
    (or chain); unmatched outside matched range keep legacy
    by-position inheritance (replace/grow pinned semantics);
    NaN timings repaired finite as before.
  - `spacesBefore` recorded only for multi-space (>1) or leading
    spaces; single-space output shape byte-identical to before.
- `caption-preview.tsx`: consumes `deriveEffectiveWords`
  (effectiveLineBreaks fallback to derived breaks); breaker
  measurer accounts extra authored spaces in row-width decisions.
  Visual inter-word gap remains the fixed flex gap (recorded
  limitation; width accounting is exact).

## Evidence

- Unit: txt044 (6) + caption-text (pinned, unmodified) + txt043 +
  txt042 = **33/33 pass**; `tsc --noEmit` exit 0 (after declaring
  `spacesBefore` on dock `WordData`).
- Browser (rebuilt production, BUILD_ID `w7C3ZXagyAJvhrJNfz5xE`):
  `words=[]` + `HELLO WORLD` → dock `["HELLO","WORLD"]` (was
  `["HELLO"]`); `words=[]` + authored newline → 2 rows preserved.
  (`evidence/TXT-044-browser-check.json`, screenshots.)
- Golden unchanged (no Rust/spec touched).

## Exclusions honoured

No redo (045), control (046), sync (047), export (048), layout
semantics beyond measurer spacing accounting, or compositor work.
