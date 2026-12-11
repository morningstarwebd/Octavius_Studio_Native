# F-01 Progress Report — Split/Trim Source-Time for Speed-Adjusted and Reversed Clips

| Field | Value |
|---|---|
| Implementation | F-01 (Editing Workspace defects, from Audit_01 follow-ups) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 06:32:55 +05:30 (IST) |
| Status | **Source-fixed · Unit-tested (executed, Rust + TS) · Typechecked · Not runtime-qualified** |
| Next step | Awaiting review. Next per recommendation: F-04. Not started. |

## 1. Exact root cause

Three sites copied timeline (display) deltas 1:1 into source (`trim`) time,
ignoring rate and direction:

1. **Split** — Rust `reducer/clips.rs` (`delta = splitTime − display.from`
   added to `trim.from`) and TS `engine-core/reducer.ts` SPLIT_CLIP
   (identical). At 2× a 2000 ms display delta advanced the source by 2000 ms
   instead of 4000 ms; reversed clips split at the wrong source boundary
   entirely (forward instead of mirrored).
2. **Trim-edge gesture** — `timeline/timeline-trim-handler.ts` added the
   frame-snapped display delta directly to the dragged source edge.
3. **Trim-edge reducer** — `computeTrimEdge` (TS `engine/trim-logic.ts` +
   Rust `reducer/trim.rs`): display duration was set to the SOURCE window
   length (`newDuration = to − from`), linked partners moved by the raw
   display delta in source units, and the moved source edge was chosen by
   display edge name only (wrong edge for reversed clips). TS linked sync
   additionally used the tail delta for head trims (Rust had the D20 fix;
   TS did not — parity gap closed here).

Effect: speed-adjusted/reversed splits and trims produced wrong source
boundaries — e.g. a 2× clip split mid-way kept 2× too little source in the
first piece; head-trimming a reversed clip cut the wrong end of the media.

## 2. Mapping convention used (authoritative, not invented)

Direct inverse of evaluation's `resolve_source_time`
(`rust/export/crates/evaluation/src/clip_eval/source_time.rs`), static-rate
branch:

- rate `r = max(0.0625, (timeRemap% / 100) × max(0, playbackRate))`
- forward: `src(d) = trim.from + d·r` → split boundary `trim.from + Δ·r`;
  head trim `trim.from += Δd·r`; tail trim `trim.to += Δd·r`
- reverse (`details.reverse === true`, window `trim.to > trim.from`):
  `src(d) = trim.to − d·r` → boundary `trim.to − Δ·r`; display-left edge
  moves the SOURCE RIGHT edge, display-right moves the SOURCE LEFT edge
- display duration = sourceWindow / r; minimum source window
  `MIN_CLIP_MS × r` so display minimum is preserved
- linked partners: shared DISPLAY delta, converted per partner through its
  own rate/direction (sync preserved by construction)
- keyframe partition on split stays in display-local time (unchanged —
  keyframe times are clip-local display ms)

At 1× forward every formula reduces to the previous behaviour exactly
(all pre-existing tests pass unchanged).

## 3. Exact changes

6 modified files (+462/−88) + 1 new test file:

| File | Change |
|---|---|
| `rust/engine/crates/octavius-core/src/reducer/clips.rs` | `clip_source_rate`/`clip_is_reversed`/`clamp_trim_value_min` helpers; split boundary via rate+mirror |
| `rust/engine/crates/octavius-core/src/reducer/trim.rs` | Moved-source-edge selection by direction; display = srcWindow/rate; rate-scaled min window; head cap in source units; linked partners per-rate |
| `rust/engine/crates/octavius-core/src/reducer/tests/trim_tests.rs` (+220) | 10 F-01 tests |
| `apps/editor-ui/src/features/editor/engine/trim-logic.ts` | Mirrored helpers + `computeTrimEdge` rewrite incl. TS linkDelta head fix |
| `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts` | SPLIT_CLIP boundary via rate+mirror |
| `apps/editor-ui/src/features/editor/timeline/timeline-trim-handler.ts` | Gesture delta → source delta × rate on the correct source edge |
| `apps/editor-ui/tests/f01-split-trim-source-time.test.ts` (new) | 10 mirror tests (split ×7 incl. linked+boundaries, trim ×3) |

EA-01…EA-05 code untouched.

## 4. Tests and results (attempt log)

| # | Attempt | Result |
|---|---|---|
| 1 | Trace mapping contract (source_time.rs) + all split/trim sites (Rust/TS/handler/AI-tool TRIM_CLIP) | 3 defect sites confirmed |
| 2 | Rust implementation | Complete |
| 3 | Existing Rust trim/split tests | trim_edge 8/8, split 8/8 pass (1× preserved) |
| 4 | Add 10 F-01 Rust tests | **Compile fail:** `split_clip` ambiguous (commands factory vs reducer fn via glob imports) → qualified `crate::reducer::clips::split_clip` |
| 5 | Rerun F-01 Rust tests | **10/10 pass** |
| 6 | TS implementation (trim-logic, reducer split, handler) + 10 tests | **10/10 pass** |
| 7 | TS regression (keyframe-clip-ops, command-parity, locked-track, audio-range-replay) | **31/31 pass** |
| 8 | Full `octavius-core` lib suite | **300/300 pass** |
| 9 | `npx tsc --noEmit` (editor-ui) | **exit 0** (first attempt from repo root failed to locate tsc — wrong cwd, rerun in editor-ui clean) |

**Total attempts: 9.**

Coverage vs brief: 1× split/trim ✓ · 2× split ✓ · 0.5× split ✓ · reverse
split ✓ · reverse+2× split ✓ · reverse head+tail trim ✓ · linked A/V
(split + trim, own-rate partners) ✓ · boundaries (exact from/to declined) ✓.

## 5. Unresolved cases (recorded)

1. **Keyframed speed (`timeRemap` track with >1 key):** evaluation integrates
   the curve (`compute_source_time_at_frame_structured`); split/trim here use
   the static-rate branch only. Splitting/trimming a keyframed-speed clip
   still resolves boundaries at the static rate — wrong when the curve
   deviates. Exact fix needs curve integration in the reducers (TS has
   sampling in keyframe-engine; Rust core has no curve integrator). Separate
   scoped item if pursued.
2. **AI `trim_clip` tool** (`ai/tools/timeline-tools.ts`): absolute
   TRIM_CLIP with caller-supplied explicit trim is by-contract, but its
   linked-sync path shifts linked DISPLAY only (no trim shift) — wrong for
   speed-adjusted linked pairs. Outside the brief's listed locations;
   recorded, not changed.
3. **Head-cap bounds squeeze:** when source bounds are narrower than
   `MIN_CLIP_MS × rate`, clamp may exceed bounds — same structural edge as
   pre-existing code at 1× (bounds < 100 ms), parity preserved.
4. `timeRemap` + `playbackRate` both present: product rule mirrors
   evaluation exactly (starts at timeRemap% — see source_time.rs:116).

## 6. State summary (eight-state rule)

Implemented (**source-fixed**) · Unit-tested: **executed — Rust 10/10 new +
300/300 crate; TS 10/10 new + 31/31 regression; tsc clean** ·
Contract-tested: TS/Rust parity cases mirror each other · Integration-tested:
no (no live shell drag/split) · E2E-tested: no · Independently audited: no ·
Deferred: §5 items · **Not runtime-qualified: yes.**

**Stopping here. F-04 not started, pending review.**
