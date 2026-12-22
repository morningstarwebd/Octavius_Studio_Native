# 05 - Verification Gates

**Purpose:** define how each contract is proven. A gate that cannot fail is not a gate; a suite that passes before the change and after it proves nothing about the change.

## 1. Evidence categories

Evidence is classified by **kind**, not ranked as a universal ladder. The strength of a claim depends on the claim: a compiler check cannot qualify an installer, and a unit test cannot prove a pixel.

| Category | In this repository | What it can establish |
|---|---|---|
| Deterministic acceptance check | A **repository-owned executable CI check** - a committed script or workflow step that exits non-zero on failure. No hidden validator exists, and none is asserted to exist. | A defined pass/fail criterion runs unattended and is able to fail. |
| External / runtime execution | End-to-end export, clean-VM install, live application run | Real behaviour of the integrated product |
| Project tests | Rust and TS suites | Logic-level contracts per crate/helper |
| Compiler / type checker | `cargo check`/`clippy`, `tsc --noEmit` | Types and obvious errors |
| Deterministic static analysis | Exhaustive registry round-trips | Structural invariants |
| Executable reproducer | The per-defect regression test | The original failure is reproduced, then fixed |
| Structural / diff invariant | Three-representation hash equality | Data consistency |
| Independent review | The engineering assessment | Design critique |
| Self-review | - | Supplementary only, never completion evidence |

Where a category is unavailable, say so; never substitute a weaker category silently. Each item in `04_IMPLEMENTATION_PLAN.md` names the categories it requires.

**Completion rule:** the evidence must be produced *after* the last relevant mutation.

## 2. The semantic oracle (Rendering)

The oracle is analytic, not a backend. Fixtures state the expected RGBA in closed form:

```rust
// Background opaque blue over foreground red at 50% opacity, normal blend.
// out_a   = 0.5 + 1*(1-0.5)              = 1.0
// out_rgb = (src*0.5 + dst*1*0.5) / 1    = (0.5, 0.0, 0.5)
assert_frame_approximately_equal(&actual, &[0.5, 0.0, 0.5, 1.0], PixelTolerance::Lsb(1));
```

Required fixture set:

| Fixture | Proves |
|---|---|
| solid over solid, opacity 0.5 | compositing math |
| text/caption at opacity 0.5 (R-N1) | opacity applied exactly once |
| shape + colour matte with dest rect | same for non-text sources |
| two-child compound, parent opacity 0.5, parent transform, parent mask | group semantics (D-01) |
| hidden track over visible track (D-02) | hidden means no pixels |
| muted track with audio | mute semantics unchanged |
| masked clip over background | alpha seeding |
| transition between two known solids | transition math |
| FP16 vs RGBA8 profile | profile parity |

Run every fixture against **CPU, GPU/RGBA8, GPU/FP16**; any backend that cannot execute the type must be declared CPU-only in the capability table, not silently blank.

## 3. Golden corpus (cross-language keyframes)

One fixture file of keyframe tracks (linear, bezier, hold, legacy whole-keyframe handles, presets) consumed by:

- `apps/editor-ui/.../keyframe-engine`,
- `octavius-core/src/keyframes.rs`,
- `rust/export/crates/evaluation/src/keyframe_eval.rs`.

All three must produce identical samples (exact for rational arithmetic; tolerance stated for floating-point). The current pinning test that encodes the left/right in-handle bug is replaced by this corpus.

## 4. Cross-language parity (TS mirror vs Rust authority)

Expanded `verify/timeline-parity.mjs` must cover every semantic the mirror implements:

`SET_FPS, SET_PROJECT_NAME, ADD_CLIP, MOVE_CLIP, TRIM_CLIP_EDGE (ripple true/false), UPDATE_CLIP, SET_KEYFRAME_TRACK, SPLIT_CLIP, LINK/UNLINK, REMOVE_KEYFRAME_TRACK, DELETE_CLIP, RIPPLE_DELETE, MULTI_TRACK_EDITS, TRACK_LOCKS, BATCH_GESTURES, CLIPBOARD, TRANSITIONS, MERGED_CLIPS, SPEED/REVERSE, UNDO, REDO`.

**Canonicalization rule:** the comparator may not drop a field that any covered operation writes. Today it drops `sceneMoveableRef`, empty arrays (`appliedEffects`, `markers`, `guides`, `keyframes`, `effectIds`, `keyframeIds`) and `solo: false` - which hides D-05 by construction. Those fields become explicit assertions.

## 5. Capability registry gates

- Exhaustive round-trip: for every entry, `from_str(as_str(kind)) == kind`.
- Exhaustive partition: every `EffectKind`/`TransitionKind` has exactly one entry.
- Preflight rejection: for every non-executable (kind, profile) pair, preflight must reject before rendering.
- No hand-maintained list: a test fails if an executor's supported set differs from the table's derived set.

## 6. Delivery gates

- **Positive:** each advertised container produces a valid artifact; sequence export produces N numbered files and no `.mp4`.
- **Negative fixtures:** an incorrectly black result for a known non-black scene, wrong clip content, wrong codec, wrong container, truncated file, short audio - each must be rejected by validation. An all-black scene is a *valid* export when black is expected; the fixture must prove the validator rejects black only when the expectation is non-black.
- **Audio:** expected samples/timing/channel layout, including a deliberately silent section (must pass), not a non-silence test.
- **Missing-source:** range export with a missing source inside the range fails; outside the range succeeds.
- **Oversized-frame policy:** 1080p delivers when idle; a second oversized frame is not admitted until the first is released; a frame above the absolute budget is rejected.

## 7. Timeline and history gates

Per defect: a Rust reducer test reproducing the exact corruption (locked track, batch undo, solo/effects wipe, history wedge) and the TS-side equivalent where the mirror implements it. Plus the expanded parity replay from §4.

## 8. Media and persistence gates

- Reopen round-trip preserving every field (probe, provenance, source review).
- Duplicate import: one blob, expected assets; failed import leaves no bytes.
- Delete + GC frees bytes when unreferenced, and not before.
- Unknown-field round-trip: preserved or rejected loudly, never silently dropped.
- Three representations agree, or the test names which one is wrong with evidence.
- Restore-during-edit: newer edit survives or the restore is refused.
- New project then save does not overwrite the previous project file.

## 9. Audio gates

- Prep-time budget measured on a fixed project (the withdrawn "34 s" figure is never used).
- Stateful effect continuity across a 5 s window boundary.
- Mono and 6-channel device callbacks write the correct frame count.
- Volume automation ramp golden (no 100× step).
- Seek latency bounded.

## 10. Lifecycle gates

Repeated start/stop cycles leave no threads or child processes; the decoder marker is cleared when its PID is dead; one reconcile per startup.

## 11. CI and release gates

CI runs the full suites (partitioned where the host requires), the expanded parity harness, the capability round-trip and the oracle fixtures. The release gate builds an installer artifact and a clean-VM install/upgrade/uninstall test passes. Known-red tests are fixed or quarantined with a tracked reason - never silently skipped.

## 12. Reporting format

Every gate result is reported as one of: **Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented**, with the exact command output attached.

```
VERDICT: PASS
  or
VERDICT: FAIL - <reason> with failing output
```

---

## Revision 2 - how the gates are used

1. **A test must prove the change, not merely pass.** For each defect, preserve the failing reproducer first; then implement the correction and show that the reproducer now passes. A test that was green before and after the change is not evidence for it.
2. **Integration tests accompany implementation**, not a later stage: Rendering × Capability (unsupported rejected before execution), Timeline × Dispatch (optimistic IDs reconcile), Media × Persistence (VCS snapshots retain media references), Rendering × Delivery (exported frames match the authoritative expectation), Audio × Preview/Export (equivalent signal behaviour).
3. **The known-red baseline stays visible with identity.** The 5 editor failures, 8 shell failures, 4 VCS failures and the evaluation failure are each fixed or explicitly quarantined with a reason and owner - never deleted or weakened to reach green.
4. **A passing unit suite is not production qualification.** Compiler pass ≠ export pass; unit-test pass ≠ installer qualification. The report keeps the gate-ladder level explicit for every claim.
5. **Programme-wide acceptance gate.** Individual workstreams can complete, but the programme is complete only when the integrated application passes the cross-contract tests and release gates of `06_ENGINEERING_DELIVERY_AND_ARCHITECTURAL_BASELINE.md` §15-16: a real application run, a complete editing/export workflow, media reopening, VCS restoration, audio playback, preview behaviour, shutdown and clean-machine installation.

---

## 13. Numerical correctness tests (retained reference script)

Retained verbatim: `docs/unification/tests/check_numerics.py` and `docs/unification/tests/check_numerics_output.txt` (63 lines: **53 PASS, 0 FAIL**, final line `ALL CHECKS PASS`, exit 0). Command: `python docs/unification/tests/check_numerics.py` (Python 3.12, numpy 2.5.2).

**This is documentation evidence, not an engine implementation test.** No engine-level numerical correctness is claimed.

### 13.1 Time
- Complete error model over the actual sequence: **1.7383 µs** = quantization 0.5 + integer→f64 **0** (exact: `US_MAX = 4.398e15 < 2^53`) + division 0.4883 + multiplication 0.25 + final rounding 0.5. Formal derivation: 02 C1 derivation 1.
- Authoritative mapping is exact rational containment `floor(t × rate)`; no bias, no epsilon.
- Wire timestamps yield `Certain(n)` or `Ambiguous { lower, upper }` with band `1.7383 µs × rate`. The true frame is always inside the set - **proved** in 02 C1 derivation 2; the script run (420 samples, 180 ambiguous, 0 violations) is regression evidence only, including negative preroll.
- Ambiguity is never silently resolved upward. The `+2 µs` bias is kept only as a **negative fixture**: just below a boundary it selects the next frame and fails containment.
- Rust reference uses runtime `FrameRate::new` validation (no `debug_assert!`), checked arithmetic and `i64::try_from`.

### 13.2 Colour
- Independently derived literals: sRGB EOTF(0.5) = 0.214041, BT.709 inverse OETF(0.5) = 0.259589, BT.1886 `V^2.4`(0.5) = 0.189465.
- Full-range BT.601 primaries (JPEG reference values) round-trip within 2/255; BT.709 red within 3/255.
- Limited and full paths tested independently at 8-, 10- and 12-bit; neutral, white and black.
- Positive/negative chroma excursions are symmetric; the previous divisor-127 convention is a negative fixture that fails.
- Chroma siting fixture: `[0.2, 0.6]` → centred `[0.2, 0.4, 0.6, 0.6]`, left `[0.2, 0.2, 0.6, 0.6]`. Unsupported bit depths/subsampling are rejected explicitly.
- Metadata policy (declared → container → codec convention → declared default with warning, contradiction rejected) is specified in 02 C3.

### 13.3 FP16
- Distances derived from actual adjacent bit patterns with expected values counted from the patterns: 1.0 exponent transition, subnormal→normal, max finite, negative values, signed zero.
- The overflow threshold is tested separately from the domain limit: 65505 is rejected by the domain although FP16 rounds it to max finite; 65520 rounds to infinity.
- Acceptance cases come from bit patterns; a negative fixture shows an exponent-formula ULP disagrees with the true bit-pattern ULP across 1.0.
- The tolerance is a comparison policy, **not** proof of CPU/GPU parity. RGBA8 acceptance remains independent (integer ≤ 1 LSB).

### 13.4 Independence
Expected values are hard-coded from closed-form computation, not produced by the functions under test; negative fixtures demonstrate that incorrect policies fail; documentation evidence stays separate from Rust engine tests and renderer pixel tests.
