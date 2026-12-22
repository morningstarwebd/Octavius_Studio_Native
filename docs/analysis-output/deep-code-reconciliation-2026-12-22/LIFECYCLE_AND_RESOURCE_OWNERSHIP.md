# Lifecycle and Resource Ownership

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Method:** every construction, clone, storage, transfer, shutdown, cancellation and destruction of the preview and export services was searched in source. A missing explicit call is **not** by itself a leak - ownership and destruction semantics decide.

## 1. Preview render service

### Ownership

```
Tauri setup (app.rs:458)
   └─ PreviewRenderHolder (service.rs:155, OnceLock<Arc<PreviewRenderService>>)
         └─ Arc<PreviewRenderService> (service.rs:143)
               └─ Arc<PreviewRenderShared> (service.rs:88)
                     ├─ bake worker(s)   (own an Arc clone)
                     ├─ reader worker(s) (own an Arc clone)
                     ├─ flusher          [package]
                     └─ status table     (service.rs:343)
         └─ AppState holds the holder (state/core.rs)
```

### Lifecycle trace

| Step | Observed |
|---|---|
| 1. Construction | `PreviewRenderService::new` (`service.rs:229`), synchronous in setup |
| 2. Worker creation | bake/reader/flusher `[package]` |
| 3. Worker ownership | `Arc<PreviewRenderShared>` clones; no `JoinHandle` ownership established |
| 4. Request submission | `enqueue_render` (`:349`) |
| 5. Normal completion | artifact committed, status table updated `[package]` |
| 6. Error termination | logged/status `[package]` |
| 7. Explicit shutdown | `service.shutdown()` (`:567-571`) sets `stop`, wakes the gate, stops status; holder `shutdown()` (`:189`) forwards it - **neither has a caller** |
| 8. Drop behaviour | **No `Drop` impl** for the service, holder or shared state (grep in `preview_render`: none) |
| 9. Window close | `app.rs:660-683` detaches the wgpu surface, marks GPU shutdown, ends the historical session, detaches the frame stream - it does not touch the render service |
| 10. Process exit | `app.rs:702-724` stops playback, marks GPU shutdown, clears the decoder marker; the process then exits and the OS reclaims threads and memory |

### Classification

**Incomplete graceful shutdown - NOT a proven leak.** Workers can outlive the window (nothing stops them on close), but not the process. No evidence was found that threads or handles persist after exit. Whether `shutdown()` is idempotent: yes in nature (atomic stores), read at `:567-571`.

## 2. Export

### Lifecycle trace

| Step | Observed |
|---|---|
| 1. Job creation | Export UI → `commands/export.rs` |
| 2. Queue admission | `ExportQueue` (`:584`) |
| 3. Worker execution | `run_export_job` (`runtime/src/pipeline.rs:173`) |
| 4. Progress delivery | export events `[package]` |
| 5. Cancellation request | cancel command → manager cancel; token stored in `cancel_tokens` (`:587-589`, inserted `:1229-1247`) |
| 6. Cancellation observation | frame-boundary checks (`:747-768`), token cancelled (`:768`) |
| 7. Encoder/decoder cleanup | pipeline drops codecs on return `[package]` |
| 8. Output cleanup/finalization | on error/cancel the output is removed (`:1296-1306`); success promotes the staged file (`:126-160` tests) |
| 9. Completion notification | status updated, token removed (`:1277`) |
| 10. Shutdown during active export | **No exit-time cancellation is invoked.** `app.rs` holds no `ExportQueue` reference (grep: no match) |

### Classification

Cancellation is **implemented and reachable inside a job**; exit-time cancellation is **unwired**. On a forced process exit a partial temp artifact is possible - **UNVERIFIED** whether the temp path survives (cleanup only runs on the cancel/error path).

## 3. Shutdown coordinator

`ShutdownCoordinator` (`process_lifecycle.rs:175-227`) provides `request_shutdown`, `is_shutting_down`, `active_workers` and `run_supervised` (panic capture). Its only caller is its own test (`:235`). It is a correct primitive that nothing uses yet.

## 4. Answers to the required questions

| Question | Answer |
|---|---|
| Who owns each worker? | Preview workers: shared `Arc` state, no owned join handles. Export: queue/tokio tasks. |
| Does dropping the service stop the worker? | No - there is no `Drop`. |
| Does `Drop` signal cancellation? | No. |
| Does it join or detach? | Detach. |
| Can a worker outlive its owning service? | Yes within the process (Arc clones); no after process exit. |
| Can shutdown deadlock? | Not established. |
| Can shutdown race with new requests? | The stop flag is checked at the gate; exact race coverage `[package]`. |
| Is shutdown idempotent? | Yes for the atomics; not exercised by a test. |
| Are resources released on every error path? | `[package]` - not fully verified. |
| Can an export continue after closing begins? | Yes - no exit-time cancel. |
| Can cancellation leave a partial output? | The cancel path removes it; a forced exit can leave temp files - UNVERIFIED. |
| Is there one coherent shutdown sequence? | No - the coordinator exists but is unwired. |

## 5. Smallest correction

1. In `RunEvent::Exit`: `ShutdownCoordinator::request_shutdown()`, then `PreviewRenderHolder::shutdown()`, then cancel every export token and await the export tasks with a bounded timeout; a timeout is a visible failure, not silent success.
2. Add `mark_clean` on successful save and `shutdown` on project close for the recovery session.
3. Add a repeated start/stop regression test asserting no orphan threads/children.

This is a wiring change, not a new framework.
