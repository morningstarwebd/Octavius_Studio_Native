# TXT-027 — Migration semantics decision specification (no implementation)

Four decisions formalised from fresh source evidence. **Nothing below is
implemented.** Approval record at the end distinguishes user-stated
defaults from PENDING rulings — no decision is marked RULED without an
explicit user ruling in-session.

---

## D1 — Fractional stroke width (`width < 1`): historical base

**Evidence (fresh reads this slice)**
- The fraction convention exists in exactly ONE place:
  `caption-template-apply.ts:99-101` `strokePxOf(w) = w<1 ? w * template.typography.fontSize : w`,
  applied to template stroke/outline layers+singles (:110,117,135,142).
  Comment: "When width < 1, treat as fraction of font size (e.g. 0.05 * 120 = 6px)".
  Pinned by test (0.04 → 4px at template fontSize 100).
- Rust has NO fraction logic: stroke widths read raw px
  (`builder.rs:488,681` keys; `width ?? 1` defaults). TS clip readers
  (resolver/clip-compat) also treat canonical layer width as px.
  The fraction semantics are therefore **template-authoring-side only**,
  converted once at apply time. Canonical saved layers are px by construction.
- Header shorthand (`stroke:{width:0.06}`) was authored in the template
  era's vocabulary alongside a fixed generation fontSize of 32
  (`header.tsx` fontInfo, still constant today). No clip-side reader ever
  interpreted the shorthand.

**Competing interpretations**
1. **Current-fontSize rule**: at migration, `width<1 → width × clip.fontSize (current)`.
   Matches the convention's form with the only base available at migration.
   Exact for clips whose fontSize was never edited (all untouched F1 clips: 32).
   Wrong by the edit ratio for fontSize-edited clips (unknowable generation base).
2. **Generation-base recovery**: header clips only (constant 32 + `generatedCaptionFor`
   metadata). Fragile special-casing; no general rule for other sources. Rejected as general mechanism.
3. **Preserve-as-is (px verbatim)**: `0.06 → 0.06px`. Matches TXT-020 writer output
   and Rust raw reading; contradicts the only documented intent evidence
   (template convention + 0.06 is a nonsensical px stroke choice).
4. **Unified <1 rule (shorthand AND canonical layers)**: also converts
   TXT-020-era canonical `0.06` layers. Consistent outcome for identical
   authored intent across eras; risks panel-authored sub-1px canonical
   widths (panel min not yet verified — implementation slice must check).

**Compatibility consequences**
- (1)/(4): F1/TXT-020 clips gain a visible ~1.92px stroke where preview
  today shows legacy 2px (F1, via borderWidth mask) or nothing (TXT-020 clips).
  Export gains the same. FontSize-edited F1 clips: stroke scales with edits (arguably desired fraction behaviour).
- (3): stroke remains invisible forever on migrated clips; simplest, semantics-free.

**Recommendation:** Option 1 scoped to shorthand-sourced widths, extended to
canonical widths <1 ONLY if implementation-time check proves the panel
cannot author sub-1px canonical widths intentionally. **Status: PENDING USER RULING**
(user stated current-fontSize rule requires explicit approval — not yet given).

## D2 — Per-word glow `radius` interpretation

**Evidence**
- No writer emits radius-keyed per-word glow: `wordGlows` writers are the
  subtitle panel (`subtitle-edit-panel.tsx:314-323,462-469` via
  per-word-effects canonical layers) and template activeTypography expansion —
  all canonical `{color,blur,…}`. Grep: zero `radius` handling in
  `per-word-effects.ts`.
- Both readers ignore `radius`: TS normalize/resolve uses `blur ?? 18`;
  Rust `words.rs:304-307` reads `blur` only (`unwrap_or(18.0)`), clamped 14.
- Established current behaviour for a hypothetical `{radius}` per-word glow:
  blur 18 (clamped) on both surfaces — consistent today.

**Options:** (a) preserve unchanged (readers keep ignoring radius);
(b) map radius→blur at migration (changes rendering 18→authored radius-clamped
on speculation about intent that no writer evidence supports).
**Recommendation: (a) PRESERVE.** Matches user's stated default.
**Status: USER-STATED DEFAULT = preserve; awaiting explicit confirmation.**

## D3 — D13 both-present (legacy borderWidth + canonical layers)

**Evidence**
- Both-present arises ordinarily: EffectsSection stroke writes touch only
  `effects.stroke` (part_02.tsx:108-117) and NEVER neutralise
  `borderWidth` (grep: zero hits in effects-section). Any F2 factory clip
  edited in the dock panel becomes both-present.
- Readers today diverge: TS preview/resolver = canonical only (legacy
  else-if); Rust export = canonical layers **plus** D13-appended legacy
  stroke (`builder.rs:676-695`, unconditional when width>0) — export
  strokes render thicker/darker than preview for such clips.
- Canonical writers (template-apply, clip-compat TXT-019, text-preset)
  neutralise legacy on patch — established pattern that both-present is
  transitional, not intended steady state.

**Options**
1. **Neutralise at migration** (borderWidth→0, borderColor→transparent when
   canonical stroke exists): export aligns to preview. Export pixels change
   for both-present clips (single stroke instead of double) — behaviour
   change, direction = preview-faithful.
2. **Preserve both**: divergence preserved forever (preview≠export stroke).
3. **Fold legacy into canonical layer**: invented composition semantics. Rejected.
**Recommendation:** Option 1 (neutralise) — it completes the canonical-writer
pattern those writers already apply, and preview is the user-visible reference.
**Conflict to resolve:** user's stated in-session default was preserve-until-proven;
investigator recommendation is neutralise. **Status: PENDING explicit user ruling**
(investigator recommendation ≠ user default — ruling required).

## D4 — TXT-020 canonical stroke writer (0.06px vs fraction)

**Evidence**
- `auto-caption-effects.ts` (TXT-020) emits canonical layer `width: 0.06`.
  Canonical layer widths are px everywhere downstream (resolver
  WebkitTextStroke px; Rust dilation width/2 px). New auto-captions since
  TXT-020 therefore render ~invisible stroke on every surface.
- At GENERATION time the base is unambiguous: header fontSize is a code
  constant (32). Template convention conversion at write time is exact:
  0.06 × 32 = 1.92px. No ambiguity exists at write time — only in retrospect.
- Pre-TXT-020 F1 saves masked this via legacy borderWidth 2 (visible in
  both renderers); TXT-020 neutralised legacy, exposing the 0.06px.

**Options**
1. **Fix writer**: emit `width: 1.92` (0.06×32) in `autoCaptionEffectsDetails`
   (or compute from the same fontSize constant the header uses). New clips
   correct; TXT-020-era saves handled by D1 ruling (canonical <1 rule).
2. **Keep 0.06px**: invisible stroke by (presumed) accident, codified.
3. **Author 2px**: matches old legacy visual but invents intent (2 was a
   separate field's value, possibly unrelated to the 0.06 shorthand).
**Recommendation:** Option 1. **Status: PENDING USER RULING.**

---

## Approval record (explicit — nothing below is implemented)

Rulings recorded from user decisions message (post-TXT-027 close):
D1 APPROVED current-fontSize at migration (documented as compatibility
interpretation, not historical recovery); D2 APPROVED preserve unchanged;
D3 APPROVED neutralise legacy D13 carrier when canonical stroke present
(user revised conservative default: both-present arises from ordinary panel
edits on factory clips; neutralisation makes migrated result
preview-faithful; safeguards: canonical authoritative, neutralise only
identified carrier, preserve unrelated/unknown fields, test
canonical-only/legacy-only/both-present independently, idempotence,
established canonical-writer sentinel pattern — no invented sentinel);
D4 APPROVED generation-time conversion 0.06×32=1.92px in writer
(TXT-020-era saved clips NOT silently rewritten beyond D1 migration rule).

| # | Decision | Investigator recommendation | User ruling | Status |
|---|---|---|---|---|
| D1 | Fractional stroke base | Current-fontSize rule for shorthand widths (extend to canonical <1 only if panel-min check passes) | **APPROVED: current fontSize at migration; documented as compatibility interpretation** | **RULED** |
| D2 | Per-word glow radius | Preserve unchanged | **APPROVED: preserve unchanged** | **RULED** |
| D3 | D13 both-present | Neutralise at migration (preview-faithful) | **APPROVED: neutralise identified legacy carrier when canonical stroke present (safeguards above)** | **RULED** |
| D4 | TXT-020 writer | Fix writer to generation-time px conversion (1.92 @32) | **APPROVED: generation-time conversion in writer** | **RULED** |

Implementation (TXT-028) remains NOT authorised as of the rulings message
("implementation awaiting authorisation"); requires separate explicit
authorisation phrase. Identity/ledger at rulings: `0e7171ecb4da` / 196.

## TXT-028 implementation test plan (sized to recommendations; re-size after rulings)
Red-first, per format (fixtures = saved-shape details JSON):
1. F1 glow radius→blur layer; resolver + IR stacks equal Rust-legacy expectation (TXT-017 fixtures).
2. F1 stroke ≥1 px layer + neutralisers; <1 per D1 ruling (multi-fontSize cases incl. edited-fontSize clip).
3. F1 blur{amount}→details.blur; effects.blur removed; unknown sibling keys preserved.
4. F2 factory/transcribe shapes → canonical stroke layer; both-present case per D3 ruling (preview==export evaluation values).
5. F3 legacy glow → layer with plain-domain intensity/spread normalisation pin (TXT-017 F-G1/F-G2 domains); caption-domain unchanged.
6. F4 boxShadow → glyph layer (opacity default pin).
7. F5 per-word forms: canonicalisation round-trip identity for already-canonical; single-object/array forms render-equal pre/post.
8. D2 pin: per-word `{radius}` glow unchanged (blur-default behaviour preserved) — asserts NO mapping.
9. Writer pins: factory/transcribe/header outputs canonical (header width per D4 ruling); TXT-020-era canonical <1 handling per D1 ruling.
10. Global invariants: unknown-field sentinel preservation, layer order + per-layer enabled preservation, idempotence (migrate∘migrate=migrate), reopen→save→reopen semantic identity, golden 62/62 + certification untouched.

**STOP: implementation (TXT-028) requires explicit rulings on D1/D3/D4
(and confirmation of D2 default) plus separate implementation authorisation.**
