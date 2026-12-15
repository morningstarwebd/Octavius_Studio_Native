# TXT-039 — Evidence index

Baseline: identity `1d554e056283` snapshot
`evidence/TXT-039-baseline-identity-1d554e056283.json`; slice
identity `68882d2bf067` at freeze (BUILD_ID `nWT_lcJBA7sdkj8EZ5D5-`).

## Runtime (this slice, browser production build)

| Artifact | SHA-256 (16) | Contents |
|---|---|---|
| `evidence/TXT-039-audit-probe.json` | `65CDC7E3B76251CD` | All steps: seed/live/leak/layout/isolation/undo/anim/persistence |
| `evidence/TXT-039-supplementary.json` | `BA13B8BC68F1B5FD` | Ctrl+Y redo (no-op); words=[] → dock `["HELLO"]` |
| `evidence/TXT-039-A0-baseline.png` | `A732142F44538B31` | Control fixture dock |
| `evidence/TXT-039-A1-live-content.png` | `93CA179E8E1910DA` | After stationary content edit |
| `evidence/TXT-039-A2-live-style.png` | `B78B5FAB2B5153DC` | After size/italic/align |
| `evidence/TXT-039-B-leak-absent.png` | `F0A214FE7CBCF698` | Absent-properties fixture |
| `evidence/TXT-039-C-longline.png` | `6642341621D41FE2` | Long line wrapped ×3 (D039-01) |
| `evidence/TXT-039-D-authored-breaks.png` | `362C2F352FDACC6E` | Authored 2-line break |
| `evidence/TXT-039-E-undo.png` | `EB98E2DE5AC6FE30` | Post-undo state |
| `evidence/TXT-039-F-playing.png` | `A22B3E478BB0B0D1` | Playback sampling frame |

All PNGs 1600×1000. Probe script: Temp `cdp_txt039_audit.mjs`
(+ `cdp039_supp.mjs`); run log Temp `txt039-probe-run.log`.

## Source traces (file:line in deliverables)

`caption-preview.tsx:139-166,482-521,566-588`;
`subtitle-edit-panel.tsx:120-142,151-230`;
`text-section.tsx:45,191-210,393-395,446-476`;
`format-section.tsx:43-76`; `caption-clip-factory.ts:53-84`;
`caption-text.ts:31-139`; `part_01.ts:159,188,417,440-443`;
`native-preview-scrub.ts:153,170-183,219-222`;
`native-preview-revision.ts:9,27`; `word_resolve.rs:1-6` (via TXT-033).

## Carried (identified, not rerun)

TXT-029 B2 browser monitor; TXT-030 native library renders;
TXT-031 export frames; TXT-032B/D stroke pixels; TXT-034 dock
drives; TXT-035 GUI drives + monitor pixels
(`TXT-035-monitor-pixels.json`); TXT-037 card pixels/animation.

## External research

URLs + retrieved passages in `TXT-039_EXTERNAL_RESEARCH.md`
(Azelify, OpenCaptions architecture, MDN WebVTT API; WHATWG print
PDF cited as user-supplied normative reference).
