# TXT-039 — Root cause analysis

Per defect: **proven** = runtime reproduction + source trace agree;
**hypothesis** = source-plausible, runtime isolation incomplete.

## D039-01 Dock wrapping — PROVEN

Canonical state correct; dock container constrains to panel width
(`maxWidth:"100%"`, `caption-preview.tsx:487`) inside a
`flexWrap:"wrap"` row (:521) whose authored-break splitting ignores
render width. First divergence = layout constraint selection.
Fix direction: lay out at caption box width (shared with monitor
resolution), scale-to-fit visually without re-breaking lines.

## D039-02 First-token fallback — PROVEN

`effectiveWords` returns `words` when non-empty, else synthesizes
only the first whitespace token (:139-148). Reproduced:
`HELLO WORLD` + `words=[]` → dock `["HELLO"]`. Reachable whenever a
caption clip carries text without tokens (fresh/manual clips,
imports). Fix: tokenize full text in fallback (reuse
`retokenizeCaptionText` semantics).

## D039-03 Redo — PROVEN broken, cause localized to history layer

Undo reverts (81→80); neither Ctrl+Shift+Z nor Ctrl+Y redoes.
Canonical + persistence behave; divergence is at keyboard/history
dispatch (redo stack not applied or not bound). Engine-level
regression test required to localize further (stack vs shortcut).

## D039-04 Native stale frame — HYPOTHESIS (sync trigger)

Established: storage-seeded edit stuck after reload yet monitor
kept prior frame. Candidate mechanisms, in order:
1. Shell snapshot syncs on dispatch/revision events; raw
   localStorage writes bypass it (most consistent with all data).
2. Scrub dedup skips re-render when (playhead, revision) unchanged
   (`native-preview-scrub.ts:153,219-222`) — revision attached only
   on revision path (:170-183), so a seek after external seed may
   dedup against the pre-seed frame.
UI-edit sync (the user-visible path) was not conclusively isolated
on native due to multi-clip selection ambiguity in TXT-035 — the
deterministic-selection fixture belongs to the correction slice.

## D039-05 Implicit defaults — PROVEN deterministic defaults

Absent keys resolve through per-surface default chains
(`part_01.ts:417,440-443`; dock center fallback :482; factory
writes center/stroke/colors at creation). No phantom italic or
decoration reproduced. Risk is coherence (each surface may default
differently), not randomness. Export/card defaults untested.

## D039-06 Control coupling — SOURCE-PROVEN, runtime hypothesis

Weight-face pick unconditionally writes `fontStyle:"normal"`
(`text-section.tsx:393-395`), clearing toggle-set italic; Format
dual-write (`format-section.tsx:67-76`) is safe only while pressed
state readback is accurate. `Elegant` chip preview/apply mismatch
(:45) is a separate cosmetic inconsistency. Listed as plausible
mechanism for user-reported italic anomalies; not runtime-isolated.

## D039-07 Retokenize normalization — PROVEN (documented heuristic)

Whitespace runs collapse and timings inherit by position
(`caption-text.ts:31-33,107-119`). `details.text` remains exact;
rendered tokens/timings are derived approximations. Acceptable for
generated captions; lossy for hand-authored spacing/timing intent.

## D039-08 Static dock — BY DESIGN

Dock consumes no playhead/animation input (TXT-033 N2). Parity
expectation, not a defect; browser compositor (TXT-041) must not
inherit this limitation.
