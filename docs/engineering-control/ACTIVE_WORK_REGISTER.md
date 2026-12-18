# ACTIVE WORK REGISTER

> Authoritative record of what is running. Maintained by the **coordinator**
> (currently Work Buddy). Agents check this before acting and never edit
> another agent's entry.
>
> Snapshot: 2026-12-17. No new work was launched by this document.

## 1. Assignment record template

Every assignment must fill all fields:

```text
ID:                AW-YYYYMMDD-NN
Agent / provider:  (e.g. OpenCode / model, Work Buddy, Gemini Antigravity)
Phase:             EOxx
Role:              coordinator | investigator | implementer | reviewer | verifier
Scope:             exact directories/files the agent may read
Write scope:       exact paths the agent may write (or NONE)
Permissions:       read-only | docs-write | code-write (approved) | commit (human only)
Dependencies:      other assignments or decisions
Acceptance:        measurable criteria
Reporting:         required report path and fields
Status:            ACTIVE | PAUSED | BLOCKED | DONE | ABORTED
Evidence:          paths to reports/logs
```

## 2. Registered assignments

### AW-20261216-01 · EO03-TEPA-A

| Field | Value |
|---|---|
| Agent / provider | **Unspecified in repository evidence** (owner of the active investigation) |
| Phase | EO03 (TEPA-A) |
| Role | Investigator (read-only performance/technology baseline) |
| Scope | `rust/export` profiler harness; read-only measurements |
| Write scope | `docs/architecture-replacement-audit/execution-03/tepa-a/` evidence only |
| Permissions | Read-only source; no source/manifest changes |
| Dependencies | Existing `export_profile` harness; pinned FFmpeg |
| Acceptance | Smoke run valid; 720p baseline runs with stage timings; decision-rule inputs captured |
| Reporting | Evidence under `execution-03/tepa-a/` |
| Status | **DONE (CLOSED 2026-12-18)** — closed on existing evidence; no benchmark re-run |
| Evidence | `tepa-a/EO03_TEPA_A_BASELINE_REPORT.md`, `tepa-a/EO03_TEPA_A_CLOSEOUT_ADDENDUM.md`, `tepa-a/{smoke-640x360,baseline-720p,variance-720p,part-c-720p}/run.log`, `tepa-a/baseline/*` |

The planned commands in `commands.txt` were the authorised measurement plan
(60-frame 640×360 smoke, then 120-frame 720p baseline runs). Part B telemetry
edits were made to three source files under the recorded read-only permission
and later committed as `22620416a`; that permission discrepancy is recorded in
the closeout addendum. The owner remains unnamed in repository records.

### AW-20261218-01 · EO03-CRAFT (resumed)

| Field | Value |
|---|---|
| Agent / provider | Work Buddy (coordinator-delegated, 2026-12-18) |
| Phase | EO03 (CRAFT) |
| Role | Implementer (manifest-only feature narrowing) |
| Scope | `rust/engine/crates/octavius-audio-lab-core/Cargo.toml`, `apps/desktop/src-tauri/Cargo.toml` (craft-audio features only) |
| Write scope | those two manifests plus lockfile resolution changes |
| Permissions | Manifest edit approved by human directive 2026-12-18; no source `cfg` change, no attribution edit, no commits |
| Dependencies | EO03-TEPA-A closed 2026-12-18 (gate satisfied) |
| Acceptance | Feature graph drops `symphonia 0.6.1` and unused encoders; `octavius-audio-lab-core` checks and its 15 unit tests pass; shell check passes |
| Reporting | This register + EO03 phase doc |
| Status | **DONE (2026-12-18)** — manifest narrowing applied and verified |
| Evidence | `execution-03/EO03_CRAFT_NARROWING_REPORT.md`; `cargo check -p octavius-audio-lab-core --all-targets` exit 0; `cargo test -p octavius-audio-lab-core --lib` 15/15; shell `cargo check` exit 0 |

### AW-20261218-02 · EO08 canonical frame contract

| Field | Value |
|---|---|
| Agent / provider | Work Buddy (coordinator-delegated, 2026-12-18) |
| Phase | EO08 |
| Role | Implementer (interface contract + boundary bridges) |
| Scope | `rust/export/crates/color` (contract + source metadata), `decoder`, `renderer`, `encoder` (bridges), `gpu` (explicit canonical↔GPU boundary and parity tests; increment 4 read-only effect/transition probes), `docs/engineering-control/phases/EO08.md` |
| Write scope | `color/src/frame.rs`, `frame_tests.rs`, `source.rs`, `source_tests.rs`, `lib.rs`, `Cargo.toml`; `decoder/src/frame.rs`, `lib.rs`, `ffmpeg.rs`, `types.rs`, `video_provider.rs`, `gstreamer_provider.rs`, `image_provider.rs`, `prefetch.rs`, `streaming/{types,provider,process,tests}.rs`, `Cargo.toml`, `tests/color_metadata_test.rs`; `renderer/src/frame.rs`, `renderer/src/lib.rs`, `renderer/src/tests/mod.rs`, `renderer/src/tests/eo08_4_parity_tests.rs`; `encoder/src/lib.rs`, `encoder/Cargo.toml`; `gpu/Cargo.toml`, `gpu/src/lib.rs`, `gpu/src/canonical.rs`, `gpu/src/canonical_tests.rs`, `gpu/src/parity_probe.rs`; `docs/engineering-control/phases/EO08.md`; control-doc status rows |
| Permissions | Code-write approved by human directive 2026-12-18; no commits, no staging, no resets; renderer/encoder pipeline internals unchanged; `VideoFrame` and canonical frame contract unchanged in 2b |
| Dependencies | None blocking; EO07/EO10 accepted and untouched; EO12 downstream (not started) |
| Acceptance | Contract invariants enforced; conversions deterministic and unit-tested; compatibility path byte-exact; bridges compile and pass focused tests; source colour metadata captured and propagated with measured conversion evidence; explicit CPU↔GPU conversion boundary with real-GPU parity measured on GTX 1650; increment 4 parity/precision gates for representative effects/transitions with no kernel migration; EO08 scope/acceptance recorded |
| Reporting | `docs/engineering-control/phases/EO08.md` §3.1, §3.2, §3.3, §4–§6 |
| Status | **ACTIVE (2026-12-18)** — increments 1, 2a, 2b, 3a, 3b, 4, 5a done; 5b, 6, 7 outstanding (increment 4 authorized as parity-gates-only; do not start another increment in the same task) |
| Evidence | `cargo test -p ner-color` 64/64; `ner-decoder --lib` 130 passed / 2 ignored; `ner-decoder --test color_metadata_test` 5/5 with `OCTAVIUS_GSTREAMER_TEST=1` (4/4 + opt-in skip without); `pipeline_test` 5/5; `cargo test -p ner-encoder` 15/15; `ner-renderer --lib frame::` 3/3; `ner-gpu --lib canonical_tests` 12/12 (5 real-GPU tests, GTX 1650/Vulkan, no SKIP); full `ner-gpu` 30/30 + 53/53; `ner-renderer --lib eo08_4_parity_tests` 2/2 (3 effects + 2 transitions, real GPU, 0–1 LSB); full `ner-renderer --lib` 454/454; `cargo check -p ner-gpu -p ner-renderer -p ner-runtime` exit 0 |

### AW-20261217-03 · Engineering Productivity / Build Performance

| Field | Value |
|---|---|
| Agent / provider | Unspecified (another workstream) |
| Phase | Cross-cutting track |
| Role | Investigator |
| Scope | Rust / Next.js / Tauri build and test timing |
| Write scope | `docs/build-performance-audit/` |
| Permissions | Read-only source |
| Dependencies | Must not run competing heavy builds while EO03-TEPA-A measures |
| Acceptance | Defined in `BUILD_PERFORMANCE_AUDIT_SCOPE.md`; measurements not yet complete |
| Reporting | `BUILD_PERFORMANCE_AUDIT_SCOPE.md`; measurement logs |
| Status | **IN PROGRESS / UNKNOWN** |
| Evidence | Scope file exists; `measurements/frontend-typecheck-warm.log` is empty |

### AW-20261216-04 · Coordinator (control system)

| Field | Value |
|---|---|
| Agent / provider | Work Buddy (per user brief) |
| Phase | Programme-wide |
| Role | Coordinator |
| Scope | Roadmap, dependency map, decision register, active work, state |
| Write scope | `docs/engineering-control/` |
| Permissions | Documentation only; no source, no commits |
| Dependencies | Human review of the proposed control system |
| Acceptance | Control package approved and kept current |
| Reporting | This package |
| Status | **ACTIVE (proposal under review)** |
| Evidence | `docs/engineering-control/` |

## 3. Delivered, not active

| Work | Evidence | State |
|---|---|---|
| EO01 simplification | `EXECUTION_01_COMPLETION_REPORT.md`, `EXECUTION_01_CLOSURE_ADDENDUM.md` | Accepted/closed |
| EO02 Craft audit | `EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md` | Delivered (untracked) |
| EO03B technology/performance audit | `EXECUTION_03B_TECHNOLOGY_EXPLORATION_PERFORMANCE_AUDIT.md` | Delivered (untracked) |
| Professional quality audit (12 domains) | `docs/quality-audit/` (6 files) | Delivered (untracked) |
| EO16 · KI-19 combine stale-head fix | `docs/engineering-control/phases/EO16.md`; `apps/editor-ui/tests/ki19-combine-stale-head.test.ts`; `apps/desktop/src-tauri/src/tests/vcs_command_path_tests.rs` | Accepted 2026-12-17 (code + tests); live WebView2 E2E not run (KI-02) |

## 4. Rules

1. One writer per worktree. Parallel implementation requires separate
   worktrees and separate target directories.
2. No agent starts a build while another assignment owns the performance
   measurement window.
3. Active evidence directories are read-only to everyone except their owner.
4. A status change is written by the coordinator, not by the agent it
   describes, unless the coordinator delegates that duty.
5. Every "DONE" entry needs its report path; "done" without evidence is not
   done.
