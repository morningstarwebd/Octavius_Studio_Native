# Qualification checklist — Text/Subtitle workstream (manual GUI phase)

Feature scope is **frozen** (TXT-006 freeze record in `ledger.jsonl`).
TXT-001…007 are implemented and source/unit/contract-verified; every slice
remains **open** until its runtime/visual items below are executed in the
running application and recorded. A production build or a green test suite
does **not** close any item here.

## How to run and record

**Build identity first (mandatory).** The frozen tree's identity is recorded
in `BUILD_IDENTITY.md` / `build-identity.json` (identity SHA-256 short id
`c6242f90c6d5`, HEAD `1b45ba323787fa8beaf7aa337e97a1b06266a785`, Next.js
`BUILD_ID=P-SxMa2Pn6E3YRsuHlDu4`, 49 covered files). Before any GUI session:

```
py tools/text-subtitle-qc/text_qc.py verify-build-id   # must print RESULT: PASS
```

On mismatch STOP: the tree moved since freeze — either restore it or raise a
new tracked TXT slice and regenerate identity (`build-id`) explicitly; never
record evidence against a mismatched tree. Every screenshot filename and
every ledger note must quote the short identity, e.g.
`TXT-001-Q1-c6242f90c6d5.png` and `--note "TXT-001-Q1 PASS ... build c6242f90c6d5"`.

Preconditions: fresh build of the frozen tree (`next build` in
`apps/editor-ui`, or the Tauri app), plus a test project containing:
1 text clip; 3 sequential captions from one source (for multi-select and
same-source grouping); 1 caption saved with legacy-shaped details
(`backgroundColor`/`borderWidth`/`boxShadow`/flat `animation` only) for
compatibility checks; captions with power words (for animation previews).

For each item: perform the steps, capture evidence, then record one ledger
entry per item (quote the item ID **and the build short id**):

```
py tools/text-subtitle-qc/text_qc.py record --slice TXT-00X --dimension visual --result pass --note "TXT-00X-Qn PASS build c6242f90c6d5: <observed behaviour>. Evidence: evidence/TXT-00X-Qn-c6242f90c6d5.png"
py tools/text-subtitle-qc/text_qc.py record --slice TXT-00X --dimension runtime --result pass --note "TXT-00X-Qn PASS build c6242f90c6d5: <observed behaviour>"
py tools/text-subtitle-qc/text_qc.py report
```

Screenshots: save under `docs/text-subtitle-workstream/evidence/` named
`TXT-00X-Qn-<build12>.png`; a screenshot must demonstrate the behaviour
(before/after or selection state visible), not merely that a panel exists.
A dimension may be marked `pass` only when **all** its slice items pass; a
single failure keeps the slice open and becomes a new tracked correction
slice (baseline record → fix → gate), never a silent edit and never a
rewrite of the historical ledger. If a correction changes source, the build
identity is regenerated under that slice and all subsequent evidence must
quote the new short id.

Rust gate re-check (TXT-006-Q2) at any time:
`cargo test --manifest-path rust/export/tests/Cargo.toml -p integration-tests --test caption_template_suite_resolves -- --test-threads=1 --nocapture`
must print `Total: 62 | Passed: 62 | Failed: 0` with no `SKIP:` line.

## Items

### TXT-001 — selection semantics (original six)
- Q1 No selection + no active caption: Subtitle tab shows the empty state; no slider/edit can target any caption.
- Q2 One caption selected: edits apply only to that caption (verify a neighbour caption is unchanged).
- Q3 Multiple captions selected: scope banner visible; one edit changes all selected, no unselected caption.
- Q4 Preset gallery multi-select: banner shown; preset applies to selected only.
- Q5 Animation gallery multi-select: banner shown; animation applies to selected only.
- Q6 Text panel multi-select: Presets and Animations broadcast to the same targets as sibling sections (change a preset/animation and confirm every selected text clip changed).

### TXT-002 — property authority & compatibility
- Q1 Legacy-shaped caption (precondition 4 fixture) opens with identical displayed values (background, stroke, shadow).
- Q2 Horizontal-bar background/stroke/shadow edits render identically in player and exported frame.
- Q3 Multi-layer glow+shadow authored in the dock panel survive a horizontal-bar edit to a different effect kind (all layers still present in player/export).
- Q4 Applying any caption preset writes no legacy flat animation/glow/stroke keys (inspect saved project JSON).

### TXT-003 — preview parity
- Q1 Same fixture caption in mini-preview, player and exported frame: box opacity/padding/radius match.
- Q2 Caption glow vs text glow each match export radii/intensity; shadow opacity defaults match.
- Q3 Outline-only clip: outline visible in the player (not dropped).
- Q4 Per-word colour/effects/background: mini-preview matches player per word.

### TXT-004 — preset pipeline
- Q1 Floating caption preset picker lists all 31 templates (not only None).
- Q2 Applying a preset updates gallery highlight, panel controls and player identically; manual per-word styling behaviour on preset apply matches the recorded expectation (preset clears per-word maps).
- Q3 Saved project reopens (fresh app launch) with identical preset look.
- Q4 bodoni-radiance present in gallery with Libre Bodoni/Anton power words as in preview.
- Q5 Observe text-preset pill opacity (pre-existing `boxOpacity: 1` in text-preset-picker) vs caption box 0.8 — record deliberate-or-defect finding; do not fix inside qualification, raise a TXT slice if defect.

### TXT-005 — animation previews
- Q1 Cards play the selected clip's actual words (not "Your text here").
- Q2 Card font/colour/gradient/effects match the clip's resolved style.
- Q3 Duration/stagger/impact sliders visibly change preview timing/motion.

### TXT-006 — Rust golden integration
- Q1 Re-run the nocapture command above: 62 executed, 0 failed, no SKIP.
- Q2 Temporarily rename the spec snapshot: gate fails loudly (exit ≠ 0, panic naming the path); restore and re-run green. (Already proven headlessly in TXT-006; re-confirm in this environment if available.)

### TXT-007 — boxOpacity default correction
- Q1 Enable background from the horizontal bar on a clip with no boxOpacity: box renders at 80% opacity, matching the dock Background panel.
- Q2 Clip with explicit boxOpacity 50% keeps 50% after a horizontal-bar background colour change.
