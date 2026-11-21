# React Animation Globalization Plan — REVISED

> Status: **Revised after architectural review.** The review's direction is accepted.
> This file supersedes the earlier version. Companion docs:
> `docs/REACT_CODEBASE_ANALYSIS.md`, `docs/REACT_GLOBALIZATION_PLAN.md`.

---

## 0. Verification of the review (evidence-backed)

Every correction in the review was checked against actual source before acceptance:

| Review claim | Verified? | Evidence |
|---|---|---|
| Keyframe engine has its own Bézier handles, hold semantics, color interpolation | ✅ | `engine/keyframe-engine/part_01.ts:14-22`, `:28`, `:135`, `:167-191` — `solveCubicBezier`, `InterpolationType` includes `hold`, "Colors interpolate per RGB channel", legacy `interpolation` fallback |
| Easing ≠ interpolation ≠ execution | ✅ | `easing-wasm.ts`, `transitions/easing.ts`, `keyframe-engine` are three separate implementations today |
| rAF workloads are not interchangeable | ✅ | Async capture + inflight guards (`video-scopes-panel/part_01.tsx:158-211`, `scopes-grid.tsx:117-134`, gallery cards); meter polling via `setInterval` (`inspector-meter-footer.tsx:16`) and rAF (`mixer-strips.tsx:343`, `console-meters.tsx:70`); coalesced sync (`use-raf-scroll-sync.ts`); one loop for all audio subscribers (`audio-analysis-engine.ts:12`) |
| rAF must not be the authoritative playback clock | ✅ | `player/live-playhead.ts:21,75,109,129` — "native Rust clock publishes…", "media-authoritative writer", "desktop shell runs the authoritative playback clock in Rust"; rAF is only the anchor observer |
| Framer Motion has non-flattenable semantics | ✅ | `control-item-horizontal/part_02.tsx:69-138` — spring damping/stiffness, drag end by velocity, `whileHover`, layout drawer |
| Reduced-motion policy exists but is duplicated | ✅ | `genie-animation.ts:307`, `panel-expand-animation.ts:11`, `panel-visibility-context.tsx:6,111`, `use-panel-fullscreen-animation.ts:14,112,151,259` |
| Domains have different config shapes | ✅ | `caption-templates.ts:21` `{entry, durationMs, perWordStaggerMs}`; genie has durations/easings/path (`genie-animation.ts:148-158`); clips use `durationInFrames` + `Easing` (`get-animations.tsx:40-41`) |
| Saved projects store animation data | ✅ | `updateDetails(id, { animations: { [type]: { name, composition } } })` in animation pickers/caption tools; caption templates carry `durationMs` |
| Compatibility tests already exist | ✅ | `tests/easing-parity.test.ts`, `easing-derivative.test.ts`, `transition-easing-parity.test.ts`, `source-time-easing-parity.test.ts`, `keyframe-evaluator.test.ts`, `css-keyframes.test.ts`, `transition-visual-target-guard.test.ts` |
| Performance baseline infra exists | ✅ | `tests/perf-mode.test.ts`, `perf-probe.test.ts`, `preview-perf-contract.test.ts` |

**Verdict on review: ACCEPTED IN FULL.** All four required pre-A1 changes are incorporated below.

---

## 1. Core principle (simple language)

Six animation languages answer the same question — "what value should this
property have at time *t*?" — but each answers it differently.

Globalization means **one shared contract, vocabulary and math foundation**,
not one library and not one behavior. A Genie panel transition and a rendered
caption keep their own timing and curves; they simply share the same evaluator,
tokens and scheduling primitives.

The objective is explicitly **not** "make every animation use the same library".

---

## 2. The three responsibilities MUST stay separate

| Concept | Owns | Must NOT own |
|---|---|---|
| **Easing** | progress `t → eased t` | property values, lifecycle, scheduling |
| **Interpolation** | values between two points (`lerp`, color channels, keyframe segments) | easing curves, lifecycle |
| **Execution / scheduling** | applying values over time, cancellation, capability handling | math |

This is the single most important correction. `easing.ts` computes progress;
`interpolate.ts` computes values; drivers/hooks apply them.

**The existing keyframe engine is NOT replaced.** Its Bézier handles, hold
semantics, per-channel color interpolation and timeline evaluation keep their
own domain math and are exposed through an adapter.

---

## 3. Target structure

```
src/lib/animation/
├── core/
│   ├── easing.ts          # progress only: named/bezier/spring → eased t
│   ├── interpolate.ts     # values only: lerp, lerpColor, segmentProgress
│   ├── bezier.ts          # shared cubic-bezier solver (wraps curves/bezier-core)
│   ├── spring.ts          # velocity + elapsed-time spring evaluation
│   └── time.ts            # ms ↔ frames ↔ normalized progress conversions
│
├── tokens.ts              # named domains: ui.*, panel.*, caption.*, clip.*, transition.*
├── catalog.ts             # strongly typed per-domain animation specifications
├── alias.ts               # legacy key → canonical key AND legacy semantics preservation
├── fade-shape.ts          # DONE — shared quadratic fade geometry
├── presets.ts             # DONE — will become a catalog view (keep re-export)
│
├── drivers/
│   ├── types.ts           # MotionSpec, MotionDriver, typed unsupported-capability result
│   ├── css.ts             # CSS vars / classes — capability: opacity, transform, color
│   ├── waapi.ts           # element.animate — capability: keyframes, path, fill
│   └── framer.ts          # framer-motion — capability: spring, gesture, AnimatePresence, layout
│
└── adapters/
    ├── remotion.ts        # Remotion Easing → canonical EaseSpec
    ├── wasm.ts            # easing-wasm presets → canonical EaseSpec
    └── keyframe.ts        # keyframe engine segment → canonical InterpolationSpec
```

**CSS bridge:** token values mirror to CSS custom properties so CSS and JS use
the same numbers.

---

## 4. Scheduling — shared primitives, NOT one global loop

Different workloads keep **separate lifecycles and cancellation behavior**:

| Workload | Primitive | Requirement |
|---|---|---|
| Playback clock | `useRafTicker` | schedules visual updates only; **native clock stays authoritative** |
| Canvas rendering | `useCanvasFrame` | frame-driven draw + DPR bitmap reuse |
| Audio meters | `useMeterFrame` | periodic sampling (rAF or interval), newest-wins |
| Scope capture | `useScopeCapture` | async capture + in-flight guard + stale-sequence rejection |
| Scroll sync | `useRafScrollSync` (done) | coalesced updates, 0.5px skip |
| Parameter sync | `useRafThrottle` (done) | coalesced state delivery |

A slow scope capture must never block an unrelated UI animation. No single
scheduler owns multiple workloads.

---

## 5. Drivers — capabilities, not approximations

`MotionDriver` exposes a typed capability set. Unsupported requests return a
typed `UnsupportedCapability` result — never a silent downgrade.

Framer Motion's spring physics, gesture integration, `AnimatePresence` lifecycle,
layout animation and exit sequencing stay first-class in `drivers/framer.ts`.
They are not flattened into a CSS-style object.

The same *named* animation may have a CSS and a WAAPI representation; the
driver executes a shared spec, it does not redefine the animation.

---

## 6. Catalog — domain-specific and strongly typed

Not one flat list. Each domain has its own valid configuration:

```ts
type AnimationDomain = "ui" | "panel" | "caption" | "clip" | "transition";

// caption
{ entry: string; durationMs: number; perWordStaggerMs?: number }
// panel (genie)
{ durationMs: number; easing: EaseSpec; path: string; scale: number }
// clip
{ durationFrames: number; easing: EaseSpec; interpolation: InterpolationSpec }
```

### 6a. Compatibility — preserve *meaning*, not just key name

An alias that maps `"slideUpImpact"` to a new key but changes its duration,
curve, stagger or defaults **is still a breaking migration**.

Rules:
1. Legacy keys resolve via `alias.ts` to canonical keys.
2. Every migrated preset has a **compatibility test comparing old and new
   outputs at representative timestamps or frames** (reuse the existing
   `*-parity.test.ts` pattern).
3. Keyframe identity `(clip_id, canonical_property_path)` unchanged.
4. Remotion frame math stays frame-exact; no float drift in canonical identity.
5. Unknown easing/preset id → typed error or explicitly named fallback.
6. No destructive migration of saved caption templates or clip animations.

---

## 7. UI animation vs content animation vs native playback

| Layer | Can share | Must never do |
|---|---|---|
| **UI animation** (panels, menus, dialogs) | easing math, tokens, drivers, schedulers | override native playback timing |
| **Content animation** (clips, captions, keyframes) | easing/interpolation core, catalog | lose frame-exactness or legacy semantics |
| **Native playback** (Rust clock, WebGPU presentation) | nothing authoritative | be driven by rAF or UI state |

Existing exceptions stay: native preview presentation loop, native transport
clock, and any timing owned by Rust.

---

## 8. Revised implementation order (per review)

The keyframe engine, Remotion and WASM adapters are **not** migrated before
canonical types and catalog contracts exist.

| # | Phase | Scope | Gate |
|---|---|---|---|
| **A1** | Pure animation core | typed EaseSpec, InterpolationSpec, bezier, spring, time math. **No component migrations.** | unit tests |
| **A2** | Registry + compatibility | domain-specific catalog, aliases, legacy resolution; verify existing presets unchanged | parity tests |
| **A3** | Keyframe + easing adapters | keyframe engine, Remotion, WASM through adapters; frame-exact preserved | parity + contract tests |
| **A4** | Scheduler primitives | separate rAF hooks; migrate small low-risk families first | typecheck + targeted tests |
| **A5** | Animation drivers | CSS/WAAPI/Framer; Genie + simple entrances before drawer | typecheck + visual-target guards |
| **A6** | Gesture consolidation | custom pointer machines + compatible react-draggable, individually | typecheck |
| **A7** | Cleanup + acceptance | remove unused deps only after checking dynamic imports; full visual/compatibility audit | full suite + independent audit |

### Checklists

**A1** `[x]` — VERIFIED 2026-11-21
- [x] `core/easing.ts` — `EaseSpec` union (`linear | bezier | preset | transition | spring`), `evaluateEase`, typed `UnknownEasingError` (fail-closed). Delegates to authorities; no reimplemented math.
- [x] `core/interpolate.ts` — `clamp01`, `lerp`, `lerpHexColor`, `isDiscrete`, `interpolateValue` (discrete domains HOLD).
- [x] `core/bezier.ts` — delegates to WASM-pinned `solveCubicBezier`/derivative; `BezierSpec` type.
- [x] `core/spring.ts` — physical spring params/defaults; delegates to WASM `evaluatePreset("spring")`.
- [x] `core/time.ts` — `msToFrame`, `frameToMs`, `progressAt`, `DEFAULT_FPS`; frame-exact integer math.
- [x] Tests: `tests/animation-core-{easing,interpolate,time}.test.ts` — 17 tests, 17 pass.
- [x] Mutation check: collapsing `transition:spring` into physical spring made the parity test redden (actual 0.9889 vs expected 1.0957); restored, green.
- [x] VERIFY: `npm run typecheck` → 0 errors; 17/17 tests pass.
- **No component migrations in A1** (as required by the review).

**A2** `[x]` — VERIFIED 2026-11-21
- [x] `catalog.ts` — domain-discriminated specs (`caption | clip | panel | transition | ui`), real values for 12 clip presets and 2 Genie panel timings, `CAPTION_ENTRY_KEYS` covering the full union
- [x] `alias.ts` — legacy subtitle keys → canonical caption entries; resolver copies the full legacy spec so duration/stagger survive unchanged
- [x] `tests/animation-catalog-compat.test.ts` — source-contract tests pin catalog values against `animation-gallery-panel/part_01.tsx`, `genie-animation.ts` and `caption-template-types.ts`; alias test proves no default substitution
- [x] `presets.ts` stays the authority; catalog re-exports `getKeyframeFor` / `KEYFRAME_FOR_PRESET` / `previewDurationCss` as a view (existing callers untouched — no component migration in A2)
- [x] Mutation check: substituting a 250ms default in the alias reddened the test (250 vs 160); restored, green
- [x] VERIFY: `npm run typecheck` → 0 errors; 23/23 tests pass

**A3** `[x]` — VERIFIED 2026-11-21
- [x] `adapters/keyframe.ts` — describes a keyframe segment (`interpolation | ease | discrete`) and evaluates through the existing `segmentProgress` authority. Engine untouched; hold semantics and Bézier handles preserved.
- [x] `adapters/remotion.ts` — maps verified React-Native Easing names; unknown/modifier names throw `UnsupportedRemotionEasingError` (fail-closed).
- [x] `adapters/wasm.ts` — typed facade over the preset authority.
- [x] All 4 `kfEpsilon` duplicates migrated to `@/lib/numeric` (`keyframe-editor-strip`, `keyframe-panel` ×2, `selected-keyframe-detail`). Note: the strip previously used `1000/fps` without the `Math.max(1,fps)` guard; the shared helper's guard only differs for fps < 1, which is not a valid sequence rate.
- [x] `tests/animation-adapters.test.ts` — parity against real Remotion `Easing`, WASM preset authority, and keyframe `segmentProgress`; source-contract guard for the 4 migrated files.
- [x] Mutation check: changing Remotion `ease` to CSS bezier `(0.25,0.1,0.25,1)` reddened the parity test; restored, green. Remotion's actual `ease` is `bezier(0.42,0,1,1)`.
- [x] VERIFY: `npm run typecheck` → 0 errors; 28/28 tests pass
- **No component behavior migrations beyond the kfEpsilon duplication removal.**

**A4** `[~]` — VERIFIED for the first migration batch
- [x] 4 separate primitives created under `src/hooks/animation/`: `useRafTicker` (delta-time, visual only), `useCanvasFrame` (DPR + optional rAF draw), `useScopeCapture` (raf/interval + inflight + stale-sequence), `useMeterFrame` (raf/interval + inflight). Each owns its own cleanup.
- [x] Migrated: `gallery-stills.tsx` → interval 500ms capture; `scopes-grid-6up.tsx` → raf native-first capture; `inspector-meter-footer.tsx` → interval 120ms meter; `genie-panel.useMinSizePx` → existing shared `useRafThrottle`.
- [x] `tests/animation-schedulers.test.ts` (6 source-contract tests) proves each primitive has its own cancellation path and that the native clock is still authoritative in `live-playhead.ts`.
- [x] Mutation check: changing gallery interval 500 → 250 reddened the guard; restored, green.
- [ ] Remaining migrations deferred: 4 more scope-capture guards, 3 more meter polls, 4 more hand-rolled rAF throttles, canvas DPR duplication. Each needs the same one-at-a-time review. `useRafTicker` / `useCanvasFrame` have no caller yet (cross-app ticker blocked by P7; canvas owners will migrate in A5).
- [x] VERIFY: `npm run typecheck` → 0 errors; 34/34 tests pass

**A5** `[~]` — drivers built and first migrations verified
- [x] `drivers/types.ts` — `MotionSpec`, `MotionCapability`, typed `UnsupportedCapability` result, shared `checkCapabilities`
- [x] `drivers/css.ts` — exact easing→CSS mapping (`cubic-bezier(...)`), `--anim-duration`/`--anim-easing` tokens; returns null/unsupported for springs instead of approximating
- [x] `drivers/waapi.ts` — `run()` executes keyframes with duration/easing/fill from the catalog spec; typed unsupported result for non-WAAPI features
- [x] `drivers/framer.ts` — capability declarations + shared `FRAMER_SPRING`, `FRAMER_DEFAULT_SPRING`, `FRAMER_DRAWER` tokens. Framer semantics (spring/gesture/presence/layout) NOT flattened into MotionSpec.
- [x] Genie migrated: `panel-animation-layer.tsx` reads `getPanelAnimation("genie.*")` and calls `waapiDriver.run` — duration/easing now come from the catalog; typed unsupported path throws into the existing catch/fallback.
- [x] Framer tokens applied: `interrupt-prompt.tsx` keeps framer's default spring via `FRAMER_DEFAULT_SPRING` (no numeric change); drawer uses `FRAMER_SPRING` / `FRAMER_DRAWER` with the original 25/300, 0.3/0.2, 50/500 values.
- [x] `tests/animation-drivers.test.ts` (6 tests) — capability checks, exact CSS token strings, typed unsupported result, source-contract for all 3 migrations.
- [x] Mutation check: corrupting `easingToCss` to return `"ease"` reddened the exact-token test; restored, green. A second guard caught one hardcoded drawer spring I had missed — fixed.
- [ ] Remaining: tokenize literal Tailwind `duration-*` classes (needs CSS-var config changes, deferred to avoid visual risk); migrate the remaining framer `file-preview` entrance.
- [x] VERIFY: `npm run typecheck` → 0 errors; 40/40 tests pass

**A6** `[~]` — first two machines migrated and verified
- [x] `divider-handle.tsx` → `usePointerDrag<"x"|"y">` + `useRafThrottle`, preserving RAF coalescing, axis selection and `stopPropagation`. Removed local `startDividerDrag`.
- [x] `keyframe-timeline-lane.tsx` → `usePointerDrag<{kf: Keyframe}>`, preserving selection, `excludeIds` snapping, and `beginKeyframeEdit`/`endKeyframeEdit` (one undo entry per gesture). Removed dead `dragStartX`/`dragStartTime` refs.
- [x] `tests/animation-gestures.test.ts` (3 source-contract tests) + mutation check (reintroducing a local `pointermove` listener reddened the guard; restored, green).
- [x] `interactify Moveable` confirmed as a documented domain exception in `scene/interactions.tsx`.
- [ ] Remaining ~23 custom drag machines + 11 `react-draggable` sites deferred — each needs individual review; no bulk rewrite.
- [x] VERIFY: `npm run typecheck` → 0 errors; 43/43 tests pass

**A7** `[x]` — VERIFIED 2026-11-21
- [x] Dependency audit: `lottie-web` has no direct imports but IS a peer of `@remotion/lottie` in `pnpm-lock.yaml`; `motion@12.42.0` has no source imports but removing it requires lockfile regeneration. **Decision: keep both** — no unverified dependency removals.
- [x] Independent audit (fresh agent) found one SEVERE regression: a plain keyframe click opened an undo batch that never closed, disabling global history. **FIXED** — `beginKeyframeEdit()` now runs in `onStart` (paired with `onEnd`), never on `onBeforeStart`.
- [x] Other audit findings fixed: transition easings fail closed in CSS driver; first scope capture is immediate; meter poll regained the post-unmount guard and lost the added throttling; RAF throttle exposes `cancel()` used by divider + genie; first keyframe move now also moves the keyframe; meter no longer polls immediately on mount; Genie specs declare real capabilities.
- [x] 5 new AUDIT guards added to the animation tests; auditor re-verified all fixes: "No remaining blocking defect."
- [x] Final verification: `npm run typecheck` → 0 errors; animation tests **48/48**; full `npm test` **3698 tests, 3693 pass, 5 fail** — the same 5 pre-existing failures baselined in the earlier React globalization work.
- [ ] Residual non-blocking: ~19 tests are source-string contracts, not runtime component tests (no testing-library installed); deferred duplication (4 scope guards, 3 meter polls, ~23 drags) remains documented, not introduced by this work.

---

## 9. Additional acceptance requirements (all mandatory)

| Requirement | Enforcement |
|---|---|
| Reduced-motion support | one policy consumed by every driver (currently duplicated in 4 files) |
| Cancellation and cleanup | no orphaned rAF callbacks, unfinished WAAPI animations, or interval leaks |
| Visibility handling | background tabs must not corrupt timing (existing `visibilitychange` handling is for native runtime/save flush, not animation — must be added) |
| Deterministic evaluation | identical inputs → identical outputs; tests pin this |
| Frame-exact tests | video/timeline animations preserve accuracy (existing parity tests extended) |
| Driver capability tests | unsupported features return typed result, never silent degrade |
| Visual regression guards | **source-contract / visual-target tests** (e.g. `transition-visual-target-guard.test.ts`), not screenshot automation — Playwright is forbidden by repo rules |
| Performance baseline | no extra renders or frame loops; compare against `perf-*` test baselines |

---

## 10. Verification commands

From `apps/editor-ui`:

```bash
npm run typecheck
node --import tsx --test tests/animation-*.test.ts tests/*parity*.test.ts
npm test                        # only at A7 acceptance
```

Tiering: typecheck + targeted tests per phase; full suite only at A7.
Every new guard must be mutation-checked (break → red → restore → green).

---

## 11. Final statement of scope

A unified animation system for Octavius means shared contracts, vocabulary and
mathematics wherever they genuinely apply — while preserving the specialized
behavior of the video timeline, caption engine, Genie panels and native playback.

---

## 12. Status log (append only, verbatim results)

| Date | Phase | Action | Command | Result | Status |
|---|---|---|---|---|---|
| 2026-11-21 | Review | Verified all review claims against source | `grep` on keyframe-engine, live-playhead, scopes, meters, framer drawer, caption templates, easing tests | all claims confirmed | PASS |
| 2026-11-21 | A1 | Add 5 pure core modules under `src/lib/animation/core/` | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | A1 | Add 3 test files (17 tests) | `node --import tsx --test tests/animation-core-*.test.ts` | 17 tests, 17 pass, 0 fail | PASS |
| 2026-11-21 | A1 | Mutation check: collapse transition spring into physical spring | easing test | test reddened (0.9889 vs 1.0957); restored → green | PASS |
| 2026-11-21 | A2 | Add `catalog.ts` + `alias.ts` (typed domains, meaning-preserving aliases) | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | A2 | Compatibility + source-contract tests | `node --import tsx --test tests/animation-*.test.ts` | 23 tests, 23 pass, 0 fail | PASS |
| 2026-11-21 | A2 | Mutation check: alias substitutes default duration | catalog-compat test | test reddened (250 vs 160); restored → green | PASS |
| 2026-11-21 | A3 | Add 3 adapters; migrate 4 `kfEpsilon` duplicates | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | A3 | Adapter parity tests | `node --import tsx --test tests/animation-adapters.test.ts` | 5 tests, 5 pass, 0 fail | PASS |
| 2026-11-21 | A3 | Mutation check: corrupt Remotion ease mapping | adapters test | parity test reddened; restored → green | PASS |
| 2026-11-21 | A3 | Full A1–A3 animation suite | `node --import tsx --test tests/animation-*.test.ts` | 28 tests, 28 pass, 0 fail | PASS |
| 2026-11-21 | A4 | Add 4 scheduler primitives; migrate 4 callers | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | A4 | Scheduler source-contract tests | `node --import tsx --test tests/animation-schedulers.test.ts` | 6 tests, 6 pass, 0 fail | PASS |
| 2026-11-21 | A4 | Mutation check: gallery interval 500→250 | scheduler test | guard reddened; restored → green | PASS |
| 2026-11-21 | A4 | Full A1–A4 animation suite | `node --import tsx --test tests/animation-*.test.ts` | 34 tests, 34 pass, 0 fail | PASS |
| 2026-11-21 | A5 | Add 4 driver modules; migrate Genie + 2 framer callers | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | A5 | Driver tests | `node --import tsx --test tests/animation-drivers.test.ts` | 6 tests, 6 pass, 0 fail | PASS |
| 2026-11-21 | A5 | Mutation check: corrupt CSS easing token | drivers test | guard reddened (ease vs cubic-bezier); restored → green | PASS |
| 2026-11-21 | A5 | Full A1–A5 animation suite | `node --import tsx --test tests/animation-*.test.ts` | 40 tests, 40 pass, 0 fail | PASS |
| 2026-11-21 | A6 | Migrate divider + keyframe drags to `usePointerDrag` | `npm run typecheck` | 0 errors | PASS |
| 2026-11-21 | A6 | Gesture source-contract tests + mutation check | `node --import tsx --test tests/animation-gestures.test.ts` | 3 tests, 3 pass; guard reddened then green | PASS |
| 2026-11-21 | A6 | Full A1–A6 animation suite | `node --import tsx --test tests/animation-*.test.ts` | 43 tests, 43 pass, 0 fail | PASS |
| 2026-11-21 | A7 | Dependency audit | `grep` source + `pnpm-lock.yaml` | lottie-web is a Remotion peer; motion has no imports → kept both | PASS |
| 2026-11-21 | A7 | Independent audit (fresh agent) | source + git diff + tests | 1 SEVERE (undo batch leak), 6 CONCERNs | FAIL→REMEDIATED |
| 2026-11-21 | A7 | Remediate all audit findings | edits + 5 new guards | 48 tests, 48 pass; typecheck 0 errors | PASS |
| 2026-11-21 | A7 | Auditor re-verification | same session, fresh source read | all 7 fixes confirmed; "No remaining blocking defect" | PASS |
| 2026-11-21 | A7 | Final full suite | `npm test` | 3698 tests, 3693 pass, 5 fail (same pre-existing) | PASS |
