# Repair readiness matrix

Checkpoint: 2026-12-12 IST. This document records evidence gates; it does not authorize implementation. No new runtime test, build or installation was performed.

| Finding | Source-level evidence | Automated-test evidence | Runtime evidence | Installed-build evidence | Release qualification | Readiness |
|---|---|---|---|---|---|---|
| DEF-UAT-03 project name | **Confirmed** no-op callback at `editor.tsx:356`; action/reducer available. | Existing reducer/native setting tests establish command behavior, **not** dialog-to-save end to end. | Historical UAT 3/3 failure; no post-fix run. | Installed source revision unverified. | Pending create→name→save→close→reopen→rename cycle. | **Ready for targeted source repair on separate authorization.** |
| DEF-UAT-02 Color Matte | **Confirmed** payload includes color, `mockUpload` omits it, clip `details.color` absent, native graph black fallback. | Existing representation/parity tests do not prove this drag path; focused field-propagation and pixel tests required. | Historical black frame; no post-fix run. | Installed source revision unverified. | Pending matte alpha, compositing, save/reopen and preview/export parity. | **Ready for targeted source repair on separate authorization.** |
| DEF-UAT-09 drop position | Gap-fit append branch confirmed. | Specific gap-fit tests may exist; not run here. | Historical 3 appends without coordinates. | Unverified. | Product collision policy unresolved. | **Contract decision and coordinate evidence before repair.** |
| DEF-UAT-01 crash | Asynchronous placement/extraction path identified; failing instruction unknown. | Existing tests do not identify WER fault. | Historical 2/2 crash. | Faulting binary provenance/stack missing. | Long-media stability and resource tests pending. | **Investigate first.** |
| Adjustment Layer | Standalone no-effect case identified. | Over-footage effect test needed. | Historical black standalone frame only. | Unverified. | Compositing contract pending. | **Define contract and reproduce first.** |
| Sequence/export FPS | Rate handoff paths identified; current export files postdate installed mtime. | Rate tests exist but no run in this audit. | Historical 25→30 mismatch. | IPC/build provenance missing. | Fractional FPS, frame count, timestamps, AV sync pending. | **Capture boundary evidence first.** |
| DEF-UAT-06 cache | Cache generation, resolver, in-memory access and checkpoint paths identified. | Hit/miss/invalidation tests not run. | Historical generation and persistence; reuse/invalidation unproven. | Unverified. | Edit-key and pixel correctness pending. | **Capture key/hit telemetry first.** |
| DEF-UAT-04 controls | Dialog/command paths identified; route ambiguous. | Focused control tests not run. | Historical UI interaction failure. | Unverified. | Save/reopen and timeline preservation pending. | **Capture DOM/IPC events first.** |
| DEF-UAT-05 Ctrl+Z | Shortcut registration and history route identified. | Focus/shortcut integration test needed. | Historical keyboard fail, toolbar pass. | Unverified. | Editing operations and text-input isolation pending. | **Capture event/history response first.** |
| DEF-UAT-07 In/Out | Snapshot and native range paths identified; saved marks null. | Range-boundary tests not run. | Historical full export after attempted marks. | IPC payload missing. | Video/audio/caption boundaries pending. | **Capture submission marks/range first.** |
| DEF-UAT-08 overlay | Frame-age to `waiting` banner path identified. | State transition tests not run. | Historical screenshots only. | Preview mode unverified. | Seek, preroll, delay, failure cases pending. | **Capture synchronized frame/status/DOM trace first.** |

## Targeted corrections and verification for the two ready candidates

### DEF-UAT-03 — project name

- **Minimal correction:** dispatch a validated `setProjectName` command from the dialog route and derive Navbar title/name from canonical project state.
- **Affected subsystems:** menu dialogs, Navbar, engine reducer, native command mirror, session autosave and native Save As/load.
- **Focused tests:** New Project and Settings name acceptance; reducer/native command parity; saved JSON; reopen/rename; empty-name rejection.
- **Runtime gate:** in a new isolated project, create → name → Save As → close → reopen → rename → save → reopen; compare visible title, local state and native saved JSON at each step.
- **Risk:** callback timing relative to `clearAll`, asynchronous native mirroring, stale local Navbar title and old-project migration.

### DEF-UAT-02 — Color Matte

- **Minimal correction:** carry and validate the payload's color through `prepareMediaDrop` into `UploadedFile.color` and canonical clip `details.color`; keep native parser/graph contract explicit.
- **Affected subsystems:** Project panel drag payload, timeline drop conversion, upload store/clip command, serialization, native snapshot and render graph.
- **Focused tests:** drop payload to clip state; save/reopen retains hex/RGBA; native parser yields expected color; solid pixel export and alpha compositing.
- **Runtime gate:** separate diagnostic project and output with #3B82F6 matte alone/over footage and partial alpha; sample exported pixels and compare Program preview. Do not use the original UAT project/cache.
- **Risk:** legacy matte clips lacking color, invalid color values, alpha conversion, and different behavior for context-add versus drag-drop.

## Conditions before Phase 2 verification

Establish an isolated project and cache root, record the exact build revision and binary hash, and keep the UAT project/cache untouched. A successful source change or unit test is not runtime or installed-package verification. No release-readiness decision follows from these two repairs alone.
