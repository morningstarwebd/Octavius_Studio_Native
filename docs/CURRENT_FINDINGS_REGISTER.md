# Current findings register

Checkpoint: HEAD `c09a46015e17e8a53a7efb339ca8c28a63762b44` on `chore/batch-457-commits`, 2026-12-12 IST. No commits or tracked source changes since Phase 1. “Safe reproduction” below means a **separate diagnostic project and cache root with isolation verified before launch**; rerunning against the installed shared UAT state is unsafe under this task.

| Finding | Original observation and existing evidence | Classification and confirmed mechanism | Remaining unknown; exact next evidence | Source change since Phase 1 | Safe runtime reproduction? |
|---|---|---|---|---|---|
| DEF-UAT-01 long-media crash | 2/2 long AV1/H.264 audio-video drops crashed ~10 s later; WER 0xe0000008, B16/B22/B90/B91. | **Inconclusive**. Detached post-drop audio extraction path traced; fault not located. | WER dump/faulting stack and timestamped drop, native extract IPC, worker and fallback events for both original files. | None | Only in verified isolated profile/project/cache; crash can leave partial state. |
| DEF-UAT-02 Color Matte | #3B82F6 exported RGB 0,0,0; B50 frame, saved matte lacks `details.color`. | **Confirmed root cause**. `prepareMediaDrop` omits payload color; native graph defaults absent color to black. | New runtime export pixel comparison and preview parity after correction; old-project policy. | None | Only isolated project/output/cache; no rerun on UAT project. |
| DEF-UAT-02 Adjustment Layer | Standalone segment black at B50; saved clip has zero effects. | **Inconclusive as defect / product contract unestablished**. No valid over-footage test. | Define standalone semantics; test effect-bearing adjustment over underlying footage and compare preview/export. | None | Isolated project only. |
| Sequence FPS vs export FPS | Saved sequence 25; UAT MP4 ffprobe 30/1, 40,077 frames. | **Inconclusive**. Exact rate entering installed export job unknown. | Installed-binary provenance; captured snapshot and `octavius_export_start` payload, native settings, ffprobe. | None since Phase 1; relevant export code predates Phase 1 but postdates installed mtime. | Isolated project/output only. |
| DEF-UAT-06 cache | 641 ready artifacts; no new segments after edits; access timestamp unchanged. | **Inconclusive**. `note_access` is in-memory, so disk timestamp alone does not prove no hit. | Resolver hit/miss, before/after dependency keys, status, checkpoint trace and pixel comparison for each edit. | None | Only separate cache root and project. |
| DEF-UAT-03 project name | New/Settings name lost 3/3; saved `Untitled Project`. | **Confirmed root cause**. `editor.tsx:356` supplies no-op callback; no `SET_PROJECT_NAME` from dialog. | Post-fix native mirror, Save As and cross-launch restore runtime checks. | None | Isolated project only. |
| DEF-UAT-04 sequence controls | Width/Height input/spinners and FPS increment inert; decrement worked; B07–B10. | **Inconclusive**. Multiple dialog and immediate-clamp paths; active failure untraced. | Active dialog identity, DOM input/change events, command/IPC acceptance, post-save values. | None | Isolated project only. |
| DEF-UAT-05 Ctrl+Z | Timeline delete stayed deleted after key; toolbar Undo/Redo passed; B76–B79. | **Inconclusive**. Shortcut exists; event/guard/native result missing. | Keydown target/combo/focus, handler invocation and native history response in same run. | None | Isolated project only. |
| DEF-UAT-07 In/Out export | Shift+I/O attempted, full 40,077-frame output; B44–B49. Saved marks later null. | **Inconclusive**. Null marks would produce full snapshot, but submission marks unknown. | Capture marks immediately before export, frontend frame range, IPC range and output boundaries. | None | Isolated project/output only. |
| DEF-UAT-08 overlay | Buffering text persisted/overlapped; B12/B18/B23. | **Inconclusive**. Status uses presented-frame age; no synchronized trace. | Frame arrival/presentation timestamps, state transitions and overlay DOM count while symptom occurs. | None | Isolated project/profile only. |
| DEF-UAT-09 drop positioning | Three apparent end appends; B16/B41/B42. | **Confirmed mechanism, unresolved product contract**. `resolveGapFitStartMs` appends when drop overlaps occupied span or lacks fitting gap. | Exact clientX/dropTime/track occupancy and intended overlap policy; before/between/after controls. | None | Isolated project only. |

## Previously observed behavior not reproduced

- Historical toolbar Undo failure: contradicted by UAT toolbar Undo/Redo success; keyboard path remains DEF-UAT-05.
- Historical FPS change erasing timeline: not reproduced when 30→25; dimension-change preservation remains untested due control issue.
- Historical slow import: UAT found automation focus misses, not demonstrated processing slowness.
- Scratch Disks tab and Sequence Settings open failures: UAT observed the tabs/dialog opening.

## Not tested or still unqualified

UAT inventory: 496 deduplicated records, 38 touched, **458 NOT TESTED**. This measures UAT control coverage, not codebase completion. Insert/Overwrite placement, media “+”, transition drag-to-cut, edge trim and clip drag-move remain unproven, not failed. High-density timeline performance and cache benefit were not qualified. Do not promote these to defects or passes without new evidence.

The installed executable's source commit is unverified. `CURRENT_PROJECT_STATE.md` was absent at this handoff; see [validation report](POST_PHASE1_HANDOFF_VALIDATION.md).
