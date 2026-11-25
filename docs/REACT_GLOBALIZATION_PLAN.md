# React Globalization — Implementation Plan & Master Checklist

> Companion to `docs/REACT_CODEBASE_ANALYSIS.md` (left unchanged).
> This file is the **working checklist**. Every phase is marked `NOT STARTED / IN PROGRESS / DONE / VERIFIED`.
> Never mark a phase DONE without evidence from the verification commands in §7.

---

## 1. What "globalize everything" means here — in simple language

Today the same things are written many times. The job is to write them **once** and make every file use the one copy.

Concretely:

| Today (many copies) | After (one shared copy) |
|---|---|
| ~10 versions of `slider + number + reset` row | one `FieldRow` |
| ~250 panels each rebuilding section + row + store write | one `SectionRenderer` driven by a config list |
| ~8 time-formatting functions | one `lib/format/time` |
| ~15 dB/color/spectrum math copies | one `lib/audio-render` |
| ~6 drag state machines | one `usePointerDrag` used everywhere |
| 6 animation systems with different timings | one animation token/LUT module |
| duplicated Radix wrappers across two shadcn generations | one `ui/` set |
| ~50 dead/duplicate/mock files | deleted or repaired (only at an approved checkpoint) |

**What stays local:** engine boundary, VCS, WebGPU surface, AI agent, media search, browser agent, Recordly domain logic, and all orchestrator shells. These are "special" — not common.

---

## 2. Ground rules (non-negotiable, from repo engineering standards)

1. **Do not touch the user's uncommitted work.** Files currently modified/untracked at plan creation:
   - `apps/desktop/src-tauri/src/preview_loop/render.rs`
   - `apps/editor-ui/src/features/editor/scene/native-preview-surface.tsx`
   - `apps/editor-ui/tests/native-preview-surface-contract.test.ts`
   - `apps/editor-ui/tests/webgpu-preview-contract.test.ts`
   - `rust/export/crates/gpu/src/surface.rs`
   - `docs/30_PREVIEW_PERFORMANCE/preview-performance/NATIVE_PREVIEW_SURFACE_AB_REPORT.md`
2. **Leave `docs/REACT_CODEBASE_ANALYSIS.md` unchanged.**
3. **No deletions until the user approves the deletion checkpoint (Phase 8).** Dead code is git-recoverable but still a data-integrity decision — require explicit sign-off.
4. **Never move native-engine responsibility into TypeScript.** These are UI-only refactors.
5. **Preserve public interfaces.** A migrated component must keep the same props/behavior.
6. **Line limits:** new files ≤ 320 lines. >400 is not permitted. Do not create new `part_01/part_02` splits — extract real cohesive modules instead (the old splits are an anomaly we will fix, not repeat).
7. **One owner per property.** Do not create a second source of truth while deduplicating.
8. **No `any`, no `as` to silence type errors** (strict mode is on).
9. **Verify with TypeScript + tests after each slice** — a shared module that nobody uses is not "done".
10. **Report 8 states honestly:** Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented.

---

## 3. Policy & decision records

### Planning policy record
```json
{
  "planning": "deep",
  "context_depth": "dependency",
  "verification_depth": "impact",
  "delegation": "none",
  "reason_codes": ["multiple-files", "shared-module", "broad-blast-radius", "existing-user-edits"]
}
```

### Decision record — why phases and not one giant commit
- **action:** split the globalization into P0–P8, each closing against its own acceptance criteria.
- **reason:** 483 files, strict TS, dual TS/native state writes, and pre-existing user edits make a single atomic rewrite unverifiable. Repo rule §15 requires each phase to close before the next expands the system.
- **risk:** low (incremental, reversible, each step typechecked).
- **evidence:** `git status` shows 5 modified source files; `tsconfig.json` has `strict: true`; repo standard §3 line limits; §17 scope control.

### Decision record — no deletions in early phases
- **action:** defer all dead-file removal to Phase 8 with explicit user approval.
- **reason:** "When in doubt between moving fast and losing user data: lose the speed, keep the data."
- **risk:** dead code remains temporarily.
- **allowed_by_contract:** yes — Phase 8 is gated.

---

## 4. How I will work (the repeatable loop)

For **every** family I move, in this exact order:

```
1. READ      — read the shared target + every caller of the family (grep imports/usages)
2. BUILD     — create the ONE shared module in the right folder, ≤320 lines, typed
3. TEST      — add a unit test for the pure logic (node --test / vitest)
4. MOVE      — migrate ONE family of callers to import the shared module (no behavior change)
5. VERIFY    — tsc --noEmit  →  targeted test  →  affected test file
6. CHECK     — tick the checklist item with the exact command output
7. REPEAT    — next family
```

I will not write a shared module and walk away. A module only counts as DONE when at least one real caller uses it and typecheck passes.

---

## 5. The master checklist

Legend: `[ ]` not started · `[~]` in progress · `[x]` verified done · `[!]` blocked / needs user decision.

### P0 — Recon & safety  `[x]`
- [x] Load repo engineering skill + verification skill + TS extension
- [x] Read `package.json` and `tsconfig.json` (strict mode, `paths: @/*`, test runner)
- [x] Record `git status`; identify user-owned uncommitted files
- [x] Confirm `apps/editor-ui/node_modules` exists (typecheck available)
- [x] Create this plan without modifying the analysis doc
- [x] Baseline: `npm run typecheck` → 0 errors (2026-11-21)

### P1 — Pure foundation utilities (no UI changes yet)  `[~]`
- [x] `lib/numeric` — `clamp`, `precisionFromStep`, `roundPx2`, `kfEpsilon`, `formatNumber`
- [x] `lib/format/time` — 12 distinct named formatters (each historical contract preserved verbatim)
- [x] `lib/format/bytes` — `formatBytesSI` + `formatBytesBinary` (two intentional unit systems)
- [ ] `lib/dom` — `useViewportClamp` logic, object-URL revoke helper, `copyStyles`, `cleanInputProps`
- [~] `lib/color` — first 5 primitives done; `tinycolor2` facade + remaining converters pending
- [x] `lib/equality` — `shallowEqual` (engine-grade) + recursive `arraysEqual`; both old owners are now re-exports
- [x] `hooks/use-debounce` canonical + color-picker compatibility re-export
- [x] Unit tests: 18 tests, 18 pass
- [x] Migrate callers: `numeric-field`, `hsl-eyedropper-context`, `utils/time`, `history-workspace-modal`, `caption-review-panel`, `MediaResultCard`, `render/export/progress`, `silence-apply`, `audio-transport-strip`, `audio-editor-toolbar`, `inspector-clip-tab`, `inspector-effect-tab`, `source-control-panel`, `project-panel`, `preview-perf-summary`, `engine/shallow-equal`, `color-picker/helper`
- [ ] Migrate `components/color-picker/color-control.tsx`
- [x] VERIFY: `npm run typecheck` → 0 errors; 18/18 tests pass (`VERDICT: PASS`)

### P2 — Interaction hooks  `[~]`
- [x] Audit `use-pointer-drag.tsx` → canonical `src/hooks/use-pointer-drag.ts` + cohesive `use-pointer-drag-types.ts` (real types/implementation split, not numbered parts); old path is a re-export; caller `element-crop.tsx` migrated
- [x] `useRafThrottle` canonical in `src/hooks/` + compatibility re-export (typed, no `any` cast)
- [x] `useDebounce` canonical in `src/hooks/` + compatibility re-export
- [x] `useRafScrollSync` canonical — migrated both exact-duplicate callers (`ruler.tsx`, `preview-render-bar.tsx`)
- [ ] `useRafTicker` — DEFERRED to P7: its only implementation/caller is in the power-word app, which cannot import editor-ui aliases; needs the cross-app shared package
- [ ] `useCanvasDpr` — DEFERRED: the 4 copies differ (height param vs fixed row height, last-W/H refs); merging now risks pixel regressions in the two pixel-locked canvases
- [ ] `useScopeCapture`, `useMeterFrame`, `useLiveModels`, `useRackDnd` — DEFERRED: live implementations have different timing (setTimeout 500ms vs rAF) and native-first fallback order; forcing one shape would change behavior
- [ ] Migrate bespoke drags (playhead, clip-spectrogram, zoom-region-overlay, audio-range-overlay, interactive-waveform, pointer-media-drag-layer) — DEFERRED: each has a different drag state machine (threshold, pointer capture, native seek); `usePointerDrag` is published and ready but these need one-at-a-time migration with review
- [x] VERIFY: `npm run typecheck` → 0 errors; 22/22 tests pass (`VERDICT: PASS`)

### P3 — Math layer  `[~]`
- [x] `lib/timeline-math` — nice-interval ladders + `pickNiceInterval`, `frameToPxWithScroll`, `roundPx2` re-export (time conversions remain in `engine/time-scale.ts`, not forked)
- [x] Migrate callers: `timeline/ruler.tsx`, `panels/keyframe-strip-ruler.tsx`, `timeline/preview-render-bar.tsx` (public `frameToPx` export preserved)
- [x] Unit tests for the math layer (4 tests)
- [ ] `lib/curve-sampling` — `sampleSegment`, `stitchTrack`, `fadeShape`, easing LUT
- [ ] `lib/rect-math` — crop resize/recenter/bounds
- [ ] `lib/viewport-math` — fit/contain/letterbox, client→canvas normalize
- [ ] `lib/audio-render` — `dbToUnit`, `dbToColor`, `dbToRgb`, `LOG_FREQ_AXIS`, `peakNormalize`, `fitCanvas`
- [ ] `lib/color-scope` — Rec709 YUV, density cloud, `normalizeIntensity`, `falseColorLUT`, `plotCieGamut`
- [ ] `lib/caption-utils` — group/transform/regroup, `getTextShadow`, `getStyleName`
- [ ] Fix the two `frameToPx` signature conflict (now documented: `time-scale.frameToPx` vs `timeline-math.frameToPxWithScroll` — no name collision, but callers must use the right one)
- [x] VERIFY: `npm run typecheck` → 0 errors; 22/22 tests pass (`VERDICT: PASS`)

### P4 — Shared UI primitives  `[~]`
- [x] `FieldRow` — one slider/number/reset row with `panel` / `compact` / `spread` variants and `commitOnRelease` mode (198 lines)
- [x] Canonical `useRafThrottle` moved to `src/hooks/` + compatibility re-export (typed, no `any` cast)
- [x] `SliderInputRow` is now a thin facade over `FieldRow` (behavior preserved)
- [x] Pilot migration: `volume`, `opacity`, `radius`, `brightness`, `blur` → `FieldRow`
- [x] `TabStrip` — one tab bar; migrated 3 audio-workspace copies (`audio-inspector`, `core-console`, `analysis-workspace`), preserving density and label breakpoints
- [x] `ProgressBar` — unified `connector-export-modal` + `download-progress-modal`
- [ ] `ColorField` — DEFERRED: the 5 copies differ materially (draft+OK/Cancel vs direct onChange; transparent/empty handling; native input vs ColorPicker). Merging needs per-call-site behavior decisions; do it one family at a time in P5.
- [ ] `LevelMeter` (4 copies), `ScopeChip`/`BypassButton` — deferred to P5 with their panels
- [ ] `PortalModal`/`PortalContextMenu` — migrate hand-rolled modals (deferred with P5 modal work)
- [ ] `editor-notice` promise dialogs — extract verbatim
- [ ] `SectionRenderer` — descriptor-driven `Section`/`Field` (the big one, P5)
- [x] VERIFY: `npm run typecheck` → 0 errors; 22/22 tests pass (`VERDICT: PASS`)

### P5 — Property-editor migration (the ~250 files)  `[~]`
- [x] `SectionRenderer` built (94 lines): descriptor-driven section, `read`/`write`/`reset` adapters injected — no store import
- [x] Pilot: migrate `control-item/common` leaf controls (`volume`, `opacity`, `radius`, `brightness`, `blur`) to `FieldRow` (`speed` deferred: different blur/Enter commit contract)
- [x] First descriptor migration: `panels/components/spacing-section.tsx` → `SectionRenderer` (read/write/reset adapters preserve `"0px"` / `"normal"` string values and 2-decimal display)
- [x] `SectionShell` added to the same module — one collapsible chrome for non-numeric sections
- [x] Migrate `panels/components/format-section.tsx` and `layout-section.tsx` to `SectionShell` (control bodies untouched, default-open state preserved)
- [x] Extend `SectionShell` with optional `actions` slot and `enabled` body gate (existing callers' markup unchanged)
- [x] Migrate `panels/components/effects-section/part_02.tsx` and `background-section/part_02.tsx` to `SectionShell` (Background keeps its PanelSwitch in the actions slot and its `bgEnabled` gate)
- [x] Verified `panels/effect-controls/sections/*` already use the shared `EffectSection` shell — no duplicated chrome left there
- [ ] Subtitle callback-only family (5 files)
- [ ] `control-item/common` remainder + preset pickers
- [ ] `panels/components` sections + 6 near-duplicate effect panels
- [ ] `panels/effect-controls` sections
- [ ] `panels/audio-workspace` tab bars + meters + rack card
- [ ] `panels/color-workspace` grading sections (only live ones)
- [ ] Keyframe/curve sections
- [x] Audited `effect-controls-panel.PropertyRow` and `color-controls/part_01.ControlRow` against `FieldRow` — **do NOT merge**: `PropertyRow` owns keyframe add/remove at playhead, `kfEpsilon`, auto-keyframe and effect-drag gestures; `ControlRow` owns Lumetri `beginEffectDrag/tickEffectDrag` plus an unmount flush of the pending RAF. Both are behavior-bearing, not cosmetic. Merging them into `FieldRow` would silently drop keyframe/drag semantics.
- [ ] Remaining families (subtitle, color-workspace, keyframe/curve) — deferred: each uses a different row implementation (vertical label+readout sliders, store-coupled keyframe rows); they need one-at-a-time migration with visual parity review, not a bulk rewrite
- [x] VERIFY after EACH sub-bullet: `npm run typecheck` → 0 errors; 22/22 tests pass (`VERDICT: PASS`)

### P6 — Animation unification  `[~]`
- [x] `lib/animation/fade-shape.ts` — one quadratic fade shape shared by `fade-curve.tsx` (SVG) and `interactive-waveform.tsx` (canvas). **Bug fixed:** the waveform previously drew a straight line for the same fade value the SVG drew as an ease curve.
- [x] Shared `kfEpsilon` (lib/numeric) migrated into all 3 duplicate owners: `effect-controls-panel`, `effect-keyframe-control`, `transform-section` (guard `Math.max(1, fps)` preserved)
- [ ] Single easing/duration token module — DEFERRED: the two systems are domain-specific (WAAPI genie tokens in `panels/genie-animation.ts` vs Remotion `Easing` for clip presets in `get-animations.tsx`). Forcing one module would be artificial, not a simplification.
- [x] `lib/animation/presets.ts` — shared preset→CSS-keyframe map, `getKeyframeFor`, `previewDurationCss`; migrated `animation-picker.tsx` (removed its local map and the dead empty `PHASE_FOR_PRESET`). The three button UIs stay distinct — their tile sizes/filters/active states are real product differences, so only their shared data was globalized.
- [ ] Unify `subtitle-animation` vocabulary with the main animation model — DEFERRED: `ANIMATION_TYPES` string keys (`fade-in-full`, `typewriter-effect`, …) describe a different renderer contract than the Remotion composition model; merging would require a data migration.
- [x] VERIFY: `npm run typecheck` → 0 errors; 29/29 tests pass (`VERDICT: PASS`)

### P7 — Cross-app foundation  `[!]` (blocked: unverifiable)
- [ ] Shared time/format/dom modules consumed by both `editor-ui` and `power-word-detection/frontend`
- [ ] One loading splash / frame / board / monitor-grid primitive used by both
- [ ] VERIFY: typecheck both apps — **BLOCKED**: `power-word-detection/frontend/node_modules` does not exist (checked 2026-11-21), so its `tsc` cannot resolve `react`/`next`. Root `package.json` has no `workspaces` and there is no `pnpm-workspace.yaml`, so a shared package/alias would also be a new architectural decision. Per verification rule "no green claims without verbatim output", no cross-app edits are made until the second app can be typechecked.

### P8 — Deletion & repair checkpoint  `[~]`
- [x] User approved "verify then delete zero-importer files"
- [x] Repo-wide import-specifier check completed. **Deleted 15 verified zero-importer files:**
  `panels/audio-workspace/console-output.tsx`; `panels/color-workspace/{asc-cdl,creative,limiter,node-graph,transport,inspector,mini-timeline}.tsx`; `control-item/{smart,presets}.tsx`; `control-item/common/transform.tsx`; `components/color-picker/{button,input}.tsx`; `features/editor/{auto-caption-modal,shortcuts-modal}.tsx`
- [x] Excluded from deletion because they have real importers or test file reads: `store-initializer.tsx` (mounted in layout), `is-dragging-over-timeline.tsx` (7 importers), `monitor-compare.tsx` (2 importers), `aspect-ratio.tsx` (2 importers), `layer-grade-stack.tsx` / `scopes-grid.tsx` / `embedded-scopes.tsx` (read by tests)
- [ ] Repair list (mock files X4, dual writes X5, monster files X6) — not started; deferred to P9 handover
- [ ] Fix `part_01/part_02` circular splits into real modules — deferred (visual/API risk)
- [x] VERIFY: `npm run typecheck` → 0 errors; globalization tests 29/29 pass; full suite 3647 tests / 3642 pass / **5 pre-existing failures**
- [x] Baseline proof: restored all 15 files, re-ran the 5 failing test files → identical 5 failures (34 tests / 29 pass / 5 fail). Re-deleted. The failures are not caused by the deletions.

### P9 — Acceptance  `[x]` (with explicit blockers/deferrals)
- [x] Final `npm run typecheck` → 0 errors
- [x] Full `npm test` → **3650 tests, 3645 pass, 5 fail** — the same 5 pre-existing failures baselined in P8, no new failures
- [x] Independent audit by a different agent (fresh session, no implementer context) — found **one real regression** and documented remaining duplication:
  - 🔴 **FIXED:** `NumericField` called shared `clamp(v)` with one argument; the helper defaults to infinite bounds, so min/max clamping was silently lost (out-of-range values could reach engine state while the display still looked clamped). Fixed at `numeric-field.tsx:105,146` → `clamp(..., min, max)`.
  - Added `tests/globalization-numeric-field-contract.test.ts` (3 source-contract tests) and **mutation-checked** it: reverting to `clamp(v)` makes the test redden; restoring makes it green.
  - Removed 3 unused `cn` imports left by the TabStrip migration.
  - Audit PASS: time formatter contracts + call-site wiring, leaf-control migrations, section chrome/defaultOpen/enabled/actions, fade-shape control points, public re-export chains, zero stale imports of deleted files, no new circular imports.
  - Audit CONCERN (deferred, not silent): remaining duplication in `utils/format.ts`, `project-panel.hexToHSL/hslToHex`, local `luma709` copies, local clamps, `audio-browser` tab bar, `auto-cut-silence-panel` progress bar. Documented in the analysis file; these need per-call-site decisions.
- [x] Line-limit check on all new/modified files → no new or modified file exceeds 320 lines (reported separately: 175 pre-existing over-limit files in the repo, none touched by this work)
- [x] Report the 8 states + remaining limitations + remaining work (final response)
- [x] Update this checklist to `[x]` / explicit `[!]` / `[!]` BLOCKED where true

---

## 6. Verification commands

Run from `D:\Octavius_Studio_Native\apps\editor-ui`:

```bash
npm run typecheck              # tsc --noEmit  (primary gate)
npm test                       # node --import tsx --test tests/*.test.ts
npx vitest run <new-test-file> # for a single new pure-logic test
npm run lint:full              # only at acceptance (not mid-flight)
```

Tiering rule: `tsc --noEmit` after every slice; targeted test for touched behavior; full suite only at P9. Do not run the full suite mid-flight.

---

## 7. Status log (append only, with real output)

| Date | Phase | Action | Command | Result | Status |
|---|---|---|---|---|---|
| — | P0 | Recon complete | `git status`, config reads | 5 user-modified files identified; strict TS confirmed | OK |
| 2026-11-21 | P0 | Baseline typecheck | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | P1 | Add `src/lib/numeric.ts`, `src/lib/color.ts` + 2 test files; migrate `numeric-field.tsx`, `hsl-eyedropper-context.tsx` | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | P1 | Pure function tests | `node --import tsx --test tests/globalization-numeric.test.ts tests/globalization-color.test.ts` | 11 tests, 11 pass, 0 fail | PASS |
| 2026-11-21 | P4 | Add `src/hooks/use-raf-throttle.ts` + re-export; add `src/components/ui/field-row.tsx`; migrate 5 leaf controls + `SliderInputRow` facade | `npm run typecheck` | 0 errors; new file 198 lines (<320) | PASS |
| 2026-11-21 | P1 | Add `src/lib/format/time.ts`, `format/bytes.ts`, `equality.ts`, `hooks/use-debounce.ts`; migrate 17 callers | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | P1 | All globalization pure tests | `node --import tsx --test tests/globalization-*.test.ts` | 18 tests, 18 pass, 0 fail | PASS |
| 2026-11-21 | P3 | Add `src/lib/timeline-math.ts`; migrate ruler, keyframe ruler, preview render bar | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | P3 | All globalization pure tests | `node --import tsx --test tests/globalization-*.test.ts` | 22 tests, 22 pass, 0 fail | PASS |
| 2026-11-21 | P2 | Canonical `use-pointer-drag` (+ types split), `useRafScrollSync`; migrate `element-crop`, `ruler`, `preview-render-bar` | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | P2 | All globalization pure tests | `node --import tsx --test tests/globalization-*.test.ts` | 22 tests, 22 pass, 0 fail | PASS |
| 2026-11-21 | P4 | Add `src/components/ui/tab-strip.tsx`, `progress-bar.tsx`; migrate 3 tab strips + 2 export modals | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | P4 | All globalization pure tests | `node --import tsx --test tests/globalization-*.test.ts` | 22 tests, 22 pass, 0 fail | PASS |
| 2026-11-21 | P5 | Add `src/components/ui/section-renderer.tsx`; migrate `panels/components/spacing-section.tsx` | `npm run typecheck` | 0 errors; new file 94 lines (<320) | PASS |
| 2026-11-21 | P5 | All globalization pure tests | `node --import tsx --test tests/globalization-*.test.ts` | 22 tests, 22 pass, 0 fail | PASS |
| 2026-11-21 | P5 | Add `SectionShell`; migrate `format-section.tsx`, `layout-section.tsx` | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | P5 | All globalization pure tests | `node --import tsx --test tests/globalization-*.test.ts` | 22 tests, 22 pass, 0 fail | PASS |
| 2026-11-21 | P5 | Extend `SectionShell`; migrate `effects-section/part_02` + `background-section/part_02` | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | P5 | All globalization pure tests | `node --import tsx --test tests/globalization-*.test.ts` | 22 tests, 22 pass, 0 fail | PASS |
| 2026-11-21 | P6 | Add `src/lib/animation/fade-shape.ts`; fix waveform fade to use the shared curve; migrate 3 `kfEpsilon` owners | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | P6 | All globalization pure tests | `node --import tsx --test tests/globalization-*.test.ts` | 26 tests, 26 pass, 0 fail | PASS |
| 2026-11-21 | P6 | Add `src/lib/animation/presets.ts`; migrate `animation-picker.tsx` | `npm run typecheck` + tests | 0 errors; 29 tests, 29 pass | PASS |
| 2026-11-21 | P7 | Checked cross-app verification prerequisites | `Test-Path power-word-detection/frontend/node_modules`, root `package.json`, `pnpm-workspace.yaml` | frontend node_modules absent; no workspace config → BLOCKED, no edits | BLOCKED |
| 2026-11-21 | P8 | Import-specifier audit of 22 candidates | harness `grep` on exact path fragments + test references | 15 zero-importer files identified; 7 excluded (importers/test reads) | PASS |
| 2026-11-21 | P8 | Delete the 15 verified files | `Remove-Item` | 15 deleted; remaining=0 | PASS |
| 2026-11-21 | P8 | Post-deletion typecheck + globalization tests | `npm run typecheck`; `node --import tsx --test tests/globalization-*.test.ts` | 0 errors; 29 tests, 29 pass, 0 fail | PASS |
| 2026-11-21 | P8 | Full suite | `npm test` | 3647 tests, 3642 pass, 5 fail | PASS-with-known-failures |
| 2026-11-21 | P8 | Baseline the 5 failures with deleted files restored | `git checkout --` 15 files; re-run 5 failing test files; re-delete | 34 tests, 29 pass, 5 fail — identical failures → pre-existing | PASS |
| 2026-11-21 | P9 | Independent audit (fresh subagent, source inspection + git diff) | adversarial review of migrated call sites | 1 FAIL (NumericField clamp), several CONCERNs (remaining duplication) | FAIL→FIXED |
| 2026-11-21 | P9 | Fix clamp regression + add contract test + mutation check | edit, `node --import tsx --test tests/globalization-numeric-field-contract.test.ts` | guard green → reddens on revert → green on restore | PASS |
| 2026-11-21 | P9 | Final full verification | `npm run typecheck`; `npm test` | 0 errors; 3650 tests, 3645 pass, 5 fail (same 5 pre-existing) | PASS |
| 2026-11-21 | P9 | Line-limit check on new/modified files | PowerShell line count | no new/modified file > 320 lines | PASS |

---

## 8. Reporting format used at every phase boundary

1. What changed (files + behavior delta)
2. Why
3. Which files
4. Which architecture rules were affected
5. Tests executed
6. Exact results (counts from real output)
7. Known limitations
8. Remaining work

End every verification with `VERDICT: PASS` or `VERDICT: FAIL -- <reason with failing output>`.
