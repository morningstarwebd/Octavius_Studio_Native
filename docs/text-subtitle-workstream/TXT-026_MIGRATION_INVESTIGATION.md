# TXT-026 — Saved-shorthand migration investigation (no implementation)

Stages 1–5 executed in recorded order. No source/fixture/golden changes.
Identity frozen `0c413a0ca840` (contracts-only diff from `7c38792dc336`).

## Stage 1 — Inventory: legacy shorthand formats present today
| # | Format | Shape | Writers (live unless noted) | Found in |
|---|---|---|---|---|
| F1 | Header shorthand | `effects.glow{radius,color,intensity}`, `effects.stroke{width,color}`, `effects.blur{amount}` + legacy `borderWidth/borderColor` | header.tsx pre-TXT-020 (historical saves only) | TXT-020 characterization fixture; no committed fixture uses it |
| F2 | Factory legacy stroke | `borderWidth:2, borderColor:#000` only, no `effects` | **still live**: caption-clip-factory.ts:76-77; ai/utils/transcribe.ts:201-202 | every factory/transcribe-generated caption |
| F3 | Legacy top-level glow | `details.glow{enabled,color,blur/intensity/spread/opacity}` or `{radius}` | pre-consolidation saves; no live writer found | TXT-017 legacy branches; Rust legacy slot |
| F4 | Legacy boxShadow | `details.boxShadow{x,y,blur,color}` (glyph shadow legacy carrier) | pre-consolidation saves | resolver/Rust legacy slots |
| F5 | Per-word legacy forms | `wordGlows/wordShadows/wordStrokes/wordOutlines` as array \| `{layers}` \| single-object | historical panel writes | per-word-effects.ts 3-form normalize; words.rs first_layer_obj |
| F6 | Legacy animation keys | `animation`/`animationDuration` scalars | pre-TXT-002 saves; certification caption clip uses them | Rust template path + canonical projection read them |
| F7 | Template-side shorthand | template `effects.glow{radius}`, `stroke{width<1}` | caption-templates.ts corpus (authoring-side, converted at apply) | NOT a saved-project format — listed to prevent confusion |

## Stage 2 — Consumer map (silent-ignore vs fallback vs canonical)
- **F1 under `effects.*`**: TS resolver — glow silent-ignore (no `enabled` gate pass; no top-level glow) → **glow lost**; stroke: `effects.stroke.enabled` falsy → else-if legacy `borderWidth` (2px masked). Dock: layers-based → glow/stroke shorthand ignored (container falls back via resolver legacy). clip-compat `readStroke`: fx-object-present branch → **width 0/black displayed** (diverges from resolver's legacy 2px!) and bar edits synth-replace the kind (authors' shorthand values lost). EffectsSection: `.layers ?? []` → empty display. Rust IR: kind gate (missing `enabled` ⇒ none) → glow/stroke lost; D13 append paints legacy 2px stroke in export only. **Preview≠export≠bar for F1 clips today.**
- **F2**: resolver legacy else-if paints stroke; clip-compat legacy fallback reads it; Rust legacy slot + D13 append paint it; dock via resolver. Consistent-ish (px semantics everywhere).
- **F3 top-level glow**: TS legacy branch reads `blur` ONLY (radius ignored → default 18); Rust legacy slot reads `radius` BEFORE `blur` (builder.rs:549). **TS/Rust divergence for radius-keyed legacy glow.**
- **F4 boxShadow**: TS legacy shadow branch (no opacity fold); Rust legacy shadow slot via effect_entry (opacity ??1). Aligned.
- **F5 per-word**: TS normalize accepts all 3 forms; Rust first_layer_obj accepts object-or-array (first eligible). Glow radius key ignored both sides (blur ??18).
- **F6**: Rust template path + canonical projection read legacy keys; TS dock ignores animations entirely (known).

## Stage 3 — Ambiguity verdicts (schema/consumer evidence only)
| Mapping | Verdict | Evidence |
|---|---|---|
| glow `radius` → layer `blur` | **ESTABLISHED** | template-apply `blur: l.radius ?? 18` (:78) + `g.radius ?? 18` (:87), pinned test radius22→blur22; Rust legacy slot radius-first (builder.rs:549) |
| stroke `width ≥ 1` → px layer width | **ESTABLISHED** | template-apply strokePxOf px branch (:99-101); canonical layers store px everywhere |
| stroke `width < 1` → fraction × fontSize | **ESTABLISHED convention, AMBIGUOUS BASE for saved clips** | strokePxOf template-side uses template fontSize (fixed). Saved clips: generation-time fontSize unknowable after edits; current fontSize is only available base. Header F1 width 0.06 @32px → 1.92px under current-base rule. **STOP item: base choice needs user decision.** |
| `blur{amount}` → `details.blur` | **ESTABLISHED carrier** | template-apply:229-231 writes details.blur from template.effects.blur.amount; live readers: only dead calculateContainerStyles → visual effect nil today, data preserved either way |
| legacy glow single → canonical layer | **ESTABLISHED with domain caveat** | TXT-017 aligned defaults (intensity??1, spread??0, opacity??1); plain-domain legacy ignores intensity/spread in both renderers pre-migration — converting verbatim would ACTIVATE them in plain canonical path. Migration must zero intensity→1/spread→0 for plain-domain legacy glow or keep legacy form there |
| legacy boxShadow → glyph shadow layer | **ESTABLISHED** | both legacy branches; opacity default 1 both sides |
| borderWidth/Color → stroke layer + neutralise | **ESTABLISHED mapping; behaviour-change class** | px semantics unanimous; BUT neutralising removes Rust D13 append stacking for clips carrying BOTH canonical layers and legacy>0 (export pixels change there — preview was already canonical-only) |
| per-word legacy forms → canonical arrays | **ESTABLISHED (optional)** | readers already normalize; migration harmless but unnecessary for readability |
| per-word glow `{radius}` | **NO WRITER EVIDENCE — treat as unproven** | no writer found; both readers ignore radius (blur??18). Mapping radius→blur would change rendering from 18-default; cannot establish intent |
| legacy animation keys | **ESTABLISHED readers; migration optional** | Rust template + canonical projection consume; TS dock ignores regardless |

**Entanglement flagged (not fixed here):** TXT-020's writer emits canonical
stroke `width:0.06` RAW (px) for new auto-captions, while the established
template convention reads <1 widths as fractions (→1.92px @32). Post-TXT-020
clips and migrated pre-TXT-020 clips would differ semantically at the same
authored number. Any migration slice must decide the writer-side convention
first (separate decision, likely writer fix to strokePxOf-style conversion
at generation with fontSize 32 fixed there — unambiguous at write time).

## Stage 4 — Strategy comparison
| Criterion | Load-time migration (editor-storage) | Explicit project upgrade (versioned command) | Compatibility resolver (normalize at every reader) |
|---|---|---|---|
| Unknown fields | Safe IF merge-into-effects (never replace whole object); risky if wholesale | Safest (reviewable diff per project) | Safest (bytes untouched) |
| Layer order/enabled | Preserved by construction if per-kind merge | Preserved | Preserved (read-only) |
| Visual equivalence | TS+export both canonical downstream ✓ | Only after user invokes; pre-upgrade export still divergent | Must be implemented identically in TS AND Rust readers — drift-prone (N5/N6 lesson: duplicated tables) |
| Round-trip | Idempotent if detection = canonical-shape check; re-save writes canonical (one-way) | Same, consented | Perfect (no rewrite) |
| Coverage | All downstream consumers via persistence boundary ✓ (snapshot deep-copies migrated details) | Same once invoked | Every consumer incl. future ones must normalize — perpetual tax |
| Live legacy writers (F2) | Converted on next load forever (writers keep producing) — pairing migration with writer fixes recommended | Same | Readers handle forever |
**Recommendation:** load-time migration with per-kind MERGE semantics +
canonical-shape detection (idempotent), paired with separate writer fixes
(factory/transcribe → canonical; header stroke-fraction decision). Resolver
approach rejected (duplication drift). Explicit upgrade rejected as sole
mechanism (broken-until-invoked), acceptable as fallback/manual trigger.

## Stage 5 — Migration matrix + red-first test plan (for implementation slice)
| Format | Verdict | Required red-first tests |
|---|---|---|
| F1 glow{ radius} | MIGRATE radius→blur layer | saved-shape fixture → migrated canonical; resolver+IR glow stack equal pre-migration Rust-legacy expectation |
| F1 stroke{width≥1} | MIGRATE px layer + neutralise legacy | layer preserved; export==preview stroke |
| F1 stroke{width<1} | **STOP — base decision required** (current-fontSize rule proposed) | pin chosen base; document fontSize-edited clips |
| F1 blur{amount} | MIGRATE → details.blur | value preserved; effects.blur removed |
| F2 borderWidth-only | MIGRATE → stroke layer + neutralise | factory/transcribe shapes; D13 stacking case both-present |
| F3 legacy glow | MIGRATE with plain-domain intensity/spread normalisation | caption vs plain domain pins (TXT-017 fixtures) |
| F4 boxShadow | MIGRATE → glyph layer | opacity default pin |
| F5 per-word forms | OPTIONAL canonicalise | round-trip identity on already-canonical |
| F6 legacy animation | OPTIONAL (readers established) | template path still animates post-migration |
| per-word glow{radius} | PRESERVE AS-IS (unproven) | no-change pin |
Global: unknown-field preservation (sentinel keys survive), idempotence (migrate∘migrate = migrate), layer order/enabled preservation, reopen→save→reopen semantic identity, golden/certification untouched.

**STOP items:** stroke-fraction base choice; plain-domain legacy-glow
intensity/spread handling approval; D13 both-present neutralisation
behaviour change approval. Implementation requires separate authorisation.
