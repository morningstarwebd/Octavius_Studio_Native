# Architectural Improvement Priorities

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · Read-only recommendations; no implementation authorised.

## 1. Ranking method

Findings were ranked by: severity, frequency of use, number of dependent subsystems, data-consistency risk, performance impact, failure propagation, complexity reduction, implementation risk. The five areas below dominate the product because each one either produces silently wrong output or can lose user data.

## 2. The five highest-value architectural areas

### A1 - Render-backend equivalence (highest)

- **What is wrong now:** GPU and CPU are two implementations of one semantic with no equivalence gate. Merged clips are blank on the GPU path (`builder.rs:1134-1147`), hidden tracks render (`clip_eval.rs:152`), opacity is applied twice (`builder.rs:324,343` + `composite.rs:174`), and FP16 support is not gated by preflight (`fp16.rs:37-47`). All verified in source.
- **What should own it:** the evaluation engine + one semantic oracle; the CPU renderer is the reference only where the oracle has established it.
- **What should call it:** preview consumer and export consumer, both through the same render specification.
- **What should no longer call it:** any code that constructs its own effect/transition availability lists.
- **Contract:** `docs/unification/02` C3 - analytic fixture per clip type, group-boundary semantics, hidden/muted fixture, per-backend tolerances.
- **Likely files:** `rust/export/crates/render-graph/src/builder.rs`, `evaluation/src/{lib,clip_eval}.rs`, `gpu/src/{executor,shaders}`, `preflight/src`, `renderer/src/timeline`.
- **Success measurement:** a two-child compound matches the analytic group fixture on CPU, GPU/RGBA8 and GPU/FP16 (or is explicitly CPU-only); hidden-track fixture produces no pixels; opacity fixture matches per clip type.

### A2 - Timeline transaction integrity

- **What is wrong now:** mutations can exceed their guards - ripple across locked tracks (`trim.rs:206-232`), undo during a batch (`dispatch.rs:423-431,570-578`), track flag wipe (`planner.rs:509-517`), history wedge (`history.rs:728-730`); the TS reducer mints different ids than Rust (`clips.rs:409-412` vs `reducer.ts:866-882`) and the parity gate does not cover the divergent semantics.
- **What should own it:** the Rust reducer + history as the single editing authority; the TS mirror as a gated projection.
- **What should call it:** `dispatch_fenced` with operation classes.
- **What should no longer call it:** direct/unfenced mutations and the TS mirror as an independent reducer for uncovered commands.
- **Contract:** `02` C1/C6 + the expanded parity script.
- **Likely files:** `octavius-core/src/{reducer,history.rs,ripple_delete}`, `octavius-app/src/{dispatch,dispatch_fenced}.rs`, `engine-core/reducer.ts`, `verify/timeline-parity.mjs`.
- **Success measurement:** one reducer test per defect; parity replay over ripple, locks, batch, clipboard, speed/reverse, merged; split→delete→hydrate does not resurrect.

### A3 - Lifecycle and resource ownership

- **What is wrong now:** `PreviewRenderService::shutdown` exists but is never called by the shell; no active-export cancel/join path; workers and Chromium have no single owner; exit only stops playback and clears the decode marker (`app.rs:660-724`, `preview_render/service.rs:189`).
- **What should own it:** one shutdown coordinator in the shell.
- **What should call it:** `RunEvent::Exit` and `CloseRequested`.
- **What should no longer call it:** ad-hoc per-service teardown.
- **Contract:** cancel → join (bounded) → report; a timeout is a visible failure.
- **Likely files:** `apps/desktop/src-tauri/src/{app.rs,process_lifecycle.rs,preview_render/service.rs}`, `commands/export.rs`.
- **Success measurement:** repeated start/stop leaves no orphan threads or children; export cancelled mid-run and joined; timeout produces diagnostics.

### A4 - Media and persistence lifecycle

- **What is wrong now:** three media inventories with no deletion or GC, a lossy TS mirror, a unit bug in extracted audio (`media.rs:1128`), five persistence mechanisms with no precedence, a bare project file that drops unknown fields (`format/lib.rs:133-136,163-169`), VCS and recovery unreachable (`state/core.rs:43-46`, `native-vcs-client.ts:29`), and a failing three-representation invariant.
- **What should own it:** the Rust media registry (Blob/Asset/Reference) and `octavius-format` as document of record.
- **What should call it:** the UI through typed commands; VCS through the mailbox.
- **What should no longer call it:** `upload-store` as an inventory writer; LocalStorage as a hidden second authority.
- **Contract:** `02` C2/C5.
- **Likely files:** `octavius-media`, `octavius-app/{media_ops,persistence_ops,asset_store}.rs`, `commands/{media,vcs,project}.rs`, `octavius-format`, `octavius-vcs`, `upload-store.ts`, `native-vcs-client.ts`.
- **Success measurement:** reopen round-trip preserving every field; delete+GC frees bytes; duplicate import creates one blob; three representations agree; restore cannot overwrite newer edits.

### A5 - Delivery truth

- **What is wrong now:** sequence export cannot work (`native_config.rs:40-42`); validation proves container/dimensions/duration/frame count and one decodable frame, but not content, requested codec or audio duration (`validate.rs:70-150`); the missing-source guard uses window length as absolute time.
- **What should own it:** the runtime pipeline + a validation oracle derived from the render specification.
- **What should call it:** ExportQueue only.
- **What should no longer call it:** UI format options that the muxer cannot produce.
- **Contract:** `02` C3 delivery invariants + `06` §7.
- **Likely files:** `runtime/src/{pipeline,validate,native_config}.rs`, `muxer`, `commands/export.rs`, export workspace.
- **Success measurement:** PNG sequence produces N files; negative fixtures (wrong content, codec, container, short audio) are rejected; a deliberately black scene still exports.

## 3. Execution order (dependency-driven, not phased)

```
Shared gates first (they protect every later change):
  semantic oracle + capability generator + expanded parity script

Then, in parallel where file ownership allows:
  A1 (render truth) ──┐
  A2 (timeline)    ──┤ share the snapshot contract: coordinate through the integration owner
  A3 (lifecycle)   ──┘ can start independently (shell-owned)
Then:
  A4 (media/persistence) depends on A2
  A5 (delivery)         depends on A1
Finally:
  full-application qualification (real run, editing→export, reopen, VCS, audio, shutdown, clean machine)
```

## 4. Smallest sequence that makes the system predictable

1. Build the analytic oracle and capability table; expand the parity script. (No product change yet, but every later change becomes checkable.)
2. Fix the three P0 render divergences and prove them against the oracle on every backend.
3. Fix the timeline guards and id reconciliation; prove with reducer tests + parity replay.
4. Wire the shutdown coordinator and export cancellation; prove with repeated start/stop.
5. Unify media/persistence authority and migrate old projects; prove with reopen and three-representation tests.
6. Fix delivery path and validation; prove with sequence + negative fixtures.
7. Re-run the full qualification; resolve the 19 failures with individual root causes; then package and clean-machine test.

## 5. Final decision required - direct answers

**1. Is the current architecture genuinely unified?**
Partially. The foundational authorities exist and are shared (Rust state, one command registry, one evaluation graph, one capability source per the Dec 22 report, one media model, one time foundation), but the guarantees are not enforced across backends and reducers, and lifecycle ownership is incomplete. Architecture converged; equivalence not yet proven.

**2. Where is the largest architectural fragmentation?**
Render-backend equivalence (A1) followed by timeline transaction integrity (A2).

**3. Which boundaries are already correctly established?**
The UI↔IPC boundary (single command registry), the Rust project-state authority, the shared evaluation/render graph for preview and export, the decoder split per path, and the VCS library internals.

**4. Which pipelines have the most serious ownership or synchronization problems?**
Preview/playback delivery (frame admission, worker joins) and persistence (five mechanisms, unreachable recovery/VCS).

**5. Which architectural changes should happen before fixing individual defects?**
The shared gates: analytic oracle, generated capability table, expanded parity script, and the shutdown coordinator ownership decision. The lifecycle change is architectural; the others are verification infrastructure.

**6. Which defects can be fixed safely without architectural changes?**
D-05 (two-line removal), D-04 (batch guard), D-06 (quarantine), D-29 envelope write, D-34 single reconcile, D-28 Ctrl+S binding, P-N1 admission policy, D-03 move-set lock validation - each is local and testable.

**7. What is the smallest sequence of engineering work that will make the complete system predictable?**
The seven steps in §4: gates → render truth → timeline integrity → lifecycle → media/persistence → delivery → full qualification.

## 6. Explicit non-recommendations

- No wholesale rewrite.
- No rollback of the unification.
- No new framework or IPC replacement without measurement.
- No deletion of working functionality to make a test green.
- No architectural change without a failing gate or a proven defect behind it.
