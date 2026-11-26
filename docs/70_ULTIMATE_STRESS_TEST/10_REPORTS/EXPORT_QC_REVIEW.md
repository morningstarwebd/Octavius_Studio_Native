# Export quality-control review — 2026-11-26

## Standards used

Authoritative source consulted: FFmpeg's own documentation (`ffmpeg.org/ffmpeg.html`,
fetched this session). Relevant guarantees for a deliverable export:

- stream selection must be explicit (`-map`); `-an`/`-vn` must be honored;
- encoding is lossy and deliberate — a deliverable must be checked after muxing;
- a muxer accepts only compatible codec/container pairs and aborts otherwise;
- timing comes from the output frame grid, not the wall clock.

Professional NLE acceptance criteria ( Premiere / Resolve delivery practice ): exact
frame count and duration, correct codec/resolution/fps, intact audio with A/V sync,
verified decodability of the whole file, atomic publication that never destroys the
previous good output, explicit failure events, and no accepted-but-ignored settings.

## Audit results

Two source-level audits were run (backend QC; front-end drift). Concrete gaps found:

### Backend (fixed this session)
1. **No frame-count validation** — a truncated file with a plausible container duration
   could be published. `validate.rs` only checked size, dimensions, one mid-frame and a
   ±1.5 s / ±15 % duration window.
2. **Failed/cancelled export deleted the previous good output** — `export.rs` called
   `cleanup_output(final)` on every error, defeating the backup-swap preservation in
   `validate.rs`.
3. Front-end: stale `exportOutput` could be shown as a new result; `preflighting`/
   `finalizing` stages were unmapped; native save errors were console-only and silently
   fell back to an asset URL that may be outside the webview scope.

Applied fixes (all compile-checked):
- `rust/export/crates/runtime/src/validate.rs` — ffprobe now asks for `codec_name` and
  `nb_frames`; duration must be finite/positive and within `max(2 frames, 1 %)`, and the
  probed frame count must be within 1 frame of the rendered count.
- `rust/export/crates/runtime/src/pipeline.rs` — passes `expected_frames`.
- `apps/desktop/src-tauri/src/commands/export.rs` — no longer deletes the final output on
  failure/cancel.
- `apps/editor-ui/src/features/editor/store/use-download-state.ts` — clears stale output at
  start/error/cancel; maps the new stages.
- `apps/editor-ui/src/features/editor/download-progress-modal.tsx` — completion requires
  the typed `done` stage; native save errors and saved path are shown in the UI.

Verification: `cargo check` clean, `cargo test -p octavius-format` 13/13,
`pnpm --dir apps/editor-ui typecheck:browser` clean, export contract tests 46/46.

## Correction to my earlier "stall" claim

I previously called a 15-minute export "stalled" from a file-existence timeout. That was
wrong. Subscribing to the real `octavius://export-progress` / `octavius://export-done`
events showed the job reached a **terminal `export-done` in about 3 seconds** with an
explicit error:

```
preflight blocked export: [UNSUPPORTED] clip=... operation=effect:color-correction /
film-grain ... Effect 'X' is not supported by the native renderer
```

So the correct status for that run is **failed at preflight**, not "stalled", and the
failure reason is now known. A new event-driven runner
(`tools/export_event_driven.mjs`) subscribes before starting, measures frames/sec from
real progress deltas, and waits for a terminal event instead of an arbitrary timer.

## Open blocker

The 4-hour heavy project contains effects the native renderer's preflight rejects
(`color-correction`, `film-grain`, and likely `vignette`). The preview falls back to CPU
for `vignette`, so the capability claim is inconsistent between preview and export.
Root-cause investigation is in progress. Until it is fixed, the heavy timeline cannot
complete export regardless of duration.

## Feature verification method (required before claiming anything)

Writing features into project JSON proves only that the file parses. To prove a feature
renders, each feature must be on its own clip/layer and the **exported frames** must be
inspected. `tools/verify_frames.mjs` extracts real frames from the exported MP4 and
records ffmpeg `signalstats` YAVG for the whole frame and the top/bottom/center regions
plus per-frame SHA-256. This is the evidence basis for the final feature verdict.
