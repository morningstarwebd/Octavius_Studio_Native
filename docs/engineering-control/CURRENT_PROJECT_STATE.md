# CURRENT PROJECT STATE

> **Snapshot, not authority.** This file records the observable state at the
> time it was written. The coordinator must refresh it from the repository
> before any agent relies on it. Code and Git state outrank this document.
>
> Snapshot taken: **2026-12-18** (local), by a read-only repository inspection,
> refreshed for the EO03-TEPA-A closeout. Superseded values from the
> 2026-12-17 snapshot are noted where they changed.

## 1. Repository

| Field | Value | Evidence |
|---|---|---|
| Repository | `D:\Octavius_Studio_Native` | working directory |
| Remote | `https://github.com/samm329-ui/Octavius_Studio_Native.git` | `git remote -v` |
| Current branch | `production-readiness` (was `rename/catalogue-rebrand` on 2026-12-17) | `git branch --show-current` |
| Current HEAD | `06ff08093015f320e8b33d831e892246e3e1568c` (was `6e531fa13`) | `git rev-parse HEAD` |
| HEAD commit | `06ff08093` 2026-12-17 18:35:38 +0530 `docs(build-perf): add build performance audit scope and report` | `git log -1` |
| Remote default branch | `main` | `git ls-remote --symref origin HEAD` (network observation) |
| Remote main tip observed | `e3bfb217b` | `git ls-remote` during the 2026-12-17 session |
| Local `origin/main` ref | `c21ce502a` — **stale**, not fetched | `git log origin/main -1` |
| Branch vs remote branch | not re-observed on 2026-12-18 | — |

Do not assume the remote `main` content equals the local stale ref. Fetching
was not performed because it writes refs.

## 2. Working tree

At 2026-12-18 (after EO08 increments 1/2a/2b/3a/3b/4/5a): **0 staged**, **70
modified**, **1 deleted** (`apps/editor-ui/tests/color-tool-cards-f05.test.ts`),
**35 untracked** entries. All are preserved; none was cleaned, staged or
committed. The 2026-12-17 statement "no tracked file modifications" is superseded.

Notable uncommitted work: EO08 canonical frame contract (`color/src/frame.rs`,
`frame_tests.rs`, `source.rs`, `source_tests.rs`; `decoder/src/frame.rs`,
ffprobe colour probe + provider metadata propagation; `decoder/tests/color_metadata_test.rs`;
`renderer/src/frame.rs`; `encoder` bridge; `gpu/src/canonical.rs` + `canonical_tests.rs` with explicit canonical↔GPU boundary and measured GTX 1650 parity; `gpu/src/parity_probe.rs` + `renderer/src/tests/eo08_4_parity_tests.rs` (parity gates only, no kernel changes); `phases/EO08.md`), EO14-A master limiter
(`audio/src/master_limiter.rs` untracked, `audio/src/lib.rs`, `loudness.rs`,
`audio_session.rs`), EO13-Mask typed `ort` integration, EO16/KI-19 combine
fix, typography shaping/cache, timeline/source-monitor reliability, and the
EO03/TEPA-A evidence directories.

| Path | What it is | Ownership |
|---|---|---|
| `docs/architecture-replacement-audit/execution-03/` | EO03 baseline + TEPA-A evidence (now including the closeout addendum) | EO03 |
| `docs/architecture-replacement-audit/EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md` | EO02 read-only audit report | delivered |
| `docs/architecture-replacement-audit/EXECUTION_03B_TECHNOLOGY_EXPLORATION_PERFORMANCE_AUDIT.md` | EO03B read-only technology/performance audit | delivered |
| `docs/build-performance-audit/` | Engineering-productivity scope doc + measurement log | another workstream |
| `docs/quality-audit/` | Professional-quality audit reports | delivered |
| `packaging/output.msi` | Installer artifact | build artifact |

## 3. Active and paused work

| Work | Status | Notes |
|---|---|---|
| **EO03-TEPA-A** | **CLOSED 2026-12-18** | Closed on existing evidence; corrections and provenance in `execution-03/tepa-a/EO03_TEPA_A_CLOSEOUT_ADDENDUM.md`. No benchmark re-run. |
| **EO03-CRAFT** | **ACTIVE (resumed 2026-12-18)** | Gate satisfied by TEPA-A closure. Manifest-only feature narrowing in progress (`phases/EO03.md`). |
| **EO08** | **ACTIVE (started 2026-12-18)** | Canonical frame contract defined and increments 1, 2a, 2b, 3a, 3b, 4, 5a implemented (`phases/EO08.md`): `ner-color::frame` contract + `ner-color::source` metadata model, decoder/renderer/encoder bridges, ffprobe colour metadata capture with measured FFmpeg/GStreamer evidence, explicit canonical↔GPU boundary with real GTX 1650/Vulkan parity evidence, and increment 4 parity/precision gates for 3 representative effects + 2 transitions (0–1 LSB, canonical linear ≤0.007324; no kernel or renderer behaviour change); pipeline migration (5b/6) and full regression (7) outstanding. |
| Engineering productivity / build performance | **UNKNOWN / IN PROGRESS** | Owned by another workstream; do not duplicate. |
| EO04–EO07, EO09–EO18 (except EO16 KI-19) | **NOT DEFINED** | Phase files are placeholder stubs; no scope or acceptance criteria exist. |

## 4. Last recorded verification evidence

These are **historical results from the reports below**, not re-run in this
snapshot.

| Check | Result | Source |
|---|---|---|
| Tauri shell build before/after EO01 | exit 0 both sides | `EXECUTION_01_COMPLETION_REPORT.md` §6 |
| Editor tests | 4,144 tests / 54 suites / 4,115 pass / **29 pre-existing failures** | `baseline/editor_test_before.txt`, EO01 report §1.3 |
| Playback suite after EO01 (partitioned) | 253/253 unique tests covered: **244 pass / 8 pre-existing fail / 1 ignored / 0 new** | `baseline/playback_after_partitioned_summary.txt`, `EXECUTION_01_CLOSURE_ADDENDUM.md` |
| Playback suite single-process | **Could not complete on this 8 GB host** (allocator aborts) | EO01 report §6 |
| Cold-start shell smoke | **BLOCKED by environment** (stalls in Tauri/WebView2 window creation) | `EXECUTION_01_CLOSURE_ADDENDUM.md` §3 |
| Vendored-deps gate | self-test 9/9; real gate 13/13 | `EXECUTION_01_CLOSURE_ADDENDUM.md` §2 |
| CI workflows | `bridge-wiring-gate.yml`, `canonical-parity.yml`, `engine-workspace-gate.yml` present; GitHub runs not observed | `.github/workflows/` |
| EO02 craft attribution | **Attribution test fails**: four required `filmcraft-main/` licence/notice files are missing | `EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md` |
| EO03-TEPA smoke run | Log shows compilation output; no completed measurement is claimed here | `execution-03/tepa-a/smoke-640x360/run.log` |

## 5. Runtime configuration facts

- Built-in VCS kill-switch in the shell: `VCS_ENABLED = true` only under
  `#[cfg(all(test, feature = "vcs-test"))]`; otherwise **false**
  (`apps/desktop/src-tauri/src/state/core.rs:44-46`). The VCS library is mature,
  but the production shell path is disabled by default.
- Native preview default: `PreviewDefault::NativeOnly` with
  `PROOF_RECORDED: bool = false` (`octavius-app/src/preview_default.rs:86,94`,
  as reported by `Readme.md`). Parity proof is not recorded.
- FFmpeg and GStreamer runtimes are bundled by the Tauri configuration
  (`apps/desktop/src-tauri/tauri.conf.json`).

## 6. Environment quirks (carried from EO01/EO03 records)

- `LIBCLANG_PATH` may point at a deleted temp directory; override required for
  `whisper-rs-sys` builds.
- Stale Cargo target artifacts have caused spurious build failures;
  `cargo clean -p <crate>` was needed once.
- The full playback suite cannot run single-process on 8 GB RAM; run
  partitioned, and `export_chain` needs `--test-threads=1`.
- WebView2 cold-start smoke is unreliable on this host; not a proven
  product regression.

## 7. What this snapshot does NOT establish

- No build, test, benchmark or media run was executed for this document.
- No runtime performance, memory, quality or sync measurement is claimed.
- The remote repositories may have moved since the local refs were read.
- `docs/build-performance-audit/` and the EO03-TEPA-A run are owned by other
  workstreams; their status is as observed on disk only.
