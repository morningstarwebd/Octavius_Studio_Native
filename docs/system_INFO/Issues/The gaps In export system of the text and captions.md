# The gaps In export system of the text and captions

# Q1 — Is there something in the editor panels that is NOT registered in the native runtime?

**Yes.** The canonical registry is `native-export-runtime/crates/evaluation/src/feature_registry.rs:20-106` (`FEATURES`, 86 entries). Cross-checked against every key the panels write:

| Editor key (written by) | Registered? | Native behavior |
|---|---|---|
| `fontUrl` — `text-section.tsx:325`, caption paths, presets | **NO** | Ignored (fonts travel via `snapshot.fonts`, `job.rs:673`) — but it would fail `validate_caption_details` if that were wired |
| `animDurationMs` — `animations-section.tsx:71`, `animation-gallery-panel.tsx` | **NO** | Read anyway (`animation_eval.rs:381`) — consumed but unregistered |
| `impactIntensity`, `motionVariability` | **NO** | Read (`animation_eval.rs:391,395`) — consumed but unregistered |
| `animatedWordIndices` | **NO** | Read (`animation_eval.rs:386`) — consumed but unregistered |
| `brightness`, `contrast`, `saturation` (container filters, `styles.ts:346`) | **NO** (`blur`/`backdropBlur` are) | Silently dropped at export |

**The bigger structural problem:** `validate_caption_details` (feature_registry.rs:170) — the validator designed to fail exports on unmapped keys — is **never called in the export pipeline**. Only a unit test invokes it; the pipeline only logs coverage (`export_diag.rs:412`). So every registry violation is silent. This is the single biggest "missing piece" in the pipeline.

---

# Q2 — What can break export / make it not match preview?

Ranked by impact, with file:line:

### 1. Spacing written as strings, Rust accepts only numbers (HIGH — most likely your bug)
The Spacing section writes:
- `letterSpacing` → `` `${v}px` `` (`spacing-section.tsx:49`), `wordSpacing` → `"Npx"` (`:59`), `lineHeight` → `String(v)` (`:69`)
- Templates do the same (`caption-template-apply.ts:60-61`)

TS evaluator tolerates it: `parseFloat(String(...))` (`caption-word-evaluator.ts:810`). The TS registry even declares `type: "number|string"` (`caption-feature-registry.ts:54`).

Rust does not: `get_f64` = `as_f64()` only (`text_render_ir.rs:276-278`) → a `"5.5px"` string returns `None` → NaN → **spacing silently reverts to default**. Preview shows the spacing, export doesn't. `fontWeight` alone has a string-parse fallback (`text_render_ir.rs:498`) — spacing has none. And `validate_typography` (`validate.rs:427-434`) checks `v.is_number()` first, so strings slip past validation too.

### 2. `textGradient.enabled: false` still renders a gradient (HIGH)
- Editor keeps the object after toggling off: `{enabled: false, colorA, colorB, ...}` (`colors-section.tsx:183`); preview gates on `gradient?.enabled` (`styles.ts:325-328`).
- `resolve_fill` (`text_render_ir.rs:340-358`) only checks colorA/colorB presence — **never reads `enabled`** → a disabled gradient is exported anyway.
- `type: "radial"` is also ignored: `ir_to_typography_style` hardcodes `kind: "linear"` (`text_render_ir.rs:713`).

### 3. Clip-level `effects.outline` is not exported at all (HIGH)
- Preview renders `effects.outline.layers` as a transparent-fill stroke wrapper (`styles.ts:265-275`, `caption-word-renderer.tsx:635`).
- `build_text_render_ir` reads `effects.stroke/glow/shadow` layer arrays (`text_render_ir.rs:588-634`) — **no outline branch**. Registry maps `wordOutlines`→stroke (per-word only). Clip-level outline simply vanishes.

### 4. Glow `intensity` + `spread` dropped; per-layer `opacity` dropped (MED-HIGH)
Editor glow layers: `{color, blur, intensity, spread, opacity}`; preview multiplies `blur * intensity`. Rust glow layers read only `opacity→amount, blur→radius` (`text_render_ir.rs:608-615`) — intensity/spread lost → glow visibly weaker. Shadow/stroke layers also don't apply per-layer opacity (`applyOpacityToColor` has no Rust equivalent in the layer path).

### 5. `wordBehavior` break-layout parameters unimplemented (MED)
`read_word_behavior` (`word_resolve.rs:133-149`) reads only `mode`, `activeWordColor`, `inactiveWordOpacity`. `compute_caption_lines` handles `layoutMode: "break"` + `is_power` (`typography_eval.rs:1255-1262`), but **`breakMode: splash/centre`, `isolatePower`, `balance`, `breakRowScale` appear nowhere in the Rust tree** (verified by graft grep — 0 hits). The "small / BIG / small" splash layout exports as a straight break.

### 6. Legacy text-clip animations → static export (MED)
Panel gallery (12 keys) is fully mapped (`animation_eval.rs:135-173`). But `player/animated/text-animated-types/*` ships 14-in/12-loop/11-out presets (domino-dreams, beatiful-question, sound-wave, great-thinkers…) which can land in `details.animations`; unknown names fall through to `FrameStyle::STATIC` (`animation_eval.rs:302`) → preview animates, export is static. No warning emitted beyond the small `KNOWN_ANIMATION_KINDS` list (`validate.rs:259`).

### 7. Minor fidelity notes (LOW, documented)
- `effects.shadow` double-read as BOTH text-shadow layers and box-shadow fallback (`text_render_ir.rs:400, 616`) — a text shadow can leak onto the box when `boxShadow2` absent.
- `boxStyle: "glass"` backdrop blur not reproducible in raster; `boxBlur` maps to word blur.
- Effect algorithms are "Degraded" by verdict, not bugs: stroke = centered dilation, glow = 4-ring stamp, gradient = per-glyph sampling (consumption matrix docs).

---

## Suggested fix plan (not started)

1. **String-tolerant numeric parsing** in `text_render_ir.rs` `get_f64` (strip `px`, `parseFloat` semantics) — fixes spacing parity.
2. Honor `textGradient.enabled` + `type` (radial) in `resolve_fill`/`ir_to_typography_style`.
3. Add `effects.outline` layer consumption to `build_text_render_ir`.
4. Map glow `intensity`/`spread` and per-layer opacity; register `fontUrl`, `animDurationMs`, `impactIntensity`, `motionVariability`, `animatedWordIndices`, `brightness`/`contrast`/`saturation` in the registry.
5. Wire `validate_caption_details` into snapshot validation (warn, not fail) so silent drops become visible.
6. Optionally port break-layout params (`splash`, `isolatePower`, `balance`, `breakRowScale`).
