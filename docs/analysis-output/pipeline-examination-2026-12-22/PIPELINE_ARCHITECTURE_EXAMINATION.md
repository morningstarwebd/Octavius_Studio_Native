# Pipeline Architecture Examination - Executive Findings

**Date:** 2026-12-22
**Repository:** `D:/Octavius_Studio_Native` · branch `production-readiness` · HEAD `0402ce46d`
**Mode:** read-only examination. No source code, tests, dependencies, Git state or existing reports were modified.
**Documentation consulted:** only `analysis-output/` and `docs/unification/` (per assignment). All other repository evidence comes from source files read directly.

## 1. What was examined

| Layer | What was mapped |
|---|---|
| Frontend | Next.js/React app, TS bridge (`dispatch-facade.ts`, `native-content-driver.ts`, `native-persistence-client.ts`, `native-vcs-client.ts`, `native-event-bridge.ts`, `native-ingest.ts`, `native-gesture-batch.ts`), engine mirror (`engine-core/reducer.ts:426`), media store (`upload-store.ts`) |
| Integration | Tauri command surface (`app.rs:13-655`, 275 registered commands), setup hook (`:458`), window/exit handlers (`:658-724`), DTOs and fenced dispatch types |
| Backend orchestration | `octavius-app` (25 modules in `lib.rs:12-36`), `Store` (`dispatch.rs`), fenced store (`dispatch_fenced.rs`), persistence (`persistence_ops.rs`), media ops (`media_ops.rs`), export manager |
| Domain / execution | `octavius-core` (reducer, history, temporal), `octavius-media`, `octavius-playback` (`audio_session.rs`), `octavius-vcs`, `octavius-format` (+ `recovery.rs`), `ner-*` export stack |
| Platform | GStreamer preview / FFmpeg export, wgpu GPU, preview cache, workers, Chromium/WebView2 |

## 2. Headline findings

Each claim carries its evidence class: **VERIFIED** (source read here), **SOURCE-CONFIRMED** (evidence package + source), **STRONG HYPOTHESIS**, **UNVERIFIED**.

1. **Two project-state authorities exist by design, with one narrow gate.** The Rust `Store` is authoritative (`dispatch.rs`, `dispatch_fenced.rs:193`); the TS `engineStore` is an optimistic mirror (`engine-core/reducer.ts:426`) reconciled through `dispatch-facade.ts:232-391`. The executing parity gate covers 120 operations at the time of the evidence package (now reported as 144) and canonicalises away fields that hide known divergences. **VERIFIED** that both reducers exist; **SOURCE-CONFIRMED** for the gate's narrowness.
2. **The integration boundary is clean at the command level and heavy at the orchestration level.** 275 commands are registered through one macro (`app.rs:13-15`), but the same shell also owns preview workers, export queue, persistence, VCS, media, lifecycle and the decode policy. `octavius-app` alone has 25 modules. **VERIFIED**.
3. **Rendering has two backends and no enforced equivalence.** `Merged` clips produce a transparent solid on the GPU path (`render-graph/src/builder.rs:1134-1147`) while the CPU renders children (`renderer/src/timeline/clips.rs:1246-1267`); hidden tracks are never gated in evaluation (`clip_eval.rs:152`); opacity is applied twice on GPU (`builder.rs:324,343`, `composite.rs:174`). **VERIFIED** (source).
4. **Timeline mutations can exceed their guards.** Ripple trim moves clips on locked tracks (`trim.rs:206-232` vs `locks.rs:115-147`); undo is not guarded during a batch (`dispatch.rs:423-431,570-578`); ripple delete wipes `solo` and `applied_effects` (`planner.rs:509-517`); a failed undo wedges history (`history.rs:728-730`). **VERIFIED** (source).
5. **Preview delivery can drop every 1080p frame.** The 4 MiB in-flight gate compares `inflight + frame.len()` (`preview_loop/delivery.rs:10,326`); a 1080p RGBA frame is 8.29 MB. **VERIFIED** (source + arithmetic).
6. **Persistence has five mechanisms and no declared precedence.** User file (bare JSON, `octavius-format/src/lib.rs:133-136`), LocalStorage autosave, recovery journal (`recovery.rs:161-275`), VCS DAG, undo. The recovery session's `shutdown`/`mark_clean` have no production caller (**SOURCE-CONFIRMED** in the evidence package; `recovery.rs` API read here).
7. **VCS and recovery are unreachable in release builds.** Rust `VCS_ENABLED=false` outside tests (`state/core.rs:43-46`) and a separate TS `VCS_ENABLED=false` (`native-vcs-client.ts:29`); `invokeVcs` returns `null` (`:32-37`); `scanRecovery` rides the same client (`:472`). **VERIFIED** (source).
8. **Lifecycle ownership is incomplete.** `PreviewRenderService::shutdown` exists (`preview_render/service.rs:189`) but no shell caller was found; `RunEvent::Exit` stops playback and clears the decoder marker (`app.rs:702-724`); no active-export cancellation/join path was established. **SOURCE-CONFIRMED** (evidence package), with the exit handler re-read here.
9. **Startup repeats expensive work on the main thread.** The preview cache is reconciled in `PreviewArtifactStore::open` (`store.rs:158-159`) and again in `PreviewRenderService::new` (`service.rs:247-259`), synchronously in setup, over a measured 220.9 MB / 689-file cache. **VERIFIED** (source).

## 3. Qualification state (as supplied)

The December 22 qualification summary reports: 19 failing tests - 5 TypeScript bridge/workflows, 5 playback audio, 8 Tauri shell, 1 evaluation text rendering - plus 2 GPU cold-start timing failures that pass when serialized. These are **not** treated as 19 independent production defects. The qualification report itself is not in the permitted documentation set, so exact test identities beyond the categories are **UNVERIFIED** here (see `FAILURE_LOCALIZATION_MATRIX.md`).

Notable suite evidence from the same summary: `octavius-core` 339/339, `octavius-app` 293/293, `octavius-vcs` 47/47, `ner-renderer` 471/471, `ner-audio` 125/125, timeline parity 144/144. These are per-suite results, not product coverage.

## 4. Is the current architecture genuinely unified?

**Partially.** The foundational authorities are shared and implemented: Rust project state, one command registry, one evaluation graph feeding preview and export, one capability source (per the Dec 22 qualification), one media registry model, one time foundation with an eight-rate matrix. What is not yet unified is executable equivalence: GPU vs CPU semantics, TS vs Rust reducer semantics, preview vs export delivery, and the resource lifecycle. The distinction matters: the architecture has converged, the guarantees have not.

## 5. The five architectural areas with the largest improvement

Ranked by severity × fan-out × data risk (details in `ARCHITECTURAL_IMPROVEMENT_PRIORITIES.md`):

1. **Render-backend equivalence** - one semantic oracle, GPU/CPU goldens, hidden/compound/opacity correctness.
2. **Timeline transaction integrity** - one move-set validation, batch-undo guards, flag preservation, id reconciliation, expanded parity gate.
3. **Lifecycle and resource ownership** - one shutdown coordinator, export cancellation/join, cache readiness boundary.
4. **Media and persistence lifecycle** - one inventory, delete/GC, versioned envelope, one persistence authority per purpose, three-representation canonicalization.
5. **Delivery truth** - sequence export path, content-aware validation, marked-range time domain.

## 6. What this examination does not establish

- No live GUI run, no end-to-end editing/export in the application, no clean-machine install.
- The 19 failures are mapped by category and known identities only; the qualification report was not available in the permitted documentation set.
- No performance comparison with Premiere or Resolve (neither is installed).
- Line references are valid at HEAD `0402ce46d`; `[package]`-inherited ones must be re-checked immediately before editing.

## 7. Recommendation

Keep the unification architecture. Do not roll it back and do not start another redesign. Move into a controlled stabilization effort that closes the equivalence gates above and proves the actual application runs. The detailed priorities and the smallest predictable sequence are in `ARCHITECTURAL_IMPROVEMENT_PRIORITIES.md`.
