# Environment record

Recorded 2026-12-23. Repeat this record (values, not assumptions) at the start
of every run.

## Repository

| Item | Value |
|---|---|
| Root | `D:\Octavius_Studio_Native` |
| Branch | `production-readiness` |
| HEAD | `b4e0e5af2` |
| Working tree | 15 untracked entries preserved (TEPA-A benchmark media, `packaging/output.msi`, `.next.cold-build-audit`, bootstrap `Cargo.lock`, parity JSON). Nothing is reset, cleaned, stashed, staged, committed, switched or pushed by this campaign |

## Runtime sessions

| Environment | Capability | Used for |
|---|---|---|
| This agent session (OpenCode) | Shell, native executables, Rust/TS test harnesses; **no interactive desktop** | Native/headless workstreams, fixture generation, analysis |
| Interactive desktop session on this machine | Runs the packaged Tauri app with WebView2 (runtime 159.0.4402.72 installed) | Live-editor dimensions, human-driven, telemetry exported |
| External Windows qualification machine | Not needed for stress testing - this host is the target hardware | Only the pre-existing Wave One E6/E7/MSI handoff |

The Wave One runtime package recorded WebView2 startup stalling at `HWND=0`
when launched from the agent session. That finding stands until a live session
demonstrates otherwise; no live measurement is claimed from this session.

## Toolchain

- cargo / rustc 1.97.1
- node v24.12.0 / npm 11.14.1 (editor UI workspace also uses its committed package manager setup)
- ffmpeg 8.1.2 essentials, ffprobe from the same build
- Windows 11 10.0.26300, WebView2 159.0.4402.72

## Constraints in force for the whole campaign

1. No CDP, Playwright, DevTools protocol or external browser automation.
2. No simulated measurements presented as actual editor measurements.
3. Use the running native application, existing instrumentation, Rust
   telemetry and direct diagnostic exports.
4. Reuse existing stress infrastructure and fixtures; no parallel testing
   system.
5. No expensive production release build for this campaign.
6. Preserve all working-tree changes; no git state mutations.
7. Keep the torture threshold at 300 (owner decision 2026-12-22); VCS stays
   disabled.
8. Stop a destructive test at the first sign of project corruption or
   uncontrolled system instability; preserve evidence first.
