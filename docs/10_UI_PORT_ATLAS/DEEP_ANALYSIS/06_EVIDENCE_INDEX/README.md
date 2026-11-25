# Evidence index — proof for every claim

This folder is a **link index**, not a copy of binaries. Every map entry cites one or more of these.

## Evidence kinds

| kind | Location | Used for |
|---|---|---|
| `source` | `apps/editor-ui/src/**`, `apps/native-gpui/src/**`, `rust/**`, `apps/desktop/src-tauri/src/**` | behaviour, commands, state |
| `measurement` | `docs/UI_PARITY_ATLAS/measurements/*.json`, `docs/all-about-front-end/measurements/*.json` | exact rects, strings, counts, z |
| `capture` | `docs/UI_PARITY_ATLAS/captures/{react,gpui,superimpose,diffmaps}/*.png` | visual proof at a moment |
| `test` | `verify/*.txt`, `cargo test` verbatim tails | mutation checks, green state |
| `decision` | `docs/CODE_PORT_ATLAS/07_DECISIONS.md`, `docs/UI_PARITY_ATLAS/DECISIONS_R13.md`, `DECISIONS_GPUI_PORT.md` | scope and precedence |

## Files to be produced

- `manifest-evidence.csv` — manifest path → evidence kind → evidence path → claim id.
- `coverage-proof.md` — verbatim output of `tools/check_coverage.ps1` showing 100% read coverage.
- `source-citation-index.md` — file → what it proves → which map entries reference it.

## Rule

A claim with no evidence path is not a claim; it is a guess and must be marked `inferred: true`.
A claim with `inferred: true` can never satisfy an acceptance gate.
