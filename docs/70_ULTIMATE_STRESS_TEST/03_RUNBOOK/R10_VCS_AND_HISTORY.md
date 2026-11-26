# R10 — Source control / VCS / history

**Phase:** P8. **Critical gate:** read `VCS_ENABLED` first.

## Gate

`apps/editor-ui/src/features/editor/bridge/native-vcs-client.ts:29`:
`const VCS_ENABLED = false;` ⇒ `invokeVcs()` returns null (`:31-39`), `getCurrentState()`
null ⇒ navbar `{vcsState && (…)}` block (`navbar.tsx:467`) never renders
`Save Version` / `History`. **Do not flip this flag during the stress test.** Record it
as evidence and mark VCS UI rows `Blocked` if hidden. If the flag is true in the build
under test, proceed with the full workflow below.

## Reachable UI even when disabled

- Navbar: branch pill, version pill `vN`, `Saved`/`Unsaved`,
  `title="Unsaved changes in timeline"`, `title="All changes saved to version control"`
  (`navbar.tsx:84-151,465-560`).
- Ctrl+S handler grabs `canvas[data-scope-source="gpu"]` or first canvas for a JPEG
  thumbnail, then calls `octavius_vcs_save_version` (`:113-141`).
- Save notices `Save is unavailable outside the desktop app.` / `Open is unavailable outside the desktop app.` (`:180,214`).

## Full workflow (if reachable)

- `HistoryWorkspaceModal` tabs `history|branches|compare|milestones`
  (`history/history-workspace-modal.tsx:67`), native data from
  `getCurrentState/getGraph/listVersions` (`:107-118`), event `octavius-vcs-changed` (`:142`).
- Version search `Search by version name, message, or commit ID...`,
  `Showing N of M versions`, `Current`, diff tags `+N clips/-N clips/~N edited/N tracks`
  (`history-versions-tab.tsx:79-175`); export action `nativeVcsClient.historicalExport` (`:49-60`).
- Dialogs: create-branch, combine, save-version, history-compare-tab, history-graph-tab,
  recovery-dialog (`aria-label="Close dialog"`), historical-preview banner hooks
  `data-historical-preview-banner`, `data-historical-preview-version`,
  `data-historical-preview-exit`.
- Commands: `octavius_vcs_*` (`native-vcs-client.ts:250-469`).

## Candidate-project rule (mandatory)

1. Clone active project → candidate.
2. Apply the stress edit to the candidate only.
3. Validate candidate (relationship closure + adapter validation).
4. Publish only on success; discard candidate on failure.
5. Assert active project byte-identical when validation fails.

Record `CK4` after publish, `CK5` after crash (R12), `CK6` after fresh-process reopen.

## Negative tests specific to VCS

- Conflicting concurrent edits → explicit conflict, never default "ours".
- Invalid temporal value / duplicate identity → typed error, publication blocked.
- Interrupted save (kill runtime) → no partial valid state published.

## Evidence

`steps/P08-VCS-*.json`, `snapshots/CK4..CK6/`, `captures/P08-*.png`,
`logs/08_runtime.both.log`, `logs/08_tauri.both.log`.
