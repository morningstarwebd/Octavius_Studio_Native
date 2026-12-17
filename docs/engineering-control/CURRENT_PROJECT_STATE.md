# CURRENT PROJECT STATE

> **Snapshot, not authority.** This file records the observable state at the
> time it was written. The coordinator must refresh it from the repository
> before any agent relies on it. Code and Git state outrank this document.
>
> Snapshot taken: **2026-12-17** (local), by a read-only repository inspection.

## 1. Repository

| Field | Value | Evidence |
|---|---|---|
| Repository | `D:\Octavius_Studio_Native` | working directory |
| Remote | `https://github.com/samm329-ui/Octavius_Studio_Native.git` | `git remote -v` |
| Current branch | `rename/catalogue-rebrand` | `git rev-parse --abbrev-ref HEAD` |
| Current HEAD | `6e531fa136deb312d73296f83cf5c32b2a02ba07` | `git rev-parse HEAD` |
| HEAD commit | `6e531fa13` 2026-12-17 03:35:24 +0530 `docs(audit): retain raw EO01 verification logs with the completion report` | `git log -1` |
| Remote default branch | `main` | `git ls-remote --symref origin HEAD` (network observation) |
| Remote main tip observed | `e3bfb217b` | `git ls-remote` during the 2026-12-17 session |
| Local `origin/main` ref | `c21ce502a` — **stale**, not fetched | `git log origin/main -1` |
| Branch vs remote branch | `rename/catalogue-rebrand` was ahead of its remote (3 commits at TEPA baseline). Latest local commits may differ. | `docs/architecture-replacement-audit/execution-03/baseline/git-state.txt` |

Do not assume the remote `main` content equals the local stale ref. Fetching
was not performed because it writes refs.

## 2. Working tree

No tracked file modifications were observed (`git status --short` lists only
untracked entries). Untracked items:

| Path | What it is | Ownership |
|---|---|---|
| `docs/architecture-replacement-audit/EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md` | EO02 read-only audit report | delivered, uncommitted |
| `docs/architecture-replacement-audit/EXECUTION_03B_TECHNOLOGY_EXPLORATION_PERFORMANCE_AUDIT.md` | EO03B read-only technology/performance audit | delivered, uncommitted |
| `docs/architecture-replacement-audit/execution-03/` | EO03-CRAFT baseline + EO03-TEPA-A baseline/smoke evidence | active work; **do not modify** |
| `docs/build-performance-audit/` | Engineering-productivity scope doc + empty measurement log | status unknown; another workstream |
| `docs/quality-audit/` | Six professional-quality audit reports from the 2026-12-16 investigation | delivered, uncommitted |
| `packaging/output.msi` | Installer artifact | build artifact |

Ignored but present: `docs/AGENTS.md` (record-only audio prompt; see
`docs/STRUCTURE.md` "Important rule about AGENTS.md").

## 3. Active and paused work

| Work | Status | Notes |
|---|---|---|
| **EO03-TEPA-A** (technology exploration & performance audit, part A) | **ACTIVE** | Baseline captured under `docs/architecture-replacement-audit/execution-03/tepa-a/baseline/`; a 640×360 smoke run log exists. **Do not interrupt, duplicate or restart.** |
| **EO03-CRAFT** (Craft dependency minimisation + attribution repair) | **PAUSED** | Baseline captured under `docs/architecture-replacement-audit/execution-03/baseline/`. Paused by user directive pending EO03B/TEPA decisions. |
| Engineering productivity / build performance | **UNKNOWN / IN PROGRESS** | `docs/build-performance-audit/BUILD_PERFORMANCE_AUDIT_SCOPE.md` exists; measurement log is empty (0 bytes). Treat as owned by another workstream; do not duplicate. |
| EO04–EO18 | **NOT STARTED / NOT DEFINED** | No repository phase documents exist. |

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
