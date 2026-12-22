# 06 - Test Strategy and Release Gates

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
Every test is classified EXECUTED (ran this session), REPORTED (claimed by another programme), or PLANNED.

## Level 1 - Pure unit tests

| Area | Test | State |
|---|---|---|
| Rational time | 8-rate conversion matrix, boundary containment, wire uncertainty | `wire_time` 6/6 EXECUTED; `check_numerics.py` 54/54 EXECUTED |
| Command validation | every command has one policy; no permissive default | PLANNED |
| Editing operations | per-defect reducer tests | `octavius-core` 341/341 EXECUTED (covers landed fixes) |
| Inverse generation | apply → undo → before, per mutating command | PLANNED |
| History invariants | no-op entries, compound grouping, eviction | PLANNED |
| Media reference counting / leases | lease RAII, GC eligibility | PLANNED |
| Capability resolution | table ↔ executor tuples + overstatement meta-test | PLANNED |
| Evaluation semantics | analytic fixtures per clip type | PLANNED |
| Colour transforms | sRGB/BT.709/BT.1886/range/bit depth | EXECUTED in `check_numerics.py` |
| Audio DSP blocks | adjacent-block equivalence, state continuity | PLANNED |
| Persistence format | envelope round-trip, unknown fields, legacy decode | `octavius-format` 24/24 REPORTED |

## Level 2 - Cross-module integration

| Chain | Test | State |
|---|---|---|
| Rust command → Store → receipt | fenced dispatch tests | `octavius-app` 294/294 EXECUTED |
| ID mapping → subsequent command | split → mapped id → edit | PLANNED (mandatory) |
| Store → render snapshot | snapshot from project | PLANNED |
| Evaluation → CPU/GPU render | golden corpus | PLANNED |
| Media registry → persistence | import → save → reopen | PLANNED |
| Recovery → hydration | crash → candidate → recover | PLANNED |
| Audio graph → preview/export adapters | equivalence | PLANNED |
| Capability table → TS UI | generated definitions | PLANNED |
| Agent request → canonical dispatch | UI vs agent equivalence | PLANNED |

## Level 3 - End-to-end application workflows

**Workflow A - Editing** (PLANNED): New → import → place → split → move → trim → ripple → transition → effect → undo → redo → save → reopen → verify timeline.
**Workflow B - Media** (PLANNED): Import → multiple clips → save → close → reopen → remove one reference → shared asset remains → release last → GC.
**Workflow C - Playback** (ENVIRONMENT-BLOCKED on this host): load → play → seek → pause → resume → structural change → verify order and A/V sync.
**Workflow D - Export** (PLANNED): representative fixture → export → decode → inspect frames/audio/duration/metadata → compare with oracle.
**Workflow E - Recovery** (PLANNED): create → edit → save → edit → abnormal termination → restart → recover → verify.
**Workflow F - Agent parity** (PLANNED): UI edit vs agent edit → normalized state and history equal.
**Workflow G - Project lifecycle** (PLANNED): New → Open → Save → Save As → Save Copy → switch → close → reopen.

## Level 4 - Runtime and release qualification

| Gate | State |
|---|---|
| Live Windows WebView2 session | ENVIRONMENT-BLOCKED (`HWND=0` on this host) |
| Real media fixtures | PARTIAL (limited fixtures exist) |
| Real audio device | ENVIRONMENT-BLOCKED |
| GPU and CPU paths | PARTIAL (GPU suites REPORTED; 2 timing flakes) |
| Repeated start/stop | PLANNED |
| Clean-machine install/upgrade/uninstall | ENVIRONMENT-BLOCKED (no VM hypervisor; stale MSI) |

## Independently executed in this session (evidence)

```
octavius-core --lib                                 341 passed, 0 failed
octavius-app --lib                                  294 passed, 0 failed, 1 ignored
octavius-vcs three_representation_test                 4 passed, 0 failed
octavius-playback track_chain_test (serialized)        6 passed, 0 failed
octavius-core wire_time                               6 passed, 0 failed
editor-ui null-envelope-contract.test.ts              2 passed, 0 failed
editor-ui tsc --noEmit                               exit 0
```

## Release gates (each needs owner, fixture, command, expected, evidence)

| Gate | Owner | Fixture | Command | Expected | Evidence file |
|---|---|---|---|---|---|
| G-EDIT | CMD-01 owner | split/hydrate project | core + integration tests | all pass, identity stable | receipt log |
| G-TIME | TIME-01 owner | 8-rate matrix | `cargo test -p octavius-core` + TS golden | 0 diffs | test log |
| G-PARITY | CMD-01 owner | timeline parity script | `node verify/timeline-parity.mjs` | ≥144 ops, 0 diffs | parity output |
| G-RENDER | RENDER-03 owner | golden corpus | export tests | all fixtures within documented tolerance | frame comparisons |
| G-EXPORT | EXPORT-01 owner | representative timeline | export + decode + oracle compare | video/audio/metadata match | decoded report |
| G-MEDIA | MEDIA-02 owner | lease/GC fixture | integration test | no leaked or wrongly collected blob | GC report |
| G-LIFE | LIFE-01 owner | lifecycle fixture | integration test | every transition valid, no data loss | state trace |
| G-AUDIO | AUDIO-01 owner | deterministic source | preview/export comparison | equivalent signal within tolerance | audio diff |
| G-SHELL | shell owner | full library suite | `cargo test -p octavius-tauri-shell --lib` | 0 failures | test log |
| G-TS | frontend owner | full TS suite | `pnpm test` | 0 failures | test log |
| G-LIVE | QUAL-01 owner | real host | manual/automated session | workflows A-G pass | session recording |
| G-RELEASE | QUAL-02 owner | clean VM | install/upgrade/uninstall | no data loss | installer report |

A gate that cannot run is recorded as BLOCKED - never as a pass.
