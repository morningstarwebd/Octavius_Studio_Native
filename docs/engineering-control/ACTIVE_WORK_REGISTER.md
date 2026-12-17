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
| Status | **ACTIVE — DO NOT INTERRUPT** |
| Evidence | `tepa-a/baseline/commands.txt`, `environment.txt`, `input-hashes-sha256.txt`, `media-inventory.txt`, `smoke-640x360/run.log` |

The planned commands in `commands.txt` are the only authorised measurement plan observed. They include a 60-frame 640×360 smoke run and, only if valid, 120-frame 720p baseline runs (3 runs).

### AW-20261216-02 · EO03-CRAFT

| Field | Value |
|---|---|
| Agent / provider | Unspecified |
| Phase | EO03 (CRAFT) |
| Role | Investigator / implementer when resumed |
| Scope | Craft dependency features, attribution repair |
| Write scope | `NONE` while paused |
| Permissions | Paused |
| Dependencies | EO02 findings; EO03B/TEPA decision gate |
| Acceptance | Not yet defined for the resumed work |
| Reporting | `execution-03/baseline/` already captured |
| Status | **PAUSED** |
| Evidence | `execution-03/baseline/*` |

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
