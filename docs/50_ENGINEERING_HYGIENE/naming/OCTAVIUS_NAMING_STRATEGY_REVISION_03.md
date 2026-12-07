# Octavius Studio — Naming Strategy, Revision 03 (final)

Status: **AUTHORITATIVE FINAL PLAN FOR REVIEW.** Audit-only. No source file,
identifier, test, shader or serialization format was modified.

Revisions 01 and 02 are superseded. Revision 01 contained the contradictory
`Chroma Key` vs `Chroma Key (Advanced)` / `Color Select Key` pair; Revision 02
already replaced it with `Chroma Key` / `Simple Color Key`. This revision
consolidates that correction and resolves the remaining five review issues:
classification consistency, Film Impact label validation, the Morph Cut
decision, Adobe menu inspection, and the strengthened independence test.

---

## 0. Review decisions carried forward

| Decision | Status |
|---|---|
| Display / canonical / implementation / persistence separation | Approved direction |
| Preserve internal IDs, parameter paths, instance IDs | Approved |
| Lumetri Color → Color Grading | Approved |
| Film Impact brand-prefix removal | Approved for **group labels**; per-effect labels deferred (§1.4) |
| Ultra Key / Color Key distinction | Verified (§1.3) |
| Cineon Converter replacement | Verified (§1.3) |
| Morph Cut | Verified pending in both UIs (§1.5) |
| Generic terminology | Keep |
| Transition group labels | Deferred |
| XML protocol constants | Preserve |
| Attribution and licensing | Preserve |
| Stage B internal ID migration | Deferred indefinitely |

---

## 1. Corrected naming catalog (Point 1)

Rule adopted from review: **every replacement must describe the operation the
code actually performs.** A name that merely differs from a competitor's name
is rejected.

### 1.1 Tier 1 — Approved now

| Existing | kind | Approved name | Evidence |
|---|---|---|---|
| Lumetri Color | lumetri-color | **Color Grading** | Adobe brand; descriptive. |
| Ultra Key | ultra-key | **Chroma Key** | Verified full chroma keyer (§1.3). |
| Color Key | color-key | **Simple Color Key** | Verified 3-control color keyer (§1.3). |
| Cineon Converter | cineon-converter | **Log Density Conversion** | Verified Cineon printing-density kernel, not a generic log-curve library (§1.3). |
| Film Impact Essential FX | category label | **Essentials** | Group label only; category ID unchanged. |
| Film Impact Lights & Blurs FX | category label | **Light & Focus** | Group label only; category ID unchanged. |
| Film Impact Motion FX | category label | **Motion** | Group label only; category ID unchanged. |
| Film Impact Tools FX | category label | **Utilities** | Group label only; category ID unchanged. |
| GuitarSuite | guitar-suite | **Guitar Processing** | Descriptive; DSP stages not audited, so no amp claim. |

### 1.2 Tier 2 — Keep (generic terminology, no legal gain in renaming)

`ProcAmp`, `Extract`, `Lighting Effects`, `Color Pass`, `Leave Color`,
`Change to Color`, `Color Replace`, `Unsharp Mask`, `Channel Blur`,
`Compound Blur`, `Focus Blur`, `Bokeh Blur`, `Camera Blur`, `Directional Blur`,
`Alpha Adjust`, `Logo Cutout`, `Brush Strokes`, `Roughen Edges`, `Alpha Glow`,
`Bevel Alpha`, `Block Dissolve`, `Basic 3D`, `Auto Align`, `Replicate`,
`Linear Wipe`, `Posterize Time`, `Strobe Light`, `Simple Text`, `Clip Name`,
`Metadata Burn-in`, `Scientific Filter`, `Mastering`, `Surround Reverb`,
`De-Click`, `De-hum`, `Noise Reduction (Spectral)`, `Amplify / Gain`,
`Normalize (Peak)`, `Loudness Normalize (LUFS)`, `Channel Volume`,
`Bass & Treble`, `Graphic EQ (31 Band)`, `Filter (HPF/LPF/BPF/Notch)`,
`Simple 3-Band EQ`, `Notch Filter (6-Band)`, `Dynamics Rack`, `Multitap Delay`,
`Analog Delay`, `Distortion / Saturation`, `Spectrum / Spectrogram`,
`Stereo Tools`, and every generic transition name (Wipe, Cross Dissolve,
Dip to Black, Slide, Push, etc.).

### 1.3 Verified disputed entries

**Ultra Key vs Color Key** (`video-effects/categories/keying.ts`):
- `ultra-key` has **19 controls**: key color, output modes (composite/alpha/
  color), settings presets, transparency, highlight, shadow, tolerance,
  pedestal, choke, soften, matte contrast + mid point, spill, spill
  desaturate/range/luma comp, CC saturation/hue/luminance.
- `color-key` has **3 controls**: key color, tolerance, edge feather.
- Conclusion: the original assumption was correct here, now proven. `ultra-key`
  is the advanced chroma keyer; `color-key` is the simple one. Names above
  reflect that, and the pair is unambiguous.

**Cineon Converter** (`transform.ts:233-263`, `octavius-core/src/effects_registry/utility.rs:140-147`,
`rust/export/crates/renderer/src/vendor/color.rs:116-156`, `evaluation/src/types/effects/params.rs:425-434`):
- The Rust kernel is a **Cineon-style printing-density** conversion: 10-bit code
  values scaled by the classic density slope `0.002 / 0.6`, with black/white
  code points, internal black/white points, gamma and highlight rolloff.
- Supported modes: 0 = Log→Linear, 1 = Linear→Log, 2 = Log→Log (mode 2 is a
  simple black/white normalization to the 95..685 code range).
- It is **not** a general camera-log curve library: S-Log, V-Log, ACES or
  arbitrary transfer functions are not selectable.
- The preview applies no CSS approximation; the Rust kernel is authoritative.
- Conclusion: `Log Density Conversion` is retained and is accurate. The
  catalog description should say "Cineon-style printing-density log/linear
  conversion" and must not imply support for arbitrary log formats.

### 1.4 Film Impact per-effect labels — DEFERRED

Verification result:
- All four Film Impact categories are in `DISABLED_EFFECT_CATEGORIES`
  (`video-effects/constants.ts:68-73`), so none are offered in the active UI.
- Native GPU shader arms exist for all 17 `fi-*` kinds
  (`gpu/src/executor/effects/shader.rs:14-18,867-882`), so the TypeScript
  `buildFilter` bodies are fallbacks, not the authoritative implementation.
- The TS fallbacks do not honor many declared controls. Examples:
  `fi-rgb-split-fx` applies blur+saturation rather than an RGB channel split;
  `fi-focus-blur-fx` is a plain blur despite Focus X/Y/Size controls;
  `fi-bokeh-blur-fx` is blur+brightness despite a shape selector;
  `fi-camera-shake-fx` is a static translate.
- Several proposed names would collide with existing active effects
  (Vignette, Glint, RGB Split, Edge Glow, Light Leaks, Bokeh Blur, Focus Blur,
  Camera Shake).

Conclusion: **do not finalize per-effect FI labels yet.** The brand prefix
must eventually go, but each descriptor requires reading its native shader arm
first. Group labels are approved now because they are labels only.

**Explicit retraction (per review):** none of the per-effect FI names proposed
in Revision 01 are approved. `Cream Bokeh`, `Focus Pull`, `Leak Wash`,
`Dream Glow`, `Trail Glow` and the other 12 descriptors are withdrawn. No
replacement descriptor may be adopted until the native shader arm is read and
the label is checked against the controls it actually honors.

### 1.5 Morph Cut

- React: `adopted-transitions/catalog-extended.ts:325-326` is a `pending` row;
  the contract test enforces that pending rows never resolve to an applicable
  kind.
- GPUI: `transitions_panel.rs:32` renders it with badge `"Soon"`;
  `transition_apply.rs:123` documents it as the lone "Soon" row.
- Native mapping: `evaluation/src/types/transitions.rs:64` maps `morph_cut` to
  `cross-dissolve`.

Conclusion: both interfaces already treat it as non-applicable. **Final
decision: it is hidden from the usable transition catalog** (React
`available = status !== "pending-kernel" && hostKind`, adopted-transition-panel.tsx:120;
apply guard at :187; GPUI badge "Soon", transitions_panel.rs:32). The visible
row is a disabled roadmap entry only, never presented as a working effect. No
distinctive new name is authorized. The id `morph_cut` remains a legacy alias.
No code change is required to satisfy this decision; removing the roadmap row
entirely is an optional separate UI change with catalogue-count updates.

### 1.6 Transitions

Stage A touches descriptions and group labels only. Group-label proposal
(Blend / Reveal / Motion / Light / 360 / Texture) remains deferred, not approved.

---

## 2. Three-way classification (Point 2)

| Class | Members | Treatment |
|---|---|---|
| **1. Genuine third-party brand** | Lumetri (all layers), Ultra Key, Film Impact / FI:, Cineon (brand-adjacent), GuitarSuite, Adobe Stock / Media Encoder menu items | Rename user-facing forms; preserve legal/attribution forms |
| **2. Distinctive feature name of another product** | Morph Cut, ProcAmp, Extract, Leave Color, Change to Color, Color Pass, Lighting Effects, Posterize Time, Strobe Light, Basic 3D | Rename only with verified accuracy; otherwise keep |
| **3. Internal implementation terminology** | `lumetri.rs`, `lumetri_registry.rs`, `LumetriColorEffect`, `LumetriControl`, `lumetri_helpers`, `film_impact.rs`, `film-impact.ts`, `lumetri-types/`, `lumetri-color-panel.tsx` | Defer; not user-visible |

Classification correction: `Mastering` and `Surround Reverb` are generic
audio-engineering terms, not brand names. They stay in the generic class and
are not renamed. `GuitarSuite` is a distinctive product-style name and is the
only one of the three renamed (`Guitar Processing`). A term appearing in
another product's menu does not by itself make it proprietary.

Preserved by necessity: interoperability references (Premiere Pro, DaVinci
Resolve), attribution/license files, historical docs, measurement captures.

---

## 3. Completed inspections (Point 3)

### 3.1 Interchange XML writer

- Generator: `connector/src/writers/xmeml-writer.ts`.
- Rust runtime writes the received string verbatim
  (`rust/export/crates/runtime/src/package_job.rs:225-227`); it generates no
  effect names.
- `effectToFilterXml` (`xmeml-writer.ts:279-306`) dispatches on **kind** and
  emits destination-NLE protocol names: `Brightness & Contrast`, `Saturation`,
  `Gaussian Blur`; Motion/Opacity at lines 255, 262; transitions always emit
  `Cross Dissolve` (line 181).
- Translation set: `connector/src/classifier/rules.ts:7-18` (`brightness`,
  `contrast`, `brightness-contrast`, `saturation`, `blur`, `gaussian-blur`,
  `crop`, `volume`, `audio-volume`).
- Manifest carries no effect names.

Consequence: display renames cannot change the XML. The protocol constants are
interchange vocabulary and must not be renamed with the catalog.

### 3.2 "Audition"

Ordinary verb in app and vendor code ("Loop the selected range for audition").
No Adobe Audition branding. No action.

### 3.3 "After Effects"

Single match is the test label `"transition applied after effects"`
(`transition_chain.rs:617`) — an English phrase, not the Adobe product. No action.

### 3.4 Remaining scope limits

Not all 273 "Lumetri" files were read individually; classification rests on the inspected registry, dispatch and serialization sites. Binary assets are excluded.

---

## 4. Display-only proof and exceptions (Point 4)

`AppliedEffect { id, kind, params, enabled }` (`octavius-core/src/model.rs:85-92`)
and `ExportTransition { id, kind, family, shader, ... }`
(`protocol/src/snapshot.rs:246-273`) carry no display name. `effectName` is
derived at read time (`use-keyframe-store.ts:445`) and is not persisted.

Every exception found:

| # | Site | Exception | Impact | Action |
|---|---|---|---|---|
| 1 | `tests/blur-standins.test.ts:44,138,171,180,204` | Lookup by display name | Test-only | No blur name changes → no edit |
| 2 | `keyframe-panel.tsx:207-213` | Group key `${effectName}\|${effectId}` | Cosmetic | None (id unique) |
| 3 | `use-keyframe-store.ts:445` | Derived display name | Cosmetic | None |
| 4 | `effects-tab/part_02.tsx:138,394`; `menu-adoption/dialogs.tsx:176` | Search by name | Search results | Optional keywords |
| 5 | `effects-tab/part_02.tsx:280` | Drag payload `name` | Drag ghost | Drop uses `kind` |
| 6 | `applied-effect-row.tsx:180` | Undo label | Cosmetic | None |
| 7 | `native-gpui/src/ui/effect_controls_model.rs:130-137` | Hardcoded labels | GPUI/React divergence | Update together |
| 8 | `video-effects/registry.ts:5-9`; `audio-effects/registry.ts:85-89` | Appends " [Rust]" | Double suffix | Never rename to end with it |
| 9 | `use-preset-store/part_01.ts:37-47` | Preset stores `name` + `effectKind` | Apply uses kind | Stage A safe |
| 10 | `transition-panel.tsx:306` | Display name fallback | Display | None |
| 11 | `xmeml-writer.ts` | Destination-NLE names | Independent | Preserve constants |
| 12 | GPUI tests `effects_catalogue_model.rs:35-53`, `effect_controls_model.rs:280` | Exact label assertions | Will fail on rename | Update together |

No runtime dispatch site branches on a display name.

---

## 5. Internal ID migration reconsidered (Point 5)

**Recommendation: defer indefinitely. Do not build alias infrastructure now.**

- IDs are not user-visible.
- They are persisted in project JSON, localStorage presets (`effectKind`),
  VCS snapshots/history, clipboard objects, connector translation sets and
  fixtures.
- Migration would require aliasing in TS, Rust export, the Tauri shell, the
  connector and VCS tests, plus a versioned project migration.
- Stable IDs are an engineering asset; renaming buys cosmetic consistency only.
- Existing compatibility requirements remain (old projects must keep working),
  but they are not a reason to introduce a new alias system.

Reopen only if IP counsel identifies a serialized trademark that must not be
distributed. Even then: read-compatible aliases forever, canonical IDs for new
writes only, no parameter renames.

---

## 6. Revised Stage A tests and file plan (Point 6)

### 6.1 Tests

Required:
1. `catalog-naming-lint.test.ts` — scoped to catalog display fields only, with
   allowlists for interoperability strings, attribution, compatibility IDs and
   historical docs.
2. `display-name-independence.test.ts` — **immutable baseline**, not a live
   before/after comparison. A baseline fixture
   (`apps/editor-ui/tests/fixtures/naming/effect-definition-baseline.json`) is
   generated from the current catalogs **before** any rename and committed. For
   every effect and transition it records, with display fields excluded:
   `kind`, the full control list (key, label, type, default, min, max, step,
   unit, options, animatable), parameter schema/defaults, category ID,
   disabled-state flag, capability metadata (nativeCpu/nativeGpu/audioOnly) and
   the resolved native dispatch path. The test looks up each entry by `kind`
   and deep-equals the normalized current definition against the baseline. It
   also asserts the kind set is unchanged (no additions, removals or renames).
   Regenerating the baseline requires explicit approval and must be shown as a
   reviewed diff. Any difference outside the approved display fields fails.
3. GPUI label tests updated (`effects_catalogue_model.rs`,
   `effect_controls_model.rs`).
4. Existing catalog contract tests re-run unchanged.
5. `blur-standins.test.ts` unchanged under this catalog.
6. `connector-naming-independence.test.ts` — **independent before/after
   generation from one fixed fixture**:
   - Fixture: deterministic project JSON containing one renamed effect
     (e.g. `lumetri-color`), one unaffected translatable effect
     (`gaussian-blur`), one transition (`cross-dissolve`), one audio effect
     (`volume`) and one baked clip type (text), with stable ids and media paths.
   - Before: generate XML + manifest with the pre-change code and store both
     as committed goldens.
   - After: regenerate both from the same fixture post-change.
   - Assert XML is byte-identical and manifest is byte-identical. The manifest
     contains `generatedAt` timestamps and a date-stamped root name
     (`manifest-writer.ts:26,90-91,114-115`; `package-builder.ts:89`), so both
     runs must use a frozen clock (fake timers). Verify the runner supports it;
     otherwise normalize only those timestamp fields and record the
     normalization as unresolved until confirmed.
   - Separate assertion: no Octavius display label (old or new) appears in
     either output. Build the banned list from the catalog display names, not
     from a hand-written sample.
   - Note: no Tier 1 renamed effect is XMEML-translatable today, so this proves
     non-leakage and classification stability, not a renamed filter path.
7. One representative export smoke check on the existing golden path.
8. `third-party-attribution-preservation.test.ts` — verify notice files **and
   their contents** (license text, donor names, copyright lines), not filenames
   alone.
9. `param-key-immutability.test.ts` (cheap guard).

Not now (Stage B only): alias contract, TS/Rust alias parity, legacy-ID
project round-trip through a resolver, keyframe path stability migration,
unknown-ID preservation migration and canonical identifier migration tests.

Stage A instead reuses existing compatibility suites unchanged (no new
migration or alias infrastructure): `native-persistence-contract`,
`native-export-save-contract`, `keyframe-typed-roundtrip`, `audio-persistence`,
`audio-presets`, `preset-params-contract` and `audio-effect-chain-guard`.

### 6.2 Stage A file plan

| # | Category | File | Change |
|---|---|---|---|
| 1 | A Catalog display | `data/video-effects/categories/color.ts` | `Lumetri Color` → `Color Grading` |
| 2 | A Catalog display | `data/video-effects/categories/keying.ts` | `Ultra Key` → `Chroma Key`; `Color Key` → `Simple Color Key` |
| 3 | A Catalog display | `data/video-effects/categories/transform.ts` | `Cineon Converter` → `Log Density Conversion` |
| 4 | A Catalog display | `data/video-effects/constants.ts` | Four Film Impact group **labels** (IDs unchanged) |
| 5 | A Catalog display | `data/audio-effects/categories/creative.ts` | `GuitarSuite` → `Guitar Processing` |
| 6 | A Catalog display | `data/video-transitions/transitions-base.ts` | Rewrite "Premiere Pro-accurate" description |
| 7 | A Catalog display | `data/audio-effects/categories/dynamics.ts` | Rewrite "Premiere-style Dynamics" description |
| 8 | B GPUI parity | `apps/native-gpui/src/ui/effects_catalogue_model.rs` | `GROUP_LABELS` |
| 9 | B GPUI parity | `apps/native-gpui/src/ui/effect_controls_model.rs` | `effect_label` + test line 280 |
| 10 | C Menu removal | `apps/editor-ui/src/features/editor/menu-bar.tsx` | **Remove** "Search Adobe Stock" and "Send to Adobe Media Encoder" (both verified `disabled: true` placeholders at lines 352, 358) |

**Change-category allowlist (nothing outside these five categories is permitted):**

| Category | Files | Permitted | Forbidden |
|---|---|---|---|
| A Catalog display | Rows 1-7 | `name`, `description`, category label literals | `kind`, ids, controls, params, category IDs, registry logic |
| B GPUI parity | Rows 8-9 | Label constants and their assertions | Any behavior, model field or count change |
| C Menu removal | Row 10 | Delete the two disabled entries | Adding replacements; touching the shared `na` constant |
| D Documentation | Active prose docs listed below | Prose describing the menu or names | Measurement captures, attribution/license text |
| E Tests/fixtures | New test files and the baseline JSON | Additive test and fixture files | Editing behavioral assertions or goldens |

### 6.2.1 Documentation changes (Category D)

Active prose: `12_MENU_ADOPTION_PLAN.md`, `MISSED_AND_STUBS.md`,
`UX_AND_INTERACTIONS.md`, `08_MENUS_TOOLBARS.md`, `R11_EXPORT.md`,
`02_SCENARIO_MATRIX.md`. Historical captures under `measurements/` are not
edited.

**Adobe menu cleanup scope (verified):**
- Command handler: none exists. Both entries have no `onClick`.
- Imports: none are dedicated to them.
- Constants: they share `na` ("Currently not available"), which stays for
  other disabled entries.
- Tests: none reference either label (searched `apps/*/tests`, Rust tests and
  `apps/native-gpui`).
- GPUI: no reference.
- Documentation: update active prose docs that describe the current menu
  (`docs/10_UI_PORT_ATLAS/CODE_PORT_ATLAS/12_MENU_ADOPTION_PLAN.md`,
  `.../all-about-front-end/MISSED_AND_STUBS.md`,
  `.../all-about-front-end/UX_AND_INTERACTIONS.md`,
  `.../gpuui_conversion/research/08_MENUS_TOOLBARS.md`,
  `docs/70_ULTIMATE_STRESS_TEST/03_RUNBOOK/R11_EXPORT.md`,
  `.../UI_PARITY_ATLAS/02_SCENARIO_MATRIX.md`).
- Do **not** edit measurement captures
  (`measurements/menu-File.json`, `submenu-file-export.json`,
  `submenu-file-new.json`); they are historical records.
- Preserve: the stock-provider regex in `capability-planner.ts:351,396`
  (detects real external services in user requests, not Octavius branding)
  and all Premiere Pro / DaVinci Resolve connector references.

No change needed for Morph Cut: it is already non-applicable in both UIs (§1.5). No change to `video-effects/categories/film-impact.ts` until shader verification (§1.4).

Not modified: any `kind`, parameter key, shader, Rust dispatch, serialization type, VCS schema, donor id, category ID, license or attribution file.

Category-ID check: labels change only; `film-impact-*` IDs, membership, filtering, search and `DISABLED_EFFECT_CATEGORIES` remain identical. No preset references category IDs (presets store `effectKind`).

### 6.3 Stage A acceptance criteria (pass/fail)

Stage A passes only if every row is PASS. Any FAIL stops the change and
requires the diff to be reverted or the criterion to be re-approved.

| # | Criterion | Pass condition | Evidence |
|---|---|---|---|
| 1 | Identifier immutability | Zero `kind` strings added, removed or renamed across TS catalogs, Rust `EffectKind` and `KNOWN_TRANSITIONS` | Baseline fixture kind-set assertion + `git diff` review |
| 2 | Parameter immutability | Zero changes to parameter keys, paths, schema or defaults; Lumetri module paths untouched | `param-key-immutability` + baseline fixture |
| 3 | Existing serialization compatibility | Existing persistence suites pass unchanged: `native-persistence-contract`, `native-export-save-contract`, `keyframe-typed-roundtrip`, `audio-persistence` | Existing test log; no new migration test |
| 4 | Implementation resolution | Every kind resolves to the same native path (CPU/GPU/audio) before and after | Capability manifest unchanged + `display-name-independence` |
| 5 | Existing project/preset compatibility | Existing preset suites and unknown-kind quarantine behavior pass unchanged: `audio-presets`, `preset-params-contract`, `audio-effect-chain-guard` | Existing test log |
| 6 | Connector output stability (fixture-scoped) | XML and manifest byte-identical from the fixed fixture; no Octavius display label leaks. This does not prove every renamed effect's export behavior | `connector-naming-independence` |
| 7 | Attribution preservation | Every notice/license file present and its contents unchanged | `third-party-attribution-preservation` |
| 8 | Categorized diff | Every change belongs to category A-E and matches the allowlist; no other source changes | Reviewed diff against §6.2 |
| 9 | Required tests | `display-name-independence`, `catalog-naming-lint`, `connector-naming-independence`, `third-party-attribution-preservation`, `param-key-immutability`, existing catalog contract tests, GPUI label tests all pass | Test log |
| 10 | No export behavior change | Representative export smoke output matches its golden | Existing golden path |

---

## 7. Open items before go/no-go

Resolved in this revision: Chroma Key / Color Key pair; Morph Cut presentation;
GuitarSuite classification; Adobe menu item status; FI per-effect retraction.

1. Approve Tier 1 (§1.1) and confirm the Tier 2 keep-list (§1.2).
2. Decide whether FI per-effect labels get a shader-verification pass now or
   the whole FI rename waits until those effects are re-enabled.
3. Trademark clearance of final names.
4. IP counsel review of catalog compilation and donor provenance.

No implementation begins until these are answered.

---

## 8. Scope of the export conclusion (explicit limitation)

This document establishes **naming independence only**. The XMEML inspection
proves that Octavius catalog display names do not reach the connector XML and
that the writer uses `kind` plus destination-NLE protocol constants. It does
**not** constitute an audit of the export architecture.

Not covered here: `ExportSnapshot` construction, `TransferPlan` generation,
effect evaluation, unsupported-effect classification, bake-group generation,
native rendering, video/audio encoding, muxing, and final package
construction. Those are separate verification concerns and must not be
inferred as audited from this document.

The connector fixture proves non-leakage for that fixture only. It does not
verify every renamed effect's export behavior and is not a full export
architecture audit.

---

## 9. Parallel-work protection gate (MANDATORY before implementation)

### 9.1 Repository evidence captured for this review (2026-12-07)

- Branch `gstreamer`, HEAD `b4c943ded` ("add:
  rust/engine/crates/octavius-vcs/tests/rs2_gate_coverage_test.rs").
- Worktrees:
  - `D:/Octavius_Studio_Native` → `gstreamer`.
  - `C:/Users/jishu/.local/share/opencode/worktree/9318b1/p0-4-recovery-spec`
    → `work/native-vcs-bridge` @ `9e1a65e98`.
- Main worktree uncommitted changes (path-inferred workstream):
  - Preview: `static-serve.mjs`, `webgpu-preview-contract.test.ts`,
    `PREVIEW_PLAYBACK_CORRECTNESS_INDEX.md`, the
    `SMOOTH_PREVIEW_IMPLEMENTATION_PLAN.md` move.
  - Dispatch/auth tests: `browser-auth-pending.test.ts`,
    `editor-dispatch-authority.test.ts` (ownership inferred, not declared).
  - State machinery: `octavius-vcs` merge/entity.rs, merge/mod.rs,
    operations/mod.rs, acceptance_integration_test.rs, new merge/track.rs,
    operations/finite_gate.rs, tests/acceptance/merge_content_fields.rs,
    `docs/STATE_MACHINERY_AUDIT_2026-12-07.md`.
  - Audio: `rust/export/crates/audio/src/lib.rs`, new `downmix.rs`.
- Second worktree uncommitted changes: VCS persistence/state machinery
  (`src-tauri` app.rs, commands/captions.rs, project.rs, vcs.rs, state/core.rs,
  state/mod.rs, vcs_command_path_tests.rs, new vcs_event_outbox.rs and
  vcs_recovery.rs, `native-vcs-client.ts`, `history-workspace-modal.tsx`, new
  history-delta-actions tests, `native-vcs-recovery-contract.test.ts`,
  Code-cleanup docs).
- Stage A file comparison: all 10 planned files are clean in both worktrees
  and none appear in the `gstreamer...work/native-vcs-bridge` diff.
- Stashes exist (2, from 2026-11-29). They must not be touched.
- Integration risk: other branches have committed changes to Stage A files
  (`menu-bar.tsx`, `categories/color.ts`, `effect_controls_model.rs`,
  `effects_catalogue_model.rs`), so a later merge may conflict even though the
  working trees are clean now.
- Ownership above is inferred from paths and recent commits; the repository
  has no declared ownership metadata.

### 9.2 Repeat at implementation start (do not rely on the snapshot)

- [ ] `git branch --show-current` and `git rev-parse HEAD`.
- [ ] `git worktree list` and `git status --porcelain` in **every** worktree.
- [ ] `git stash list` (read only; never drop).
- [ ] Map dirty files to Preview, Timeline, Storage Monitor, Project Media,
      State Machinery and Text/Subtitle workstreams.
- [ ] Compare every Stage A file against that map; flag shared files.
- [ ] If shared: defer the file or coordinate explicitly with the owner.
- [ ] Never overwrite, revert, stash, reset or clean another workstream's work.
- [ ] Verify the integration strategy: branch vs worktree, shared commits,
      merge/rebase order.
- [ ] Re-run the relevant tests **after integration**, not only in isolation.

A separate branch is not sufficient protection if agents share a working
directory.

## 10. Isolation boundary

Naming work stays independent of preview, timeline, media, storage, state
machinery, text editing, subtitle editing, rendering and export
implementation. If a Stage A file becomes shared with any of those
workstreams, it is deferred rather than edited.
