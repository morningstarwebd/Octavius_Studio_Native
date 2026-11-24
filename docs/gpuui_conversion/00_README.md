# GPUI conversion — analysis index

Branch: `GPUI_conversion` (created from `react-globalization` at `12d66cf41`).

This folder contains the **pre-implementation deliverables** required by the
2026-11-23 engineering directive: replace Rune with GPUI for the native UI,
preserving the existing React product 1:1.

> Status: **ANALYSIS COMPLETE — PHASE 1 FOUNDATION IMPLEMENTED AND VERIFIED**.
> See `11_PHASE1_REPORT.md` for exact commands, counts and the captured window.
> Phases 2–6 are not implemented.

## Deliverables

| # | Document | Content |
|---|---|---|
| 1 | `01_ARCHITECTURE.md` | Revised GPUI architecture and crate boundaries |
| 2 | `02_COMPONENT_MIGRATION_INVENTORY.md` | React component → GPUI component inventory |
| 3 | `03_GPUI_API_DEPENDENCY_VERIFICATION.md` | Verified GPUI version/API facts with sources |
| 4 | `04_NATIVE_VIDEO_SURFACE_DESIGN.md` | Program Monitor / native video surface design |
| 5 | `05_STATE_AND_EVENT_ARCHITECTURE.md` | State, commands, events, thread boundaries |
| 6 | `06_PERFORMANCE_AND_RENDERING_STRATEGY.md` | Performance budget and invalidation strategy |
| 7 | `07_PHASED_MIGRATION_ROADMAP.md` | Phase 1–6 roadmap with gates |
| 8 | `08_TESTING_AND_VISUAL_REGRESSION.md` | Visual parity and test strategy |
| 9 | `09_RISKS_AND_OPEN_QUESTIONS.md` | Risks, unresolved questions, decisions taken |
| — | `10_PHASE1_FOUNDATION_SPEC.md` | Concrete Phase 1 file-level specification |
| — | `11_PHASE1_REPORT.md` | Phase 1 verification evidence and eight-state report |
| — | `12_PHASE2_PROGRESS.md` | Engine bridge, transport and native surface evidence |
| — | `13_PHASE2_3_PROGRESS.md` | Video placement math and engine-backed timeline evidence |
| — | `14_VISUAL_PARITY_PROGRESS.md` | Static panel chrome parity with the React golden |
| — | `15_FRAME_PIPELINE_FINDINGS.md` | Real frame chain, process boundary and placement correction |
| — | `16_PANEL_DRAWER_RESEARCH.md` | React drawer/subpanel/interaction research and GPUI mapping |
| — | `17_REACT_LAYOUT_GROUND_TRUTH.md` | Exact measured geometry/text/colors of the React Edit workspace (source of truth for GPUI) |
| — | `18_GROUND_TRUTH_ALIGNMENT.md` | Phase 3 pass aligning GPUI to that source; golden screenshot found stale |
| — | `19_FRONTEND_MIND_MAP.md` | Complete frontend mind map: topology, panels, controls, graphs, backend, states, traps |
| — | `20_FILE_INVENTORY.md` | All 1,134 editor-ui source files with line counts and group summary |
| — | `21_PANEL_BY_PANEL_PLAN.md` | Panel-by-panel execution order with a reusable work card and verification protocol |
| — | `22_SCHEMA_INDEX.md` | JSON Schema contracts and how to use them |
| — | `research/01_TEXT.md` … `research/10_TIMELINE.md` | Exhaustive per-domain source reads (~575 KB) |
| — | `schema/*.json`, `schema/validate.py` | Machine-readable panel/topology specs + validation (`19 specs PASS`) |

## Evidence legend

- **[V]** verified from a primary source in this repo or an official upstream source (URL quoted).
- **[D]** decision taken under this directive (rationale recorded).
- **[P]** proposed work — not implemented, not verified.
- **[U]** unresolved / unverifiable at analysis time.

## Ground rules carried into implementation

1. No Rune anywhere. **[V]** A search of every `Cargo.toml` and `Cargo.lock` in the
   repo found **zero** `rune` dependencies — the removal is a no-op on this branch.
2. No engine rewrites. Reuse `octavius-core`, `octavius-app`, `octavius-playback`,
   `ner-*` crates as-is.
3. React + Tauri remain the working UI and visual reference until feature parity
   is proven; no premature removal.
4. Visual parity is measured against `verify/n1-react-golden.png` (1600×900),
   not described subjectively.
5. Report using eight states: Implemented · Unit-tested · Contract-tested ·
   Integration-tested · E2E-tested · Independently audited · Deferred ·
   Not implemented. No "done" claims from compilation alone.

## Pre-existing documents (not modified)

- `docs/GPUI_NATIVE_UI_CONVERSION_PLAN.md` — untracked user document. It defines
  "GPUI" as a *pattern* (Win32 child HWND + wgpu `SurfacePresenter`) rather than
  the Zed framework. This directive supersedes that definition; the file is left
  untouched as user work. Its fail-closed / golden-parity rules are retained.
- `docs/AGENTS.md` — a separate audio-engine mission. `docs/STRUCTURE.md` states
  it is stored for record only and must not be treated as session instruction;
  the active task is this GPUI directive.
