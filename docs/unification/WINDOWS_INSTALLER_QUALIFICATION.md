# Windows Installer & Packaging Qualification (Workstream E)

**Status:** **BLOCKED** (Environment lacks clean Windows VM hypervisor; `packaging/output.msi` is stale; production build skipped per user instruction).

---

## 1. Inspected Artifacts

- `packaging/output.msi`:
  - **Size:** `955,085,452` bytes (~910.8 MB)
  - **LastWriteTime:** `2026-12-15 10:22:52 AM`
  - **Validity:** **STALE** — built 6 days before the S1–S6 / W1–W8 unification changes (`2026-12-21` / `2026-12-22`). Does not contain any post-unification fixes.
- `apps/desktop/src-tauri/tauri.conf.json`:
  - **Bundle Resources:** `browser-runtime -> browser/`, `ffmpeg-9.0.2-essentials_build -> ffmpeg-9.0.2-essentials_build/`, `gstreamer-runtime -> gstreamer-runtime/`
  - **WebView2 Mode:** `offlineInstaller`
  - **CSP (`D-40`):** `'unsafe-eval'` removed (`script-src 'self' 'unsafe-inline'`).
- `rust/export/crates/bootstrap`:
  - Fixed standalone Cargo invocation (`[workspace]` added to `rust/export/crates/bootstrap/Cargo.toml`) — `cargo test --manifest-path rust/export/crates/bootstrap/Cargo.toml` exits `0` (`0 passed; 0 failed` — `install.rs` has no unit tests for `verify_archive_bytes` / Zip-Slip yet).

---

## 2. Clean Windows VM Checklist

| Step | Check | Status | Reason |
|---|---|---|---|
| 1 | Build fresh post-unification MSI | **SKIPPED** | Skipped per user instruction ("You don't have to do the production build"). |
| 2 | Check VM hypervisor availability | **BLOCKED** | Windows 11 Home host has no `VBoxManage`, `vmrun`, or `Get-VM` (Hyper-V). |
| 3–9 | Clean-VM MSI install, launch, bundled runtime verify, edit/export/reopen, upgrade, uninstall inspection | **NOT TESTED (Blocked)** | Requires clean Windows VM + fresh post-unification MSI. |
