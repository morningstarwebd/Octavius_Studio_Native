# Octavius Studio — Naming Strategy, Revision 01

Status: **REVISED PLAN FOR REVIEW.** No source file, identifier, test, shader or
serialization format was modified in producing this revision.

Supersedes the naming-catalog portion of the first audit. The architecture
(display / canonical / implementation / persistence separation) is approved in
direction; implementation is not authorized by this document.

---

## 0. Decisions carried forward from review

| Decision | Status |
|---|---|
| Rename UI labels without changing internal IDs | Accepted |
| Preserve parameter paths | Accepted |
| Preserve effect instance IDs | Accepted |
| Keep Rust and TypeScript catalogs synchronized | Required |
| Preserve third-party attribution | Mandatory |
| Keep old project identifiers working | Accepted |
| Separate Stage A and Stage B | Accepted |
| No GPU shader/dispatch changes in Stage A | Accepted |
| Preserve generic technical terminology | Accepted |
| Internal ID migration | **Reconsidered — deferred (see §5)** |
| Proposed names | **Revised (see §1)** |

---

## 1. Corrected naming catalog (Point 1)

The first catalog over-renamed. Only names that are (a) third-party branding or
(b) demonstrably inaccurate are changed. Everything else is kept.

### 1.1 Tier 1 — Mandatory (brand or false technical claim)

| Existing | kind | Revised name | Reason / evidence |
|---|---|---|---|
| Lumetri Color | lumetri-color | **Color Grading** | Adobe brand. Descriptive. |
| Ultra Key | ultra-key | **Chroma Key** | Adobe product name. See collision note §1.4. |
| Cineon Converter | cineon-converter | **Log Film Conversion** | Kodak-originated format name; describes the transfer. |
| FI: Alpha FX | fi-alpha-fx | **Alpha Matte** | Film Impact brand prefix. |
| FI: Blur FX | fi-blur-fx | **Soft Blur** | Film Impact brand prefix. |
| FI: Vignette FX | fi-vignette-fx | **Soft Vignette** | Film Impact brand prefix. |
| FI: Mosaic FX | fi-mosaic-fx | **Tile Mosaic** | Film Impact brand prefix. |
| FI: Rounded Crop FX | fi-rounded-crop-fx | **Round Crop** | Film Impact brand prefix. |
| FI: Stroke FX | fi-stroke-fx | **Outline Stroke** | Film Impact brand prefix. |
| FI: Long Shadow FX | fi-long-shadow-fx | **Cast Shadow** | Film Impact brand prefix. |
| FI: RGB Split FX | fi-rgb-split-fx | **RGB Offset** | Film Impact brand prefix. |
| FI: Edge Glow FX | fi-edge-glow-fx | **Rim Glow** | Film Impact brand prefix. |
| FI: Echo Glow FX | fi-echo-glow-fx | **Trail Glow** | Film Impact brand prefix. |
| FI: Bokeh Blur FX | fi-bokeh-blur-fx | **Cream Bokeh** | Film Impact brand prefix. |
| FI: Focus Blur FX | fi-focus-blur-fx | **Focus Pull** | Film Impact brand prefix. |
| FI: Glint FX | fi-glint-fx | **Sparkle** | Film Impact brand prefix. |
| FI: Light Leaks FX | fi-light-leaks-fx | **Leak Wash** | Film Impact brand prefix. |
| FI: Volumetric Rays FX | fi-volumetric-rays-fx | **God Rays** | Film Impact brand prefix. |
| FI: Wonder Glow FX | fi-wonder-glow-fx | **Dream Glow** | Film Impact brand prefix. |
| FI: Camera Shake FX | fi-camera-shake-fx | **Handheld Shake** | Film Impact prefix + `camera-shake` already exists. |
| Film Impact Essential FX | category | **Essentials** | Third-party brand. |
| Film Impact Lights & Blurs FX | category | **Light & Focus** | Third-party brand. |
| Film Impact Motion FX | category | **Motion** | Third-party brand. |
| Film Impact Tools FX | category | **Utilities** | Third-party brand. |
| GuitarSuite | guitar-suite | **Guitar Processing** | Assumes an amp-stack design not verified in the DSP. |
| Morph Cut | morph_cut (donor id) | **Keep as pending; no distinctive display name** | See §1.3. |

### 1.2 Tier 2 — Optional, not approved

These are Adobe-associated but generic/descriptive. Recommended default: keep.

`ProcAmp` (established broadcast term), `Extract`, `Lighting Effects`,
`Color Pass`, `Leave Color`, `Change to Color`, `Color Replace`, `Unsharp Mask`,
`Channel Blur`, `Compound Blur`, `Focus Blur`, `Alpha Adjust`, `Logo Cutout`,
`Brush Strokes`, `Roughen Edges`, `Alpha Glow`, `Bevel Alpha`, `Block Dissolve`,
`Basic 3D`, `Auto Align`, `Replicate`, `Linear Wipe`, `Posterize Time`,
`Strobe Light`, `Simple Text`, `Clip Name`, `Metadata Burn-in`,
`Scientific Filter`, `Mastering`, `Surround Reverb`, `De-Click`, `De-hum`,
`Noise Reduction (Spectral)`, `Amplify / Gain`, `Normalize (Peak)`,
`Loudness Normalize (LUFS)`, `Channel Volume`, `Bass & Treble`,
`Graphic EQ (31 Band)`, `Filter (HPF/LPF/BPF/Notch)`, `Simple 3-Band EQ`,
`Notch Filter (6-Band)`, `Dynamics Rack`, `Multitap Delay`, `Analog Delay`,
`Distortion / Saturation`, `Spectrum / Spectrogram`, `Stereo Tools`.

Rationale: a generic industry term is not proprietary merely because another
editor uses it. Renaming these adds churn with no legal gain.

### 1.3 Camera Blur / Directional Blur / Morph Cut corrections

- **Camera Blur, Directional Blur** — kept. Renaming to "Lens Defocus" /
  "Directional Defocus" asserts a physical optical model that the donor kernel
  has not been shown to implement. Accuracy wins over novelty.
- **Morph Cut** — verified: `rust/export/crates/evaluation/src/types/transitions.rs:64`
  maps `morph_cut` to `cross-dissolve` (comment: "morph_cut IS the donor's plain
  cross dissolve"). The adopted row is `pending-kernel` with the note that a real
  face/morph kernel is research-grade. Do **not** display "Morph Merge"; it would
  promise interpolation that does not exist. Options: hide the row until a
  kernel lands, or display "Morph (pending)". The id `morph_cut` stays as a
  legacy alias forever.

### 1.4 Ultra Key collision

`keying.ts` already defines `color-key` ("Color Key"). Renaming `ultra-key` to
"Chroma Key" while "Color Key" exists creates two near-synonyms. Proposed pair:
`ultra-key` → **Chroma Key (Advanced)**, `color-key` → **Color Select Key**.
Both are display-only changes.

### 1.5 Transitions

Stage A touches transition **descriptions and group labels only**. The
Merge/Reveal/360/Classic grammar from the first audit is demoted to a reviewed
proposal, not an approved rename. Generic transition names (Wipe, Cross
Dissolve, Dip to Black, Slide, Push) are kept.

Group labels remain a candidate: `Dissolve` → Blend, `Wipe` → Reveal,
`Transformers` → Motion, `Lights` → Light, `Immersive` → 360, `Grunge` → Texture.
Not approved yet.

---

## 2. Three-way classification (Point 2)

Every occurrence is now assigned exactly one class. Only class (1) requires a
rename; class (2) is a judgment call; class (3) is preserved.

### 2.1 Genuine third-party brand references

Lumetri (all layers), Ultra Key, Film Impact / FI:, Cineon (brand-adjacent),
GuitarSuite / Mastering / Surround Reverb (mirrored product names), Adobe Stock
and Adobe Media Encoder menu items.

### 2.2 Distinctive feature names associated with another product

Morph Cut, ProcAmp (judgment), Extract, Leave Color, Change to Color, Color Pass,
Lighting Effects, Posterize Time, Strobe Light, Basic 3D. These get descriptive
names **only if** the replacement is verifiably accurate; otherwise kept.

### 2.3 Internal implementation terminology

`lumetri.rs`, `lumetri_registry.rs`, `LumetriColorEffect`, `LumetriControl`,
`lumetri_helpers` (WGSL), `effects_registry/film_impact.rs`, `film-impact.ts`,
`lumetri-types/`, `lumetri-color-panel.tsx`.

**Decision: not renamed in Stage A.** They are not user-visible. They may be
renamed later as a pure code-refactor with no serialization impact, except
`lumetri_registry.rs` which is generated from `extract-lumetri-inventory.cjs`.

### 2.4 Preserved by necessity

Interoperability: Premiere Pro / DaVinci Resolve export and import paths
(`connector-export-modal.tsx:25`, `interchange/adapter.ts:24,56,61,232`,
`menu-bar.tsx:365-366`, `export-tools.ts:10-13`, `help-tools.ts:144-148`).

Attribution/licensing: `VENDOR.md`, `*.attribution`, `filmcraft-main/LICENSE-*`,
`NOTICE`, `ATTRIBUTION.md`, `THIRD-PARTY-NOTICES.md`, `TRANSIT-ATTRIBUTION.md`.

Historical documentation under `docs/` and measurement captures under
`docs/10_UI_PORT_ATLAS/**` (do not edit captures).

Generic vocabulary: see §1.2 and the transition keep-list.

---

## 3. Completed inspections (Point 3)

### 3.1 Interchange XML writer — INSPECTED

The XMEML generator is `connector/src/writers/xmeml-writer.ts`. The Rust runtime
(`rust/export/crates/runtime/src/package_job.rs:225-227`) only writes the
received `xmeml` string into the zip; it does not generate effect names.

Findings:
- `effectToFilterXml` (`xmeml-writer.ts:279-306`) dispatches on **kind** and
  emits **destination-NLE protocol names**, not Octavius catalog names:
  `Brightness & Contrast`, `Saturation`, `Gaussian Blur`; Motion/Opacity filters
  at lines 255, 262; transitions always emit `Cross Dissolve` (line 181).
- Translation eligibility is `TRANSLATABLE_EFFECT_KINDS`
  (`connector/src/classifier/rules.ts:7-18`): `brightness`, `contrast`,
  `brightness-contrast`, `saturation`, `blur`, `gaussian-blur`, `crop`, `volume`,
  `audio-volume`. Transition families/kind sets at lines 21-32.
- `manifest.json` carries no effect names (`connector/src/writers/manifest-writer.ts`,
  `connector/src/types/manifest.ts`).

Conclusion: **display renames cannot change the XML.** A future kind rename
would break classifier/switch matching unless aliased. The XML strings are
interchange protocol constants and must never be renamed with the catalog.

### 3.2 "Audition" — RESOLVED

`apps/editor-ui/src/features/editor/engine/audio-range-clipboard.ts:103` and
`audio-workspace/audio-editor-toolbar.tsx:235` use the ordinary verb
("Loop the selected range for audition"). The transit vendor occurrences are the
same verb. **No Adobe Audition branding.** No action.

### 3.3 "After Effects" — RESOLVED

The single match is `rust/engine/crates/octavius-playback/src/transition_chain.rs:617`,
a test label `"transition applied after effects"` — an English phrase, not the
Adobe product. No action.

### 3.4 Remaining scope limits

- Not all 273 files containing "Lumetri" were read individually. The classification
  rests on the registry/dispatch/serialization sites that were inspected.
- Binary assets (`ffmpeg.exe`, `ffmpeg-core.wasm`) produce false matches and are excluded.

---

## 4. Display-only proof and every exception (Point 4)

**Proof.** `AppliedEffect { id, kind, params, enabled }`
(`rust/engine/crates/octavius-core/src/model.rs:85-92`) and
`ExportTransition { id, kind, family, shader, ... }`
(`rust/export/crates/protocol/src/snapshot.rs:246-273`) carry no display name.
`effectName` is derived at read time from `kind` (`use-keyframe-store.ts:445`)
and is not persisted (no Rust/desktop matches).

**Every exception found:**

| # | Site | Exception | Impact | Action |
|---|---|---|---|---|
| 1 | `apps/editor-ui/tests/blur-standins.test.ts:44,138,171,180,204` | Looks up effects by display name | Test-only | With the revised catalog no blur name changes → no edit needed. |
| 2 | `keyframe-panel.tsx:207-213` | Grouping key `${effectName}|${effectId}` | Cosmetic grouping | effectId remains unique; no code change. |
| 3 | `use-keyframe-store.ts:445` | `effectName` for display | Cosmetic | None. |
| 4 | `effects-tab/part_02.tsx:138,394`; `menu-adoption/dialogs.tsx:176` | Search by name | Search results change | Add search aliases/keywords (optional). |
| 5 | `effects-tab/part_02.tsx:280` | Drag payload carries `name` | Drag ghost text | Drop targeting uses `kind` (`timeline-drop-helpers.ts:344-370`). None. |
| 6 | `applied-effect-row.tsx:180` | Undo label from name | Cosmetic | None. |
| 7 | `apps/native-gpui/src/ui/effect_controls_model.rs:130-137` | Hardcoded labels | GPUI vs React divergence | Update in the same change. |
| 8 | `video-effects/registry.ts:5-9`, `audio-effects/registry.ts:85-89` | Appends " [Rust]" to name | Double suffix if renamed to end with it | Never include " [Rust]" in a rename. |
| 9 | `use-preset-store/part_01.ts:37-47` | Preset stores `name` + `effectKind` | Apply uses `effectKind` | Display-only; Stage B would need kind resolution. |
| 10 | `transition-panel.tsx:306` | `displayName = adoptedDef?.name ?? def?.name ?? kind` | Display only | None. |
| 11 | `connector/src/writers/xmeml-writer.ts` | Writes destination-NLE names | Independent of Octavius names | Keep constants unchanged. |
| 12 | GPUI tests `effects_catalogue_model.rs:35-53`, `effect_controls_model.rs:280` | Assert exact labels | Will fail on rename | Update with the rename. |

No runtime dispatch site branches on a display name.

---

## 5. Internal ID migration reconsidered (Point 5)

**Recommendation: DEFER indefinitely; do not migrate internal IDs before open-sourcing.**

Reasons:
1. IDs are not user-visible. Export and persistence use them, but users never see
   `lumetri-color`.
2. They are persisted in many places: project JSON, localStorage presets
   (`effectKind`), VCS snapshots/history, clipboard objects, connector translation
   sets, fixtures and golden files.
3. A migration requires an alias layer in TS, Rust export, the Tauri shell, the
   connector and the VCS tests, plus a versioned project migration. That is a
   large compatibility surface for cosmetic benefit.
4. Stable IDs are an engineering asset. Renaming them creates merge conflicts,
   round-trip risks and potential keyframe/property confusion.
5. An open-source project can document legacy IDs honestly. `preflight` already
   demonstrates the pattern (`"saturate" | "saturation"`), and transitions already
   have `resolve_donor_transition_alias`.

**When would migration become justified?** Only if IP counsel concludes that a
specific serialized identifier containing a trademark must not be distributed in
data files. The narrow candidates would be `lumetri-color` and `fi-*`. Even then:
read-compatible aliases forever, canonical IDs for new writes only, no parameter
renames. That is a separate approved project, not part of Stage A.

---

## 6. Revised Stage A tests and file plan (Point 6)

### 6.1 Tests required for Stage A

1. `catalog-naming-lint.test.ts` — **scoped to catalog display fields only**
   (`name`, `description`, group labels) in `video-effects/`, `audio-effects/`,
   `video-transitions/`, `adopted-transitions/`. Not a repo-wide grep. Allowlist:
   interoperability strings, attribution files, compatibility IDs, historical docs.
2. `display-name-independence.test.ts` — for every renamed entry: `kind`
   unchanged, controls/params unchanged, `getEffectDef(kind)` still resolves,
   `isEffectDisabled(kind)` unchanged.
3. GPUI label tests updated (`effects_catalogue_model.rs`, `effect_controls_model.rs`).
4. Existing catalog contract tests re-run unchanged:
   `effect-capability-manifest`, `effect-panel-contract`, `audio-effects`,
   `adopted-transition-contract`, `adopted-transitions`.
5. `blur-standins.test.ts` unchanged under the revised catalog.
6. `connector-naming-independence.test.ts` (new) — XMEML/manifest output for a
   fixed fixture is byte-identical before and after the display rename.
7. One representative preview/export smoke check (existing golden path).
8. Cheap guards, not Stage B infrastructure:
   `param-key-immutability.test.ts` and
   `third-party-attribution-preservation.test.ts`.

**Explicitly not now (Stage B only):** alias contract, TS/Rust alias parity,
legacy-project round-trip, keyframe path stability migration, unknown-ID
preservation migration, canonical identifier migration tests.

### 6.2 Stage A file-change plan (minimal approved set)

| # | File | Change |
|---|---|---|
| 1 | `apps/editor-ui/src/features/editor/data/video-effects/categories/color.ts` | `Lumetri Color` → `Color Grading` |
| 2 | `.../video-effects/categories/keying.ts` | `Ultra Key` → `Chroma Key (Advanced)`; `Color Key` → `Color Select Key` |
| 3 | `.../video-effects/categories/transform.ts` | `Cineon Converter` → `Log Film Conversion` |
| 4 | `.../video-effects/categories/film-impact.ts` | 17 `FI:` names per §1.1 |
| 5 | `.../video-effects/constants.ts` | Four Film Impact category labels |
| 6 | `apps/editor-ui/src/features/editor/data/audio-effects/categories/creative.ts` | `GuitarSuite` → `Guitar Processing` |
| 7 | `apps/editor-ui/src/features/editor/data/video-transitions/transitions-base.ts` | Rewrite "Premiere Pro-accurate" description |
| 8 | `apps/editor-ui/src/features/editor/data/audio-effects/categories/dynamics.ts` | Rewrite "Premiere-style Dynamics" description |
| 9 | `apps/editor-ui/src/features/editor/data/adopted-transitions/catalog-extended.ts` | Morph Cut description/status (no misleading name) |
| 10 | `apps/native-gpui/src/ui/effects_catalogue_model.rs` | `GROUP_LABELS` for renamed categories |
| 11 | `apps/native-gpui/src/ui/effect_controls_model.rs` | `effect_label`: `Lumetri Color` → `Color Grading` (+ test line 280) |
| 12 | `apps/native-gpui/src/ui/transitions_model.rs`, `transitions_panel.rs`, `transition_apply.rs` | Morph Cut display |
| 13 | `apps/editor-ui/src/features/editor/menu-bar.tsx` | Remove/rename "Search Adobe Stock" and "Send to Adobe Media Encoder" |
| 14 | `apps/editor-ui/src/app/globals.css` | Rewrite the NLE-inspiration comment |

**Not modified:** any `kind`, parameter key, shader, Rust dispatch, serialization
type, VCS schema, donor id, license or attribution file, or category ID.

**Documentation pass (separate):** README, screenshots, `docs/**` prose,
measurement captures left untouched.

---

## 7. Open items before a go/no-go

1. Approve the Tier 1 list (§1.1) and reject/keep Tier 2 (§1.2) explicitly.
2. Approve the Chroma Key / Color Key disambiguation (§1.4).
3. Decide Morph Cut: hide the row or show "Morph (pending)" (§1.3).
4. Decide whether transition group labels are renamed in Stage A or deferred.
5. Trademark clearance of the final names before they become permanent.
6. IP counsel review of catalog compilation and donor provenance.

No implementation begins until these are answered.
