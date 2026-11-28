# Fresh-Build Desktop E2E Verification — 2026-11-27

**Gate result: NOT EXECUTED. 0 / 30 cases verified.**

This report is a new record. The original `docs/DESKTOP_E2E_VERIFICATION.md`
(stale executable) and the seven-failure baseline
(`docs/BASELINE_TEST_FAILURES.md`) are **unchanged**. No feature, menu, test,
expectation or validation was modified.

## Direct answer to the blocking question

**No — I cannot reliably interact with the actual Octavius desktop window from
this session.** The GUI-input limitation is still present, in two parts:

1. **Window interception.** An unrelated harness window (`WindowsTerminal`, and
   at times `Code` / `brave`) sits over the desktop. `WindowFromPoint` reports
   that window at the application's menu, monitor and media-panel coordinates.
   It remains the hit target even when minimized.
2. **Partial workaround, insufficient.** When I hid those windows *inside a
   single command*, `WindowFromPoint` reported `octavius-tauri-shell` at
   `(551,58)` — so input can physically reach the window. However, the captured
   frame was blank because the frontend never loaded (dev server failure below),
   and spawned processes are reaped between tool calls, so no multi-step
   interaction sequence could be sustained.

**The interactive checklist must be performed by the user** on a machine/session
with reliable GUI input.

## Fresh executable identity (retained, unchanged)

| Item | Value |
|---|---|
| Path | `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe` |
| SHA-256 | `6EA911E47620BD32731AE581C821446E0EBE3B876A00915A9D04A256889AB49B` |
| Timestamp | 2026-11-27 14:46:30 |
| Built from | HEAD `d385868470ac18b81ef3370031ceb7f56824c8ac`, current working tree (`cargo build` exit 0) |

No build work was repeated and no substitute executable was used.

## Launch attempts and environment findings

| Attempt | Procedure | Result | Evidence |
|---|---|---|---|
| 1 | `pnpm --dir apps/editor-ui dev` as a harness background task; warm with `GET /` | Dev server task was terminated by the harness (`parent exited; stopping dev server`), leaving no server; `HTTP 000`. | `fresh-e2e-next-dev.log` |
| 2 | Detached `node scripts/dev-stable.js webpack` via `Start-Process` | Same parent-exit watchdog shutdown. `HTTP 000`. | `fresh-e2e-next-dev2.log` |
| 3 | WMI-created `dev-stable` process | Server stayed alive briefly; first `GET /` returned **HTTP 500**; later died. Shell window opened but rendered blank. | `fresh-e2e-oneshot.log`, `fb-oneshot-click.png` (blank white window) |
| 4 | WMI-created direct `next dev --webpack` after clearing the generated `.next` cache | Never served; all warm attempts `HTTP 000`. | `fresh-e2e-oneshot2.log` |
| 5 | Documented `pnpm dev` inside one self-contained command | `next dev` compiled `/`, then dev-stable logged `parent exited` and shut down; `HTTP 000`. | `fresh-e2e-oneshot3.log`, `oneshot3-dev-out.log` |

Notes:
- The shell itself launched successfully each time it was tried
  (`MainWindowTitle='Octavius Studio'`, process alive), but with no healthy
  frontend it rendered a blank window.
- The `.next` **generated cache** was cleared during attempt 4 in an effort to
  remove a possible cause of the HTTP 500. No source file was removed or edited;
  the cache will regenerate on the next normal `pnpm dev`.
- Native IPC was not re-tested here; the recovery report remains the evidence
  for the fresh executable's IPC health.

## Case results

Common preconditions for every case below: fresh executable running against a
healthy, fully compiled frontend at `http://localhost:3000`, with GUI input
deliverable to the webview. **These preconditions were never satisfied.**

| Test ID | Feature / interaction | Expected | Observed | Result | Evidence |
|---|---|---|---|---|---|
| LAUNCH-01 | Fresh shell + warm dev server | UI rendered | Server unavailable or HTTP 500; blank window | BLOCKED | `fb-oneshot-click.png`, attempt logs |
| NATIVE-01 | Native command round-trip | Commands complete | Not re-run; prior recovery evidence stands | BLOCKED | `docs/NATIVE_RUNTIME_RECOVERY_REPORT.md` |
| IMPORT-01 | Media import | Asset registered | Not attempted — blank UI | BLOCKED | Attempt logs |
| TL-01 | Magnet snapping | Checked state + snapping | No clips / no UI | BLOCKED | Precondition failed |
| TL-02 | Drag clips vs clips/playhead | Snap | No clips | BLOCKED | Precondition failed |
| TL-03 | Clip-edge snapping | Edge snap | No clips | BLOCKED | Precondition failed |
| TL-04 | Apply transition | `APPLY_TRANSITION` + render | No clips | BLOCKED | Precondition failed |
| TL-05 | Undo/redo transition | Consistent state | No transition | BLOCKED | Precondition failed |
| TL-06 | Paste Insert with linked A/V | Downstream shift + copies | No linked clips | BLOCKED | Precondition failed |
| TL-07 | Locked tracks | Explicit refusal | No clips | BLOCKED | Precondition failed |
| TL-08 | Invalid destination tracks | Refusal, no partial mutation | No clips | BLOCKED | Precondition failed |
| PS-01 | Save custom workspace | Snapshot saved | No UI | BLOCKED | Precondition failed |
| PS-02 | Restart + reload workspace | Restored | Depends on PS-01 | BLOCKED | Precondition failed |
| PS-03 | Reset workspace | Restored | Depends on PS-01 | BLOCKED | Precondition failed |
| PS-04 | Delete workspace | Removed | Depends on PS-01 | BLOCKED | Precondition failed |
| SK-01 | Shortcut preset export/import | JSON file in/out | Dialog not reachable | BLOCKED | Precondition failed |
| SK-02 | Malformed JSON preset | Explicit error | Depends on SK-01 | BLOCKED | Precondition failed |
| SK-03 | Conflicting shortcuts | Conflict reported | Depends on SK-01 | BLOCKED | Precondition failed |
| PM-01 | Create/filter Search Bin | Filters assets | No assets / no UI | BLOCKED | Precondition failed |
| PM-02 | Sort by metadata | Deterministic order | No assets | BLOCKED | Precondition failed |
| PM-03 | Metadata in list/grid | Toggle changes rows | No assets | BLOCKED | Precondition failed |
| PM-04 | Dock focus/maximize/restore/hide | Lifecycle works | No UI | BLOCKED | Precondition failed |
| IC-01 | EDL export | File downloaded | No clips / no UI | BLOCKED | Precondition failed |
| IC-02 | FCPXML export | File downloaded | No clips / no UI | BLOCKED | Precondition failed |
| IC-03 | Open in external editor | Files load | Depends on IC-01/02 | BLOCKED | Precondition failed |
| IC-04 | Verify positions/durations/refs | Semantics preserved | Depends on IC-01/02 | BLOCKED | Precondition failed |
| CR-01 | Undo/redo across operations | Consistent clips/keyframes | No operations possible | BLOCKED | Precondition failed |
| CR-02 | Transition rendering + export frames | Rendered frames | No clips | BLOCKED | Precondition failed |
| CR-03 | External interchange comparison | Structure matches | No files | BLOCKED | Precondition failed |
| GUI-01 | Deliver mouse input to shell | Click opens menu | Hit-test reached shell, but UI blank | BLOCKED | `fb-oneshot-click.png` |

### Counts

| Result | Count |
|---|---|
| PASS | 0 |
| FAIL | 0 |
| BLOCKED | 30 |
| **Total** | **30** |

## Reliability risks identified

- The harness cannot sustain a dev server across tool calls: the `dev-stable`
  watchdog shuts down when its launching parent exits.
- GUI input is intercepted by an overlay window; the workaround only works
  inside a single command and only when the frontend is healthy.
- No evidence in this run contradicts the recovery report's IPC findings; no
  evidence in this run supports any capability being E2E-verified.

## Recommended next step

Have an operator run the 30-case checklist on the fresh executable above:
1. Start `pnpm --dir apps/editor-ui dev` in a terminal that stays open and wait
   for `GET / 200` after compilation.
2. Launch `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe`.
3. Execute the checklist in `docs/FEATURE_CAPABILITY_REGISTRY.md` §6 with real
   clicks, recording state mutations, persisted files and screenshots.

Record the operator's results in a new report rather than editing this one or
the original E2E report. No capability row has been upgraded to `E2E-tested`.

**STOP — no remediation or feature work was started.**
