# End-to-End Qualification

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Rule:** a successful process exit is not proof of correct output. Each workflow separates what was executed, what was only reported, and what is blocked.

## Independent runs executed in this session

| Command | Result |
|---|---|
| `cargo test -p octavius-core --lib` | **341 passed, 0 failed** |
| `cargo test -p octavius-app --lib` | **294 passed, 0 failed, 1 ignored** |
| `cargo test -p octavius-vcs --test three_representation_test` | **4 passed, 0 failed** |
| `cargo test -p octavius-playback --test track_chain_test -- --test-threads=1` | **6 passed, 0 failed** |
| `node --import tsx --test tests/null-envelope-contract.test.ts` | **2 passed, 0 failed** |
| `npx tsc --noEmit` (editor-ui) | **exit 0** |
| `cargo test -p octavius-core wire_time` | **6 passed, 0 failed** |

## Workflow A - Project lifecycle

| Field | Result |
|---|---|
| Executed | `octavius-app` suite (includes persistence tests) RUNTIME 294/294; `octavius-format` REPORTED 24/24 |
| Runtime observation | Save writes the versioned envelope (`format/lib.rs:133-135`); decode accepts envelope, legacy envelope and bare JSON |
| Unverified | Full GUI create → import → edit → save → close → reopen; crash-recovery replay |
| Reason | Standalone WebView2 shell does not create a window on this host (qualification: `HWND=0`); no UI automation harness |

## Workflow B - Timeline editing

| Field | Result |
|---|---|
| Executed | `octavius-core` RUNTIME 341/341 (reducers, history, locks, ripple); TS mirror suite REPORTED 4,153/4,153; parity REPORTED 144/144 across 8 rates |
| Runtime observation | Rust is authoritative; TS mirror reconciled through receipts |
| Unverified | Split → reconcile ids → select → move → delete → undo → hydrate as one executed integration test |
| Reason | Requires the id-mapping integration test that the plan still lists as open (TL-N01 end-to-end) |

## Workflow C - Media lifecycle

| Field | Result |
|---|---|
| Executed | `octavius-media` REPORTED 38/38 |
| Runtime observation | `MediaAsset.duration` is **seconds** by producer convention (`media_ops.rs:408`) with consumers converting (`:550`, `commands/media.rs:1128`); the suspected seconds→ms defect is **refuted at current source** |
| Unverified | Lease acquisition, durable reclaim markers, crash reconciliation, concurrent GC - `blob_registry.rs` exists but was not exercised |
| Reason | Needs the integration tests specified in the plan (W-E2) |

## Workflow D - Preview and playback

| Field | Result |
|---|---|
| Executed | Admission-gate test REPORTED 1/1; delivery gate VERIFIED in source (`delivery.rs:10-38,357`) |
| Runtime observation | Oversized single frame admitted when idle up to 64 MiB; aggregate in-flight budget 4 MiB |
| Unverified | Decode → deliver → play → pause → seek → resume; frame ordering, stale frames, A/V sync |
| Reason | No live GUI; full playback suite cannot run single-process on the 8 GB host |

## Workflow E - Rendering and export

| Field | Result |
|---|---|
| Executed | `ner-runtime` REPORTED 60 lib + 89 integration; MP4/audio export ITs REPORTED 5/5, 1/1, 1/1; `ner-evaluation` REPORTED 436/436 |
| Runtime observation | Validation now optionally compares a decoded frame against an oracle with MAE tolerance and checks audio duration (`validate.rs:39-41,164-168`); sequence output paths derive `%06d` patterns (`native_config.rs:39-51`) |
| Unverified | A representative multi-clip timeline with transition, text, effects and audio exported and inspected against expectations in this session |
| Reason | Export integration tests take minutes and were not re-run here; the reported results stand unverified by me |

## Workflow F - Audio

| Field | Result |
|---|---|
| Executed | `track_chain_test` RUNTIME 6/6 serialized; `ner-audio` REPORTED 125/125 |
| Runtime observation | The five reported playback failures now pass in my run of the track-chain suite |
| Unverified | Multi-track mixing, master limiter, SRC and channel handling on real devices |
| Open concern | The implementation programme fixed the failures using a **150 ms Lane B settle drain** and **-1.0 dBTP limiter headroom**. These are not yet established as correct production behaviour: they are plausible test-stability measures, and could equally be tuning to the test. They require a specification-level justification or reversion before being accepted - do not treat the green suite as proof |

## Workflow G - Persistence and recovery

| Field | Result |
|---|---|
| Executed | `octavius-format` REPORTED 24/24; recovery unit tests within it |
| Runtime observation | `RecoverySession` API complete (`recovery.rs:161-286`); session open/save/close in `commands/project.rs` REPORTED; `ExitRequested` shutdown wired (`app.rs:709-729`) |
| Unverified | Interrupted save, abnormal termination then recovery, project switch, missing/corrupted media |
| Reason | Requires killing the app mid-write - not performed |

## Workflow H - Version control

| Field | Result |
|---|---|
| Executed | Three-representation invariant RUNTIME **4/4**; `octavius-vcs --lib` REPORTED 47/47 |
| Runtime observation | VCS is disabled in the product (`VCS_ENABLED=false`); normal save/recovery works independently of it |
| Unverified | Branch/restore/clone end-to-end in the product surface |
| Reason | Product switch is off by decision; do not enable it to make tests pass |

## GPU cold-start timing (2 tests)

Fails under default parallel threads (`120.5 ms`, `136.5 ms`), passes 9/9 serialized (REPORTED). Classification: test isolation / timing-threshold question, not an established rendering defect. Needs a documented reproducible timing policy.

## Unverified scenarios and reasons

| Scenario | Reason |
|---|---|
| Live WebView2 editing, preview, playback | Shell window creation stalls (`HWND=0`) on this host; no UI automation |
| Clean-machine MSI install/upgrade/uninstall | No VM hypervisor on Windows 11 Home; the MSI is stale; packaging deliberately excluded |
| Real-time performance (FPS, seek latency) | Requires a running GUI and fixed media fixtures |
| Full playback suite | 8 GB host cannot run it single-process |
| Caption accuracy | No model/audio fixture committed |
