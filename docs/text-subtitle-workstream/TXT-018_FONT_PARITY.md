# TXT-018 — Font & typography parity report

Evidence: Audit D (source, full chain traced), Audit A §D9, browser dock
computed-style case (Inter/400/Regular, campaign identity). Standing rule:
**name-string equality is never font parity** — no test anywhere asserts
font bytes/outlines.

## D9-A Transport — FAIL (divergent, narrower than matrix-era)
- `fontUrl` never enters TextRenderIR (no field, `types.rs:128-138`; zero
  `fontUrl` reads in rust/export). Export supply is snapshot.ts fonts[]
  rebuilt BY NAME: first-wins registry dedup, extension-only sanitization
  (stale cross-family .ttf not fixed), derived-URL guessing, regular-file
  reuse for expanded Bold labels (only Inter/JetBrains rescued by bundled
  bypass), top-level-clips-only scan, picker stale-url retention,
  template apply never writes fontUrl.
- Native preview reads fontUrl (projection.rs:522-543) but deduped-last by
  (family,ps); TS never writes postScriptName → ps defaults to family string.
- fontFamily overloaded (family/face/PS-name); factory default writes PS
  name "Roboto-Bold" as family.

## D9-B Face/weight — FAIL (divergent)
- Browser: descriptors always 400/normal via loadFonts (no call site passes
  weight/style); boot Regular-only; @fontsource subset only; UA synthesis
  on top of misregistered files.
- Rust: keys inferred from NAME substrings (never file metadata); lookup
  chain exact→family+weight→400→closest (style-blind)→any→Inter.
  Defects: "normal"≠"regular" step-1 miss (HashMap-order face pick);
  oblique dead-end (no slant); semibold-600 shortfall silent;
  ExtraBold→700 inference order bug (adapter + word_box).
- Tiles: 400-only preload; R5 default 700 vs applied 400; @fontsource
  coverage masks this for some families, not Anton/Libre Bodoni.

## D9-C Shaping — FAIL (structural)
Browser shapes (kern/ligatures/bidi/clusters/emoji/per-char fallback).
Rust main path: per-char glyph_id+h_advance, zero kern calls, no GSUB/GPOS,
no bidi, no grapheme handling, .notdef for missing. Only burn_text (vendor
timecode path) kerns — Rust internally inconsistent. No shaping crate in
export workspace (ab_glyph only). Widths/breaks/positions diverge whenever
kerning/ligature/script features occur — even with identical bytes.

## D9-D Tile parity — FAIL
Canvas ctx.font sets true template weight but preloads 400 only (UA
synthesis); DOM tiles same. Face picker writes file-choice without
weight/PS (basic-text) → weight intent lives only in ignored fontUrl.

## Typography-adjacent (non-font) parity notes
- Per-word font maps: TS dock reads wordFontFamilies/Weights/Styles/Sizes;
  Rust layout reads index maps but NOT embedded words[].fontSize/fontFamily
  (IR carries size; layout ignores) — divergence source-proven (Audit B).
- wordWeights caption path: builder reads as_f64 only (keyword strings
  dropped at that hop; rescued by parse_word_data lenient parse).
- letterSpacing: TS passthrough; Rust consumed (per-word expands measured
  width, test pinned). wordSpacing see D6 FAIL.
- Campaign browser: dock Inter 400 Regular computed correctly for seeded
  clip — single-config evidence only; no weight/italic/fallback case run.

## Tests/gaps
All existing font tests assert strings/URLs. Missing: bytes/hash identity,
fontUrl→IR transport (field absent), shaping cases (kern pair, ligature,
bidi RTL, emoji ZWJ, combining mark), expanded-face URL resolution,
non-400 tile rendering. Native font rendering: NOT TESTED (no session).
