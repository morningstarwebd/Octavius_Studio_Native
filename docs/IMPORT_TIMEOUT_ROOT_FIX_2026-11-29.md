# `octavius_import_media` 60 s timeout — root fix (2026-11-29)

## Symptom

```
Native command "octavius_import_media" timed out after 60000ms
(the shell may have reloaded mid-call).
```

This string is produced by the **frontend** hang guard in
`apps/editor-ui/src/features/editor/bridge/native-invoke.ts:44,67-90` — a
`Promise.race` with a 60,000 ms timer. Rust never returned an error; the bridge
stopped waiting. `native-media-client.ts:172-173` calls the import with the
default timeout (compare `pickMedia` at `:163-166`, which passes `timeoutMs: 0`).

## Why the delay was 60 s

The importer itself is fast (copy + SHA-256 + ffprobe, typically well under a
second). The stall comes from the global media slot in
`apps/desktop/src-tauri/src/commands/media.rs`:

- `AppState::import_slot` (`state/core.rs:125`) serialises file import, blob
  ingest finish, thumbnail extraction and audio extraction.
- All four commands called `import_slot.lock()` with **no deadline**. One
  stalled holder parked every later import until the frontend guard fired.
  This exact incident is already recorded in
  `docs/70_ULTIMATE_STRESS_TEST/10_REPORTS/INTEGRATED_UI_VERIFICATION.md:47-48`.
- ffprobe (`octavius-media/src/media_probe.rs::FFPROBE_TIMEOUT`) and thumbnails
  (`media_thumb.rs::THUMBNAIL_TIMEOUT`) were already bounded at 10 s.
  **Audio extraction was the only child waited on with a bare `.status()`**
  (`media.rs:857` before the fix): a stalled ffmpeg held the slot forever.
- The frontend timeout does not cancel the Rust job, so a timed-out import kept
  running and holding the slot — one timeout could cause the next one.

A second, unrelated path can produce the same message: a Next.js/Webpack hot
reload (or the preview OOM abort fixed in
`docs/PREVIEW_DECODE_OOM_FIX_2026-11-29.md`) kills the Tauri callback id, so
`invoke()` never settles. No lock change can prevent that; it is a dev-reload
artifact.

## Fix (`apps/desktop/src-tauri/src/commands/media.rs`)

1. `lock_media_slot(state, budget)` replaces all four unbounded `lock()` calls.
   It polls `try_lock` and returns a typed `"media busy: ..."` error after
   `MEDIA_SLOT_WAIT = 45 s` — before the bridge's 60 s guard. No project
   mutation has happened at that point, so the failure is closed.
2. `wait_child_bounded(...)` replaces `Command::status()` in
   `octavius_extract_audio` with a wall-clock deadline
   (`AUDIO_EXTRACT_TIMEOUT = 30 s`). It drains stderr on a helper thread,
   kills and reaps the child on deadline/cancellation, and the caller deletes
   the partial WAV before returning the error — no partial asset registration.
3. The existing `import_cancel` flag is now checked *during* the ffmpeg wait,
   not only at stage boundaries.

No timeout value in the frontend was changed.

## Verification

- `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml -p octavius-tauri-shell -j 1`: 0 errors (pre-existing warnings only).
- `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml -p octavius-tauri-shell --lib media_budget_tests -j 1`: 2 passed, 0 failed.
  - `media_slot_wait_is_bounded_and_reusable`: held slot fails with a typed error within its budget and is reusable after release.
  - `bounded_child_wait_kills_a_stalled_process`: a real 20 s child is killed and reaped in ~164 ms at a 150 ms budget.
- No GUI click-driver reproduction was run; runtime confirmation still needs a live editor session.

## Remaining limitations / what you will see now

- A genuinely enormous source whose copy/hash alone exceeds 60 s can still hit
  the bridge guard; that work is bounded by cancellation, not a wall clock.
- If another media job is really running past 45 s, the import now returns
  `media busy: ...` immediately instead of hanging for 60 s. Retry after the
  active job finishes.
- Editing editor source while importing in dev can still invalidate the Tauri
  callback; avoid hot reloads during an import. The 60 s message is generic and
  cannot by itself distinguish this from a real stall. Check the terminal for
  `[media-debug] import row ...` — if it appears, Rust finished and the
  callback was lost; if not, the import was still running/queued.

Status: Implemented · Unit-tested · Contract-tested (targeted) · Not E2E-tested · No commit made.
