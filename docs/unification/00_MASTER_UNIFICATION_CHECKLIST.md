# 00 - Master Unification Checklist

**ONE CONTINUOUS PROGRAMME · PARALLEL OWNERSHIP · NO PHASE COMPLETION**

This is the operational authority for implementation. The other documents are the technical specification and evidence sources. Every entry expands into individual defect IDs and concrete implementation tasks - it never replaces them.

**Status vocabulary:** Not started · Implementing · Blocked · Fixed - unverified · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Verified · Superseded with evidence · Accepted limitation with approval.

**Documentation baseline:** FROZEN 2026-12-21 (`09_CONSISTENCY_REPORT.md` §10). Implementation proceeds against it; documentation is reopened only for a demonstrable contradiction or mathematical defect.

**Completion rule:** an item leaves this checklist only when its regression test passes *after the last relevant mutation* and its evidence is recorded. A green suite elsewhere does not close it.

## A. Shared contracts and implementation foundations

- [ ] Time contract implemented and all callers migrated.
- [ ] Media registry implemented and existing inventories migrated.
- [ ] Semantic render oracle implemented with real corrections.
- [ ] Capability registry connected to actual executors and preflight.
- [ ] Persistence authority and migration implemented.
- [ ] Dispatch receipt and ID reconciliation implemented.
- [ ] Shared streaming audio path implemented.

## B. Workstream implementation

- [ ] W1 - Every rendering defect corrected.
- [ ] W2 - Every timeline and dispatch defect corrected.
- [ ] W3 - Every delivery and export defect corrected.
- [ ] W4 - Every media, persistence and VCS defect corrected.
- [ ] W5 - Every audio defect corrected.
- [ ] W6 - Every preview-delivery defect corrected.
- [ ] W7 - Every lifecycle and startup defect corrected.
- [ ] W8 - Every qualification, security and release defect corrected.

## C. Cross-contract integration

- [ ] Rendering × Capability.
- [ ] Rendering × Delivery.
- [ ] Timeline × Dispatch.
- [ ] Media × Persistence.
- [ ] Audio × Preview/Export.
- [ ] Preview × Lifecycle.
- [ ] Persistence × Recovery/VCS.

## D. Whole-application qualification

- [ ] Full editor, engine, export, shell and VCS test suites.
- [ ] Cross-language parity.
- [ ] Full preview and export integration.
- [ ] Real project save, close and reopen.
- [ ] VCS restore and branch behaviour.
- [ ] Repeated startup and shutdown.
- [ ] Clean-machine install, upgrade and uninstall.
- [ ] Security and distribution qualification.

---

## How one checklist item works

A checklist item owns the entire correction - not separately completable investigation, test and implementation tasks while the defect remains unresolved.

```
D-01 - Compound clips render transparently on GPU
Status: Open
Required implementation
- Implement the compound render-group boundary.
- Preserve parent transform, opacity, mask and effects.
- Preserve child time mapping and nested groups.
- Connect GPU execution or an explicit qualified fallback.
Acceptance criteria
- [ ] Analytical group fixture passes.
- [ ] CPU output passes.
- [ ] GPU/RGBA8 output passes or is explicitly CPU-only.
- [ ] GPU/FP16 output passes or is explicitly CPU-only.
- [ ] Preview and export produce the expected result.
- [ ] Existing compound editing behaviour remains intact.
- [ ] No regression in neighbouring rendering tests.
Completion evidence
- [ ] Tests executed after the last code change.
- [ ] Relevant integration test passes.
- [ ] Exact revision and test output recorded.
```

One implementation may close several defects, but **each defect ID keeps its own recorded acceptance result**.

## Master register fields

The register (`03_UNIFIED_DEFECT_CATALOGUE.md` + `analysis-output/forensic-2026-12-21/DEFECT_REGISTER.json`) is the machine-readable authority. Counts are not unique defects: 43 registered + 46 new + 91 referenced may overlap and must be deduplicated with traceability. Every row carries:

| Field | Purpose |
|---|---|
| Finding ID | Stable identifier from the register |
| Severity | P0/P1/P2/P3/S2/S3 |
| Evidence class | Verified, source-confirmed, hypothesis, unverified |
| Current location | Rechecked source location |
| Required behaviour | What Octavius must do |
| Implementation owner | One accountable workstream |
| Shared dependencies | Contracts or other defects involved |
| Regression test | Exact reproducer or acceptance fixture |
| Integration test | Cross-subsystem proof |
| Status | Vocabulary above |
| Evidence | Commands, logs, results and revision |

## Programme-wide acceptance gate

The programme is not complete when the workstreams are. It is complete when `06_ENGINEERING_DELIVERY_AND_ARCHITECTURAL_BASELINE.md` §15 (scenarios A-F) and §16 (acceptance criteria) pass on the integrated application, including a real run, complete editing/export workflow, media reopen, VCS restore, audio playback, preview behaviour, shutdown and clean-machine installation.

## Coordination rules

1. Each file has one active implementation owner.
2. Cross-stream interface changes require agreement from affected owners.
3. Every task identifies its dependencies before implementation.
4. Agents work concurrently only where file ownership and interfaces do not conflict.
5. An agent reports actual changed files, tests run, failures, unresolved issues and remaining callers.
6. No agent claims a defect fixed without post-change evidence.
7. No Git operations (commit, staging, reset, clean, stash, branch change) without explicit human authorization.
8. The shared integration ledger records which contract versions and interface assumptions each workstream is using.

## E. Defect-level traceability (one entry per register ID)

Every ID in `DEFECT_REGISTER.json` (43 registered + 46 new findings) is individually traceable. The register is canonical; shorthand used in earlier drafts maps to it (see `07_CONTRADICTION_LOG.md` CL-01). Completion statuses follow `06_ENGINEERING_DELIVERY_AND_ARCHITECTURAL_BASELINE.md` §14.1 - the register status column below is the evidence status, not completion.

| Finding ID | Severity | Register status | Category | First recorded location |
|---|---|---|---|---|
| D-01 | P0 | CONFIRMED | render | rust/export/crates/render-graph/src/builder.rs:1134-1146 |
| D-02 | P0 | CONFIRMED | render | rust/export/crates/snapshot/src/project_state.rs:221-234 |
| D-03 | P1 | CONFIRMED | timeline | rust/engine/crates/octavius-core/src/reducer/trim.rs:206-232 |
| D-04 | P1 | CONFIRMED | history | rust/engine/crates/octavius-app/src/dispatch.rs:570-578 |
| D-05 | P1 | CONFIRMED | ripple | rust/engine/crates/octavius-core/src/ripple_delete/planner.rs:509-517 |
| D-06 | P3 | CONFIRMED | history | rust/engine/crates/octavius-core/src/history.rs:695-794 |
| D-07 | P2 | CONFIRMED | timeline | apps/editor-ui/src/features/editor/timeline/timeline-overwrite.ts:114-116 |
| D-08 | P2 | CONFIRMED | shortcuts | apps/editor-ui/src/features/editor/editing-toolbar.tsx:361-364 |
| D-09 | P2 | CONFIRMED | dispatch | rust/engine/crates/octavius-app/src/dispatch.rs:376-400 |
| D-10 | P2 | CONFIRMED | dispatch | rust/engine/crates/octavius-app/src/dispatch_fenced.rs:248-317 |
| D-11 | P3 | PARTIALLY_CONFIRMED | ripple | rust/engine/crates/octavius-core/src/ripple_delete/planner.rs:350-391 |
| D-12 | P1 | CONFIRMED | export | rust/export/crates/runtime/src/native_config.rs:38-42 |
| D-13 | P2 | CONFIRMED | export | rust/export/crates/runtime/src/native_config.rs:40-42 |
| D-14 | P2 | CONFIRMED | export | rust/export/crates/muxer/src/capabilities.rs:213-214,237 |
| D-15 | P1 | CONFIRMED | export | rust/export/crates/runtime/src/validate.rs:70-150 |
| D-16 | P2 | CONFIRMED | transitions | rust/export/crates/preflight/src/capability/transitions.rs:342-504 |
| D-17 | P1 | CONFIRMED | preview-parity | rust/engine/crates/octavius-app/src/preview_default.rs:86,94 |
| D-18 | P1 | CONFIRMED | audio | rust/engine/crates/octavius-playback/src/audio_session.rs:2251-2263,1996-2002,1540-1553 |
| D-19 | P2 | CONFIRMED | audio | rust/engine/crates/octavius-playback/src/audio_session.rs:4184-4203,4252-4310,5289-5315 |
| D-20 | P2 | CONFIRMED | audio | rust/export/crates/audio/src/lib.rs:2560-2626,3004-3005 |
| D-21 | P2 | CONFIRMED | audio | rust/engine/crates/octavius-playback/src/audio_session.rs:4544-4553,4616-4642 |
| D-22 | P1 | CONFIRMED | media | apps/desktop/src-tauri/src/commands/media.rs:1182 |
| D-23 | P2 | CONFIRMED | media | apps/desktop/src-tauri/src/commands/media.rs:1316-1333 |
| D-24 | P2 | CONFIRMED | media | rust/engine/crates/octavius-core/src/model.rs:1170-1201 |
| D-25 | P2 | CONFIRMED | media | apps/editor-ui/src/features/editor/media/media-reconciliation.ts:320-398 |
| D-26 | P2 | CONFIRMED | media | rust/engine/crates/octavius-media/src/media_probe.rs:59,349-379 |
| D-27 | P1 | CONFIRMED | vcs | apps/desktop/src-tauri/src/state/core.rs:43-46,571-572 |
| D-28 | P2 | CONFIRMED | shortcuts | apps/editor-ui/src/features/editor/navbar.tsx:110-141,191-217 |
| D-29 | P2 | CONFIRMED | persistence | rust/engine/crates/octavius-format/src/lib.rs:36-43,136-141,164-168 |
| D-30 | P2 | CONFIRMED | vcs | apps/desktop/src-tauri/src/commands/vcs.rs:55-74,249-344,426-476,514-589 |
| D-31 | P2 | CONFIRMED | recovery | rust/engine/crates/octavius-format/src/recovery.rs:180-281 |
| D-32 | P2 | CONFIRMED | lifecycle | apps/desktop/src-tauri/src/process_lifecycle.rs:175-249 |
| D-33 | P2 | CONFIRMED | decoder | %APPDATA%/studio.octavius.editor/octavius/hw-decode-session.marker |
| D-34 | P2 | CONFIRMED | startup | rust/engine/crates/octavius-preview-cache/src/store.rs:145-160 |
| D-35 | P1 | PARTIALLY_CONFIRMED | decoder | rust/export/crates/decoder/src/gstreamer_provider.rs:62,2014-2157 |
| D-36 | S2 | CONFIRMED | security | rust/export/crates/bootstrap/src/install.rs:17-48 |
| D-37 | S2 | CONFIRMED | licensing | apps/desktop/src-tauri/tauri.conf.json bundle.resources |
| D-38 | S3 | PARTIALLY_CONFIRMED | licensing | rust/export/crates/renderer/src/vendor |
| D-39 | S3 | CONFIRMED | security | apps/desktop/src-tauri/src/media_fetch.rs:17-48,77-91,147-160 |
| D-40 | S3 | CONFIRMED | security | apps/desktop/src-tauri/tauri.conf.json app.security.csp |
| D-41 | P1 | CONFIRMED | ci | .github/workflows/windows-release-gate.yml |
| D-42 | P2 | SUPERSEDED | tests | apps/editor-ui/tests |
| D-43 | P1 | CONFIRMED | captions | rust/engine/crates/octavius-captions/tests/eval_real_audio.rs:62-87 |
| PREV-N1 | P1 | CONFIRMED | preview-delivery | apps/desktop/src-tauri/src/preview_loop/delivery.rs:10,326-331 |
| REND-N1 | P1 | CONFIRMED | render | rust/export/crates/render-graph/src/builder.rs:318,343,791,945,1070 |
| REND-N7 | P1 | CONFIRMED | render | rust/export/crates/gpu/src/executor/fp16.rs:37-47,185-197,255-271 |
| EXPORT-N1 | P1 | CONFIRMED | export | rust/export/crates/runtime/src/pipeline.rs:682-710 |
| MEDIA-N1 | P1 | CONFIRMED | media | rust/engine/crates/octavius-core/src/reducer/reduce.rs:843-855 |
| AUDIO-N6 | P1 | CONFIRMED | audio | rust/export/crates/audio/src/rack/automation_helpers.rs:164-169,183,191 |
| UI-N1 | P1 | CONFIRMED | ui | apps/editor-ui/src/app/export/page.tsx:19-36 |
| VCS-N2 | P1 | CONFIRMED | vcs | rust/engine/crates/octavius-vcs/tests/three_representation_test.rs:40 |
| PERS-N1 | P1 | CONFIRMED | persistence | rust/engine/crates/octavius-vcs/src/operations/history.rs:168-179 |
| PERS-N2 | P1 | CONFIRMED | persistence | apps/editor-ui/src/features/editor/menu-adoption/adoption-dialogs.tsx:46-59 |
| EXPORT-N5 | P2 | CONFIRMED | export | rust/export/crates/muxer/src/profiles.rs:311-324,639-687 |
| EXPORT-N6 | P2 | CONFIRMED | export | rust/export/crates/runtime/src/pipeline.rs:1022-1025 |
| EXPORT-N2 | P2 | CONFIRMED | export | rust/export/crates/renderer/src/pipeline.rs:926-950 |
| EXPORT-N3 | P2 | CONFIRMED | export | rust/export/crates/runtime/src/pipeline.rs:380-479,1017 |
| SH-N5 | P1 | CONFIRMED | ipc | apps/desktop/src-tauri/src/commands/audio.rs:1042-1092 |
| SH-N7 | P2 | CONFIRMED | ai | apps/desktop/src-tauri/src/ai/gateway/generate.rs:38-42 |
| SH-N8 | P2 | CONFIRMED | mask | apps/desktop/src-tauri/src/mask_intel.rs:189-380,39-160 |
| MEDIA-N4 | P2 | CONFIRMED | performance | apps/desktop/src-tauri/src/commands/media.rs:167 |
| MEDIA-N5 | P2 | CONFIRMED | media | rust/engine/crates/octavius-app/src/asset_store.rs:158-159,349-375 |
| MEDIA-N6 | P2 | CONFIRMED | media | apps/desktop/src-tauri/src/commands/media.rs:677-684,821-860 |
| MEDIA-N7 | P2 | CONFIRMED | storage | rust/engine/crates/octavius-preview-cache/src/store.rs:59-75,413-470 |
| UI-C1 | P2 | CONFIRMED | shortcuts | apps/editor-ui/src/features/editor/menu-bar.tsx:327-607 |
| UI-N2 | P2 | CONFIRMED | ui | apps/editor-ui/src/features/editor/menu-item/menu-item.tsx:14-56 |
| UI-N5 | P2 | CONFIRMED | captions | apps/editor-ui/src/features/editor/timeline/header.tsx:277-361 |
| UI-N6 | P2 | CONFIRMED | captions | apps/editor-ui/src/features/editor/bridge/native-captions-client.ts:84-95,139-155 |
| UI-C7 | P2 | CONFIRMED | captions | apps/editor-ui/src/features/editor/timeline/header.tsx:251-264,368,423,435-443 |
| UI-C8 | P2 | CONFIRMED | captions | apps/editor-ui/src/features/editor/timeline/header.tsx:286-292 |
| REND-N3 | P2 | CONFIRMED | keyframes | rust/export/crates/evaluation/src/keyframe_eval.rs:84-104 |
| REND-N4 | P2 | CONFIRMED | keyframes | rust/engine/crates/octavius-core/src/keyframes.rs:638-641,1080-1135 |
| REND-N8 | P2 | CONFIRMED | render | rust/export/crates/snapshot/src/project_state.rs:232 |
| SH-N3 | P2 | CONFIRMED | browser | apps/desktop/src-tauri/src/browser/chromium_host/lifecycle.rs:116-164,235-311,428-435 |
| PERS-N4 | P2 | CONFIRMED | persistence | apps/desktop/src-tauri/src/commands/project.rs:78-116 |
| PERS-N13 | P2 | CONFIRMED | persistence | apps/desktop/src-tauri/src/commands/project.rs:283-318 |
| SH-N14 | P2 | CONFIRMED | security | apps/desktop/src-tauri/src/commands/browser_cmd/control.rs:243-255 |
| MUX-N10 | P3 | CONFIRMED | export | rust/export/crates/muxer/src/lib.rs:512-686 |
| MUX-N11 | P3 | CONFIRMED | export | rust/export/crates/protocol/src/export_config.rs:103 |
| AUDIO-N1 | P2 | CONFIRMED | audio | rust/engine/crates/octavius-playback/src/audio_session.rs:4544,4616-4642 |
| AUDIO-N3 | P2 | CONFIRMED | audio | rust/export/crates/audio/src/rack/restoration.rs:109-110,129-132,155,236-243 |
| AUDIO-N8 | P2 | CONFIRMED | audio | rust/engine/crates/octavius-playback/src/audio_session.rs:4969-5180 |
| SH-N4 | S3 | CONFIRMED | security | apps/desktop/src-tauri/tauri.conf.json capabilities |
| DEAD-01 | P3 | CONFIRMED | dead-code | apps/editor-ui/src/features/editor/menu-item |
| TL-N01 | P1 | CONFIRMED | timeline | rust/engine/crates/octavius-core/src/reducer/clips.rs:8-21,409-412 |
| TL-N02 | P1 | CONFIRMED | timeline | rust/engine/crates/octavius-core/src/reducer/locks.rs:53 |
| TL-N03 | P1 | CONFIRMED | timeline | rust/engine/crates/octavius-core/src/timeline_ops.rs:441-624 |
| TL-N06 | P2 | CONFIRMED | timeline | rust/engine/crates/octavius-app/src/dispatch.rs:540-556 |
| TL-N13 | P2 | CONFIRMED | timeline | rust/engine/crates/octavius-app/src/dispatch.rs:277-288,295-336 |

Each row expands into its own checklist item with the master-register fields (required behaviour, owner, dependencies, regression test, integration test, evidence). A workstream summary is never a substitute for these entries.
