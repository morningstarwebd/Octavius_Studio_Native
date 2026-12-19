# PHASE DEPENDENCY MAP

> **DRAFT for human review.** Only dependencies supported by repository
> evidence are marked `VERIFIED`. Everything else is `UNKNOWN` or
> `INFERRED` and must be confirmed by the coordinator.

## 1. Evidence levels

| Level | Meaning |
|---|---|
| VERIFIED | Stated in a repository report or directly visible in code/Git state |
| INFERRED | Reasonable from the architecture, but not documented as a dependency |
| UNKNOWN | No evidence |

## 2. Known graph (EO01–EO03 + cross-cutting)

```text
EO01 (workspace/vendor simplification, ACCEPTED)
  └─> EO02 (provenance & usage audit)            [VERIFIED: EO02 builds on post-EO01 tree]
        └─> EO03-CRAFT (dependency minimisation) [VERIFIED: EO03 baseline is post-EO02 HEAD]
              └─> decision gate <- EO03B / EO03-TEPA findings   [VERIFIED: EO03-CRAFT paused for the gate]

EO03-TEPA-A (read-only performance baseline)
  ├─ independent of EO03-CRAFT code changes      [VERIFIED: no Craft optimisation in EO03B]
  └─ shares build/target resources with any build-running work  [INFERRED, operationally important]

Engineering Productivity (build/test investigation)
  ├─ read-only, independent of phase code        [INFERRED]
  └─ must not launch competing heavy builds while EO03-TEPA-A measures  [RECOMMENDED]

EO04–EO18: no dependency evidence.                  [UNKNOWN]

EO08 (canonical frame contract)
  ├─ prerequisite for EO12 grading/scopes          [INFERRED: quality audit CO-01..04; no EO12 doc]
  └─ interface-critical to decoder/renderer/gpu/encoder/runtime/preview  [VERIFIED: shared types and bridges, 2026-12-18]

Rendering precision waves (human-directed, outside EO numbering)
  Wave 1 (RGBA8 infrastructure, COMPLETE)
    └─> Wave 2A (production FP16 integration, COMPLETE / accepted 2026-12-19)
          └─> Wave 2B (full FP16 subsystem support, IMPLEMENTATION COMPLETE 2026-12-19; substantial completion accepted, formal acceptance pending)
                └─> Wave 2C (delivery/qualification: preview delivery, precision-aware cache, export, profile selection, KI-28 streaming, E2E qualification; ACTIVE 2026-12-19)
  [VERIFIED: human directive 2026-12-19; CURRENT_PROJECT_STATE.md §3.1; AD-10..AD-13; AW-20261219-03]
  Wave 2B depends on Wave 2A's profile contract and the EO08 canonical frame contract.
```

## 3. What can run in parallel safely

| Work type | Parallel-safe? | Condition |
|---|---|---|
| Reading reports and source in separate areas | **Yes** | No writes to shared docs or the active `execution-03/` tree |
| Read-only investigations in different crates | **Yes** | Each agent's scope is written; no build or benchmark competition |
| Rust builds / tests / benchmarks | **No by default** | One shared target directory and one 8 GB host; serialize or use isolated worktrees with separate target dirs |
| Tauri shell builds | **No by default** | Same resource constraint |
| Implementation on shared interfaces | **No** | One owner per interface; integration gate required |
| Writes to `docs/architecture-replacement-audit/execution-03/` | **No** | Owned by the active EO03-TEPA-A work |
| Branch switching / commits | **No** | Requires explicit authorisation |

## 4. Strictly sequential dependencies

1. **EO03-TEPA-A measurements → EO03-CRAFT decision.** No Craft optimisation
   while the performance/technology gate is open
   (`EXECUTION_03B_…AUDIT.md` §0, §1.7).
2. **Human approval → any manifest/source change.** EO02 and EO03 are
   read-only until approved.
3. **Attribution repair → removal of adopted third-party code.** Missing
   notices must be restored before any provenance-affected deletion.
4. **Float/linear colour representation → OCIO-style management.** A colour
   configuration cannot deliver professional accuracy over an 8-bit,
   non-linear grade path (see `docs/quality-audit/`). EO08 defines the frame
   contract; EO12 grading/scopes remain downstream and unstarted.

## 5. Interface-dependent phases (must agree on contracts)

These are architectural interfaces that any parallel work must not change
unilaterally:

- `EditorCommand` / DTO wire shapes between TS and Rust.
- `ExportSnapshot` and `ExportConfiguration` schemas.
- Frame contract (RGBA8 today; any float/10-bit change is cross-cutting).
- Transition/effect registries and shader dispatch tables.
- `KeyframeTrack` / typed keyframe schema.
- Audio graph contract shared by preview session and export mixer.
- VCS publication gate and adapter schema ownership.

## 6. Integration checkpoints

| Checkpoint | Trigger | Required evidence |
|---|---|---|
| CP-1 | Any phase's read-only report delivered | Report path, verdict, uncertainties |
| CP-2 | Before any implementation | Approved scope + acceptance criteria |
| CP-3 | After implementation | Targeted tests + affected suite, before/after baseline |
| CP-4 | Before merge/commit | Human authorisation, integration test, no regressions |
| CP-5 | Phase closure | Completion report + independent audit |

## 7. Shared-resource conflicts

| Resource | Conflict | Mitigation |
|---|---|---|
| Cargo target dir | Parallel Rust builds corrupt/lock or exhaust disk/RAM | One build at a time, or separate `CARGO_TARGET_DIR` per worktree |
| 8 GB RAM | Full playback suite and shell builds OOM | Partition tests; avoid concurrent suites |
| Working tree | Two writers on one branch | One writer per worktree; coordinator assigns |
| `execution-03/` evidence | Overwrites active evidence | Read-only for everyone except the active owner |
| GitHub/VCS state | Concurrent branch operations | Coordinator-only |
| FFmpeg/GStreamer runtime | Concurrent launches | Serialize performance runs |

## 8. Unknowns

- EO04–EO18 scope and therefore their dependencies.
- Whether the engineering-productivity audit already has an owner.
- Whether the remote `main` or `rename/catalogue-rebrand` is the canonical
  integration branch for the next phase.
