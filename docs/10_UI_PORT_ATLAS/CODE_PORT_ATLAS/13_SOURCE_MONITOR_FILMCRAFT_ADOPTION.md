# 13 — Source Monitor: FilmCraft behaviour adoption (React only, 2026-11-28)

## Scope and decision

User decision: **Source Monitor** (`source-control-panel.tsx`), **both batches** (transport/editing + view tools), **React layer only**. The GPUI native panel, engine command additions and the VCS/history panel are explicitly out of scope.

Donor: `filmcraft-main/crates/ui-egui/src/panels/monitor.rs` and `monitor_view.rs` (read-only; no donor file changed).

## What changed and why

| Area | Adopted behaviour | Donor reference | Octavius implementation |
|---|---|---|---|
| Transport | Go to In (`Shift+I`), Go to Out (`Shift+O`), Clear In/Out, Add Marker (`M`) | `monitor.rs:451-465,532-544` | `source-monitor-actions.ts`; source-local markers (not sequence markers) |
| Editing | Insert (`,`) at sequence playhead with ripple (split + shift), Overwrite (`.`) with typed `RESOLVE_OVERWRITE` | `monitor.rs:508-512`, `commands.rs:1802-1803` | `source-monitor-controller.ts` + `source-monitor-edit.ts`; exact placement in `upload-store.ts` |
| View | Zoom ladder Fit/10…1600 %, precision zoom shortcuts, playback/paused preview resolution, Composite/RGBA/waveform/split display, rulers, draggable guides, safe margins | `monitor_view.rs:30-32,229-251,312-367,424-541`, `monitor.rs:217-225,258-299` | `source-monitor-model.ts`, `-controls.tsx`, `-guides.tsx`, `-waveform.tsx` |
| Timecode | In/Out-corrected duration readout | `monitor.rs:263-270` | `selectedDurationFrames` in model |

Donor defects deliberately **not** copied: Source Play no-op, Add Marker misrouted to the *sequence*, inert `show_transport` flag, Export Frame stub. Source playback here really calls `element.play()`; markers stay on the source scrub bar.

Architecture notes:
- Files were split (`source-control-panel.tsx` 920 → 133 lines; controller 359 lines, other modules ≤294). `panels-parity.test.ts` was updated to count the whole `source-monitor-*` module set so modularisation cannot be mistaken for a placeholder revert.
- `upload-store.ts` gained `placementMode: "gapFit" | "exact"` and `afterPlacement`; exact mode places at the edit point with or without an explicit lane, and the post-placement hook runs only after the extracted audio companion lands.
- All edits are dispatched through `dispatchEditorCommands` (one typed command path, mirrored to Rust); no direct clip writes from React.

## Verification matrix

| Requirement | Code path | Test | Result |
|---|---|---|---|
| Exact placement at edit point | `upload-store.ts addFileToTimeline` | `tests/source-monitor-edit-contract.test.ts` | PASS 2/2 (exact=2000 ms, gapFit=5000 ms) |
| Frame math, markers, guides, waveform peaks, zoom, resolution | `source-monitor-model.ts` | `tests/source-monitor-model.test.ts` | PASS 11/11 |
| Ripple split/shift planners | `source-monitor-edit.ts` | same test file | PASS (2 cases) |
| Placeholder guard survives modularisation | `source-control-panel.tsx` + modules | `tests/panels-parity.test.ts` | PASS 4/4 |
| Drop contract / pointer drag unchanged | existing paths | targeted TS tests | PASS (46/46 targeted run) |
| Type safety | all changed TS/TSX | `npx tsc --noEmit` | PASS, 0 errors |
| Full editor-ui suite | whole package | `npm test` | 3813 pass / 10 fail / 3823 total; every failure is in unrelated modules (compare-view, creative-look, dispatch authority, effect manifest, frontend conventions, menu adoption, snapshot keyframes, text-native dispatch, agent-x drift) |

Line counts: panel 133, controller 359 (warning band 321–400, already split once into `-actions.ts`), controls 250, guides 294, waveform 269, model 237, edit 91, actions 103, transport 89, scrubber 64, audio 61, input 23.

## Independent audit and remediation

An independent read-only audit found three high-severity defects; all were fixed and re-verified:

1. **Exact placement ignored without target lane** — clip was appended at lane end, so Overwrite never touched overlapping clips. Fixed in `upload-store.ts`; regression test added.
2. **Double-trim of audio/image sources** — upload duration was the trimmed length while the absolute In/Out range was retained, silently shortening the clip. Fixed by keeping full source duration unless extraction produces a new file.
3. **Async race / swallowed failure / re-entrant shortcuts** — fail-closed position check added in `afterPlacement`, native decline reported with `toast.error`, `extracting` gate added to both buttons and keyboard, menu/dialog focus guard added.

Also fixed: Alpha channel matrix now derives greyscale from source alpha; prominent timecode ref now tracks the live playhead; extract-audio/video buttons respect source capability.

## Eight states

| Feature | State |
|---|---|
| Transport, marks, go-to, In/Out loop, frame stepping | Implemented · Unit-tested · Independently audited |
| Insert / Overwrite | Implemented · Unit-tested (planners + placement contract) · Independently audited; **no E2E** |
| Zoom / preview resolution / RGBA / waveform / split | Implemented · Unit-tested (pure maths) · Independently audited |
| Rulers / guides / safe margins | Implemented · Unit-tested (guide helpers) · Independently audited |
| Drop parsing / drag-out payload / extraction buttons | Implemented · Contract-tested (shared contracts) · Independently audited |
| GPUI parity, real browser playback E2E, persisted guide templates, single undo batch for a whole Insert | Deferred / Not implemented |

## Known limitations (honest)

- "Playback/Paused Resolution" uses donor labels but in the browser it changes the **canvas draw resolution**; decoder resolution remains browser-controlled. It is not donor draft decode.
- Ruler/guide positions are media pixels, not donor frame pixels; in split mode the overlay covers the container rather than the letterboxed fitted picture.
- Source markers are panel-local and clear when the source changes; they are not persisted to the project.
- Insert is split → move → shift in separate typed commands, so it can take more than one Ctrl+Z in dev/web mode.
- Native `SPLIT_CLIP` / `MOVE_CLIP` parity is documented as `PARTIAL / WIRING_INCOMPLETE` in `rust/engine/docs/native/COMMAND_PARITY_MATRIX.md`; TS/native identity for ripple Insert is not proven.
- Video audio companion is extracted asynchronously; `afterPlacement` waits for it but a fresh-process recovery test was not run.
- No browser click-driver E2E was run; the historical stress P07 evidence is VOID (see `docs/70_ULTIMATE_STRESS_TEST/10_REPORTS/INVALID_RUN_NOTICE.md`).

No commit was made, per the standing user instruction.
