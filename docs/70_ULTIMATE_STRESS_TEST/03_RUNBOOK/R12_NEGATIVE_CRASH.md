# R12 — Negative tests, real process crashes, recovery

**Phase:** P8/P9 boundary. Repo rule §10 requires real process termination, not simulated errors.

## Negative inputs

| Test | Input | Expected |
|---|---|---|
| N1 | invalid temporal value (negative duration / zero timebase) | typed error, publication blocked |
| N2 | duplicate clip id / duplicate adapter id | explicit conflict, no silent overwrite |
| N3 | missing media reference (delete M47 after import) | error on readback, original project untouched |
| N4 | conflicting concurrent edits from two branches | explicit conflict, never default "ours" |
| N5 | truncated media (`media/corrupt/M47_truncated.mp4`) | probe failure surfaced, no crash |
| N6 | malformed project JSON | fail closed, no default substitution |
| N7 | interrupted publish (kill runtime mid-save) | no partial valid state |

For each: record request, exact error string, project hash before/after, screenshot.

## Real crash tests

1. **Renderer/webview kill**: record PID from `Get-CimInstance Win32_Process`, apply an
   unsaved edit, kill only that PID with `Stop-Process -Id <pid> -Force`, capture time and
   last log offset. Relaunch in a **fresh process**. Verify project hash, track count,
   clip count, effect count against CK4/CK5/CK6.
2. **Native runtime kill during render/export**: kill only the runtime PID, observe UI
   error surfacing (must not become "Saved"), verify no partial output published.
3. **Tauri shell kill**: kill shell PID mid-edit, reopen, verify autosave state and
   candidate-project rule.

Do **not** claim power-loss safety. Record explicitly: "process crash tested; power loss not tested".

## Recovery assertions

- Active project unchanged when candidate validation fails (byte-for-byte).
- No silent repair/prune of invalid entities.
- Errors surface in UI with native text, not swallowed into "Saved".
- Fresh-process reopen shows the same canonical project hash as the last valid publish.

## Stop conditions

If a kill threatens the machine or another user's process, stop immediately (charter §7).
Record PID, command line, and reason for every kill.

## Evidence

`steps/P08-CRASH-*.json`, `steps/P08-NEG-*.json`, `snapshots/CK5/`, `snapshots/CK6/`,
`logs/12_crash_timeline.log`, `captures/P12-*.png`.
