# TXT-018 Audit D — Font pipeline end-to-end (source-level, read-only)

Provenance: subagent `ses_d8dacf7eeffe9pB29KZ95i1VhB`. Baseline TXT-011:197-204.

## Manifest (key files)
TS: utils/fonts.ts (loadFonts), data/fonts/bundled.ts, default-font.ts, font-definitions.ts (207), font-imports.ts (@fontsource), app/layout.tsx (next/font), editor.tsx (boot), text-section.tsx (pickers), format-section.tsx (bold/italic), text-properties-panel.tsx:40-46, caption-template-apply.ts:152-198, player/styles/part_01.ts:393-395, preset-gallery-panel.tsx:341-346, caption-preset-picker.tsx:37-96, render/export/snapshot.ts, native-export-adapter/part_01.ts:391-485, layout/editor-storage.ts. Rust: protocol/snapshot.rs (Font{name,post_script_name,url}), text_render_ir types/builder/typography/validation/parity, typography_eval words/builder/word_box, clip_eval/typography.rs:136-164, text_renderer font_store/bundled_fonts/word_run/layout/pipeline, renderer/fonts.rs (download/cache), runtime/job.rs:828-856, octavius-playback projection.rs:498-543, octavius-core fonts.rs. Tests: font-contract.test.ts etc.

## Transport verdicts (proven)
- **fontFamily**: survives as string but overloaded (family / face name / PS name "Roboto-Bold" factory default). Every Rust hop re-derives identity by suffix-stripping (canonical_family_key ×3 crates + TS normalizeFamily snapshot.ts:33-44). String equality proves nothing about loaded file.
- **fontUrl**: **does NOT survive TS→IR→native export.** FontIR has NO url field (types.rs:128-138); builder never reads fontUrl; grep fontUrl in rust/export = 0. Bag key crosses wire verbatim but export consumers ignore it; bytes come only from snapshot.fonts[] rebuilt BY NAME (job.rs:832-839 → build_font_store). Lossy hops: extension-only sanitization (snapshot.ts:412-415, comment claims family check :403-411 false); first-wins registry dedup (:366-375) — clip's picked style file not consulted; regular-file reuse for expanded Bold faces (only 4 .ttf defs, all Regular :65,93,178,205; labeled Bold may point at Regular bytes, rescued only by bundled bypass Inter/JetBrains); derived Google-raw URL guessing unvalidated (:385-388); top-level clips only scan (:287,339); picker stale-url retention (text-section.tsx:278 writes only if font.url, never clears; many local defs have no url); template apply never writes fontUrl (stale inherited). Native preview exception: projection.rs:522-543 reads fontUrl but deduped last by (family,ps) — dropped if pair exists; TS never writes postScriptName so ps=family string.
- **fontWeight**: survives when written (numbers/strings/keywords builder.rs:64-87). Non-writers: family pickers (basic-text style dropdown picks face FILE but writes neither weight nor PS). Adapter injection from name substrings with ORDER BUG bold→700 checked before extrabold→800 (part_01.ts:445-446; same word_box.rs:386-389). Mapper defaults 400 despite validation erroring missing weight.
- **fontStyle**: survives; face-identity override (name contains italic/oblique → Italic even if style normal, builder.rs:172-182).
- **postScriptName**: no TS writer; IR postscript_name None for TS clips.
- **File identity NEVER checked**: load_font trusts label, only ab_glyph parseability; cache key = URL-string hash; tests assert strings only. Mislabelled Regular-as-Bold passes all gates. Name equality ≠ parity (standing rule).

## Assets
Tracked: 12 .ttf (6×2 copies: public/fonts + evaluation/fonts include_bytes): Inter Regular/Medium/SemiBold/Bold/Italic + JetBrainsMono-Regular (~2.35MB/copy). filmcraft-main/assets/fonts untracked different bytes (excluded). out/ 384 woff2 build artifacts.
Browser: @font-face ONLY via @fontsource imports (font-imports.ts, fixed family/weight subset); no hand-written @font-face in src. loadFonts registers 400/normal descriptors always (no call site passes weight/style — 12 sites grep-verified) → Bold file acts regular, UA synthetic bold on top. Boot: Regular-only bundled (editor.tsx:334-339). Catalog URLs remote gstatic etc.
Rust: bundled bypass Inter/JetBrains; else HTTP GET snapshot url (10s/req, 300s store deadline), URL-hash disk cache + ETag. Relative/local urls fail → Inter fallback. WOFF2 fails parse → skip (sanitization exists to prevent).

## Resolution browser vs Rust (both name/descriptor approximations, neither reads file metadata)
Browser: UA matching over fontsource + next/font variable Inter + loadFonts 400-registered faces; synthetic bold/italic by UA.
Rust registration keys INFERRED FROM NAMES (renderer/fonts.rs:37-82). Lookup chain font_store.rs:229-282 exact→family+weight→family+400→closest weight (style-blind)→any→bundled Inter.
DEFECTS: (1) style string mismatch: registration "regular" vs render request "normal" → step1 never matches upright; step2 first same-weight in HashMap order — can paint bundled Inter italic outlines for upright text while measuring regular (order-dependent latent). (2) closest-weight style-blind. (3) Oblique dead-end: parsed/carried, never registered, synth gate tests =="italic" only → upright face no slant. (4) Synthetic bold only ≥700 & face<700 (600 shortfall silent); italic shear 0.30 only literal "italic". (5) Mislabelled file satisfies step1, disables synthesis, parity green.

## Shaping
Browser DOM/Canvas: UA shaping (kern/lig/bidi/clusters/emoji/fallback). Rust main text path: char-by-char glyph_id+h_advance, ZERO .kern( in evaluation/src; no GSUB/GPOS/ligature/bidi/cluster/emoji/per-char fallback (.notdef). Only kern-aware path = vendor burn_text (simple-text/timecode, no-shaping documented) → Rust internally inconsistent. Crates: ab_glyph 0.2 only; cosmic-text in GPUI lock only (UI chrome, zero src refs). Consequence: breaks/widths/positions differ whenever kern/ligature/Arabic/Indic/bidi/emoji present — structural.

## D9 verdicts
- D9-A Transport: FAIL divergent (mechanism narrower than matrix: snapshot rebuild side-channel exists but lossy; IR path dead).
- D9-B Face/weight: FAIL divergent (independent approximations; new normal/regular + oblique + inference-order defects).
- D9-C Shaping: FAIL structural unchanged.
- D9-D Tiles: FAIL divergent; partially masked for @fontsource-covered families (true faces exist in browser); Anton/Libre Bodoni uncovered → 400-only preload + UA synthesis. R5 tile default 700 vs applied 400 confirmed.

## Tests/gaps
Existing assert strings only (font-contract triple equality, face-identity string tests, typography_eval keyword weights, empty-store→Inter pinned). NO bytes/hash/outline identity test; NO fontUrl→IR test (field absent); NO shaping tests; NO expanded-URL resolution test; NO tile non-400 weight test.
