# TXT-039 — External research (validated against Octavius source)

Retrieved via local Firecrawl MCP (`firecrawl_scrape`) during TXT-039;
search endpoint unavailable in this deployment (cloud-flag error), so
the three user-supplied URLs were scraped directly (MDN substituted
for the full WHATWG print PDF, same normative area).

## 1. Azelify — Text and animated captions in a browser video editor

URL: https://azelify.com/blog/browser-video-editor/text-and-captions-in-a-browser-video-editor

Key passages (paraphrased with short quotes):
- Canvas `fillText` draws one line and cannot wrap/shape/animate per
  word; browsers' HTML/CSS layout already handles fonts, wrapping
  (Unicode line-break algorithm UAX #14), emoji and effects — draw
  text in DOM and snapshot for export.
- The two steps that most often go wrong: **fonts must be ready
  before layout** (wrong font → wrong line breaks) and **layout at
  the wrong width wraps at the wrong places**.
- Caption pipeline: track (words with start/end) → load fonts →
  lay out (line breaks, widths) → seek to time t (same state every
  time) → snapshot → composite.

**Validation vs Octavius:** Directly corroborates D039-01's
mechanism (dock lays out at panel width ≠ render width) and the
TXT-036 DOM-overlay-first recommendation (CSS layout reuse). Seek
determinism ("same state every time") matches our correctness
contract. Octavius dock already uses DOM/CSS; defect is width
source, not engine choice.

## 2. OpenCaptions — Architecture

URL: https://docs.opencaptions.app/project/architecture/

Key passages:
- One Rust **engine** draws captions for both preview and render
  ("POST /render"; preview drawn by the engine in the browser).
- Render cache key hashes *everything that decides output*,
  including a **render revision** bumped with any drawing change,
  guarded by a golden-frame test — "a cached file is never from an
  older drawing than the preview".
- Autosave via PATCH on every edit; words edited on the preview,
  captions retimed on the timeline, nothing else mutates transcript.

**Validation vs Octavius:** Supports D039-04's framing (preview/
export must share one evaluation + revision discipline; Octavius
native path mirrors this, dock/browser does not yet). The render-
revision idea maps to our native revision dedup
(`native-preview-scrub.ts`) — where Octavius diverges is that the
dock has no revision concept and the shell snapshot sync trigger is
the suspect seam. Not copied; used as parity-design evidence.

## 3. WebVTT / HTML text-track rendering

URLs: user-supplied
https://html.spec.whatwg.org/print.pdf (p.1469 anchor); retrieved
MDN summary: https://developer.mozilla.org/en-US/docs/Web/API/WebVTT_API

Key points (MDN): cues are time-aligned units with per-cue settings
(region, position, alignment, size); rendering attaches to the media
element timeline; `::cue` styling is per-element. The HTML spec's
cue-rendering rules (stepwise cue box layout, alignment and line
positioning against the video viewport) are the normative reference
for how a browser compositor should place timed text.

**Validation vs Octavius:** Supports TXT-036 R5/R6 (monitor-scale
layout is a spec'd function of viewport + cue settings, not panel
metrics) and TXT-041's requirement that any browser compositor
implement deterministic cue placement from canonical state — the
same function dock/monitor/export should share.

## Conclusions carried into roadmap

1. Layout must happen at render width with fonts ready (D039-01 fix
   direction; font-loading check belongs in TXT-041 gates).
2. One evaluation engine (or fixture-proven equivalents) for
   preview+export, with revision discipline (D039-04).
3. Timed-text placement is a deterministic function of
   (state, t, viewport) — the correctness contract in TXT-039 terms.
