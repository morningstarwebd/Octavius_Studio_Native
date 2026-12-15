# TXT-040 — Defect prioritisation and correction architecture

Investigation only at baseline `68882d2bf067` (ledger 326). Input:
TXT-039 defects D039-01…08. No implementation authorised here;
each slice below needs its own contract + authorisation (TXT-042
campaign, per-slice).

## Shared root causes

| RC | Cause | Defects |
|---|---|---|
| RC-A | Per-surface style/default resolution (×4 implementations: dock `part_01`, cards, Rust `word_resolve`/builder, factory writes) | D039-05, contributes D039-01/08 |
| RC-B | Dock layout at panel width, not render width | D039-01 |
| RC-C | Dual content source (`text` vs `words[]`) with lossy derivation | D039-02, D039-07 |
| RC-D | History layer: redo stack/binding incomplete | D039-03 |
| RC-E | Store→shell sync/revision semantics undefined for external/UI edits | D039-04 |
| RC-F | Control coupling (dual writes across sections) | D039-06 |

D039-08 (static dock) is by-design scope, not a cause to fix.

## Correction slices (dependency-ordered)

### TXT-042 — Shared style/default resolution (RC-A) · foundation
- **Scope:** single TS resolver for absent-key defaults (family,
  weight, style, decoration, spacing, align), mirrored by Rust
  resolver fixtures; factory defaults stay explicit canonical writes.
- **Files (indicative):** `player/styles/part_01.ts` defaults,
  `caption-preview.tsx` overlay sites, `rust/export/.../word_resolve.rs`
  fixture alignment, `caption-clip-factory.ts` (no behaviour change).
- **Red-first tests:** absent-vs-explicit fixture table (039-B
  values) in TS + Rust; existing suites green.
- **Gate:** dock/card computed defaults identical pre/post on
  control fixtures; TXT-034 probe values unchanged.

### TXT-043 — Dock layout at render width (RC-B, after 042)
- **Scope:** shared layout function (rows at caption box width);
  dock scales visually without re-breaking. Authored breaks honoured;
  wrap only at box width.
- **Files:** `caption-preview.tsx` container/row styles,
  shared layout util (new, unit-tested).
- **Red-first:** long-line fixture renders 1 row at box width in
  dock (039-C inverted); authored-break fixture unchanged.
- **Gate:** TXT-039 probe C/D rows pass; TXT-032D dock pixels unchanged.

### TXT-044 — Content derivation fidelity (RC-C, parallel-safe with 043)
- **Scope:** empty-`words[]` fallback tokenizes full text;
  retokenize preserves authored spacing offsets where present.
- **Files:** `caption-preview.tsx:139-148`, `panels/utils/caption-text.ts`.
- **Red-first:** `HELLO WORLD`/`words=[]` renders both tokens;
  double-space fixture preserved in rendered tokens.
- **Gate:** 039 supplementary case passes; TXT-034 content edits unchanged.

### TXT-045 — Redo restoration (RC-D, independent)
- **Scope:** localize redo stack vs binding (engine unit test
  first), wire Ctrl+Shift+Z + Ctrl+Y.
- **Red-first:** engine undo→redo round-trip (size/text/fill);
  browser CDP 039-U2 inverted.
- **Gate:** TXT-039 undo/redo rows pass both bindings.

### TXT-046 — Control write decoupling (RC-F, independent)
- **Scope:** weight picks write weight only; Format toggles write
  single properties; `Elegant` chip preview == apply.
- **Red-first:** face-pick keeps italic; Bold toggle keeps italic;
  chip apply matches preview (unit + CDP).
- **Gate:** 039 live-style rows unchanged.

### TXT-047 — Native sync contract (RC-E, after 042)
- **Scope:** snapshot push on every canonical dispatch; revision
  bump per dispatch; scrub dedup keyed by revision on all paths.
- **Files:** `native-preview-scrub.ts`, `native-preview-revision.ts`,
  driver/router, shell revision mirror.
- **Red-first:** engine/TS unit for revision increments; GUI
  qualification with deterministic-selection B1 fixture (TXT-035
  gap): stationary UI edit → monitor frame updates, pixel-verified.
- **Gate:** TXT-035 monitor leg re-run passes B1 fixture.

### TXT-048 — Export parity fixtures (verification, after 042/043/044)
- **Scope:** extend txt031 probe with 039 fixtures (long-line,
  empty-words, absent-style); frame assertions vs dock/monitor.
- **Gate:** export frames match expected layout/content/style per
  fixture or divergence is filed as new defect (no renderer change
  bundled).

## Sequencing rationale

042 first: every later parity claim depends on one resolver.
043/044 next (user-visible dock correctness, independent of each
other). 045/046 parallel-safe (interaction layer). 047 after 042
(revision semantics need the shared resolver's snapshot identity).
048 last as verification net. Browser compositor implementation
(TXT-041 design) must consume 042+043 outputs — implementing it
before them would bake in a second layout/resolver model.

## Non-goals

No TXT-032B/D reopening, no golden regeneration without explicit
approval, no card-legibility redesign (separate product decision
from TXT-037), no performance optimisation (TXT-038 closed).
