# Runtime Reachability Map

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Rule:** a registered command, type, module or test does not make a subsystem active. Classification is by actual production caller: **1** implemented and reachable · **2** implemented but disabled · **3** implemented but unwired · **4** proposed/conceptual.

| Subsystem | Class | Evidence |
|---|---|---|
| **VCS commands (Rust)** | **2 - disabled** | `state/core.rs:43-46` - `VCS_ENABLED = true` only under `cfg(all(test, feature = "vcs-test"))`, else `false`; gate at `:569` returns "Octavius built-in VCS is disabled in this build." |
| **VCS client (TS)** | **2 - disabled** | `native-vcs-client.ts:29` `const VCS_ENABLED = false`; `:37` `if (!VCS_ENABLED) return null;` |
| **Recovery session creation** | **2 - disabled in practice** | Created at `commands/vcs.rs:645` inside the VCS command path, which is gated by the switch above |
| **Recovery `mark_clean` / `shutdown`** | **3 - unwired** | Defined at `octavius-format/src/recovery.rs:254,275`; no production caller found |
| **Recovery scan** | **2 - disabled in practice** | `scan_recovery_candidates` called at `commands/vcs.rs:544`; UI reaches it only through the disabled TS client (`:472`) |
| **ShutdownCoordinator** | **3 - unwired** | `process_lifecycle.rs:175-227`; only caller is its own test at `:235` |
| **PreviewRenderService::shutdown** | **3 - unwired** | `preview_render/service.rs:567` (service), `:189` (holder); no shell caller found; no `Drop` impl |
| **Export cancellation** | **1 - reachable during a job** | `commands/export.rs:587-589` tokens; frame-boundary checks `:747-768`; token removed on completion `:1277` |
| **Export cancellation at application exit** | **3 - unwired** | `app.rs` holds no `ExportQueue` reference (grep: no match) |
| **Preview frame delivery** | **1 - active** | `preview_loop/delivery.rs`, gate `:326`; wired in the running app |
| **GPU executor** | **1 - active** | `rust/export/crates/gpu` used by the render graph |
| **CPU timeline renderer** | **1 - active** | `renderer/src/timeline` - fallback/reference path |
| **Capability registry** | **1 - active per Dec 22 qualification** | Not re-verified at symbol level in this pass |
| **`wire_time` module** | **3 - unwired** | `octavius-core/src/wire_time.rs` - implemented with 6 passing tests; no production caller yet |
| **`CpalSink`** | **2 - disabled** | Behind a never-enabled feature (`cpal_impl` / `Cpal` variant) |
| **`octavius_compute_scopes`** | **3 - unwired** `[package]` | No UI caller |
| **LocalStorage autosave** | **1 - active** `[package]` | Not re-verified in this pass |
| **Preview cache** | **1 - active** | `store.rs:145`, `service.rs:247` |
| **Shader-based preview / GPU pipeline** | **1 - active** | `gpu/src/executor` |

## What this corrects in the current-state diagrams

- Diagram E showed Rust state feeding the recovery journal and VCS. In production today those connections are **disabled** (2) or **unwired** (3): the journal is written only through the VCS command path, and `mark_clean`/`shutdown` are uncalled.
- The `ShutdownCoordinator` node is **test-only** today.
- The preview `shutdown()` node has **no caller**.
- Export cancellation is real **inside** a job but not invoked at exit.

## Product decision preserved

Project versioning is a deliberate, user-controlled operation, not automatic background Git-style history. Nothing in this map changes that contract.
