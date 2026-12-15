# TXT-015 — D4 Padding Audit and Canonical Definition

Audit slice only: **no runtime padding behaviour was changed.** This
document identifies the quantities actually in play, who writes/reads them,
where they diverge on the current corpus, and defines the single canonical
representation to be implemented by a later, separately authorised slice.

## 1. Three quantities, one coordinate space

All padding values are **design-space px** (clip space, the same units as
`fontSize`): TS previews scale them visually (dock `fitScale`, card tile
scaling, export raster scale) but the stored quantity is identical.
Divergences below are therefore *value/precedence* divergences, not
unit/coordinate conversions.

| Quantity | Meaning | Keys |
|---|---|---|
| **A — clip container box padding** (per-axis) | Inset between a caption/text clip's background box edge and its glyphs; also the box the renderer paints | authored as template `layout.containerPaddingX/Y`; edited/applied as `boxPaddingX/Y` |
| **B — legacy scalar padding** | Pre-box-model single-value padding; survives only as the head of Rust fallback chains | `details.padding` (no current writer) |
| **C — per-word pill padding** (per-axis) | Inset inside an individual word's background pill (`wordBackgrounds[i]`) | `wordBackgrounds[i].boxPaddingX/Y` |

A and C are different quantities (whole-caption box vs per-word pill) and
must not be merged. B is a legacy scalar alias of A's X axis.

## 2. Ownership: writers

| Writer | A (container) | A (box) | C (per-word) | Evidence |
|---|---|---|---|---|
| Template definitions (`caption-templates.ts`) | `layout.containerPaddingX/Y` authored (5/31 templates) | — | — | `data/caption-templates.ts:278,442,494,603,829` |
| Apply builder (`caption-template-apply.ts:258-282`) | **writes both**: `containerPadding* = layout ?? 0` **and** `boxPadding* = layout ?? 16/8` | ✓ | clears word overrides | duplication originates here |
| Background section UI (`background-section/part_02.tsx:46-47,245-257,432-433`) | never | edits `boxPaddingX/Y`, defaults/reset 16/8 | in word-selected mode the subtitle panel routes the same property names to `wordBackgrounds` (`subtitle-edit-panel.tsx:178-179,258-259`) — reset there writes **16/8**, not C's 8/4 fallback | scope depends on word selection |
| Export adapter (`native-export-adapter/part_01.ts:414-417`) | never | injects `boxPaddingX/Y = 16/8` into snapshots when box on and keys missing | never | masks missing-A defaults on the export path only |
| AI tools schemas (`ai/tools/*`) | never | optional `boxPaddingX/Y` passthrough | — | `text-tools.ts:81`, `caption-tools.ts:106` |
| Caption factory | neither (resolver defaults apply) | neither | — | `caption-clip-factory.ts` (no padding keys) |

## 3. Ownership: readers/resolvers

| Resolver | Chain for A | Default when absent | Location |
|---|---|---|---|
| TS player (`calculateTextStyles`) + dock `CaptionPreview` + shared box style | `boxPaddingX/Y` only — **container and scalar never read** | 16/8 (both caption and plain) | `player/styles/part_01.ts:294-295,357`; `caption-preview.tsx:229-230`; `render/shared/caption-box-style.ts:171` |
| Rust renderer (ii) `resolve_word_box` — layout positions + painted box | per-word `boxPadding` → clip `containerPaddingX/Y` → path default | caption (16,8); **plain (16,16)**; per-word (8,4) for C | `typography_eval/word_box.rs:266-292` |
| Rust IR gap scalar (i) → `TypographyStyle.padding` | `padding → containerPaddingX → containerPaddingY → boxPaddingX → boxPaddingY → snake_case → 0` | 0 | `text_render_ir/builder.rs:589-601`; `text_render_ir/typography.rs:82` |
| Rust IR `BoxIR.padding_x/y` | `boxPaddingX/Y` only (`Option`) | absent (validation warns/errors on missing when box enabled, `validation.rs:39`) | `builder.rs:352-353` |
| Canonical typography (iv) → golden `canonicalTypography.padding` | `padding → containerPaddingX → containerPaddingY → 0` (**no box**) | 0 | `canonical.rs:500-503` |
| Canonical word box (iii) → golden `words[].padding` | `wo.padding → boxPaddingX → boxPaddingY → padding → containerPaddingX/Y → 0` (clip-level box leaks into word scalar; per-word `boxPadding` itself unread) | 0 | `word_resolve.rs:753-759` |

TS per-word C: dock `wbg.boxPaddingY ?? 4 / boxPaddingX ?? 8`
(`caption-preview.tsx:591`) — agrees with Rust (ii) per-word defaults (8,4).

## 4. Corpus quantification (31 templates, 62 goldens)

Simulating every resolver over `specs/canonical-text-schema/caption-template-suite.json`
(all 31 applied templates carry container+box, none carry scalar `padding`):

- **26/31 default templates**: container (0,0), box (16,8). TS and Rust-(ii)
  agree on (16,8) → painted box and layout are *already consistent*.
  IR scalar (i) and canonical typography (iv) resolve **0** (explicit
  `containerPaddingX=0` shadows box); canonical word (iii) resolves 16.
- **5/31 explicit templates** (22/12, 22/14, 20/12, 24/12, 32/18):
  container == box. TS/(ii) agree per-axis; all scalars resolve containerX
  (Y is unrepresentable in scalar fields).
- Golden fields observed: `canonicalTypography.padding` = 0.0 ×52 samples,
  explicit-X ×10; `words[].padding` = 16.0 ×156 words, explicit-X ×30.
  Layout positions in goldens come from (ii), so they already use (16,8).

**Root cause classification:** duplicated representation at apply-write
(container `??0` written explicitly alongside box `??16/8`), compounded by
precedence divergence (i)/(iv) container-first chains that let the written
`0` shadow the real box values, plus one stale default (Rust-(ii) plain
(16,16) vs TS (16,8), currently masked on export by adapter injection).
Not a scaling/coordinate problem; not a TS-vs-Rust painted-box problem on
the applied corpus (both already box-first).

## 5. Shape × resolver matrix (current behaviour)

Characterized by `apps/editor-ui/tests/padding-canonical.test.ts` (9 tests,
all passing at audit time) and Rust `txt015_*` tests in
`text_render_ir/tests.rs` (scalar/BoxIR per shape):

| Shape | TS player/dock | Rust (ii) renderer | IR scalar (i) | Canon. typo (iv) | Canon. word (iii) |
|---|---|---|---|---|---|
| Applied default (cont 0/0, box 16/8) | 16/8 | 16/8 | **0** | **0** | 16 |
| Applied explicit (cont=box=22/12) | 22/12 | 22/12 | 22 | 22 | 22 |
| Box-only (20/9) | 20/9 | 20/9 | 20 | **0** | 20 |
| Container-only (22/12) | **16/8 (ignored)** | 22/12 | 22 | 22 | 22 |
| Scalar-only (`padding:24`) | **16/8 (ignored)** | 16/8 (default) | 24 | 24 | 24 |
| Neither | 16/8 | caption 16/8; **plain 16/16** | 0 | 0 | 0 |

C (per-word) current: TS dock and Rust-(ii) agree on defaults (8,4) and on
explicit `wordBackgrounds[i].boxPaddingX/Y`; (iii) ignores per-word
`boxPadding` and falls back to clip-level boxPaddingX (quantity leak A→C in
the canonical word scalar), and the Background-section reset in word mode
writes 16/8 (A defaults) instead of C's 8/4.

## 6. Canonical definition (proposed for the implementation slice)

**Quantity A canonical keys: `boxPaddingX` / `boxPaddingY`.** Rationale:
they are the only keys TS reads, the only keys the editing UI writes, the
keys the export adapter guarantees, and Rust-(ii)'s first choice — i.e.
already the de-facto single source for painted/layout behaviour.
`layout.containerPaddingX/Y` remains the *template-authoring* input name
only. Compatibility rules:

1. **Per-axis resolution (all surfaces, one chain):**
   X: `boxPaddingX ?? containerPaddingX ?? padding ?? 16`;
   Y: `boxPaddingY ?? containerPaddingY ?? 8`.
   `padding` (B) is honoured as an X-axis legacy hint only when box and
   container are both absent.
   Defaults (16,8) for caption **and** plain text (fixes Rust-(ii) plain
   (16,16); export behaviour is unchanged because the adapter already
   injects 16/8 into snapshots).
2. **Apply builder:** stop writing `containerPaddingX/Y` into applied
   clips; write only `boxPaddingX/Y = layout.containerPaddingX/Y ?? 16/8`.
   (Templates keep authoring container names; the spec details therefore
   lose the container keys — spec regeneration belongs to the
   implementation slice's golden sequence.)
3. **Scalar fields (i)/(iv)/(iii)** become derived views of resolved A:
   `scalar = resolved padX` (chain in rule 1), so (i) ≡ (iv) ≡ (iii) for
   clip-level values by construction. Golden impact: `typography.padding`
   0→16 on 52 samples (26 default templates ×2); `words[].padding`
   unchanged on the corpus (already boxX-first, no per-word overrides);
   layout positions unchanged ((ii) already box-first for captions).
   Regenerate goldens via the TXT-006 sequence in that slice; do not
   regenerate here.
4. **Existing projects:** container-only legacy clips resolve via rule 1's
   container fallback on *every* surface (TS gains the fallback — its
   preview changes 16/8→container values, aligning preview with the
   already-correct export). Box-only and applied shapes are unchanged on
   TS/(ii). Scalar-only legacy clips keep scalar=X on (i)/(iv)/(iii) and
   gain it as X hint on TS/(ii) instead of the 16 default.
5. **Quantity C:** canonical keys `wordBackgrounds[i].boxPaddingX/Y`,
   defaults (8,4) everywhere (already TS/(ii)); (iii) must read per-word
   `boxPadding` before any clip-level fallback; Background-section reset
   in word-selected mode writes 8/4. No clip-level (A) value may leak
   into C's scalar except through the documented clip-scalar fallback
   when a word has no box entry at all.
6. **Adapter:** unchanged (already guarantees explicit box 16/8 on
   snapshots; rule 1 makes its defaults canonical rather than compensatory).

## 7. Implementation scope for the next slice (not done here)

TS: apply builder (stop container writes), player/dock fallback chain
(rule 1), Background reset word-mode defaults. Rust: (i) scalar chain,
(iv) chain + box fallbacks, (ii) plain default (16,8) + stale comment,
(iii) per-word reading. Tests: flip the characterization expectations that
encode divergence (container-only TS, scalar-only TS/(ii), IR scalar on
applied-default/container-only shapes, plain default), golden regeneration
+ gate, identity + ledger. Glow (TXT-014) and fonts (D9) untouched.

## 8. Explicitly not decided here

Whether scalar `padding` fields should eventually be removed from the
canonical schema (they are derived views under rule 3; removal would be a
schema change outside D4's no-new-IR constraint). Whether plain-text
default (16,16) was ever intentional (no live reader distinguishes it
post-adapter; treated as stale).
