# TXT-039 — Pipeline trace (first-divergence analysis)

Canonical pipeline: **interaction → canonical props → state/subscriptions
→ persistence → evaluation/animation → layout/fonts → renderer →
pixels/export**. Dock and native monitor consume the same canonical
clip `details` through different evaluation paths.

## Dock (TS) path

1. **Interaction.** Text Box `onChange` fires `onPropertyChange` three
   times (`text-section.tsx:207-209`, non-atomic) → retokenize
   (`caption-text.ts:59-139`). Format/Size/Fill controls dispatch
   single keys via `updateProp` (`subtitle-edit-panel.tsx:151+`) with
   per-word routing when words are selected (:196-198).
2. **Canonical state.** Engine store `details` (text, words,
   lineBreaks, per-word maps). Verified correct in all live-edit
   rows — first divergence is **never** at canonical write for
   content/size/italic/align (storage polled matches drives).
3. **Persistence.** Autosave to `acs_project_v1`; external seeds race
   autosave (attempt-1 failures throughout TXT-029/034/035/039 —
   harness-relevant, retry pattern proven). Reload read-back exact.
4. **Evaluation (dock).** `CaptionPreview`: `effectiveWords =
   words.length ? words : [firstToken(text)]` (`caption-preview.tsx:139-148`
   → **D039-02 divergence: word derivation**); row split only by
   `details.lineBreaks` (:150-166); container
   `maxWidth:100%` + row `flexWrap:wrap` (:487,:521 → **D039-01
   divergence: layout constraint**); per-word style from
   `calculateTextStyles` defaults (`part_01.ts:417,440-443`) overlaid
   by per-word overrides (`caption-preview.tsx:566-588`).
5. **Renderer.** DOM/CSS in panel; static (no playhead input) —
   animation state intentionally absent (D039-08).

## Native monitor path

1. Edits dispatch in TS store → shell sync via native events/revision
   mirror (`native-preview-revision.ts:9,27` subscribes to shell
   `project-changed` revisions; scrub dedup by (playhead, revision,
   size) `native-preview-scrub.ts:153,170-183,219-222`).
2. Shell `evaluate_scene` (`scene/projection.rs:686`) → ner-evaluation
   (timed ladder `word_resolve.rs`) → ner-renderer pixels → ORPV2/PNG
   events → WebGPU canvas.
3. **First divergence (D039-04, hypothesis):** between canonical
   store and shell snapshot — external localStorage seeds do not
   trigger the sync/revision path a UI dispatch does; dedup may then
   also skip re-render at unchanged (playhead, revision). UI-edit
   sync on native remains not conclusively isolated (TXT-035
   selection ambiguity in multi-clip project).

## Cards path

Animations gallery reuses dock resolution at tile scale
(`animation-preview-style.ts`, TXT-032D copies). Divergence is
scale-only (TXT-037): same evaluation, subpixel widths.

## Export path

Rust `run_export_job` consumes a snapshot built from canonical
project state (TXT-031). Not re-run for 039 fixtures: first
divergence for export is **untested** — dock/layout defects
(D039-01/02) may or may not reproduce in Rust layout (different
widths/word derivation); roadmap C8 extends fixtures.

## Summary of divergence points

| Defect | Stage | Canonical correct? |
|---|---|---|
| D039-01 wrap | Layout (dock width) | yes |
| D039-02 first-token | Word derivation (dock) | yes (text exact, words empty) |
| D039-03 redo | History/keyboard | n/a (redo never applied) |
| D039-04 stale monitor | Store→shell sync/revision | yes in storage |
| D039-05 defaults | Resolver defaults (per-surface) | absent ≠ rendered |
| D039-06 interference | Control write coupling | n/a |
| D039-07 normalization | Retokenize | text exact, words normalized |
