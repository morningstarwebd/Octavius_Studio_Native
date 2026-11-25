# 40_ARCHITECTURE_SURVEYS — architecture, surveys, product narrative

| Folder | Purpose |
|---|---|
| `architecture/` | Native-engine consolidation report and 15-part expedition comparison. `filmcraft-main/xtask/src/main.rs` enforces the layer rules described here. |
| `system_INFO/` | Legacy survey pack: Agent X plans, audio/browser/keyframe audits, issues, 11 `.docx` surveys. `system_INFO/agent-x/agent-x-implementation-plan/08-parity-matrix.md` is read at runtime by `apps/editor-ui/tests/agent-x-parity-matrix.test.ts` — do not move that file independently. `system_INFO/browser/final_Browser_experience.md` is embedded by `apps/desktop/src-tauri/build.rs`. |
| `story/` | Product narrative. |

`system_INFO/native-engine/NATIVE_MIGRATION_PLAN_V2.md` links across to
`20_SUBSYSTEM_SPECS/native-core/`; those links were adjusted for the extra
directory level during migration.
