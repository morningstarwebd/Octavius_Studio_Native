# Exact Code Evidence

**Repository:** `D:/Octavius_Studio_Native` · branch `production-readiness` · HEAD `e0e39ab8d` (working tree dirty, uncommitted changes preserved).
**Rule:** every entry below was re-read in the current working tree during this investigation. Line numbers are from those reads. Evidence class is stated per entry. Nothing here is inferred from a filename or a comment alone.

Evidence classes: **SOURCE** (code read directly) · **RUNTIME** (executed in this session) · **CONFIG** (configuration read directly) · **HISTORICAL** (recorded logs in the repository or on disk).

---

## D-01 · Merged/compound clips render transparent on the GPU render-graph path

- **Severity:** P0 (silent wrong pixels)
- **Evidence class:** SOURCE (independently re-read)
- **Location:** `rust/export/crates/render-graph/src/builder.rs:1134-1147`
- **Symbol:** clip-node builder arm for `ClipType::Merged | Audio | MotionGraphic | Illustration | Overlay`
- **Mechanism:** the arm emits `RenderNode::SolidColor { color: [0.0, 0.0, 0.0, 0.0], width, height }` and returns it as the clip's whole node chain. Fully transparent output.
- **Contrast (working implementation):** the CPU timeline renderer handles merged clips explicitly: `rust/export/crates/renderer/src/timeline/core.rs:531-548` calls `self.render_merged_clip(...)`; implementation at `rust/export/crates/renderer/src/timeline/clips.rs:1246` (reads `merged_clip_data`, decodes each entry, applies effects).
- **No alternate GPU routing:** `rg -i merged rust/export/crates/gpu/src` returns zero matches. The GPU executor has no merged-clip node or handler.
- **Why it survives tests:** no test in `render-graph/tests/` builds a `Merged` clip through the builder; all `merged_clip_data` occurrences in the builder tests are `None` (e.g. `builder_roundtrip/helpers.rs:70`, `golden_fixtures.rs:52-53`). The CPU renderer tests do not exercise the GPU graph.
- **Scope of the shared arm:** `Audio` has no pixels, and `MotionGraphic`/`Illustration`/`Overlay` are deliberately non-renderable and rejected earlier (`evaluation/src/clip_eval.rs:111-123`). `Merged` is the only member of that arm that should render, so the defect is specifically merged/compound clips.
- **User-visible effect:** any compound/merged clip is blank in preview and export when the GPU path renders it (the default fast profile).
- **Proposed correction:** route `Merged` through the same interior evaluation the CPU path uses, or evaluate merged interiors into layers before graph construction; add a GPU/CPU golden for a two-child compound.
- **Regression test:** build a merged clip with two opaque children, render through GPU and CPU, assert both produce non-transparent pixels matching the CPU reference.
- **Confidence:** High (source mechanism direct; runtime impact follows from the default GPU path, not separately reproduced here).

## D-02 · Hidden video tracks still render

- **Severity:** P0 (silent wrong output in preview/export)
- **Evidence class:** SOURCE
- **Locations:**
  - `rust/export/crates/snapshot/src/project_state.rs:221-234` copies each track's `hidden` flag into the evaluation `Track`.
  - `rust/export/crates/snapshot/src/project_state.rs:429` sets `hidden: false` for a synthesized track.
  - `rg hidden` over `rust/export/crates/evaluation/src` and `rust/export/crates/renderer/src` finds no production reader (only test fixtures and an unrelated text word-hidden concept).
  - `apps/editor-ui/src/features/editor/render/native-export-adapter/part_02.ts:70-88` sends `hidden: t.hidden`; `render/export/snapshot.ts:141` does the same. The TS snapshot validator (`render/shared/snapshot-validator/part_02.ts:112,218`) only validates; it does not filter hidden-track clips out.
- **Mechanism:** `hidden` is carried end-to-end but never consumed by evaluation or rendering. Muting is honoured for audio; hiding is not honoured for video.
- **Contrast:** audio does honour `muted`/`solo` in the audio path (see audio crate track chain).
- **Proposed correction:** in `clip_eval::evaluate_clip` (the track is already resolved at `rust/export/crates/evaluation/src/clip_eval.rs:152-154`) return `None` for visual clips whose track is `hidden`, or filter in `EvaluationEngine::evaluate_frame` (`evaluation/src/lib.rs:113-123`). One place covers preview and export because both consume the same evaluation engine. Audio clips must retain mute/solo semantics rather than being hidden.
- **Regression test:** snapshot with two tracks, one hidden and containing a red frame over a blue frame; assert output is blue on both GPU and CPU, preview and export.
- **Confidence:** High.

## D-03 · Ripple trim moves clips on locked tracks

- **Severity:** P1 (timeline data integrity)
- **Evidence class:** SOURCE
- **Locations:**
  - `rust/engine/crates/octavius-core/src/reducer/trim.rs:206-232`: when `ripple && delta != 0`, every clip whose `display.from >= anchor` is shifted by `delta`, across all tracks, with **no track lock check**.
  - `rust/engine/crates/octavius-core/src/reducer/locks.rs:115-147`: the central guard expands only the named clip's link group and checks only those tracks (plus explicitly named track ids).
- **Mechanism:** the lock guard's scope (primary + linked companions) is narrower than the mutation's scope (all downstream clips on every track).
- **Contrast:** the TS path checks every affected clip (reported by the timeline investigation; the parity harness does not cover this because the gesture is not in its script).
- **Proposed correction:** compute the full move set first, then reject if any destination track is locked (one shared guard for all ripple engines), or clamp the ripple at locked boundaries.
- **Regression test:** three tracks, middle locked, ripple-trim a clip on V1; assert the locked track's clips are byte-identical and the command is declined or bounded.

## D-04 · Undo during an open batch corrupts history

- **Severity:** P1 (data integrity)
- **Evidence class:** SOURCE
- **Locations:**
  - `rust/engine/crates/octavius-app/src/dispatch.rs:570-578`: `Store::undo` has no `batch_depth` guard.
  - `rust/engine/crates/octavius-app/src/dispatch.rs:423-431`: `end_batch` compares `batch_before` with the now-undone project and pushes one merged entry describing the undone state.
- **Mechanism:** undo mutates the project while a batch is open; the batch's saved "before" snapshot no longer corresponds to reality, so the gesture entry records a state the user already undid.
- **Proposed correction:** decline undo/redo while `batch_depth > 0` (return an explicit reason), or close/cancel the batch first.
- **Regression test:** begin batch → dispatch edit → undo → end batch → assert history depth and project equal the pre-batch state, and redo is not wedged.

## D-05 · Ripple delete apply wipes track `solo` and `applied_effects`

- **Severity:** P1
- **Evidence class:** SOURCE
- **Location:** `rust/engine/crates/octavius-core/src/ripple_delete/planner.rs:509-517`
- **Mechanism:** rebuilding a touched track constructs `Track { clip_ids, solo: false, applied_effects: vec![], ..track }`. The struct-update keeps other fields but explicitly overrides `solo` and `applied_effects`.
- **Contrast:** the TS implementation preserves them (reported by the timeline investigation).
- **Proposed correction:** omit those two overrides (keep `..track` only).
- **Regression test:** project with a soloed track carrying two applied effects, run ripple delete; assert `solo` and `applied_effects` are unchanged.

## D-12 · Sequence/image export always fails in the Tauri path

- **Severity:** P1 (advertised feature is broken)
- **Evidence class:** SOURCE
- **Locations:**
  - `rust/export/crates/runtime/src/native_config.rs:38-42`: `output_for(job_id)` returns `{work_root}/{job_id}.mp4` (no frame pattern).
  - `rust/export/crates/muxer/src/lib.rs:444-459`: `mux_sequence` bails with "a picture sequence needs a frame-number pattern like 'shot-%06d.png'" when the path contains no `%`.
  - `apps/desktop/src-tauri/src/commands/export.rs:12` uses `NativeDirs::standard().output_for(job_id)` as the job output.
  - UI advertises PNG/EXR/DPX/JPEG/Targa sequences (`commands/export.rs:894-898` maps the sequence container names).
- **Mechanism:** the encoding path selects a sequence container but the output path is a single `.mp4` filename, so the muxer rejects it deterministically.
- **Proposed correction:** derive the output path from the chosen container and append `%06d` for sequence containers, or remove sequence options from the UI until supported.
- **Regression test:** export one PNG sequence through the Tauri command path; assert N numbered files exist and no `.mp4` is produced.

## D-17 · No preview parity oracle; proof not recorded

- **Severity:** P1 (verification)
- **Evidence class:** SOURCE
- **Location:** `rust/engine/crates/octavius-app/src/preview_default.rs:86` (`PREVIEW_DEFAULT = PreviewDefault::NativeOnly`), `:94` (`PROOF_RECORDED: bool = false`)
- **Mechanism:** the native renderer is the only preview, while the module itself documents that the GATE 2 proof is outstanding. The policy constant explicitly separates "renderer is gone" from "proof recorded".
- **Proposed correction:** restore an independent preview oracle (WebGL/CPU reference) or record the parity proof before claiming NativeAuthoritative; a gate that cannot fail is not a gate.
- **Confidence:** High.

## D-27 · VCS and native recovery are unreachable in release builds

- **Severity:** P1 (compiled product surface that cannot be used)
- **Evidence class:** SOURCE
- **Locations:**
  - `apps/desktop/src-tauri/src/state/core.rs:43-46`: `VCS_ENABLED = true` only under `cfg(all(test, feature = "vcs-test"))`; otherwise `false`.
  - `apps/desktop/src-tauri/src/state/core.rs:571-572`: disabled path returns "Octavius built-in VCS is disabled in this build."
  - `apps/editor-ui/src/features/editor/bridge/native-vcs-client.ts:29`: separate TS `const VCS_ENABLED = false`; `invokeVcs` returns `null` without calling the shell (`:32-37`).
  - `native-vcs-client.ts:472`: `scanRecovery()` goes through the same disabled client, so the recovery dialog sees no candidates even though the Rust recovery commands are exempt from the Rust switch.
- **Mechanism:** two independent kill switches (Rust and TS) both off; recovery shares the TS one.
- **Proposed correction:** one switch source; either enable and qualify the product path or remove the surface. Ctrl+S must not be bound to a disabled client (see D-28).

## D-28 · Ctrl+S is a silent no-op

- **Severity:** P2
- **Evidence class:** SOURCE
- **Location:** `apps/editor-ui/src/features/editor/navbar.tsx:126` (`await nativeVcsClient.saveVersion({ thumbnailBase64 })`)
- **Mechanism:** the handler calls the VCS client, which returns `null` while disabled; the keydown handler calls `preventDefault()`, so no fallback save happens and no message is shown when `res` is null. File > Save still works through another path.
- **Proposed correction:** bind Ctrl+S to the project save command; if VCS versions are intended, surface an explicit disabled notice.

## D-33 · Software-decode latch survives abnormal exit (confirmed present on this host)

- **Severity:** P2 (performance)
- **Evidence class:** HISTORICAL (marker on disk) + SOURCE (clear path)
- **Location:** `%APPDATA%/studio.octavius.editor/octavius/hw-decode-session.marker`, content `armed pid=4588 octavius-hw-decode-marker-v1`, last written 2026-12-18 00:22:30.
- **Mechanism:** the marker is cleared only on `RunEvent::Exit`; a crash or forced kill leaves it, demoting H.264 decoders to software until cleared or `OCTAVIUS_HW_DECODE=force-hw`.
- **Evidence:** the marker still exists days after the owning process ended; startup logs on this host show the resulting software policy.
- **Proposed correction:** include a process-liveness check (PID no longer alive → clear) and clear on next successful startup.

## D-37 · Bundled FFmpeg is GPLv3 with no corresponding-source offer found

- **Severity:** S2 (release/legal blocker)
- **Evidence class:** CONFIG + SOURCE text
- **Locations:**
  - `apps/desktop/src-tauri/tauri.conf.json` bundle resources map `ffmpeg-9.0.2-essentials_build` into the application.
  - `apps/desktop/src-tauri/ffmpeg-9.0.2-essentials_build/LICENSE.txt` line 1: "FFmpeg 9.0.2 \"essentials_build\" — GPLv3 License Notice"; the text states GPLv3 or later.
- **Gap:** a search of `packaging/` and `docs/60_RELEASE/` for GPL/corresponding-source offer text returned nothing.
- **Proposed correction:** ship the GPL notice, the exact FFmpeg source version/build scripts and a written offer for corresponding source, or replace the build/codecs with an LGPL-compatible configuration.

## D-16 · Transition registry has unreachable duplicate arms (confirmed by the compiler)

- **Severity:** P2
- **Evidence class:** RUNTIME (compiler diagnostics during `cargo test -p ner-runtime --lib`, 2026-12-21)
- **Location:** `rust/export/crates/preflight/src/capability/transitions.rs` (`TransitionKind::from_str`)
- **Observed:** rustc emitted **23 `unreachable_patterns` warnings**, e.g. `:424 "ocx-panel-wipe" => Some(TransitionKind::PanelWipe)` is unreachable because `:394` already matches the same string as `FiPanelWipe`; the same for plateau-wipe, stretch-wipe, chaos, earthquake, flicker, liquid-distortion, vhs-damage, shape-flow, text-animator, burn-chroma, film-roll, block/flip/fold/pop/pull/spin/spring-motion, louver, slice, motion-camera, motion-tween.
- **Mechanism:** duplicate string literals; the first arm wins, so `as_str`→`from_str` does not round-trip for those kinds. The compiler warning is a direct, independent proof (not an inference from reading).
- **Proposed correction:** one table (kind ↔ string) as the single source; generate both directions; add an exhaustive round-trip test.

## D-06 · Failed undo permanently wedges the history stack

- **Severity:** P3 (mechanism high confidence; reachability low per the independent timeline investigation)
- **Evidence class:** SOURCE
- **Location:** `rust/engine/crates/octavius-core/src/history.rs:695-744` (guard at `:728-730`)
- **Mechanism:** if the top entry's apply/restore returns false, `undo` returns false **without popping** the entry. Every later undo retries the same failing entry, so all older entries become unreachable.
- **Proposed correction:** on failure, quarantine or drop the failing entry with a diagnostic, or fall back to a snapshot restore; never leave it at the top.
- **Regression test:** inject a failing delta at the top of a three-entry stack; assert the next undo reaches the second entry.

## D-32 · Shutdown coordinator/workers/Chromium are not stopped

- **Severity:** P2 (resource lifecycle)
- **Evidence class:** SOURCE
- **Locations:** `apps/desktop/src-tauri/src/process_lifecycle.rs:175-227` (coordinator defined; only use is its own test at `:235`); `apps/desktop/src-tauri/src/preview_render/service.rs:191` (holder shutdown called only internally, no shell caller); `apps/desktop/src-tauri/src/app.rs:682-701` (`RunEvent::Exit` clears the decoder marker only).
- **Mechanism:** no single owner stops preview bake/reader workers, the playback clock, render-loop workers or Chromium on exit.
- **Proposed correction:** one coordinator called from exit handling, stopping workers in reverse dependency order with bounded joins.

## D-34 · Preview artifact store reconciles twice on the main thread at startup

- **Severity:** P2 (startup latency)
- **Evidence class:** SOURCE
- **Locations:** `rust/engine/crates/octavius-preview-cache/src/store.rs:145-160` (`open()` calls `load_index()` then `reconcile()`); `apps/desktop/src-tauri/src/preview_render/service.rs:246-259` (second `store.reconcile()` after attaching the free-space probe); `PreviewRenderService::new` runs synchronously in the Tauri setup hook.
- **Cost evidence:** preview cache on this host = 689 files / 220.9 MB (measured); `reconcile` SHA-256s every servable artifact.
- **Proposed correction:** remove the second reconcile or move it off-thread after first paint.

## D-29 · Main project file is unversioned; unknown fields are dropped on re-save

- **Severity:** P2 (forward-compatibility / data fidelity)
- **Evidence class:** SOURCE
- **Locations:**
  - `rust/engine/crates/octavius-format/src/lib.rs:136-141`: `encode_project_file` is `serde_json::to_vec_pretty(project)` - a bare `Project`, no envelope, no schema version.
  - `rust/engine/crates/octavius-format/src/lib.rs:36`: `CURRENT_SCHEMA_VERSION: u32 = 1`; `:43`: `MIGRATIONS: &[MigrationFn] = &[]` (empty).
  - `rust/engine/crates/octavius-format/src/lib.rs:164-168`: `decode` transparently accepts envelopes, the legacy envelope and bare project JSON.
  - `rust/engine/crates/octavius-app/src/persistence_ops.rs:66-78`: save path writes the bare file after prune/synthesis.
- **Mechanism:** version checking (`TooNew`/`TooOld`) applies only to enveloped payloads. A future bare project written by a newer build loads here with unknown fields silently dropped (serde default behaviour; `Project` does not deny unknown fields), and the next save writes the lossy result permanently.
- **Also observed:** `generator_string()` reports `Octavius {CARGO_PKG_VERSION}` = `0.1.0` while the product package version is `1.0.0` - version identity is not single-sourced.
- **Proposed correction:** write the main project file as a versioned envelope (keeping a bare-JSON reader for compatibility), add `deny_unknown_fields` where safe or preserve unknown fields, and record a migration policy.
- **Regression test:** write a project JSON with an unknown field; load and re-save; assert the field is either preserved or rejected loudly, never silently dropped.

## D-36 · Bootstrap runtime download/extract is unverified

- **Severity:** S2 (supply-chain integrity)
- **Evidence class:** SOURCE
- **Location:** `rust/export/crates/bootstrap/src/install.rs:17-48`
- **Mechanism:** `reqwest::blocking::get(&url)` downloads the runtime ZIP into memory, then `zip::ZipArchive` entries are written to `config.install_dir.join(file.mangled_name())`. There is no hash check, no signature check and no size bound before extraction. `mangled_name()` does mitigate classic zip-slip path traversal.
- **Contradiction:** `deny.toml` suppresses zip extraction advisories on a rationale that the runtime only writes zips; this code downloads and extracts an externally supplied ZIP.
- **Also observed:** the installer prints "Installing Trimora Native Runtime..." - a stale product name in a shipped code path (`install.rs:11`).
- **Proposed correction:** pin a SHA-256 (or a signed manifest) for the runtime archive and refuse extraction on mismatch; rename the stale product string.
- **Regression test:** serve a modified archive byte and assert installation aborts before writing any file.

## D-40 · CSP allows unsafe-eval/inline and broad asset scopes

- **Severity:** S3
- **Evidence class:** CONFIG
- **Location:** `apps/desktop/src-tauri/tauri.conf.json` → `app.security.csp` and `app.security.assetProtocol`
- **Observed:** `script-src 'self' 'unsafe-eval' 'unsafe-inline'`; `connect-src ... https: ... ws://localhost:3001`; asset scope includes `$HOME/Downloads/**`, `$HOME/Videos/**`, `$HOME/Pictures/**`, `$HOME/Music/**`.
- **Assessment:** these are deliberate, documented trade-offs in parts (Next.js dev tooling, local media), but the combination enlarges the attack surface if any web content runs in the same origin. No S0/S1 exploit was established.
- **Proposed correction:** remove `unsafe-eval` in production builds, narrow `connect-src`/asset scopes, and document any remaining exception.

## NEW-03 · The Tauri shell library suite has 8 failures in the current working tree

- **Severity:** P2 (test/integration integrity; product impact depends on the failure)
- **Evidence class:** RUNTIME (executed 2026-12-21: `cargo test -p octavius-tauri-shell --lib`)
- **Result:** 1,358 tests: **1,348 passed, 8 failed, 2 ignored**, 26.04 s.
- **Failures:**
  1. `preview_diag::tests::worker_progress_staleness_is_exposed_for_heartbeat_analysis` (`preview_diag.rs:1490`)
  2. `preview_pipeline::tests::scene_fps_is_the_projects_scene_fps_not_the_transport_fps` (`preview_pipeline/tests.rs:688` - "root fps 0 is exactly where the two readers diverge")
  3. `media_providers::tests::video_tests::a_native_import_asset_url_reaches_the_rendered_frame` (`media_providers/tests/video_tests.rs:364`)
  4. `tests::decoder_instrumentation_tests::decoder_hooks_exist_at_the_real_sites` (`tests/decoder_instrumentation_tests.rs:14` - asserts source text `max_edge: decode_config.max_edge` is present)
  5. `media_providers::tests::slot_tests::a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` (`slot_tests.rs:291`)
  6. `tests::worker_clock_tests::preview_diagnostics_explain_an_empty_native_timeline` (`worker_clock_tests.rs:174`)
  7. `tests::worker_clock_tests::transport_play_checked_refuses_empty_timeline_pra06fu11` (`worker_clock_tests.rs:689`)
  8. `tests::worker_clock_tests::transport_play_refuses_an_empty_timeline` (`worker_clock_tests.rs:154`)
- **Isolation:** the three `worker_clock_tests` failures reproduce deterministically with `--test-threads=1` (47 passed, 3 failed, 2.59 s); they are not load flakes. The other five were not re-run in isolation.
- **Provenance:** `state/transport.rs`, `tests/mod.rs`, `app.rs` and `preview_pipeline/render.rs` are modified and uncommitted; the failures may be caused by the working-tree changes. Whether the empty-timeline transport behaviour or the tests is wrong is unresolved: the assertion says the transport must refuse an empty timeline, while the code returns `Ok(TransportState{...})`.
- **Significance:** these are functional transport/preview tests, unlike the known `cold_start` flakes. They are not covered by the CI release gate (which runs only five shell filter groups).
- **Proposed correction:** decide the empty-timeline contract, fix the losing side, and update the decoder-instrumentation test to assert behaviour rather than source text.

## NEW-02 · Three-representation invariant fails in the VCS suite (snapshot vs disk vs memory)

- **Severity:** P1 if confirmed as a product inconsistency; P2 if it is a fixture artifact. Not yet distinguished.
- **Evidence class:** RUNTIME (executed 2026-12-21: `cargo test -p octavius-vcs`)
- **Failing tests:** `tests/three_representation_test.rs` - all 4:
  - `test_three_representations_agree_after_save_version`
  - `test_three_representations_agree_after_branch_switch`
  - `test_three_representations_agree_after_three_way_merge`
  - `test_three_representations_agree_after_restore_and_rollback`
- **Assertion:** `assert_eq!(vcs_hash, disk_hash, "VCS snapshot hash must equal disk project hash")` at `rust/engine/crates/octavius-vcs/tests/three_representation_test.rs:40`.
- **Observed (one example):** left (VCS snapshot) `3c716c76…bc5f`, right (disk project) `8d35bd2e…d922`. All four tests fail at the same assertion with different hashes.
- **What the test is for:** Invariant I17 - authoritative VCS refs/HEAD, the persisted `.octavius` file and the in-memory project must agree bit-for-bit.
- **Root-cause candidates (not yet resolved):**
  1. `octavius_format::decode` performs repairs/normalization (e.g. duration normalization) that `octavius_vcs::canonical::canonicalize_project` does not, so decoding a file changes its canonical hash.
  2. The save path (`octavius-app/src/persistence_ops.rs:66-78`) prunes dangling clip refs and synthesizes media assets before writing, while the VCS snapshot hashes the unmodified in-memory project.
  3. A genuine publication inconsistency between the VCS working file and the snapshot.
- **Related registered defects:** D-24 (save-time synthesis diverges file from memory), D-29 (unversioned bare project), D-30 (restore revision re-check).
- **Proposed correction:** establish one canonicalization function shared by the project writer, the VCS snapshot and the invariant test; make decode/re-encode idempotent under it; then assert the invariant in CI.
- **Unresolved question:** which representation is "wrong" - the VCS snapshot or the disk file - requires reading `VcsEngine::save_version` publication order and `decode` repairs.

## TL-N01 · TS and Rust mint different clip ids; delete of an unknown id succeeds silently

- **Severity:** P1 (possibly P0: deleted clips can resurrect after a hydrate)
- **Evidence class:** SOURCE (lead re-read of the decisive lines)
- **Locations:**
  - Rust split mints `uuid::Uuid::new_v4()` for both pieces: `rust/engine/crates/octavius-core/src/reducer/clips.rs:409-412`.
  - TS split mints `nanoid()`: `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts:866-882`.
  - `delete_clips_linked` returns `true` unconditionally, even when no requested id exists: `rust/engine/crates/octavius-core/src/reducer/clips.rs:8-21`.
- **Mechanism:** the TS optimistic reducer runs first and mints ids; the Rust reducer independently mints different ids; the dispatch response carries only a boolean, no ids. A subsequent delete of the TS-minted ids finds nothing in Rust, returns true, and the fenced receipt records committed. No reconciliation is triggered. The Rust store keeps the clips; the next hydrate (undo/redo/paste/open) can bring them back.
- **Corroboration:** the project's own `apps/editor-ui/src/features/editor/engine/audio-range-replay.ts:1-19` documents this exact class ("a locally minted id does not exist in the native store... turning the miss into a SILENT divergence") and works around it for audio-range operations only.
- **Not executed:** the end-to-end resurrection requires running both stores together; not performed in this investigation.
- **Proposed correction:** return minted ids from native dispatch and reconcile, or make id minting deterministic from command inputs; make delete of an unknown id decline instead of returning true.
- **Regression test:** split a clip through the facade, delete both halves, force a hydrate, assert neither half returns.

## NEW-01 · Five editor contract tests fail in the current working tree (fenced dispatch)

- **Severity:** P2 (test/integration integrity; product impact not established)
- **Evidence class:** RUNTIME (full editor suite executed 2026-12-21)
- **Result:** 4,150 tests / 54 suites / 4,145 passed / **5 failed** / 284 s.
- **Failures:**
  - `tests/integrated-four-panel-workflow.test.ts` (2 failures)
  - `tests/native-command-snapshot.test.ts` (1)
  - `tests/native-content-driver-contract.test.ts` (2)
- **Mechanism seen in output:** `TypeError: Cannot read properties of null (reading 'fence')` at `apps/editor-ui/src/features/editor/bridge/native-content-driver.ts:429` and `:510`; also "native declined SET_SELECTION / ADD_TRACK".
- **Provenance:** `native-content-driver.ts` is **modified and uncommitted** in the working tree; the failing test files are not modified. This points at an uncommitted change, not a long-standing committed state.
- **Unresolved:** whether the root cause is a stale test mock (unmocked `octavius_project_envelope` resolving to `null`) or a real null-dereference in the driver (the code checks `if (!envPending)` but not `if (!env)` after `await`). Both are plausible; not resolved in this pass.
- **Resolution evidence (this pass):** `tests/native-content-driver-contract.test.ts:158-159` scripts its invoke as `if (command === "octavius_dispatch") return Promise.resolve(false); return Promise.resolve(null);`. The fenced driver now calls `octavius_project_envelope` first, so the mock resolves `null` and `:429` dereferences it. The newer untracked `tests/fenced-dispatch-contract.test.ts` does mock the envelope, which supports "stale mocks" as the primary cause. The missing post-await null guard in the driver remains a real robustness gap (a malformed native response would crash the mailbox).
- **Proposed correction:** make the driver fail closed on a null envelope, then update the three stale test mocks to model the fenced envelope contract.
