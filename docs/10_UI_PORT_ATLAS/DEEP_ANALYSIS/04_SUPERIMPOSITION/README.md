# Superimposition — comparing the two maps on common ground

Pixel superimposition is one of three comparison layers here; the other two are graph comparison
(same element graph?) and behavioural bag comparison (`../05_VERIFICATION_SYSTEM/`).

## Files to be produced

| File | Content |
|---|---|
| `compare-matrix.json` | One row per mapped surface: web element id → GPUI element id → visual verdict → behaviour verdict → evidence |
| `gap-register.json` | Every difference classified as bug / documented-approximation / deferred / missing, with citation |
| `superimposition-plan.md` | Which surfaces are compared how, and the honest limits of the metric |

## Rules

- Manual rect superimposition via `compare_manual.py` is the visual method. Rect pairs are recorded
  explicitly; crop parity percentages are **indicative triage**, never ≤1 px proof.
- ≤1 px geometry is proven only from measured rects at both 1600×900 and 1536×864. The GPUI client
  offset (1539×844 vs 1600×900) is recorded, not hidden.
- A surface passes only when both the graph verdict and the behavioural verdict pass. Identical
  pixels with different behaviour is a **fail** (this is why the verification system exists).
- Every "missing" entry must either have an implementation plan entry (P03–P16) or a deferred
  citation. Nothing is silently dropped.

## Existing comparison evidence to reuse

`docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/measurements/R01..R28_*_compare.json`,
`p01_media_bin_final_compare.json`, `p02_timeline_quickbar_compare.json`, and
`S001..S100` scenario measurements. `docs/10_UI_PORT_ATLAS/all-about-front-end/measurements/` holds the authoritative
web geometry for every panel, drawer, dialog and workspace.
