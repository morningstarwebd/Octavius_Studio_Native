# TXT-041 — Browser compositor architecture revision

Investigation only at baseline `38708190b145` (ledger 333). Revises
TXT-036 (DOM-overlay-first) with TXT-039 defect evidence. This is a
candidate design for separate implementation authorisation, not an
accepted implementation.

## Frozen requirements R1–R12

Carried from TXT-036 (unchanged): **R1** frame clock from TS
transport snapshot; **R2** scene evaluation at time t (active window,
track order); **R3** media decode/composition (blob-capable in
browser); **R4** TS timed word resolution ported from canonical Rust
ladder, fixture-pinned against `caption-template-suite.json`;
**R5** text layout/style at monitor scale via shared resolver;
**R6** presentation lifecycle inside existing surface chrome/states;
**R7** skipped-source honesty badges.

Added by TXT-039:
- **R8 Live-sync/revision (D039-04):** every canonical dispatch bumps
  a project revision; compositor renders `(revision, t)` only — no
  dedup that can strand a stale frame at unchanged playhead.
  Mirrors TXT-047's native contract so browser/native share semantics.
- **R9 Shared layout at render width (D039-01):** compositor and dock
  consume the TXT-043 shared layout function (box width, authored
  breaks); panel-width wrapping must not exist in any surface.
- **R10 Deterministic fixtures (D039-04/TXT-035 lesson):**
  qualification fixtures select clips by ID through the store, never
  by timeline-pixel clicking in multi-clip projects; each fixture
  carries expected canonical + computed + pixel assertions.
- **R11 Origin/environment:** Tauri IPC is origin-bound (dev origin
  `localhost:3000`); compositor must treat non-dev origins as
  `no-shell`-equivalent for native commands while browser-local
  rendering still works. (TXT-035 `[::1]` evidence: gate stayed off.)
- **R12 Font-ready gating:** no layout until `document.fonts` ready
  for the clip's families (Azelify evidence; wrong-font layout is
  the classic wrong-breaks cause).

## Interface contracts (frozen for implementation slice)

- **Driver seam (existing):** `native-preview-driver.ts:100-182`
  router (`config`, `renderFrame(timeMs,w,h)`) — browser impl
  returns resolved layers, never invokes shell.
- **Pure resolution:** `resolveMonitorLayers(clip, tMs, rect,
  fontsReady, revision) -> Layer[]` (text spans with per-word style,
  stroke copies widest-first per TXT-032D, glow/shadow, box) — the
  SAME function dock extraction (TXT-043) produces; no second model.
- **Revision:** store subscription increments revision per dispatch;
  surface re-renders iff `(revision,t)` changed (latest-wins mailbox
  pattern from `webgpu-preview-canvas.tsx:15-19`).
- **Surface states:** existing `PreviewSurfaceState` +
  `browser-live`; `scene.tsx` mounts browser surface iff
  `!isNativeShell()`; shell branch byte-untouched.
- **Ownership:** new `player/browser-preview/{driver,surface,
  timed-word-resolve,media-layer}.tsx|ts`; shared layout/resolver
  extracted first (TXT-042/043) — compositor imports, never forks.

## Phasing (dependencies first)

1. TXT-042 shared resolver + TXT-043 shared layout (prereqs).
2. Phase 1: text-only browser monitor (DOM overlay, R4/R5/R9/R12)
   + revision plumbing (R8).
3. Phase 2: media tracks (R3) + transitions.
4. Phase 3: parity harness vs TXT-031 export + TXT-047 native
   frames using R10 fixtures (incl. 039 long-line/empty-words/
   absent-style cases) with TXT-036 tolerance gates.

## Risks updated by TXT-039

Dock layout extraction is the critical path: building the
compositor before TXT-043 would freeze panel-width wrapping into a
second surface. Native sync (TXT-047) and browser revision (R8)
must share semantics or parity gates will flap. Multi-clip
deterministic selection (R10) is a qualification prerequisite, not
a runtime feature. Origin binding (R11) means packaged-file/static
serving needs an explicit dev-origin decision in the
implementation slice.

## Non-goals

No compositor code in TXT-041; no TXT-032/034/035/037/038 reopening;
card legibility (TXT-037) remains a separate thumbnail-policy
decision, not a compositor concern.
