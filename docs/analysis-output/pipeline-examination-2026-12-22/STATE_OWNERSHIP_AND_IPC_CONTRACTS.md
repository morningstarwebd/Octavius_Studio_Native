# State Ownership and IPC Contracts

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
Source-read this session unless marked `[package]`.

## 1. State authorities

| State | Owner | Location | Class |
|---|---|---|---|
| Project domain (clips, tracks, media records, keyframes, markers) | **Rust `Store`** | `octavius-app/src/dispatch.rs`, `dispatch_fenced.rs` | Authoritative domain |
| Shell resource state (playback, preview, export queue, decode policy, VCS handle, paths) | **`AppState`** (72 fields) | `apps/desktop/src-tauri/src/state/core.rs` | Authoritative runtime |
| Editing history / undo | Rust `History` | `octavius-core/src/history.rs` | Authoritative domain |
| Playback clock and audio session | `AudioSession` | `octavius-playback/src/audio_session.rs:1500` | Authoritative runtime |
| Export jobs | `ExportQueue` | `commands/export.rs:584` | Authoritative job state |
| Version history | `octavius-vcs` | `rust/engine/crates/octavius-vcs` | Authoritative history (product switch off) |
| Crash snapshot | Recovery journal | `octavius-format/src/recovery.rs` | Secondary persistence |
| Preview artifacts | Preview cache | `octavius-preview-cache` | Derived cache |
| Editor mirror | TS `engineStore` | `engine-core/reducer.ts:426` | Synchronized representation + temporary optimistic |
| Media panel | `upload-store.ts:85` | `apps/editor-ui/src/store` | Synchronized representation (currently can be lossy - MEDIA-N1 `[package]`) |
| Panel layout / visibility / workspace | React context + workspace storage | `apps/editor-ui/src/features/editor` `[package]` | Pure presentation |
| LocalStorage autosave | Browser storage | `acs_project_v1` `[package]` | Secondary persistence |

**Classification of the TS stores (mandatory decision 1):**

| Store | Classification | Required treatment |
|---|---|---|
| `engineStore` | 2 (synchronized representation) + 3 (temporary optimistic) | Keep; expand the parity gate so it cannot diverge silently; reconcile receipts including minted ids |
| `upload-store` | 2 (synchronized representation) | Must become a view over the Rust media registry; never a second inventory |
| Panel/workspace/UI state | 4 (pure presentation) | Stays in TS |
| Transient drag/selection state | 3 (temporary) | Stays in TS |

No frontend store is classified as authoritative domain state. Where a store currently holds a duplicate (media inventory), it is a migration item.

## 2. Rust-authoritative IPC contract (fenced dispatch)

Types (all read in source):

```rust
// octavius-app/src/dispatch_fenced.rs
pub struct RevisionFence { ... }          // :24
pub struct ProjectEnvelope { ... }        // :31
pub enum ReceiptOutcome { ... }           // :38
pub struct TransactionReceipt { ... }     // :47
pub enum ReceiptLookup { ... }            // :58
pub enum StoreError { ... }               // :74

pub fn dispatch_fenced(..) -> ..          // :193
pub fn undo_fenced(expected: RevisionFence) -> Result<RevisionFence, StoreError>  // :314
pub fn redo_fenced(expected: RevisionFence) -> Result<RevisionFence, StoreError>  // :326
pub fn rollback_batch(&mut self) -> RevisionFence                                 // :341
pub fn replace_project_lifecycle(project: Project) -> Result<RevisionFence, StoreError> // :356
```

TS mirror of the DTOs: `native-content-driver.ts:67-104` (`RevisionFence`, `ProjectEnvelope`, `ReceiptOutcome`, `TransactionReceipt`, `FencedDispatchResponse`, `ReceiptLookup`, `FencedDispatchOutcome`).

**Contract properties observed:** revision fencing on every fenced dispatch; idempotent receipt lookup (`transaction_status` `:165`); batch poisoning (`is_batch_poisoned` `:155`, `poison_batch` `:159`); explicit rollback. **Gap:** the receipt does not return minted ids `[package]` (TL-N01).

## 3. Persistence IPC

```ts
// native-persistence-client.ts
interface NativeProjectIo { ... }          // :74
interface LoadRepair { ... }               // :92
interface LoadedProjectEnvelope { ... }    // :101
interface ProjectIoBegin { ... }           // :131
interface NativePersistenceClient { ... }  // :142
function fenceProjectSwitch(): void { ... } // :182
const nativePersistenceClient = ...         // :233
```

Rust side: `commands/project.rs`, `octavius-app/persistence_ops.rs:61-209` (`save_project_atomic`, `load_project_from_file`, `load_project_only`), `octavius-format` envelope/decode.

## 4. Event channel

`native-event-bridge.ts:79` `isNativeShell()`, `:87` `NativeEventEnvelope<T>`. Events are the async push direction (progress, preview status `[package]`); commands are the request/response direction.

## 5. Commands and registry

- **275 Tauri commands** registered from one macro (`app.rs:13-15`), so no second list exists. `[package]` bridge-wiring gate: 275/275 commands, 238 UI callers, 212 allow-listed.
- **118 `EditorCommand` variants** `[package]` flow through `octavius_dispatch_fenced`.
- Separate non-fenced entries exist: `octavius_dispatch`, clipboard endpoints and direct VCS invokes `[package]` (D-10 class).

## 6. Communication architecture assessment (mandatory decision 2)

| Mechanism | Used for | Strengths | Weaknesses |
|---|---|---|---|
| Typed command/response IPC | Editing, persistence, media, VCS | Fenced revisions, receipts, idempotency | Serialization per command; main-thread command load (165 main-thread commands `[package]`) |
| Event push | Progress, preview status | Decoupled, async | Ordering/backpressure not established as a contract - **UNVERIFIED** |
| Frame transport (`frame_stream`) | Preview frames | In-flight byte accounting, newest-wins | 4 MiB admission defect (P-N1); tap copy cost |
| Shared-memory / zero-copy | Not established | - | - |

**Recommendation (evidence-based, not architectural fashion):** keep the hybrid - commands for mutations, events for progress, a bounded streaming channel for frames - and fix the observed defects in each rather than replacing the mechanisms. There is no measured latency evidence in this package showing that a different transport would be faster.

## 7. Reconciliation behaviour after native operations

| Outcome | Current behaviour | Evidence |
|---|---|---|
| Committed | Mirror keeps the optimistic result; envelope/receipt used to resync | `native-content-driver.ts:415-424`; `dispatch-facade.ts` reconcile path |
| Declined | Facade records the decline and rolls back the optimistic change | `dispatch-facade.ts:310-351` (`HARMLESS_DECLINE_TYPES` `:80`) |
| Failed / thrown | Error propagates to the UI caller; pending dispatch set drains via `drainPendingNativeDispatches` (`:167`) | `dispatch-facade.ts:149-169` |
| Conflicting revision | Fenced dispatch returns a revision error (`StoreError`); the driver must resync the envelope | `dispatch_fenced.rs:74`; `native-content-driver.ts:415` |

**Gaps:** id reconciliation is missing (TL-N01 `[package]`); a malformed/`null` envelope is dereferenced without a guard (`native-content-driver.ts:429` per the register; NEW-01 `[package]`), so a bad native response can crash the mailbox instead of failing closed.

## 8. Required direction of dependencies

Current: UI → facade → driver → Tauri → Store → core. Also present: shell directly calls preview/export/VCS services; `octavius-app` depends on `octavius-core`; export crates consume snapshots produced from the project. No circular Rust dependency was established in this examination. The risky inversion is the TS mirror holding domain duplicates - not a crate cycle.
