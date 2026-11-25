# Preview Repair — Test and Verification Ledger

Append-only. Every verification run records the exact command, profile, result and commit context.

## 2026-11-19 — Phase 0 telemetry implementation

Baseline HEAD: `f2ad82252672dddb592867194a57064d213466f5`. Implementation commit: `592b89ccb5c76a13288b7a0b4abfb45f98ccf757`.

| # | Command | Working dir | Profile | Result | Notes |
|---|---|---|---|---|---|
| 1 | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features` | repo root | dev | exit 0 after fixes | 3 initial compile errors in telemetry module corrected; final check clean apart from pre-existing warnings |
| 2 | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features resource_telemetry` | repo root | dev (lib test) | 4 passed, 0 failed | Initial module before PDH path fix |
| 3 | same, with `-- --nocapture` | repo root | dev (lib test) | diagnostic run | Revealed `PDH_MORE_DATA` constant was wrong (Win32 234 vs HRESULT 0x800007D2); fix applied |
| 4 | same, targeted | repo root | dev (lib test) | 6 passed, 0 failed | After PDH fix, PID parsing fix and module split |
| 5 | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features` | repo root | dev (lib test) | **1107 passed, 0 failed, 1 ignored** | Full affected suite; baseline was 1101 |
| 6 | `pnpm --dir apps/editor-ui build:tauri` | repo root | release frontend | exit 0 | Static artifact generated |
| 7 | `pnpm --dir apps/desktop tauri build` | repo root | release | exit 0 (second attempt) | First attempt failed transiently in `beforeBuildCommand`; direct command and retry succeeded |
| 8 | release smoke with `OCTAVIUS_PREVIEW_PERF=1`, `OCTAVIUS_RESOURCE_TELEMETRY=1` | repo root | release | alive after 12 s, sampler started, 0 ERROR lines, graceful close | PID 29740; log in `%TEMP%\octavius-release-telemetry-smoke.log` |

Verbatim test tail (run #5):

```
test result: ok. 1107 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 43.72s
```

Verbatim targeted tail (run #4):

```
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 1102 filtered out; finished in 0.61s
```

**Not executed:** packaged 720p/4K GUI matrix (blocked — requires authorized manual interaction). No GUI result is claimed.

## 2026-11-19 — Release-profile diagnostic execution (completion directive)

| Check | Command | Result |
|---|---|---|
| Release 4K pipeline harness | `OCTAVIUS_AB_MEDIA=C:\Users\jishu\Downloads\303976.mp4 OCTAVIUS_AB_EDGE=960 OCTAVIUS_AB_FRAMES=20 OCTAVIUS_AB_RUNS=5 cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --release --lib ab_4k_live_path -- --ignored --nocapture` | **PASS** — `1 passed; 0 failed; 1107 filtered out`, exit 0, 100/100 frames delivered, 0 drops |
| Fresh-process cold samples (5) | same harness with `OCTAVIUS_AB_FRAMES=1 OCTAVIUS_AB_RUNS=1`, 5 separate processes (last 2 via the already-built test binary to avoid the cargo lock) | decode 1,974,919 / 849,278 / 734,984 / 2,297,961 / 2,133,033 us — n=5 p50 1,974,919 us, p95/max 2,297,961 us; combined with harness cold frames n=8, p50 ~1.97 s, p95/max ~2.30 s |
| Packaged release 4K playback capture | launch `D:\octavius-tauri-target\release\octavius-tauri-shell.exe` with `OCTAVIUS_PREVIEW_PERF=1 OCTAVIUS_RESOURCE_TELEMETRY=1`, stdout redirected | **PASS (shell ran)** — `profile=release`, `[TELEMETRY] resource sampler started`, 43 s 4K playback, 0 ERROR lines, graceful close |
| CDP endpoint probes (2) | `WEBVIEW2_ADDITIONAL_BROWSER_ARGS=--remote-debugging-port=9222 ...` (2nd with unique `--user-data-dir`) | **BLOCKED** — no endpoint on either attempt; no GUI automation tooling installed; interactive matrix not performed |
| Full shell lib suite (fresh confirmation) | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features` | see verbatim tail appended below when the background run completes |

**Not executed (genuine gap):** packaged interactive 4K GUI matrix — requires authorised human execution per `PREVIEW_PHASE_0_RELEASE_BASELINE.md` section 4. No GUI result claimed.

## 2026-11-19 — Verification of the final diagnosis (resolution of three runs)

| Run | Command | Result | Disposition |
|---|---|---|---|
| V1 (full suite) | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features` | stalled >60 s in `preview_pipeline::tests::waker_wakes_parked_waiter`; terminated (`EXIT=-1`) | **VOID** — not counted in either direction. Test passes 3/3 in isolation (0.05–0.06 s); pre-existing load-sensitive race at `preview_pipeline/tests.rs:1739-1749` vs unbounded `waker.rs:67-72`. No source changed. |
| V2 (full suite minus flake, under self-inflicted load) | same + `-- --skip preview_pipeline::tests::waker_wakes_parked_waiter` | `1098 passed; 8 failed; 1 ignored; 1 filtered out`, EXIT=101 | **VOID** — agent error: a packaged 4K playback run and repeated `Get-Counter '\GPU Engine(*)'` polls (451 instances) ran concurrently. All 8 failures were timing/concurrency-sensitive tests. Not classified as pre-existing. |
| **V3 (isolated, authoritative)** | same as V2, no concurrent load | **`test result: ok. 1106 passed; 0 failed; 1 ignored; 0 measured; 1 filtered out; finished in 46.81s`**, EXIT=0 | **PASS — authoritative.** Confirms V2 failures were contention-induced. |

The 1 filtered test is the known flake `preview_pipeline::tests::waker_wakes_parked_waiter`; it passed 3/3 in isolation. Targeted telemetry tests: 6 passed / 0 failed. Release harness: 1 passed / 0 failed / 1107 filtered, EXIT=0.

External resource capture (second packaged run, PID 10476, ~12 s, `profile=release`): shell working set 133→175 MB, cumulative shell CPU 2.6→22.6 s, 2 ffmpeg children (3.2 s cumulative CPU, WS 1 MB, one transient 105 MB 4K decoder), available physical RAM ~950–1,600 MB. The external `GPU Engine(*)` counter returned **no instance** for the shell PID and the query itself blocked ~23 s, so external GPU utilisation is **not established**; the app-internal PDH telemetry remains the authoritative source but could not be exported without GUI. Artifacts: `docs/30_PREVIEW_PERFORMANCE/evidence/RELEASE_RESOURCE_EXTERNAL_2026-11-19.csv`, `RELEASE_RES_4K_2026-11-19.log`.

## 2026-11-19 — Phase 1 verification (restart-cause attribution)

| Check | Command | Result |
|---|---|---|
| Targeted Phase 1 tests | `cargo test --manifest-path rust/export/Cargo.toml -p ner-protocol -p ner-decoder phase1 -- --nocapture` | 3 passed / 0 failed (decoder propagation 1, protocol serde 1, counter mapping 1) |
| Full affected suites | `cargo test --manifest-path rust/export/Cargo.toml -p ner-protocol -p ner-decoder` | **51 passed / 0 new failures / 2 pre-existing**, EXIT=101 due only to the two pre-existing failures |
| Pre-existing confirmation | detached worktree at `e4f114d5a`, separate target dir, `-p ner-decoder --lib` | **50 passed / 2 failed / 29.36 s**, same two `bounded_runner_*` tests |
| Desktop compile | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets` | EXIT=0 |
| Line-limit gate | file line counts | `perf_decoder.rs` 315 (<=320); new `perf_decoder_attribution.rs` 115 |

The two `bounded_runner_*` failures are pre-existing Windows `cmd /C ping` grandchild pipe issues (see decision log); the working tree adds exactly one passing test versus baseline (51 vs 50).

## 2026-11-19 — Phase 2 verification (still raster)

| Check | Command | Result |
|---|---|---|
| Focused raster tests | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features still_raster -- --nocapture` | 2 passed / 0 failed |
| Desktop compile | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets` | EXIT=0 |
| Frontend typecheck | `pnpm --dir apps/editor-ui typecheck` | EXIT=0 |
| Driver contract | `node --import tsx --test tests/native-preview-driver-contract.test.ts` | 23 passed / 0 failed |
| **Authoritative full desktop lib suite** | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features -- --skip preview_pipeline::tests::waker_wakes_parked_waiter` | **1108 passed / 0 failed / 1 ignored / 1 filtered, 42.51 s, EXIT=0** |

An intermediate run failed only on (a) two schema-version assertions still expecting 1 after the Phase 1 bump to 2 — corrected in `preview_perf.rs`; and (b) `recording::tests::the_clock_reports_each_paused_span`, a load-sensitive timing test that passed 3/3 in isolation. Neither was a raster regression. The filtered test is the known pre-existing `waker_wakes_parked_waiter` flake.

## 2026-11-19 — Live decoder coverage repair verification

| Check | Command | Result |
|---|---|---|
| Focused forward-coverage test | `cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder a_forward_stream_stays_covered` | 1 passed / 0 failed |
| Phase 1 propagation retest | `... phase1_respawn_cause_survives` | 1 passed / 0 failed (targets updated beyond new 480-frame bound) |
| Decoder+protocol full | `cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder -p ner-protocol` | 52 passed / 0 new failures / 2 pre-existing (Windows `bounded_runner_*`) |
| Desktop compile | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets` | EXIT=0 |
| Authoritative desktop lib suite | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features -- --skip preview_pipeline::tests::waker_wakes_parked_waiter` | 1108 passed / 0 failed / 1 ignored / 1 filtered, EXIT=0 |
| Release live-coverage harness | `live_coverage_4k` release, 3840 requested | 104/150 hits (69.3%), 1 restart (see benchmark history) |

## 2026-11-19 — Sustained 4K decoder stability verification

| Check | Command | Result |
|---|---|---|
| Sustained 62 s harness (release) | `cargo test --manifest-path rust/export/Cargo.toml --release -p ner-decoder --test live_coverage_4k_sustain -- --ignored --nocapture` | **1 passed / 0 failed, 64.02 s, EXIT=0** (all acceptance assertions passed) |
| External process/memory sampling | .NET `Thread.Sleep(2000)` ×16, `Get-Process` | ffmpeg=1 during run, 0 after exit; WS 68.9–69.0 MB (no growth) |
| Decoder+protocol full | `cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder -p ner-protocol` | 52 passed / 0 new failures / 2 pre-existing `bounded_runner_*` |
| Desktop authoritative | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features -- --skip preview_pipeline::tests::waker_wakes_parked_waiter` | 1108 passed / 0 failed / 42.65 s, EXIT=0 |

**Void run recorded honestly:** the first sustained attempt hung after ~62 s because the harness itself double-locked a `Mutex` inside a single `println!` expression (first guard held to end of statement). The process was verified hung (no output progress, flat CPU), terminated (`EXIT=-1`) and classified VOID — no partial result counted. The harness was fixed (single lock acquisition, dead assignments removed), rebuilt cleanly, and the rerun above is authoritative. The repair under test (`a2c8780b6`) was not modified.

## 2026-11-19 — Reconciliation of the sustained-run summary (no rerun)

| Item | Reported | Reconciled | Basis |
|---|---|---|---|
| Total misses | 294 | 294 lifetime (confirmed) | harness `Stats.misses` = provider `try_misses` |
| Missing from reason map | 47 | ring-evicted peek samples | two sources: lifetime counter vs bounded 1024-entry decode ring also written by warmer prime samples |
| Reason split | 235 + 12 = 247 | 247 ring-observed only | `miss_buffer_empty`/`miss_not_covering` lifetime counters not printed -> exact split of the 47 NOT MEASURED |
| restarts=9 | "9 restarts" | 9 total stream OPENS (incl. initial) | `stream_restarts()` counts every spawn incl. first |
| spawn events=8 | "8 spawn events" | 8 spawn samples retained in ring | first open's sample evicted; 9 opens = 1 initial + 8 respawns |

No test was rerun for this reconciliation; the verdict is unchanged (`1 passed / 0 failed`, EXIT=0). Classification: ring-truncation mechanism CONFIRMED from source; cold-start identity of the 47 INFERRED; exact reason split of the 47 NOT MEASURED and explicitly left unresolved. Repair untouched.

## 2026-11-19 — Phase 4 verification

| Check | Command | Result |
|---|---|---|
| Six-invariant + lifecycle tests | `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib still_acquisition_tests -- --nocapture` | **10 passed / 0 failed**, 0.19 s |
| Decoder timeline unit | `cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder timeline_scope -- --nocapture` | 1 passed / 0 failed |
| Real ffmpeg child cancel/reap timeline | `cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder still_timeline_records_real_child -- --nocapture` | 1 passed / 0 failed, 0.20 s (direct `ping`, cancel at 200 ms: cancel observed + child terminated + reaped stamps all non-zero) |
| Decoder+protocol full | `cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder -p ner-protocol` | 54 passed / 0 new failures / 2 pre-existing Windows `bounded_runner_*` |
| Desktop authoritative | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features -- --skip preview_pipeline::tests::waker_wakes_parked_waiter` | **1118 passed / 0 failed / 1 ignored / 1 filtered**, 44.69 s, EXIT=0 |
| Frontend typecheck | `pnpm --dir apps/editor-ui typecheck` | EXIT=0 |
| Desktop `--all-targets` check | `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets` | EXIT=0 |

One intermediate desktop run failed `historical_preview::tests::live_transport_resumes_without_a_playhead_jump`; it passed 3/3 in isolation (timing flake) and the rerun above is clean. No killed/void runs in the authoritative set. New modules: 306 / 251 / 126 / 111 / 96 lines (<=320); modified files are pre-existing grandfathered exceptions.

## 2026-11-19 — Phase 5 verification

| Check | Command | Result |
|---|---|---|
| Phase 5 native suite | `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib monitor_presentation -- --nocapture` | 22 passed / 0 failed |
| Sequence/sidecar atomicity | `... --lib phase5_sidecar_registration -- --nocapture` | 1 passed / 0 failed (wire header seq == sidecar key; never seq 0) |
| Phase 4 regression | `... --lib still_acquisition_tests` | 10 passed / 0 failed |
| Frame stream regression | `... --lib frame_stream` | 5 passed / 0 failed |
| Desktop authoritative | `cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features -- --skip preview_pipeline::tests::waker_wakes_parked_waiter` | **1141 passed / 0 failed / 1 ignored / 1 filtered**, EXIT=0 |
| Decoder+protocol | `cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder -p ner-protocol` | 54 passed / 2 pre-existing Windows `bounded_runner_*` |
| Frontend typecheck + relevant tests | `pnpm --dir apps/editor-ui typecheck`; node:test presentation-trace / preview-frame-identity / webgpu-preview | EXIT=0 / 0 fail |

Two independent adversarial reviews were run. The first found the identity/sidecar/decide were test-only and the frontend validity was hardcoded; these were corrected by wiring both production paths, making the ack return the native verdict, and removing the `try_lock`/read-after-send races. Re-review confirmed the sequence-return and single-Mutex fixes and added the wire-sequence regression test. One intermediate desktop flake (`browser_perception_tests::perception_parse_runs_in_background_and_measures`) passed 3/3 isolated; authoritative rerun clean. No GUI presentation claim.
