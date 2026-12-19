# MASTER EXECUTION ROADMAP

> **DRAFT for human review.** Reconstructed from repository evidence on
> 2026-12-17. No new investigation was started; no phase was advanced.
> Phase scope for EO04–EO18 is not defined in repository evidence.

## Status vocabulary

| Status | Meaning |
|---|---|
| `ACCEPTED / CLOSED` | Human-accepted; acceptance evidence recorded |
| `COMPLETE (AUDIT)` | The assigned read-only investigation was delivered |
| `ACTIVE` | Currently executing; must not be interrupted |
| `PAUSED` | Explicitly halted; do not resume without instruction |
| `IN PROGRESS` | Started, not yet concluded |
| `BLOCKED` | Cannot proceed until a named blocker is resolved |
| `NOT DEFINED` | No repository evidence defines scope or acceptance |
| `NOT STARTED` | Defined, but no work begun |

## Phase table

| Phase | Name / area | Status | Evidence location | Notes |
|---|---|---|---|---|
| **EO01** | Architecture simplification: remove unused vendored Transit DAW, retain cpal fork | **ACCEPTED / CLOSED** | `docs/architecture-replacement-audit/EXECUTION_01_COMPLETION_REPORT.md`, `EXECUTION_01_CLOSURE_ADDENDUM.md`, `baseline/` | 1,552 tracked files removed; engine workspace 47 → 15 members; shell build exit 0; playback suite parity 0 new failures (partitioned); cold-start smoke blocked by environment |
| **EO02** | Craft ecosystem provenance, dependency and integration audit | **COMPLETE (AUDIT)** | `EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md` (untracked) | Read-only. Retain active FilmCraft-derived DSP/renderer code and RNNoise; naming separated from removal; attribution repair pending |
| **EO03** | Technology exploration / dependency decision programme | **IN PROGRESS** | `execution-03/` (untracked) | Split below |
| EO03-CRAFT | Craft dependency feature minimisation + attribution repair | **IN PROGRESS** | `execution-03/baseline/` | Resumed 2026-12-18 after EO03-TEPA-A closure; manifest-only candidate narrowing (see `phases/EO03.md`) |
| EO03-TEPA-A | Technology exploration & performance audit, part A | **CLOSED (2026-12-18)** | `execution-03/tepa-a/` | Closed on existing evidence; `EO03_TEPA_A_CLOSEOUT_ADDENDUM.md` records provenance, corrections and verification. No benchmark re-run |
| EO03B | Technology exploration & performance audit report | **COMPLETE (AUDIT)** | `EXECUTION_03B_TECHNOLOGY_EXPLORATION_PERFORMANCE_AUDIT.md` (untracked) | Read-only; framework candidates qualified, none adopted |
| **EO04** | *Not defined in repository evidence* | **NOT DEFINED** | — | Provisional topic in the coordinator brief only (see `phases/EO04.md`) |
| **EO05** | *Not defined* | **NOT DEFINED** | — | — |
| **EO06** | *Not defined* | **NOT DEFINED** | — | — |
| **EO07** | *Not defined* | **NOT DEFINED** | — | — |
| **EO08** | Canonical frame contract (frame/colour representation, conversions, bridges) | **IN PROGRESS (2026-12-18)** | `docs/engineering-control/phases/EO08.md` | Increments 1/2a/2b/3a/3b/4/5a done: contract types + invariants (`ner-color::frame`), source colour metadata model/capture/propagation (`ner-color::source`, ffprobe), decoder/renderer/encoder bridges, explicit canonical↔GPU boundary (`ner-gpu`) and increment 4 parity/precision gates for representative effects/transitions (real GTX 1650/Vulkan, 0–1 LSB; kernels and production renderer unchanged), tested with measured FFmpeg/GStreamer evidence; runtime/preview/export migration (5b/6) and full regression (7) outstanding. Scope defined 2026-12-18 by human directive |
| **EO09** | *Not defined* | **NOT DEFINED** | — | — |
| **EO10** | *Not defined* | **NOT DEFINED** | — | — |
| **EO11** | *Not defined* | **NOT DEFINED** | — | — |
| **EO12** | *Not defined* | **NOT DEFINED** | — | — |
| **EO13** | *Not defined* | **NOT DEFINED** | — | — |
| **EO14** | *Not defined* | **NOT DEFINED** | — | — |
| **EO15** | *Not defined* | **NOT DEFINED** | — | — |
| **EO16** | *Not defined* | **NOT DEFINED** | `docs/engineering-control/phases/EO16.md` | KI-19 combine stale-head fix **COMPLETE** 2026-12-17 (implemented + tested; live WebView2 E2E not run — KI-02). Phase scope beyond KI-19 remains undefined. |
| **EO17** | *Not defined* | **NOT DEFINED** | — | — |
| **EO18** | *Not defined* | **NOT DEFINED** | — | — |

## Cross-cutting track

| Track | Status | Evidence |
|---|---|---|
| **Engineering Productivity** (Rust / Next.js / Tauri builds and tests) | **IN PROGRESS / UNKNOWN** | `docs/build-performance-audit/BUILD_PERFORMANCE_AUDIT_SCOPE.md`; measurements incomplete |
| **Rendering precision waves** (human-directed, outside EO numbering) | **Wave 1 COMPLETE · Wave 2A COMPLETE (accepted 2026-12-19) · Wave 2B IMPLEMENTATION COMPLETE (substantial completion accepted 2026-12-19, formal acceptance pending) · Wave 2C ACTIVE** | `CURRENT_PROJECT_STATE.md` §3.1, §4; `ACTIVE_WORK_REGISTER.md` AW-20261219-01/02/03; AD-10..AD-13 |

## Governing rules for this roadmap

1. No phase starts from this document alone; the coordinator must write scope,
   permissions and acceptance criteria first.
2. Investigation phases that are read-only may run in parallel when they do
   not touch the same working tree or compete for build resources.
3. Implementation phases require an approved scope, a worktree strategy, and
   integration gates.
4. Every phase closes against its own acceptance criteria with evidence.
5. A green build or test suite is not phase acceptance.
6. EO numbering is an execution grouping, not a statement that all phases are
   equally sized or sequential.
7. The roadmap does not mark any `PROPOSED` architectural decision as
   approved.

## Uncertainties

- EO04–EO18 have no repository documents. The coordinator brief suggested
  provisional topics, but they are unapproved and must not be treated as scope.
- Whether `rename/catalogue-rebrand` or `main` is the canonical reference for
  GitHub-visible language statistics is unresolved; local `origin/main` is
  stale.
- The engineering-productivity audit may already have its own owner; check
  before assigning it.
