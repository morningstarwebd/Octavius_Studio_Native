# Caption Import Integration (SRT / WebVTT)

Status: implemented and engine-verified. Runtime UI acceptance and native
save/reopen remain outstanding (see "Open" below).

## Pipeline

```
file text
  └─ caption-file-import.ts      SRT/VTT → cue records (+ warnings)
      └─ caption-import-adapter.ts   cues → caption specs (absolute ms)
          └─ caption-import-command.ts  specs → one EditorCommand batch
              └─ dispatchEditorCommands  existing facade (one transaction)
                  └─ engine + native reducer
```

No parallel caption store and no second command system: import reuses the
subtitle track, `addTrack`/`addClip`, the caption clip contract
(`caption-clip-factory.ts`, shared with auto-caption) and the dispatch facade.
The whole import is one batch: one undo removes every imported caption and a
track created by the import.

## Timing policy

- Authored timing is preserved: `gapMs` defaults to `0` and `minDurationMs`
  defaults to `1` (generated captions use a 20 ms gap and 120 ms minimum).
  A 50 ms authored cue stays 50 ms.
- Only genuine overlaps are resolved, by the existing timeline resolver:
  the earlier cue is trimmed when it can keep its minimum duration, otherwise
  the later cue is shifted forward. The later cue's authored start is kept
  whenever trimming is possible.
- Word timings are proportionally distributed inside each caption and marked
  `wordTimingSource: "synthetic"` in both the spec and the clip details. They
  are never presented as speech-aligned timings.

## WebVTT policy

- `WEBVTT` header, `NOTE`/`STYLE`/`REGION` blocks are skipped.
- Cue ids and settings (`align:start line:90%`) are preserved per cue.
- Markup (`<i>`, `<c>`, …) is kept as literal text and the import dialog warns
  that styling markup is not interpreted. Nothing is silently discarded.
- Adjacent VTT cues without a blank separator remain merged: arbitrary cue ids
  give no reliable boundary. SRT recovers such files at the numeric index.

## SRT export round trip

The real writer is `connector/src/writers/srt-writer.ts`, reached through
`@octavius/connector` (the same entry the interchange adapter uses). A real
defect was found by the round-trip test: `formatSrtTime` rounded the
millisecond field independently, producing invalid 4-digit milliseconds
(`82 999.666 ms → 00:01:22,1000`). Fixed by rounding to whole milliseconds once
and decomposing with carry (`connector/src/utils/time.ts`, `dist` rebuilt).
The production build compiles the connector first, so the fix is in the real
build path.

There is no VTT writer in the connector, so VTT export compatibility is N/A;
VTT is import-only.

## Verification ledger (executed)

| Check | Result |
| --- | --- |
| Caption suites (includes import/acceptance/round-trip) | 142/142 pass |
| Connector writer suite | 39/39 pass |
| Dispatch facade contract | 27/27 pass |
| `npm run typecheck` | clean |
| `npm run build` (connector tsc + next build) | passed; 21 routes generated (one unrelated Turbopack NFT warning in `next.config.ts` / `caption-backend/route.ts`) |

Acceptance fixtures: `tests/fixtures/caption-import/acceptance.srt` (multiline,
unicode, 50 ms cue, overlap) and `acceptance.vtt` (NOTE, cue id/settings,
markup, multiline).

## Open

- Runtime UI acceptance (file picker, dialog, preview) and native
  save/close/reopen: requires the running desktop app.
- VTT styling markup interpretation: future enhancement.
- VTT adjacent-cue recovery without a blank separator: documented limitation.
