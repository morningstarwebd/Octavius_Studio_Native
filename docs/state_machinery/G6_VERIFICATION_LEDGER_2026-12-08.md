# G6 Verification Ledger — 2026-12-08

| Field | Value |
|---|---|
| Branch | `gstreamer` |
| HEAD | `c91a09312c7ca389d80d5ec365c4324610a42042` |
| Worktree | `D:/Octavius_Studio_Native` |
| Second worktree | `work/native-vcs-bridge` @ `9e1a65e98` (not touched) |
| Third worktree | `C:/Users/jishu/AppData/Local/Temp/opencode/pra09-control-wt` @ `c91a09312` detached (not touched) |
| Rust execution | **NONE** — see §4. Toolchain was busy with gstreamer `cargo test` earlier in the session; a later check found **no `cargo`/`rustc` process running**. An idle toolchain is not authorization |
| TypeScript execution | Yes — see §2 |

## 1. Environment at start of this session

| Check | Result |
|---|---|
| `git status --porcelain` | 4 modified `rust/export/crates/decoder/**` files (gstreamer workstream) + this register |
| `cargo` / `rustc` processes | **2 `cargo.exe` running** — `cargo test -p ner-decoder --manifest-path rust\export\Cargo.toml --test gstreamer_provider_test dropping_a_provider` |
| Register corrections from the prior session | present (`47 insertions / 7 deletions`) |

The active `cargo test` belongs to the gstreamer workstream in a different cargo workspace
(`rust/export`). It is not G6's and was not terminated.

## 2. TypeScript executions

All commands run from `apps/editor-ui`. Chronological.

| # | Command | Source state | Result | Log |
|---|---|---|---|---|
| 1 | `node --import tsx --test tests/command-parity-project-scope.test.ts` | before F6 corrections | **0 passed / 4 failed** (failing-first) | console |
| 2 | same | after F6 corrections | **4 passed / 0 failed** | console |
| 3 | `node --import tsx --test tests/*.test.ts` | after F6 corrections | **4130 / 0 failed, 128 suites** | `evidence/2026-12-08-ts-full-suite.log` |
| 4 | `node --import tsx --test tests/batch-history-retention-f10.test.ts` | F10 tests added | **4 passed / 0 failed** | console |
| 5 | `npx tsc --noEmit` | after first pass | **clean** | console |
| 6 | `node --import tsx --test tests/*.test.ts` | after F10 | **4134 / 0 failed, 128 suites** | `evidence/2026-12-08-ts-full-suite-final.log` |
| 7 | `node --import tsx --test tests/command-parity-boundaries.test.ts` | boundary work | **7 passed / 0 failed** | console |
| 8 | same, with `G6_MUTATION_PROBE=1` (split remap short-circuited) | controlled mutation | **5 passed / 2 failed** — the two SPLIT tests | console |
| 9 | same, with `G6_MUTATION_PROBE=1` (keyframe fold short-circuited) | controlled mutation | **5 passed / 2 failed** — MERGE bag + boundary bias | console |
| 10 | same, probes removed | final | **7 passed / 0 failed** | console |
| 11 | `npx tsc --noEmit` | after boundary work | **clean** | console |
| 12 | `node --import tsx --test tests/*.test.ts` | after boundary work | **4141 / 0 failed, 128 suites** | `evidence/2026-12-08-ts-full-suite-f6-final.log` |
| 13 | `node --import tsx --test tests/keyframe-add-handle-semantics-k2.test.ts` | K2 characterisation | **3 passed / 0 failed** | console |
| 14 | `node --import tsx --test tests/legacy-adapter-snapshot-cost-u3.test.ts` | U3 measurement | **1 passed**; ~0.025 / 0.028 ms per subscriber | console |
| 15 | `node --import tsx --test tests/*.test.ts` | **final (frozen remediation)** | **4145 / 0 failed, 128 suites** | `evidence/2026-12-08-ts-full-suite-FINAL.log` |
| 16 | `node --import tsx --test tests/keyframe-native-dispatch-k1a.test.ts` | K1a added | **6 passed / 0 failed** | console |
| 17 | same, with a duplicate native call injected inside `mirrorKeyframeOp` | controlled mutation | **0 passed / 6 failed** — every case caught it | console |
| 18 | same, probe removed | final | **6 passed / 0 failed** | console |
| 19 | `npx tsc --noEmit` | after K1a | **clean** | console |
| 20 | `node --import tsx --test tests/*.test.ts` | after K1a | **4151 / 0 failed, 128 suites** | console |
| 21 | `node --import tsx --test tests/history-depth-contract.test.ts` | F7 evidence package | **1 passed / 0 failed** (web cap 10) | console |
| 22 | `node --import tsx --test tests/legacy-adapter-masking-warn-u3.test.ts` | U3 masking leg added | **3 passed / 0 failed** | console |
| 23 | same, with `console.warn` removed from the adapter | controlled mutation | **1 passed / 2 failed** — both warning assertions caught it; the known-name control correctly stayed green | console |
| 24 | same, probe removed | final | **3 passed / 0 failed**; `grep -c G6_U3_PROBE` = 0, production diff empty | console |
| 25 | `npx tsc --noEmit` | after U3 test | **clean** | console |
| 26 | `node --import tsx --test tests/*.test.ts` (isolated) | full suite after U3 | **4154 / 0 failed, 128 suites** | `/tmp/g6-full-suite-u3.log` |
| 27 | same, isolated rerun | stability check | **4154 / 0 failed, 128 suites** | `/tmp/g6-full-suite-u3-2.log` |

Regression arithmetic: frozen baseline **4126** → frozen remediation final **4145** = **+19 tests**
(4 F6 scope + 7 F6 boundary + 4 F10 + 3 K2 + 1 U3). **Zero pre-existing tests changed state.**

**K1a is reported separately and is NOT part of the 4145 baseline.** The frozen remediation figure
remains **4145/4145** as measured at row 15; the K1a verification addition is +6, giving
**4151/4151** at row 20. The U3 masking test adds 3 more, giving **4154/4154** (rows 26–27).
K1a and U3 close previously uncovered behavioural verification gaps; neither reopens or revises
F1–F11 remediation.

**Flake note:** one full-suite run performed concurrently with `tsc` reported 4153/4154 with one
failure; the failing test name was not captured. Two subsequent isolated runs were clean at
4154/4154. CPU contention is a plausible explanation but is **not established**; the single failed
run is not reported as a pass and the attribution remains open.

Note on the mutation probes: they were `process.env`-guarded early returns inserted into the
helpers, run, then removed. `grep -c G6_MUTATION_PROBE` on the reducer returns 0 in the final
tree — verified.

### Log durability caveat (recorded deliberately)

`docs/state_machinery/evidence/*.log` is **gitignored** (`.gitignore:62` matches `*.log`). The log
files exist on disk but are **not version-controlled**. This is the same failure mode that lost the
historical `g2-cargo-test-final.log`: a path that exists locally is not durable evidence.

The durable, tracked record of the numbers is therefore this file and
`REMEDIATION_REGISTER.md` §5 — not the log paths.

## 3. Files changed

| File | Change |
|---|---|
| `engine-core/reducer.ts` | `CLEAR_ALL` clears `keyframesByClip` + `timelineMarkers`; `REMOVE_TRACK` cascades keyframe bags and transitions; `SPLIT_CLIP`/`MERGE_CLIPS`/`UNMERGE_CLIP` retarget transitions and transfer keyframe bags; dead `MERGE_CLIPS` tautology guard removed; 6 new helpers |
| `tests/command-parity-project-scope.test.ts` | **new** — 4 F6 scope tests |
| `tests/command-parity-boundaries.test.ts` | **new** — 7 F6 boundary tests |
| `tests/batch-history-retention-f10.test.ts` | **new** — 4 F10 retention tests |
| `tests/keyframe-add-handle-semantics-k2.test.ts` | **new** — 3 K2 characterisation tests |
| `tests/legacy-adapter-snapshot-cost-u3.test.ts` | **new** — 1 U3 cost measurement |
| `docs/state_machinery/REMEDIATION_REGISTER.md` | increment section, F6/F7/K1/K2/F10/U3 dispositions, evidence |
| `docs/state_machinery/G6_F6_PARITY_ANALYSIS.md` | **new** — full command-by-command comparison |
| `docs/state_machinery/G6_EXTERNAL_DEPENDENCIES.md` | **new** — F7/K1/K2/K3/G9/F9/F10/U3 owner asks |
| `docs/state_machinery/G6_VERIFICATION_LEDGER_2026-12-08.md` | **new** — this file |

No Rust file was modified. The four modified `rust/export/crates/decoder/**` files were already
modified by the gstreamer workstream before this session and were not touched.

## 4. What was NOT executed, and why

| Obligation | Why not executed |
|---|---|
| Rust baseline suite | G2 attestation absent (no authenticated G2 channel exists in this environment). Cargo processes were later observed to have exited, but an idle process list is explicitly **not** authorization |
| F6 Rust-side parity tests | same |
| K2 Rust reproduction | same — K2 was instead dispositioned on source evidence showing both layers share the same rule |
| K1b shell-level single-write check | needs Cargo. **Not** blocked on instrumentation: `Store.history` is public (`dispatch.rs:34`) and `History::depth()` is public (`history.rs:796`). The mock IPC harness already exists (`ipc_boundary_tests.rs`), so the test is writable with no new API — it simply must be compiled |
| F9 verification | blocked on a loader-contract decision (three viable contracts; see `G6_EXTERNAL_DEPENDENCIES.md`) |
| F10 heap profile | not performed — F10 was dispositioned by structural object-retention tests, which is what the criterion asks for |

## 5. Verification levels actually reached

| Item | Level |
|---|---|
| F6 all six commands (TS) | **implemented + unit-tested + typechecked + full-suite regression-tested** |
| F6 Rust parity | **statically analysed only** — never executed |
| F10 memory aspect | **dispositioned with structural evidence** — not heap-profiled |
| K2 | **characterised + dispositioned** (shared rule, needs owner decision) — no Rust execution |
| F7 | **evidence package complete** — criterion met as written (explicit per-authority policy with rationale on both sides); TS pin executed 1/1, native pin source-verified but Cargo-gated. Owner yes/no is the only remaining step |
| U3 masking leg | **behaviourally verified** — 3 tests with mutation sensitivity (was source inspection only) |
| U3 cost leg | **measured** (~0.02–0.09 ms/subscriber) |
| **K1a** (frontend one-dispatch invariant — K1's actual allegation) | **behaviourally verified** — 6 tests, 4151/4151, sensitivity proven by controlled mutation |
| K1b (one IPC invocation → one history entry) | **specified, not executed** — Cargo-gated; observation needs no new API (`Store.history` `dispatch.rs:34`, `History::depth()` `history.rs:796`) |
| F9, K3, G9, U1 | **blocked** — no implementation attempted |

## 6. K1a — frontend single-dispatch verification (executed)

**Why this exists.** K1's allegation is mechanism 2: the frontend issued *two* native writes for one
user edit — a facade `SET_KEYFRAME_TRACK` (native write #1) plus the per-key `octavius_keyframe_*`
mirror (native write #2). A native IPC test cannot observe that, so K1 splits into K1a (frontend,
no Cargo) and K1b (native, Cargo-gated).

**Test:** `apps/editor-ui/tests/keyframe-native-dispatch-k1a.test.ts` — 6 tests.

**Interception point:** `window.__TAURI_INTERNALS__.invoke`, the real boundary `invokeNative`
delegates to. `nativeContentRouter` captures the *function* at import, but that function reads
`window` per call, so a stub installed before the ops run records every native command regardless of
which module issued it. No production code was changed to enable this.

**Coverage** — all five per-key operations, each asserting the **total** recorded call count is 1:

| Operation | Expected native call | Facade `SET_KEYFRAME_TRACK` |
|---|---|---|
| `addKeyframe` | `octavius_keyframe_add` | must be 0 |
| `removeKeyframe` | `octavius_keyframe_remove` | must be 0 |
| `moveKeyframe` | `octavius_keyframe_move` | must be 0 |
| `updateKeyframeValue` | `octavius_keyframe_update` | must be 0 |
| `updateInterpolation` | `octavius_keyframe_update` | must be 0 |

A sixth test re-asserts the facade prohibition across all five legs in one place, so a future leg
that silently reverts to the facade path fails even if its own case is edited.

**Sensitivity (requirement 6):** a duplicate native call was injected inside `mirrorKeyframeOp`
(`G6_K1A_MUTATION_PROBE`), the suite run, and the probe removed. Result: **0 passed / 6 failed**.
After removal, `grep -c G6_K1A_MUTATION_PROBE` = 0 and `git diff` on the production file is empty —
the file is byte-identical to its pre-probe state.

**What K1a does NOT establish:** that one native mutation costs one history entry, and therefore
that a single undo reverses one edit. That is K1b. **K1 overall remains open until both legs pass.**

## 7. Dependency-aware remaining queue (checked against the worktree, 2026-12-08)

Checked live: no `cargo`/`rustc` running; three worktrees present and untouched apart from this one;
`G9_OWNER_DECISION.md` unchanged (S1/S2/S3/S5 unresolved, Q3/Q5/Q6/Q8 accepted-but-dependent,
`SLICE 0 AUTHORIZED · SHARED INTEGRATION PENDING`). Categories are deliberately distinct —
"awaiting a decision" is not the same state as "genuinely unexecutable".

| State | Items | Exact blocker | Work already done |
|---|---|---|---|
| **Authorization-only** — fully specified, nothing left to design | **K1b**, **F6 Rust** | G2 authorization to run Cargo. Toolchain is idle; an idle process list is **not** authority. 919/0 has no surviving provenance and cannot authorize itself | K1b test spec, harness identified (`ipc_boundary_tests.rs`), no new API needed. F6 Rust parity matrix in `G6_F6_PARITY_ANALYSIS.md` |
| **Final yes/no only** — evidence complete, no work left | **F7** | Architecture owner sign-off on the documented per-authority depth policy | TS cap executed 1/1; native pin source-verified; both sides document rationale and cross-cite |
| **Decision changes implementation** — cannot start without it | **F9** (+ U3 dispatch leg), **K2**, **K3** (via G9 Q6), **G9** (S1/S2/S3/S5), **U1** | Loader contract A/B/C; same-time-add preserve-vs-replace; keyframe ownership; shared-ownership decisions; Preview invariant | F9 three-contract analysis; K2 characterised as a *shared* rule (a one-sided fix would create divergence); G9 request/decision docs read and current |
| **Criterion met; optional corroboration only** | **F10** | None. "No second project retained" is decided by object-identity proof (4 structural tests). A heap profile would be **weaker** evidence than identity aliasing and is not a gate | `batch-history-retention-f10.test.ts`; no heap profile performed, explicitly disclosed |
| **Complete** | F6 TS, K1a, U3 masking, U3 cost | — | 4145 frozen remediation baseline + 9 separately recorded verification tests |

**Corrected conclusion:** the earlier blanket statement that "nothing further is independently
executable" was too broad. The precise statement is: **no item remains that G6 can implement
without either Cargo authorization or an owner decision that changes what should be built.** Two
items (K1b, F6 Rust) are blocked on authorization alone; one (F7) is blocked on a yes/no alone;
the rest are genuinely decision-blocked. F10 needs no further work.
