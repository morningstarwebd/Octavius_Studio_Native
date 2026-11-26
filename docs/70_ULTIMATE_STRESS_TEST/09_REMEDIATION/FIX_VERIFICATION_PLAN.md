# Fix verification plan

For each remediation item from `PRIORITIZED_BACKLOG.md`, verification must reproduce the **original scenario** in a fresh run with the same fixture and lane.

---

## F02 — Ephemeral Blob URLs Warning Notification

- **Original evidence:** `07_RAW/ULT-20261125-173600-TAURI/steps/P08-C-crash-recovery.json`, `08_ANALYSIS/SILENT_DATA_LOSS_AUDIT.md`
- **Original behaviour:** Synthetic blob URLs without `nativePath` are silently dropped during `loadProjectFromStorage()` without user toast or warning.
- **Fix:** Add notification toast in `media-pool` / `project-storage` indicating that items without a persistent file system path cannot be restored after application restart.
- **Retest run id:** ULT-RETEST-F02 (planned)
- **Same fixture hash:** `AA25E978046D680EF8740D837E6DE5BC1E2A2DC6089DBDA1012544B538D53F65` (CK0)
- **Same lane/build:** TAURI, debug
- **Result:** PENDING RETEST
- **Side effects checked:** Standard native media import persistence; clip timeline references.
- **Reporting state after fix:** Integration-tested

---

## F04 — Serde Variant Casing Mismatch in native-export-runtime

- **Original evidence:** `07_RAW/ULT-20261125-173600-TAURI/steps/P09-C-ws-runtime.json`, `07_RAW/ULT-20261125-173600-TAURI/logs/01_runtime.both.log`
- **Original behaviour:** Runtime reported capabilities using dot-notation (`connector.package.submit`) but required snake_case for submission variants (`connector_package_submit`).
- **Fix:** Update serde attributes on `ClientMessage` and `ServerMessage` enums in `native-export-runtime/src/main.rs` to provide canonical uniform naming.
- **Retest run id:** ULT-RETEST-F04 (planned)
- **Same fixture hash:** `4A21FD5B6F13FB2739A683474E2852E96BE8B16ACE16312AA0EBCD2FDF6646D2` (CK2)
- **Same lane/build:** TAURI, debug
- **Result:** PENDING RETEST
- **Side effects checked:** Native export WS client; Premiere and DaVinci connector package generators.
- **Reporting state after fix:** Integration-tested

---

## F01 — Native VCS Architectural Kill-Switch

- **Original evidence:** `07_RAW/ULT-20261125-173600-TAURI/steps/P08-A-vcs-gate.json`
- **Original behaviour:** `VCS_ENABLED=false` explicitly set in `native-vcs-client.ts:29` and `core.rs:36`. UI surfaces display gated/blocked status.
- **Fix:** Complete backend native VCS implementation and flip feature flag `VCS_ENABLED=true`.
- **Retest run id:** ULT-RETEST-F01 (planned)
- **Same fixture hash:** `D1C1F03C583146449CEA39DD995E5175472FAA6AC8C8863A5A27E2F08AB97D84` (CK1)
- **Same lane/build:** TAURI, debug
- **Result:** PENDING RETEST
- **Side effects checked:** Project history panel, undo/redo stack, checkpoint branching.
- **Reporting state after fix:** E2E-tested

---

## F03 — Multi-Stage Test Harness Memory Management

- **Original evidence:** `10_REPORTS/DECISION_LOG.md` (DEC-004), `07_RAW/ULT-20261125-173600-TAURI/logs/01_tauri_probe.json`
- **Original behaviour:** Parallel execution of PowerShell sub-shells with WebView2 triggered CLR memory limits on 8 GB RAM machines.
- **Fix:** Standardize automation harness scripts on lightweight Node.js drivers and native OS commands (`tar.exe`).
- **Retest run id:** ULT-RETEST-F03 (verified during P10 execution)
- **Same fixture hash:** All fixtures
- **Same lane/build:** TAURI, debug
- **Result:** PASS (Verified in Phase 10 driver execution)
- **Side effects checked:** Step recording, SHA-256 manifest generation, process cleanup.
- **Reporting state after fix:** Integration-tested
