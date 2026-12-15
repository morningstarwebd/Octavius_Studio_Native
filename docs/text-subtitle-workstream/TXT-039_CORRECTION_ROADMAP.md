# TXT-039 — Correction roadmap (input to TXT-040)

Dependency-ordered candidates. Each becomes an isolated,
red-first implementation slice with its own contract — none is
authorised by TXT-039.

## C5 — Shared style/default resolution (foundation, first)

One resolver for absent-key defaults used by dock, cards, browser
compositor, and mirrored in Rust evaluation; factory-created
defaults remain explicit canonical writes. Unblocks C1/C8 parity.
Tests: fixture table (absent vs explicit for style/weight/decor/
align/family) across TS resolver + Rust word_resolve.

## C1 — Dock layout at render width (depends C5)

CaptionPreview lays out rows at caption box width (shared layout
fn with monitor), scaling to panel without re-breaking; authored
breaks and wrap decisions identical across surfaces. Tests:
long-line fixture (1 row at box width), authored-break fixture,
final TXT-034/032D dock probes unchanged.

## C2 — Empty-words content fallback (independent, quick)

Fallback tokenizes full `details.text` (all tokens) instead of
first token. Tests: `HELLO WORLD`/`words=[]` dock fixture +
unit test for derivation.

## C7 — Retokenize fidelity (with C2)

Preserve token offsets/spacing where authored; timing inheritance
only for appended words. Tests: double-space and mid-insert
fixtures (storage words + dock render + highlight timing).

## C3 — Redo restoration (independent)

Localize redo stack vs binding (engine unit test first), wire
Ctrl+Shift+Z and Ctrl+Y. Tests: undo→redo round-trip at engine and
browser levels for size/text/fill edits.

## C6 — Control write decoupling (independent)

Weight picks write only weight; style writes only style; preset
chip preview must match apply (`Elegant`). Tests: face-pick keeps
italic; Bold toggle keeps italic; chip preview==apply.

## C4 — Native sync contract (depends C5; TXT-041 fixture method)

Project snapshot pushed to shell on every canonical dispatch;
revision bumped per dispatch; scrub dedup keys include revision
from all paths. Qualification: deterministic-selection B1 fixture
(TXT-035 gap) — UI edit at stationary playhead, monitor frame
updates without playhead move, pixel-verified.

## C8 — Export parity fixtures (verification, with C1/C2/C4)

Extend txt031 export probe with 039 fixtures (long-line, empty
words, absent-style) at 640×360; frame assertions vs dock/monitor
expectations. No renderer change unless fixtures prove divergence.

## Sequencing

C5 → C1 → C2/C7 → C3/C6 → C4 → C8 (each separately contracted).
TXT-040 prioritises/confirms this order; TXT-041 revises the
browser compositor design against C1/C4/C5 contracts (shared
layout/resolver, revision-driven live updates, deterministic
selection fixtures).
