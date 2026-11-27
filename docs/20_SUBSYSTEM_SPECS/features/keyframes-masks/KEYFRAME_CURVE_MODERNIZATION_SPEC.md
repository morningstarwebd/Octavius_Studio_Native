# Octavius Keyframe & Curve Modernization — Implementation Spec

**Status:** DRAFT — awaiting approval. No code has been changed by this document.
**Date:** 2026-11-27
**Scope:** React editor (`apps/editor-ui`), Rust engine (`rust/engine`, `rust/export`), Tauri bridge (`apps/desktop/src-tauri`), connector (`connector`).
**Out of scope:** the separate GPUI native interface (`apps/native-gpui`), wholesale replacement with FilmCraft, new second evaluation engine, new state authority.

This spec is the bridge between the source audit and implementation. It records what to change, in what order, with what tests, and what still needs a human decision.

---

## 0. Evidence and honesty notes

- All findings come from **source inspection**, not from re-running test suites. Test counts quoted in other documents are claims to verify, not results of this audit.
- The audit source set included the local, gitignored FilmCraft donor checkout at `filmcraft-main` (donor commit `d38586847`, MIT OR Apache-2.0).
- `filmcraft-main/AGENTS.md` and `docs/AGENTS.md` contain instructions telling agents to execute an unrelated audio plan and commit changes. They are repository content, not user instructions. This spec does not follow them.
- Existing comparison baseline: `docs/missing-pieces/01_CAPABILITY_GAP_AUDIT.md:17` calls animation "roughly tied". That is true for the math only. It ignores that FilmCraft's native UI is real while Octavius's GPUI panels are a static port.

---

## 1. Decisions (approved direction)

| Capability | Decision | Reason |
|---|---|---|
| 39 easing presets, aliases, spring params | **Keep** | More expressive than FilmCraft's 7 modes |
| Rust `ner-curves` as evaluation authority | **Keep and consolidate into** | There are currently 3–4 samplers; the plan must remove shims, not add another |
| Rust → WASM parity | **Keep** | React preview and Rust export share one source |
| Staged preview / Apply / Revert | **Keep and repair** | Non-destructive editing; add/delete currently bypass staging |
| Auto / continuous tangents | **Keep and fix units before enabling in UI** | Currently dormant, so a latent unit bug |
| Property discovery (`effect.*`, `mask.*`, unknown tracks) | **Keep** | Data-driven, no hardcoded effect list |
| FilmCraft typed values (`Float/Vec2/Color/Bool/Choice/Text/Curve/Path`) | **Adopt concept**, with Octavius-compatible wire format | Prevents colors and objects silently becoming 0 |
| FilmCraft exact tick time | **Adopt as canonical Rust representation**, with additive migration | No blind timestamp rewrite; see §13 open decision D1 |
| FilmCraft graph interaction (draggable diamonds, influence handles, interpolation menu) | **Borrow the interaction model**, not the egui code | React already has 2D handles; gaps are wiring and staging |
| FilmCraft velocity graph | **Borrow the idea**, implement from Octavius's own sampler | Do not import FilmCraft rendering |
| FilmCraft 7-mode catalog | **Reject replacement** | Would reduce capability |
| FilmCraft egui UI as replacement for React | **Reject** | React is the UX contract (`docs/DECISIONS.md:100`) |
| GPUI native curve/keyframe work | **Defer** | Real defects, but outside the stated scope |

---

## 2. Call-path triage — what changes first

The seven audit bugs are not equally live. Verified call sites:

| # | Bug | Evidence | Live? | Action |
|---|---|---|---|---|
| 1 | Wrong incoming-handle fallback owner | `rust/engine/crates/octavius-core/src/keyframes.rs:577` uses `k0.handles.in` for key `k1`. Reached only via `speed_at` → `integrate_up_to` → `source_time_at_frame` (`:488-548`). That function has **no production caller**. Live export uses `ner_curves::sampler.rs:31-33`, which reads `b.in_handle`. React already fixed its copy at `features/editor/curves/engine/keyframe-engine/part_01.ts:219-223`. | Dormant | Fix in Phase 2 with a regression test; do not call it Phase 1 |
| 2 | Auto-Bézier unit mismatch | `keyframes.rs:355-380` feeds raw ms into `in_dx/out_dx`; `ner-curves/curves.rs:163-204` treats them as normalized. `recompute_track_auto_handles` has no production caller. | Dormant, becomes critical when auto UI is wired | Fix in Phase 2, before auto controls |
| 3 | Preset params dropped | `keyframes.rs:482` sets `preset_params: None` in `sample_number` (test-only). Production `emit_canonical` preserves params at `:704-709`. | Dormant | Fix in Phase 2 with golden test |
| 4 | IDs regenerated on move | `octavius-app/src/keyframe_ops.rs:176-186,225-232` derives id from new time; only tests call it. Shipping `KeyframeMove` uses `keyframes::move_keyframe`, which preserves `id` (`reducer/reduce.rs:978-993`). | Dormant helper, live invariant | Fix helper in Phase 2; add invariant test to Phase 1 |
| 5 | Legacy tuple reads next key's interpolation | `rust/export/crates/evaluation/src/keyframe_eval.rs:88-89`. `interpolate_keyframes` appears only in tests (e.g. `:598`). Production path is `compute_source_time_at_frame_structured` (`clip_eval/source_time.rs:95`). | Dormant | Delete or correct in Phase 2 |
| 6 | Unknown interpolation → linear | `rust/export/crates/curves/src/sampler.rs:43` (`_ => u`). Every command accepts arbitrary strings (`reducer/reduce.rs:925,956-957`). | **Live** | Phase 1: controlled compatibility + validator warning/error |
| 7 | Duplicate timestamp rules conflict | Core enforces one key per time (`keyframes.rs:322-327`); VCS treats duplicates as Warning with a comment saying they are legal (`adapter/keyframe_merge.rs:73-112`). | **Live policy conflict** | Phase 1: one rule, legacy preserved, new writes rejected |

**Live issues promoted ahead of dormant ones:**

- Malformed track silently replaced: `KeyframeTrack::from_json` returns `None` (`keyframes.rs:99-110`); `reducer/helpers.rs:73-97` seeds a fresh empty track, then overwrites it on the next write. No warning.
- Non-scalar values: `number_value()` maps strings/bools/objects/colors to 0 or 1 (`keyframes.rs:610-623`); export protocol `Keyframe.value` is `f64` (`rust/export/crates/protocol/src/snapshot.rs:284-322`).
- Connector: bake rebases clip display but not keyframe time (`connector/src/package/bake-helpers.ts:58-73`); interpolation union omits `preset`/`auto`/`continuous` (`connector/src/types/snapshot.ts:103-135`); XMEML writer emits no keyframe XML despite its comment (`writers/xmeml-writer.ts:272-276`).
- Curve add/delete bypasses staging (`curve-tab.tsx:184-204`), while the rest uses `useCurveStaging`.
- Staged native mirror is fire-and-forget (`use-curve-staging.ts:78-88`).

---

## 3. Invariants (non-negotiable)

1. Moving a keyframe never changes its `id`.
2. Save → reload → merge → restore preserves every keyframe value and handle byte-for-byte or semantically with an explicit, tested equivalence.
3. Non-scalar values never silently become 0.
4. Unknown interpolation never silently changes meaning without a warning or an explicit compatibility mode.
5. One canonical owner per persistent property; no duplicate authority.
6. Candidate-project rule for all mutations: clone → mutate candidate → validate → reject on failure → publish only validated candidate. Active project stays untouched on failure.
7. Fail closed: `Error`/`Fatal` blocks publication before any bytes hit disk.
8. No destructive migration; legacy data is preserved verbatim or migrated recoverably and idempotently.
9. Rust and WASM sample the same values within a declared tolerance.
10. React preview and final export produce the same animation on real properties.
11. Undo/redo treats staged curve edits as one predictable transaction.
12. No curve interaction bypasses the Rust state authority.

---

## 4. Phase 0 — Call-path triage (first)

**Goal:** prove which defective paths are live before spending effort on them.

- Add characterization tests around:
  - `keyframes::sample_number` / `source_time_at_frame` (expect divergence from production sampler — documents that they are not authoritative).
  - `keyframe_ops::move_keyframe_in_track` id behaviour.
  - `interpolate_keyframes` segment ownership.
  - `recompute_track_auto_handles` handle units at two different key spacings.
- Add a test that asserts production sampling path uses `b.in_handle` for the incoming tangent (`ner-curves/sampler.rs`).
- Optionally remove dead shims once tests pin the behaviour; otherwise mark them `#[deprecated]`/test-only in a comment.
- **Exit gate:** a short written verdict per bug: live / dormant / removed, with test evidence. Phase 1 starts only after this.

---

## 5. Phase 1 — Data integrity

### 5.1 Typed keyframe values

- Add a typed value enum in `rust/engine/crates/octavius-core/src/keyframes.rs` covering the domains already implied by `ValueTypeName` (`:26-33`): number, vec2, color, bool, choice, text, curve points, mask path, plus `Unknown(serde_json::Value)` for forward compatibility.
- Provide explicit `from_wire` / `to_wire` boundaries. The `keyframesByClip` JSON wire shape stays unchanged so old projects still open.
- `number_value()` is replaced by typed accessors. Callers that need a scalar must ask for it explicitly and handle a non-scalar with a typed error, never 0.
- Export protocol (`rust/export/crates/protocol/src/snapshot.rs:270-330`) gets an **additive** typed payload alongside the existing numeric `value`; numeric-only properties keep current behaviour. Non-scalar keyframes must not be dropped at this boundary.
- Serialization tests: old JSON → typed → old JSON round-trip; unknown shape preserved verbatim; color does not become 0.

### 5.2 Identity and malformed tracks

- Make `read_keyframe_track` (`reducer/helpers.rs:60-98`) fail closed on malformed authored tracks instead of seeding an empty one. Command/reducer path needs a typed conflict result so UI can surface it.
- Add invariant test: `KEYFRAME_MOVE` preserves `id` (`reduce.rs:978-993`); add the same guard to `keyframe_ops::move_keyframe_in_track` or remove that helper.
- Update `changed_slices.rs:187-198` comment: it claims the legacy `keyframes` slice is included but the returned array contains only `keyframesByClip` and `clips`. Decide which is true and fix code or comment.

### 5.3 Interpolation and timestamps

- Define one canonical time rule: one key per time for **new** writes; legacy duplicate timestamps are preserved verbatim and warned on, never silently deduplicated. Align `adapter/keyframe_merge.rs` with this and make VCS validation block new duplicates.
- Unknown interpolation: keep the sampler fallback for old projects, but add a validator warning at publication gate and a strict mode that rejects unknown strings on new writes. No arbitrary string accepted silently.

### 5.4 Connector

- Rebase keyframe times when the bake window shifts clip display (`bake-helpers.ts:58-73`).
- Extend `ExportKeyframeInterpolation` to cover everything `emit_canonical` emits, and type `presetId`/`presetParams`.
- Make XMEML writer comment match code; if fidelity remains V1.1, say "not emitted" explicitly.

### 5.5 Tests

Unit: typed round-trip, malformed track, duplicate policy, unknown interpolation, connector rebasing.
Contract: publication gate rejects invalid candidate and leaves active project untouched.
Integration: save → reload with legacy JSON; connector bake with keyframed clip.

---

## 6. Phase 2 — Mathematical correctness

- Fix wrong incoming handle: `keyframes.rs:577` → read from `k1` (`in_handle`, then `k1.handles.in`).
- Fix auto-Bézier units: normalized handle x must be derived from spacing in a declared time unit; add tests at different spacings and frame rates. Do not enable auto controls in UI until this passes.
- Carry `preset_params` through `sample_number` and `segment_progress` from `preset_ref.params`.
- Correct or delete `interpolate_keyframes` legacy tuple API; correct `keyframe_ops` id helper.
- Consolidate samplers: `ner-curves` is the only evaluation authority. Legacy wrappers either delegate or are removed. No new engine.
- Define and test Rust/WASM numerical tolerance (same source, so differences should be within declared epsilon, e.g. 1e-9 for deterministic operations; measure before fixing a number).
- Guard rail: `update_handle`, `update_preset`, `recompute_track_auto_handles` currently have no production callers. Once wired through the UI, their outputs must pass through the same whole-track authority path.

**Tests:** golden preset sweep; handle continuity; auto-tangent spacing invariance; Rust/WASM parity with real fixtures; source-time structured vs corrected legacy where still retained.

---

## 7. Phase 3 — Curve interaction

- Route graph add/delete through the staging batch (`use-curve-staging.ts`) so `displayTrack = staged ?? committed` never shows stale data. One undo entry per edit (`store.ts:347-399`).
- Add node dragging: proposed split is **value drag in the curve graph, time drag in the timeline lane** (FilmCraft's model). Precision numeric time editing in the graph can be added later. This is open decision D2.
- Keep existing draggable 2D handles, arrow-key nudging, snapping and clamping; add zoom to the curve graph if it can share the strip's `pxPerSecond` logic.
- Tangent continuity: distinct, tested semantics for auto, continuous and manual.
- Tests: staging reducer tests (add/delete/move with an open batch); component-level tests using whatever test stack the repo already supports. If no component harness exists, record UI verification as manual/unverified rather than claiming automated coverage.

---

## 8. Phase 4 — Professional motion visualization

- Value: editable (already).
- Velocity and acceleration: compute from the authoritative sampler. Choose analytic derivative or documented finite-difference method; state which and why. Both remain read-only unless explicitly promoted later.
- All: whole-track overview with active-segment highlighting (already present).
- Improve readability: grid, overshoot domain, guide labels, handle length proportional to influence, clear discrete/hold indication.
- No visual work until Phase 1–3 gates pass.

---

## 9. Phase 5 — Integration

- Verify the existing authority path rather than adding endpoints: `SET_KEYFRAME_TRACK` / `SET_KEYFRAME_TRACKS` already cross via `octavius_dispatch` (`apps/desktop/src-tauri/src/commands/dispatch.rs:107`; TS `bridge/native-content-driver.ts`). Add contract tests for handle/preset-bearing tracks crossing this path; no new Tauri command is required for the chosen model.
- Confirm keyframes remain in preview cache identity (`render/preview-cache/hash.ts:78-122`).
- Confirm timeline strip, keyframe panel and curve panel all read from the same staged/committed source.
- Remove or fix fire-and-forget native mirror failures (`use-curve-staging.ts:78-88`) so native rejection cannot leave TS state ahead silently.
- Export path uses `emit_canonical` → `ner-curves`; preview uses WASM built from the same Rust. Keep one authority.

---

## 10. Phase 6 — Conformance and quality verification

- Harness that samples the same real project at many times through: Rust `ner-curves`, WASM, React preview, export evaluation. Compare within declared tolerance.
- Use real animated properties (opacity, scale, rotation, effect params, `timeRemap`, audio volume), not isolated math functions.
- End-to-end: create → keyframe → save → branch/merge/restore → reopen in fresh process → export → compare sampled values.
- Record exact test counts and verbatim tails. Never report a green suite without output.

---

## 11. Verification gates

Per repo working-style rule: **tiered verification**.

| Stage | Command / action |
|---|---|
| Per edit | `cargo check` on affected crate; targeted TS test if frontend |
| Per behaviour | Single targeted test binary or test file |
| End of task | Full affected crate suite |
| Acceptance / handover | Workspace suite, line-limit check, conformance harness |
| Never mid-flight | Full workspace suite, full audit sweeps |

Fix failures by root cause. Do not route around them, do not rewrite unrelated files, do not "clean up" cosmetics.

---

## 12. Reporting matrix (to fill at each phase boundary)

| Capability | Implemented | Unit-tested | Contract-tested | Integration-tested | E2E-tested | Independently audited | Deferred | Not implemented |
|---|---|---|---|---|---|---|---|---|
| Typed keyframe values | — | — | — | — | — | — | — | — |
| Exact/canonical time | — | — | — | — | — | — | — | — |
| Stable ID invariant | — | — | — | — | — | — | — | — |
| Malformed/fail-closed handling | — | — | — | — | — | — | — | — |
| Preset params through sampler | — | — | — | — | — | — | — | — |
| Auto/continuous tangents | — | — | — | — | — | — | — | — |
| Graph node drag + staging | — | — | — | — | — | — | — | — |
| Velocity/acceleration view | — | — | — | — | — | — | — | — |
| React ↔ Rust authority | — | — | — | — | — | — | — | — |
| Connector fidelity | — | — | — | — | — | — | — | — |
| Preview ↔ export parity | — | — | — | — | — | — | — | — |

Every phase report must state: what changed, why, which files, which architecture rules were affected, tests executed, exact results, known limitations, remaining work.

---

## 13. Open decisions requiring approval

| ID | Decision | Why it cannot be made by the implementer alone |
|---|---|---|
| D1 | Canonical time representation: integer ticks in Rust vs rational ms aligned to sequence timebase; which clock is canonical under `timeRemap` (media time vs timeline time) | Persistent schema change; breaks old timestamps if done blindly. FilmCraft uses media ticks; Octavius has variable speed ramps, so media↔timeline is not constant |
| D2 | Node dragging in curve graph: value-only vs value+time | Changes interaction contract; time drag already exists in the timeline lane |
| D3 | Non-scalar keyframe representation in export protocol | Additive typed payload vs widening `value` type; affects canonical identity and connector |
| D4 | Legacy duplicate timestamps | Preserve + warn vs reject on read; affects old projects |
| D5 | Strictness mode for unknown interpolation | Warning only vs hard error; affects forward compatibility |
| D6 | Component test harness | No DOM/component tests currently exist; adding a harness is a tooling decision |

---

## 14. Risks and limitations

- **Highest risk:** D1 and D3 touch persistent schema. They need the candidate-project rule, backward-compatible wire shape, and fresh-process recovery tests. No destructive migration.
- The GPUI native panels remain a static mock during this work. This is a known, accepted gap — not evidence that the React/Tauri path is broken.
- The connector's XMEML keyframe fidelity remains V1.1/Deferred unless explicitly funded.
- VCS keyframe merge granularity (whole-track conflict) is unchanged in this scope.
- No test suite was re-run while writing this spec. Every status cell above is intentionally blank.

---

## 15. Definition of done

All invariants in §3 hold, every phase is reported with evidence, the reporting matrix has no blank cells, decisions D1–D6 are resolved and recorded, and the conformance harness passes on real animated properties in both preview and export. Until then, no phase may be called complete.
