# Baseline report — the seven pre-existing full-suite failures

Date: 2026-11-27
Scope: `apps/editor-ui` full test suite, measured before and independently of the
React menu-adoption batches. This report **classifies** failures; it does **not**
edit test expectations, source, or configuration to make the suite green.

## 1. Provenance of the measurement

| Item | Value |
|---|---|
| Log | `C:\Users\jishu\AppData\Local\Temp\opencode\full-suite-menu-serial.log` |
| Run mode | **Serial** (`node --import tsx --test tests/*.test.ts` with a single worker). Parallel attempts exhausted memory and were killed; those runs are **not** evidence and are not cited. |
| Totals | `tests 3725`, `pass 3718`, `fail 7`, `duration_ms 372883.371` (~6.2 min) |
| Re-check | The seven failing files were re-run together after the menu-adoption work: same seven failures, exit code 1. The two file-level failures were also re-run individually to capture their exact errors. |

## 2. Determinism

All seven are **deterministic** on this machine: the same assertions fail on the
serial full run and on a targeted re-run of just those seven files. None is a
timing flake, an ordering artefact of the parallel OOM runs, or a failure that
appeared only after the menu-adoption changes.

## 3. Relation to the menu-adoption batch and to prior user work

The working tree contains extensive pre-existing, uncommitted user work (native
Rust export/VCS changes, caption-template and keyframe work, colour-workspace
edits, and several new untracked test files). The menu-adoption batch touched a
specific set of files: `menu-adoption/*`, `scene/guides/types.ts`,
`scene/interactions.tsx`, `engine-core.ts`, `engine-core/commands.ts`,
`engine-core/reducer.ts`, `navbar.tsx`, `menu-bar.tsx`,
`layout/keyboard-shortcuts-dialog.tsx`, `layout/resizable-panel-wrapper.tsx`,
`panels/project-panel.tsx`, `timeline/timeline.tsx`, `timeline/clip-clipboard.ts`,
and its own two test files.

**None of the seven failures names a file changed by the menu-adoption batch.**
Two failures read files that carry pre-existing user edits, and one failure is
itself a new untracked user test file with a harness mismatch. Details per row
below. "Prior user work" means edits already present in the working tree that
are unrelated to menu adoption.

## 4. Exact failures

| # | Test (exact name) | Location | Owning module / asserted file | Deterministic | Related to prior user work? | Release relevance |
|---|---|---|---|---|---|---|
| 1 | `the divider is draggable and the wipe keeps its own axis` — `the divider must be draggable` | `tests/compare-view-contract.test.ts:132` | Source-text assertion on `src/features/editor/panels/color-workspace/preview-surface.tsx` (asserted file is **not** modified; other colour-workspace files are) | Yes | No — pre-existing colour-workspace debt | Cosmetic/source-shape contract on the compare view; no project-integrity impact. |
| 2 | `no production editor source dispatches outside the audited allow-list` — `the native mutation boundary must not erode` | `tests/editor-dispatch-authority.test.ts:145` | `player/native-transport-driver.ts` and `scene/preview-transport.tsx` each hold one unlisted direct `engineStore.dispatch()` call; both files unmodified | Yes | No — pre-existing committed debt | **Governance/reliability debt**: the native mutation boundary has two un-audited direct dispatch paths. Relevant to the "no silent data loss" exit condition; must be triaged, not silently allow-listed. |
| 3 | `tests/effect-capability-manifest.test.ts` (fails at module load) — `ALL_EFFECT_KINDS must exist in rust/export/crates/gpu/src/executor/tests.rs` | `tests/effect-capability-manifest.test.ts:52`, thrown from module load at `:274` | Reads `rust/export/crates/gpu/src/executor/tests.rs` (native GPU effect-kind table) | Yes | **Yes, indirectly** — the asserted native file is modified in the working tree | **Capability-parity debt**: the UI manifest and native effect-kind table disagree. Relevant to "do not advertise unsupported functionality" and to export correctness. |
| 4 | `conventions: no transition-all` — `Use transition-colors / transition-[...] with explicit properties instead.` | `tests/frontend-conventions.test.ts:42` | Five unmodified files: `export-workspace/ui.tsx:226`, `color-workspace/gallery/camera-profile-cards.tsx:178`, `color-workspace/gallery/gallery-stills.tsx:185`, `color-workspace/tool-rail.tsx:67`, `color-workspace/tool-rail.tsx:85` | Yes | No — pre-existing style debt | Cosmetic/UX convention only; no data-integrity impact. |
| 5 | `session lifecycle issues its literals with camelCase args` — strict deep-equal mismatch | `tests/native-audio-transport-contract.test.ts:103` | `src/features/editor/bridge/native-audio-transport.ts` (unmodified). Current client emits `followTransport: undefined` on `octavius_audio_session_create`/`_play` and `{followTransport: undefined}` where the test expects `args: undefined`; expected values omit it. | Yes | No — pre-existing DTO drift | **Native IPC contract drift**: which side should own the optional field is unresolved. Do not simply relax the expectation; decide the contract first. |
| 6 | `tests/snapshot-keyframe-ids.test.ts` (fails at module load) — `Vitest cannot be imported in a CommonJS module using require()` | `tests/snapshot-keyframe-ids.test.ts:1` | The test file itself uses `import { describe, it } from "vitest"`, but the repo runner (`node --import tsx --test tests/*.test.ts`) loads it as CJS | Yes | **Yes** — this is a new untracked user-authored test file | **Harness incompatibility, not a product defect.** Blocks a green full suite; the keyframe-id behaviour it intends to cover is not verified by this runner. Use dynamic `import()` or run it under Vitest. |
| 7 | `grading and caption animation controls route render-affecting edits to Rust` — `panels/color-workspace.tsx imports the native-aware facade` | `tests/text-native-dispatch-contract.test.ts:83` | `src/features/editor/panels/color-workspace.tsx` (unmodified) does not import `dispatch-facade` | Yes | No — pre-existing committed debt | **Native mutation boundary debt** (same class as #2): render-affecting colour edits are not proven to route to Rust. Relevant to editor/native divergence. |

## 5. Classification summary

- **Blocks the menu-adoption batch:** none. All seven were present in the serial
  baseline before batch 2, and none references a batch-touched file.
- **Blocks the "Editor Integration & Reliability" exit condition:** #2, #3, #5 and
  #7 are architecture/contract issues that touch the native mutation boundary,
  capability advertising, or native IPC shape. #6 blocks a green full suite and
  leaves its intended coverage unverified. #1 and #4 are cosmetic/source-shape
  issues and can be treated as unrelated technical debt.
- **Do not change expected values to make the suite green.** In particular #5
  and #7 are contract questions (who owns `followTransport`, which dispatch path
  is authoritative), not stale assertions. Fix the implementation or settle the
  contract, then update the expectation as a separate, reviewed change.

## 6. Recommended handling

1. Keep this file as the baseline; do not fold these seven into any future
   feature batch report.
2. Triage #2/#3/#5/#7 as reliability work with an owner and a contract decision
   before claiming no silent data loss.
3. Fix #6 as a test-harness issue (dynamic import or a Vitest invocation) so its
   coverage actually runs.
4. Leave #1/#4 as classified cosmetic debt unless they block a release gate.
