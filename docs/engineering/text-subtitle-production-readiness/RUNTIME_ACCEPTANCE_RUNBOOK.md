# Runtime Acceptance Runbook — Caption Import (SRT / WebVTT)

Status: handoff. The code, engine-level path and production build are
verified. This runbook is the remaining acceptance pass, which requires the
running desktop app.

## Record with the result

- App build identity: branch, commit (`b4c943ded` at handoff), build command
  (`npm run build`), and desktop bundle identity.
- Test project identity: a NEW disposable project. Never run this pass against
  a real user project.
- Date, operator, OS.

## Preconditions

- Desktop production build installed.
- `tests/fixtures/caption-import/acceptance.srt` and `acceptance.vtt`
  available on disk.
- Empty timeline (or a disposable project).

## Steps and expected results

### 1. SRT import

Click **Import Subtitles**, choose `acceptance.srt`.

Expected preview: `SRT · 5 captions`, span `00:00:01 → 00:00:09`,
no warnings, note that word timings are derived.

After **Import**, the subtitle track contains 5 captions:

| # | from | to | text |
|---|---|---|---|
| 1 | 1000 | 3200 | Welcome to Octavius Studio. |
| 2 | 3400 | 5000 | This line spans / two rows. (two lines) |
| 3 | 5100 | 5150 | Blink. (must stay 50 ms) |
| 4 | 6000 | 8000 | Café déjà vu — “quoted”, naïve façade. (trimmed from 8500) |
| 5 | 8000 | 9000 | Overlapping cue keeps its authored start. |

Check: no caption overlaps another; caption 5 starts at 8000, not later.

### 2. VTT import

Import `acceptance.vtt`.

Expected preview: `VTT · 2 captions`, one warning: markup tags are kept as
literal text.

Expected captions:

| # | from | to | text |
|---|---|---|---|
| 1 | 1000 | 3000 | First VTT caption. |
| 2 | 3500 | 5500 | Second <i>styled</i> caption / with two lines. |

The `<i>` tag must be visible as literal text, not silently removed.

### 3. Undo / redo

- One undo removes the entire VTT import (both captions).
- Redo restores both, with word details intact (open the caption panel; words
  and timing markers present).
- Repeat for the SRT import.

### 4. Save / close / reopen

Save the project, close the app, reopen the project.
Expected: both imports persist; caption count, timings, track assignment,
word details and `wordTimingSource` marker are unchanged.

### 5. Preview

Play across 1–9 s. Expected: captions appear at their imported times; word
highlighting advances inside each caption (derived word timings).

### 6. Export and compare

Export the project through the connector package, take `captions.srt`, and
re-import it.

Expected: same caption count, same start/end times and same text as the
captions in the timeline (this comparison is already verified at engine level
in `caption-import-acceptance.test.ts`).

## Failure handling

Record the failing step, the observed vs expected values, a screenshot, and
whether the failure is in the picker, dialog, dispatch, persistence, preview or
export. Do not patch the writer to make a comparison pass; fix the component
responsible for the demonstrated incompatibility.

## Out of scope for this pass

- WebVTT styling markup interpretation (future enhancement).
- VTT adjacent-cue recovery without a blank separator (documented limitation).
- Any change to G2 / transaction files.
