# Findings register

Every observed defect, architectural constraint, or environment limitation during run `ULT-20261125-173600-TAURI` is recorded below with concrete evidence and reproducibility.

| ID | Severity | Area | Title | Expected | Actual | Repro | Lane | Evidence | Reporting state | Owner |
|---|---|---|---|---|---|---|---|---|---|---|
| F01 | Env | VCS | `VCS_ENABLED=false` kill-switch active in core and UI bridge | VCS UI reachable and operational when native backend present | Kill-switch explicitly disabled (`VCS_ENABLED=false`); UI surfaces are gated | Inspect `native-vcs-client.ts:29` and `core.rs:36` | TAURI | `07_RAW/ULT-20261125-173600-TAURI/steps/P08-A-vcs-gate.json` | Blocked | VCS Team |
| F02 | P2 | Storage | Ephemeral blob URLs filtered out on reload without user warning | Storage layer or UI warns user that in-memory blob URLs will not persist across restarts | `loadProjectFromStorage()` silently discards clips/media lacking `nativePath` | Import file via blob, reload browser, observe project store | TAURI | `08_ANALYSIS/SILENT_DATA_LOSS_AUDIT.md`, `07_RAW/ULT-20261125-173600-TAURI/steps/P08-C-crash-recovery.json` | Integration-tested | Core / UI Team |
| F03 | Env | Platform | PowerShell CLR memory bottleneck under heavy headless execution on 8 GB RAM | PowerShell commands complete reliably under multi-process workload | Spawning multiple PowerShell / WebView2 instances triggers `HRESULT 80004005` in CLR | Run multi-stage PowerShell batch while CDP and dev server active | TAURI | `10_REPORTS/DECISION_LOG.md` (DEC-004), `07_RAW/ULT-20261125-173600-TAURI/logs/01_tauri_probe.json` | Environment | Infra / Harness |
| F04 | P3 | Protocol | Serde variant casing mismatch in native-export-runtime vs client protocol | Consistent snake_case or kebab-case across all WS messages and capability flags | Capabilities report dot-notation (`connector.package.submit`), while submit variants require snake_case (`connector_package_submit`) | Connect WS to 9876, inspect `hello_ok` vs `connector_package_submit` schema | TAURI | `07_RAW/ULT-20261125-173600-TAURI/steps/P09-C-ws-runtime.json`, `native-export-runtime/src/main.rs:188` | Integration-tested | Export Team |

## Rules Applied
- F01 is marked `Env` / `Blocked` per §8.1 instruction: `VCS_ENABLED=false` is a known architectural gate, not an unhandled crash.
- F02 is marked `P2` / `Integration-tested`: Project persistence intentionally filters unbacked blobs for safety, but lacks an upfront user notification toast.
- F03 is marked `Env`: System RAM (7.84 GB) constrains Windows .NET CLR when running parallel headless browsers. Workaround to Node.js/native tar was successful.
- F04 is marked `P3` / `Integration-tested`: Serialization convention discrepancy documented and bypassed cleanly in connector packages.
