# Prioritised remediation backlog

**Run id:** ULT-20261125-173600-TAURI  
**Populated from:** `../08_ANALYSIS/FINDINGS_REGISTER.md`

## Ordering Rule
1. P0 data loss / crash / unusable core flow.
2. P1 broken feature under stated load.
3. P2 degraded performance / unnotified data hygiene.
4. P3 cosmetic / protocol naming discrepancies.
5. Env items: environment or architectural gates.

## Backlog Table

| ID | Finding | Severity | Fix approach | Files likely touched | Verification step | Reporting state |
|---|---|---|---|---|---|---|
| F02 | Ephemeral blob URLs dropped on reload | P2 | Display user notification toast upon media import when fallback blob URL is used instead of persistent file path; prompt user to stage files on disk. | `apps/editor-ui/src/features/editor/storage/project-storage.ts`, `apps/editor-ui/src/features/media-pool/` | V-F02: Import synthetic blob URL, observe toast notification; reload and verify graceful warning. | Integration-tested |
| F04 | Serde variant casing mismatch in native-export-runtime | P3 | Standardize protocol variant serialization to match client protocol (`#[serde(rename_all = "snake_case")]` or uniform snake_case mapping across all capabilities and actions). | `crates/native-export-runtime/src/main.rs`, `apps/editor-ui/src/features/editor/bridge/export-client.ts` | V-F04: Dispatch WS handshake and submission using identical casing schema. | Integration-tested |
| F01 | `VCS_ENABLED=false` architectural kill-switch | Env | Complete native VCS backend integration in `core.rs` and toggle `VCS_ENABLED=true` in `native-vcs-client.ts`. Retest full VCS surface in a dedicated run. | `crates/core/src/vcs/mod.rs`, `apps/editor-ui/src/features/editor/bridge/native-vcs-client.ts` | V-F01: Enable kill-switch, launch editor, commit snapshot, branch, merge, and verify history graph. | Blocked |
| F03 | PowerShell CLR memory bottleneck under heavy headless execution | Env | Ensure all multi-stage test harnesses and CI automation invoke Node.js or native compiled binaries rather than nesting PowerShell sub-instances. | `tools/*.mjs`, `tools/*.bat` | V-F03: Run multi-stage test sequence without CLR memory errors on 8 GB RAM machines. | Environment |

## Rules
- No fix is "done" until its verification step passes in a new captured run.
- Do not fix by weakening validation or deleting invalid data (repo rule §5).
- Do not trade correctness for speed.
- Every fix keeps its evidence in a new run id linked from `../10_REPORTS/RUN_INDEX.md`.
