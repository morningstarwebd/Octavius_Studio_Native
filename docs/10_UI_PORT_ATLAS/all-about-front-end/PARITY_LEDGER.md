# Octavius Studio GPUI Parity Ledger

> This ledger tracks genuine, measured pixel and UX parity between the deployed React editor (`apps/editor-ui/out`) and the GPUI desktop port (`apps/native-gpui`).
> In accordance with `AUTONOMOUS_REFINEMENT_TO_PARITY_PROMPT.md` and `DEEP_UI_AUDIT_AND_GPUI_GAP.md`, no surface is marked `Implemented` or `Correct` without verbatim test tails, exact rect matches (≤1 px), exact control counts, and fresh visual captures.

---

## 1. Parity Progression Summary

| Area | Audit Baseline (Volume 7) | Current Target | Current Status |
|---|---|---|---|
| Window shell, 3-column layout, seam sizes, z-order | ~90% | ≥95% | **Near** (16px vertical seams aligned) |
| Navbar, 9 menus, workspace pills | ~75–85% | ≥90% | **Near** (Export & Shortcuts overlays wired) |
| Panel frames (rects, tab bars, section headers) | ~70–80% | ≥90% | **Near** |
| Panel content / data binding | ~15–25% | ≥85% | **Placeholder** (WP-1 in progress) |
| Effects catalogue + custom effect panels | ~20% | ≥85% | **Wrong model / Incomplete** (WP-8) |
| Context menus / submenus (29-row clip menu, Label) | ~5–10% | 100% | **Missing** (WP-5) |
| Text / Subtitle / Recording tabs | ~10% | ≥85% | **Placeholder** (WP-1, WP-2) |
| Expansion animations, scrim, FLIP | 0–5% | Approximated | **Missing** (WP-7) |
| Native ingest / preview / waveforms | 0% | Deferred | **Deferred** (Tauri/shell boundary) |

**Overall Estimated Parity:**
- Baseline: ~25–35%
- Target after WP 1–7: ≥85–95%

---

## 2. Per-Surface Parity Matrix

Status vocabulary: `Missing` | `Placeholder` | `Wrong model` | `Wrong geometry` | `Near` | `Correct` | `Deferred`

| Surface / Component | Target Rect (1600×900) | Target Z | Audit Baseline | Current Status | Notes & Verification Evidence |
|---|---|---|---|---|---|
| **Outer Shell & Titlebar** | (0, 0, 1600, 900) | 0–1 | Near (~90%) | **Near** | Extra native titlebar; 16px vertical seam handles aligned. |
| **Navbar & Menus** | (0, 0, 1600, 48) | 200 | ~75–85% | **Near** | 9 menu rails present, Export popover (1340,48,240×152, z-250) & Shortcuts modal (z-10060) active. |
| **Source Monitor** | (0, 48, 396, 510.2) | 1 | Divergent copy | **Divergent** | React: "Source: No clip selected", GPUI: "Select a media asset...". |
| **Program Monitor** | (404, 56, 610.2, 510.2) | 1 | Divergent copy | **Divergent** | React: "Preview is available in the desktop app", GPUI: "Click to upload...". Native video popup occlusion fail-closed. |
| **Media Panel (Left Bottom)** | (0, 558.2, 396, 337.8) | 1 | Partial (shell-bound) | **Partial** | Tabs Media/Effects present. Create New menu at (198,730,160×94) z=10001. Media assets deferred to native ingest. |
| **Transitions Panel (Center Sub-tab)** | (1022.2, 59, 81×29 tab) | 1 | Wrong model | **Wrong model** | GPUI has Auto/Start/End/Between + durations; React is plain grouped list (112 items). (WP-3). |
| **Center Keyframes Tab** | (1105.2, 59, 81×29 tab) | 1 | Wrong fields | **Wrong fields** | GPUI has 5 lanes; React has 7 lanes (Position X/Y, Scale, Rotation, Anchor X/Y, Opacity). (WP-4). |
| **Center Curve Tab** | (1188.2, 59, 81×29 tab) | 1 | Near | **Near** | PROPERTY picker, "No animated properties", Add Keyframes/Reset/Revert/Apply. |
| **Timeline Toolbar** | (404, 574.2, 871.2, 42) | 1 | Divergent | **Divergent** | GPUI has text buttons (Clear/Delete/Split...); React uses 32px icon-only buttons. (WP-6). |
| **Keyframe Editor Strip** | (404, 830, 871.2, 30+) | 1 | Wrong default | **Wrong default** | Visible by default in GPUI; must be hidden by default in React. (WP-6). |
| **Right Sidebar: Effect Controls** | (1287.2, 59, 89.1×29 tab) | 1 | Shell only (~20%) | **Unit-tested / Integration-tested (R12)** | Typed DTO from selected `Clip`; React section order (MOTION/OPACITY/ADJUSTMENTS/AUDIO/CROP/APPLIED EFFECTS/CLIP INFO), Anchor X/Y, Mask/Blend Mode/Masks (0)/TIME REMAPPING, applied-effect count + BYPASS, closed Clip Info with Type/Timeline rows. Mutation-checked `verify/R12_test.txt`. Crop 96.33% / 96.07% indicative. |
| **Right Sidebar: Text Tab** | (1376.3, 59, 73.2×29 tab) | 1 | Placeholder (~10%) | **Unit-tested / Integration-tested (R13)** | DTO bound from `Clip.details`; exact React defaults (`Heading and some body`, `21 characters`, `Inter Variable`, weight `400`, face `Regular`, size `120 px`); 8 sections in exact order; 9 preset chips plus 3 coloured treatments; empty/caption branches. Mutation-checked green tail in `verify/R13_test.txt`. Crop superimposition 95.65% indicative; GPUI-side geometry ≤1 px not yet proven. |
| **Right Sidebar: Subtitle Tab (Edit)** | (1449.5, 59, 73.2×29 tab) | 1 | Placeholder (~10%) | **Unit-tested / Integration-tested (R14)** | Data-bound caption text (`Welcome to Octavius Studio the video editor`, `43 characters`), Inter/400/Regular/48, Caption Preview, 8 sections in React order, Mode Straight. Mutation-checked `verify/R14_test.txt` (a vacuous first guard was found and rebuilt). Crop superimposition 93.32% indicative; GPUI-side ≤1 px not proven. |
| **Right Sidebar: Subtitle Animations** | (1349.2, 103, 92.9×36 tab) | 1 | Missing (0%) | **Missing** | 12 typed animation cards (None, Slide Up/Down/Left/Right, Pop Up/Down, Zoom In/Out, Typewriter, Spin, Flip, Rotation). (WP-2). |
| **Right Sidebar: Subtitle Presets** | (1442.1, 103, 73.5×36 tab) | 1 | Missing (0%) | **Missing** | 24+ caption templates in Neon, Bold, Minimal, Viral, Cinematic, Creator, Retro, Glass. (WP-2). |
| **Right Sidebar: Recording Tab** | (1522.8, 59, 73.2×29 tab) | 1 | Placeholder (~10%) | **Unit-tested / Integration-tested (R17)** | 64px four-tool rail (Scene/Motion/Cursor/Annotations), Scene header, exact adoption copy, 28px `bg-foreground/[0.08]` button. Visual comparison found and fixed a wrong purple button. Mutation-checked `verify/R17_test.txt`. Crop 95.06% indicative. |
| **Timeline Clip Context Menu** | (670, 262, 220×623.5) | 10001 | Missing (0%) | **Missing** | 29 rows, 1px separators, checked/disabled states. (WP-5). |
| **Label Submenu** | (893, 834, 140×355) | 110 / 10002 | Missing (0%) | **Missing** | 14 swatches: Aqua, Blue, Cyan, Green, Magenta, Olive, Orange, Purple, Red, Rose, Sky Blue, Tan, Yellow, None. (WP-5). |
| **Track-Header Context Menu** | (460, 738, 160×115) | 10001 | Missing (0%) | **Missing** | Add Track, Delete Track, Toggle Video Output, Toggle Audio Output. (WP-5). |
| **Expansion / Scrim Animation** | (80, 100, 1440, 700) | 9998/9999 | Missing (0%) | **Missing** | 420ms flight, 480ms scrim, cubic-bezier timing. Documented approximation for GPUI 0.2.2. (WP-7). |

---

## 3. Work Package Execution Register

- [x] **Phase 0 & Recon**: Decisions 1-9 recorded in `DECISIONS_GPUI_PORT.md`; baseline captured; vertical seams fixed to 16px; export & shortcuts overlays verified.
- [ ] **WP-1**: Data-bind the three right-sidebar tabs (`Text`, `Subtitle ▸ Edit`, `Recording`, `Effect Controls`).
- [ ] **WP-2**: Subtitle Animations (12 cards) and Presets (24+ templates) catalogues.
- [ ] **WP-3**: Correct the Transitions panel model (remove Auto/Start/End/Between, durations; grouped list + banner).
- [ ] **WP-4**: Correct Keyframes fields (7 React properties: Position X/Y, Scale, Rotation, Anchor X/Y, Opacity).
- [ ] **WP-5**: Context menus and submenus (29-row clip menu at z=10001, Label submenu, track-header menu).
- [ ] **WP-6**: Timeline chrome defaults (Keyframe Editor strip hidden by default, icon-only 32px buttons).
- [ ] **WP-7**: Expansion / scrim animation approximation.
- [ ] **WP-8**: Effects catalogue and custom panels.
- [ ] **WP-9**: Native ingest boundary (preserve exact fallback copy; mark deferred).
- [ ] **WP-10**: Full verification, visual capture at 1600×900 and 1536×864, checklist status correction.

---

## 4. R13 — Text tab: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/measurements/R13_check.json` | Class `Placeholder`; 9 concrete deltas vs `S004_text_tab.png` + `text-section.tsx`. |
| IMPLEMENT | `ui/text_tab.rs`, `ui/text_tab_model.rs`, `ui/text_tab_sections.rs`, `design_tokens.rs` | Typed `TextPanelDto` derived from `Clip.details`; removes all hardcoded React-bound values; 3 modules each ≤320 lines; `cargo build` exit 0. |
| VERIFY | `verify/R13_test.txt` | 4 tests green; mutation `fontSize 120→48` reddens `defaults_match_react_text_clip`; restore green. |
| SUPERIMPOSE | `captures/react/S004_text_tab.png` ↔ `captures/gpui/G015_text_tab_1600x900.png`; `measurements/R13_textbox_compare.json`; `captures/superimpose/R13_textbox_blend.png` | 95.65% indicative crop parity on the text-box landmark; MAE 11.088; dominant-colour delta 1.43. **Indicative only** — GPUI client is 1539×844 at a different scale, so ≤1 px geometry is not proven by this number. |
| REGISTER | This row + `AUTONOMOUS_STATE.json` | Status: `Unit-tested · Integration-tested`. Not `Independently audited`. |

**Known limitations:** right-aligned field values fall outside the captured GPUI client; Lucide align icons are text-glyph approximations; section open/closed state is hard-coded to the base capture rather than bound to `ui/panels.rs` drawer flags. **Next:** bind the drawer flags, then attempt a rect pair ≤1 px and an independent audit before claiming `Implemented`.

### R28 — Effects catalogues: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R28_check.json` | Tab rail counts 122/32/112, 21 React categories, ADJUST rows exact. |
| IMPLEMENT | `ui/effects_catalogue_model.rs`, `ui/media_panel.rs`, `shell.rs` (`effects_tab` verify state) | Replaced 8-group placeholder with React tab rail, search field, 21 groups with counts and ADJUST rows; `cargo build` exit 0. |
| VERIFY | `verify/R28_test.txt` | 2 tests green; 122→120 mutation reddens; restore green. |
| SUPERIMPOSE | `S003_media_effects.png` ↔ `G027_effects_tab_1600x900.png`; `R28_effects_*` | 95.24% indicative, MAE 12.136. |
| REGISTER | This row + state | `Unit-tested · Integration-tested` — only ADJUST rows enumerated; custom panels Deferred. |

### R21 — Expansion / scrim / FLIP: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R21_check.json` | Seven expansion constants matched from `panel-expand-animation.ts`. |
| IMPLEMENT | `ui/expansion_model.rs`; existing `shell.rs` overlay unchanged | Added the missing mutation-checked owner. |
| VERIFY | `verify/R21_test.txt` | 1 test green; `EXPAND_MAX_W 800→780` reddens; restore green. |
| SUPERIMPOSE | `S012_expand_timeline.png` ↔ `G008_expand_timeline_1600x900.png`; `R21_expand_*` | 95.64% indicative, MAE 11.121. |
| REGISTER | This row + state | `Approximation` — FLIP and backdrop-blur are not available in GPUI 0.2.2. |

### R11 — Editing rail: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R11_check.json` | Eight tools, separators before indexes 4 and 6. |
| IMPLEMENT | `ui/editing_rail_model.rs`, `timeline_view.rs` (renderer-owned separator constant) | Separators now driven by a testable constant; `cargo build` exit 0. |
| VERIFY | `verify/R11_test.txt` | 2 tests green; `[4,6]→[5,6]` mutation reddens; restore green. A vacuous first guard was rebuilt. |
| SUPERIMPOSE | `S001_base.png` ↔ `G000_base_1600x900.png`; `R11_rail_*` | 92.93% indicative, MAE 18.026. |
| REGISTER | This row + state | `Unit-tested · Integration-tested` — Lucide glyphs are approximations. |

### R10 — Media toolbar: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R10_check.json` | Ten 32px buttons, 8px gap/radius, React order. |
| IMPLEMENT | `ui/media_toolbar_model.rs`, `shell.rs` (wired constants) | Glyph order and button geometry owned by the model; `cargo build` exit 0. |
| VERIFY | `verify/R10_test.txt` | 2 tests green; `BUTTON_W 32→30` reddens; restore green. |
| SUPERIMPOSE | `S001_base.png` ↔ `G000_base_1600x900.png`; `R10_toolbar_*` | 94.28% indicative, MAE 14.578. |
| REGISTER | This row + state | `Unit-tested · Integration-tested` — Lucide glyphs are approximations, not pixel-exact. |

### R23 — Keyframe Editor strip: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R23_check.json` | React contract: hidden until requested; 8 geometry constants (176/150/320/210/30/26/22/5). |
| IMPLEMENT | `ui/keyframe_strip_model.rs`; existing `shell.rs`/`geometry.rs` unchanged after mutation restore | Already matched React; added the missing ownership/tests. |
| VERIFY | `verify/R23_test.txt` | 2 tests green; `KEYFRAME_DEFAULT_H 210→200` reddens; restore green. |
| SUPERIMPOSE | `G000_base_1600x900.png` (no strip) and `G026_keyframe_strip_1600x900.png` (strip docked below timeline, cut by 844px client) | No meaningful crop for the open state; default-hidden proven by base capture + test. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R26 — Track-header menu: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R26_check.json` | Four exact row labels + separator position from `S015_track_context.png`. |
| IMPLEMENT | `ui/track_menu_model.rs`, `context_menus.rs` (overlay fix), `shell.rs` (verify origin) | Track menu now renders; `cargo build` exit 0. |
| VERIFY | `verify/R26_test.txt` | 1 test green; `Add Track → Add Track...` mutation reddens; restore green. |
| SUPERIMPOSE | `S015_track_context.png` ↔ `G025_track_context_1600x900.png`; `R26_menu_*` | 91.97% indicative, MAE 20.475. |
| REGISTER | This row + state | `Unit-tested · Integration-tested` — **not 100%**: row icons still missing. |

### R25 — Label submenu: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R25_check.json` | 14 exact swatch names + colours from `clip-context-menu.tsx:210-228`. |
| IMPLEMENT | `ui/label_submenu_model.rs`, `context_menus.rs` (already correct data), `shell.rs` (verify origin) | Submenu now visible after R24 overlay fix; `cargo build` exit 0. |
| VERIFY | `verify/R25_test.txt` | 1 test green; `Sky Blue → Sky` mutation reddens; restore green. |
| SUPERIMPOSE | `timeline-label-submenu.png` ↔ `G024_label_submenu_1600x900.png`; `R25_submenu_*` | 92.38% indicative, MAE 19.442. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R24 — Clip context menu: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R24_check.json` | 28 rows, 14 label swatches, exact disabled/checked sets from `clip-context-menu.tsx`. |
| IMPLEMENT | `ui/context_menu_model.rs`, `ui/context_menus.rs`, `shell.rs` (verify origin) | Fixed the menu never rendering (flex child → positioned overlay), corrected six disabled states, separate Label arrow; `cargo build` exit 0. |
| VERIFY | `verify/R24_test.txt` | 2 tests green; disabled-state mutation reddens; restore green. |
| SUPERIMPOSE | `S011_clip_context.png` ↔ `G023_clip_context_1600x900.png`; `R24_menu_*` | 94.79% indicative, MAE 13.298. |
| REGISTER | This row + state | `Unit-tested · Integration-tested` — **not 100%**: per-row Lucide icons are still missing, so the context-menu gate is NOT satisfied. |

### R19 — Keyframes panel: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R19_check.json` | Clip header, Animation tracks row, 7 motion lanes (4 visible in base capture), SELECTED KEYFRAME + AUTO, TIMELINE. |
| IMPLEMENT | `ui/keyframes_model.rs`, `ui/keyframes_panel.rs`, `shell.rs` (`keyframes_panel` verify state) | Purple clip dot + action glyphs, Animation tracks/0 animated, 4-lane viewport, purple diamond + AUTO, centred hint glyph; `cargo build` exit 0. |
| VERIFY | `verify/R19_test.txt` | 1 test green; VISIBLE_MOTION_ROWS 4→5 reddens; restore green. |
| SUPERIMPOSE | `S009_keyframes.png` ↔ `G022_keyframes_panel_1600x900.png`; `R19_keyframes_*` | 97.48% indicative, MAE 6.416 — highest parity so far. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R20 — Curve panel: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R20_check.json` | Exact empty-state strings, header/property/footer geometry from `curve-tab.tsx`. |
| IMPLEMENT | `ui/curve_model.rs`, `ui/keyframes_panel.rs`, `shell.rs` (`curve` verify state) | Purple clip dot, PROPERTY row, centred empty state with Add Keyframes, muted Reset/Revert/Apply footer; `cargo build` exit 0. |
| VERIFY | `verify/R20_test.txt` | 1 test green; helper-string mutation reddens; restore green. |
| SUPERIMPOSE | `S010_curve.png` ↔ `G021_curve_1600x900.png`; `R20_curve_*` | 95.96% indicative, MAE 10.3. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R18 — Transitions panel: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R18_check.json`, `verify/compare_transition_names.py` | GPUI catalogue already matches React exactly: 112 entries, identical names/order, groups Dissolve 17 / Wipe 16 / Lights 16 / Grunge 10 / Transformers 42 / Immersive 11. |
| IMPLEMENT | `ui/transitions_model.rs` (tests only); existing `ui/transitions_panel.rs` unchanged after mutation restore | No data rewrite needed; added the missing evidence/ownership. |
| VERIFY | `verify/R18_test.txt` | 2 tests green; mutation `DISSOLVE → DISSOLV` reddens; restore green. |
| SUPERIMPOSE | `S001_base.png` ↔ `G000_base_1600x900.png`; `R18_rows_*` | 95.8% indicative, MAE 10.712. Rows interleave slightly because row spacing differs; recorded, not claimed ≤1px. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R16 — Subtitle/Presets gallery: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R16_check.json` | 30 presets, first four exact, 120px canvas + #0E0E12 footer. |
| IMPLEMENT | `ui/subtitle_preset_model.rs`, `ui/subtitle_catalog.rs`, `shell.rs` (verify state) | 120px preview with colour wash, white name + capitalised category footer, React card order/borders; `cargo build` exit 0. |
| VERIFY | `verify/R16_test.txt` | 2 tests green; mutation 120→100 reddens; restore green. |
| SUPERIMPOSE | `S007_subtitle_presets.png` ↔ `G020_subtitle_presets_1600x900.png`; `R16_cards_*` | 94.81% indicative, MAE 13.239. Per-template canvas animation is native-only and Deferred. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R15 — Subtitle/Animations gallery: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R15_check.json` | None + 12 animation cards, exact React inline geometry and colours. |
| IMPLEMENT | `ui/subtitle_animation_model.rs`, `ui/subtitle_catalog.rs`, `shell.rs` (verify state) | 84px #0E0E12 preview with 15px "Your Text Here", #1D1D23 footer with name + capitalised category, React card order, selected border; `cargo build` exit 0. |
| VERIFY | `verify/R15_test.txt` | 2 tests green; mutation 84→72 reddens; restore green. |
| SUPERIMPOSE | `S006_subtitle_animations.png` ↔ `G019_subtitle_animations_1600x900.png`; `R15_cards_*` | 95.95% indicative, MAE 10.317. Visual comparison found and fixed an 8-bit-hex colour-channel bug and flex-shrink compression before registration. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R12 — Effect Controls tab: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R12_check.json` | 7 concrete deltas vs `S001_base.png` + React section sources. |
| IMPLEMENT | `ui/effect_controls_model.rs`, `ui/panels.rs`, `shell.rs` (verify state) | DTO-driven inspector: no COLOR on video, Anchor X/Y, mask block, TIME REMAPPING, correct rows/count/labels, closed Clip Info; `cargo build` exit 0. |
| VERIFY | `verify/R12_test.txt` | 3 tests green. First mutation stayed green → **vacuous guard** (asserted the same constant used to build the value); rebuilt with literal assertions; new mutation reddens (`Anchor Point` vs `Anchor X`); restore green. |
| SUPERIMPOSE | `S001_base.png` ↔ `G018_effect_controls_1600x900.png`; `R12_motion_*` and `R12_opacity_*` | Motion 96.33% (MAE 9.352), Opacity/mask 96.07% (MAE 10.03). Indicative triage only; the 316.8px panel overflows the 1539px client so the right edge is cut. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R17 — Recording tab: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R17_check.json` | Class `Placeholder`; missing rail + wrong button style/source. |
| IMPLEMENT | `ui/recording_tab.rs`, `ui/recording_tab_model.rs`, `design_tokens.rs` | Four-tool rail, Scene header, adoption view, 28px muted ActionButton; `cargo build` exit 0. |
| VERIFY | `verify/R17_test.txt` | 1 test green; mutation reddens; restore green. |
| SUPERIMPOSE | `S008_recording_tab.png` ↔ `G017_recording_tab_1600x900.png`; `measurements/R17_recording_compare.json` | 95.06% indicative, MAE 12.604. Blend exposed the purple-button defect, which was fixed. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R14 — Subtitle/Edit tab: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R14_check.json` | Class `Placeholder`; 6 concrete deltas vs `S005_subtitle_edit.png` + `subtitle-edit-panel.tsx`. |
| IMPLEMENT | `ui/subtitle_tab.rs` (296 lines), `ui/subtitle_tab_model.rs` (142), `shell.rs`, `panels.rs` | Typed `SubtitlePanelDto` from `Clip.details`; caption preview, 8-section order, Mode; `cargo build` exit 0. |
| VERIFY | `verify/R14_test.txt` | 3 tests green. First mutation stayed green → **vacuous guard** (test supplied `fontSize` explicitly); rebuilt so defaults are the invariant; new mutation reddens 120 vs 48; restore green. |
| SUPERIMPOSE | `S005_subtitle_edit.png` ↔ `G016_subtitle_tab_1600x900.png`; `measurements/R14_textbox_compare.json` | 93.32% indicative, MAE 17.031. Widened verify panel makes text wrap on one line vs React's two — recorded limitation. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`, not independently audited. |

### R04 — 9 menu rails / submenus / stubs: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R04_check.json` | 9 navbar headers, 9 vertical rail labels, 6 horizontal rail labels, 9 search placeholders; React capture has `actResult.clicked = false` so the visible landmark is the navbar header rail. |
| IMPLEMENT | `ui/menu_rails_model.rs` (new typed constant owner + tests), `ui/menu_rails.rs` | Rail labels, glyphs and placeholders owned by testable constants; stubs stay disabled; `cargo build` exit 0. |
| VERIFY | `verify/R04_test.txt` | 2 tests green; `VERTICAL_RAIL_ITEMS[0] "Audios"→"Audio"` reddens; restore green. |
| SUPERIMPOSE | `S013_menu_rails.png` ↔ `G002_menu_rails_1600x900.png`; `measurements/R04_menu_compare.json`; `captures/superimpose/R04_menu_blend.png` | 92.95% indicative, MAE 17.977 on the 9-item navbar header rail. React rail drawer was never opened, so drawer internals are verified by typed constants, not drawer-to-drawer pixels. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. Note: capture scenario name corrected to `menu-rails` (hyphen) to match `shell.rs` verify state; the base-state capture matches React's unopened drawer. |

### R27 — Video Scopes floating window: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R27_check.json` | Window title/rect/z, exact 2x2 card titles+tags, 6px grid gap, `#111214` background from `S084_video_scopes_window.png` + `05_SCOPES.md:37-288`. New React capture added via `video_scopes` scenario (Window ▸ Video Scopes). |
| IMPLEMENT | `ui/scopes_model.rs` (new typed title/card/grid constants + tests), `shell.rs` (`scopes_overlay` wired to constants) | Card titles, tags, grid gap/pad and window title are owned by testable constants; `cargo build` exit 0. |
| VERIFY | `verify/R27_test.txt` | 2 tests green; `SCOPE_CARDS[2] "Vectorscope"→"Vector Scope"` reddens; restore green. |
| SUPERIMPOSE | `S084_video_scopes_window.png` ↔ `G012_video_scopes_1600x900.png`; `measurements/R27_scopes_compare.json`; `captures/superimpose/R27_scopes_blend.png` | 97.62% indicative, MAE 6.057. Title bar and 2x2 grid align; React axis labels/grid traces are absent in GPUI (native live scopes are Deferred). |
| REGISTER | This row + state | `Unit-tested · Integration-tested` — live scope traces are native-only / Deferred. |

### R02 — Navbar / menus / pills: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R02_check.json` | 48px navbar, 9 menu headers, 4 workspace pills, Export/Agent X labels. |
| IMPLEMENT | `ui/navbar.rs` (typed pill/menu constants wired into renderer) | Constants drive the rendered rail. |
| VERIFY | `verify/R02_test.txt` | `ui::navbar::tests` green; pill-order mutation reddens; restore green. |
| SUPERIMPOSE | `S001_base.png` ↔ `G000_base_1600x900.png`; `R02_navbar_*` | 91.51% indicative, MAE 21.659 — visible label drift remains; ≤1px not proven. |
| REGISTER | This row + state | `Unit-tested · Integration-tested` — needs a future label-drift pass. |

### R03 — Window menu dropdown: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R03_check.json` | 260px min width, 28px rows, 10 exact items, 6 checked in base. |
| IMPLEMENT | `ui/navbar.rs` (`WINDOW_MENU_ITEMS`) + `shell.rs` (`window_dropdown_overlay` absolute backdrop) | Overlay renders. |
| VERIFY | `verify/R03_test.txt` | `ui::navbar::tests::window_menu_order_matches_spec` green; mutation reddens; restore green. |
| SUPERIMPOSE | `S002_file_menu.png` ↔ `G001_file_menu_1600x900.png`; `R03_menu_*` | 92.64% indicative, MAE 18.778. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R07 — Source Monitor: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R07_check.json` | Exact empty strings + 120/24/28 geometry from `source_monitor.json`. |
| IMPLEMENT | `ui/panels.rs` (`SOURCE_MONITOR`, `SOURCE_EMPTY_HINT`, `SOURCE_*` constants) | Constants drive the rendered panel. |
| VERIFY | `verify/R07_test.txt` | `ui::panels::tests::constants_match_reference_copy` green; mutation reddens; restore green. |
| SUPERIMPOSE | `S001_base.png` ↔ `G000_base_1600x900.png`; `R07_source_*` | 98.55% indicative, MAE 3.7 — highest shell parity. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R09 — Media/Project panel: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R09_check.json` | Tabs, search, VIDEO/AUDIO groups, empty copy, Create New items. |
| IMPLEMENT | `ui/panels.rs` (`MEDIA_EMPTY_TITLE/BODY`, `CREATE_NEW_ITEMS`) + `ui/media_panel.rs` | Constants drive the rendered panel. |
| VERIFY | `verify/R09_test.txt` | `ui::panels::tests` green; mutation reddens; restore green. |
| SUPERIMPOSE | `S001_base.png` ↔ `G000_base_1600x900.png`; `R09_media_*` | 94.73% indicative, MAE 13.445. |
| REGISTER | This row + state | `Unit-tested · Integration-tested` — real thumbnails Deferred. |

### R22 — Timeline header / ruler / playhead: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R22_check.json` | 28px ruler, 140px track labels, 14px playhead, 10px/s, HH:MM:SS:FF labels. |
| IMPLEMENT | `timeline_view.rs` + `geometry.rs` (typed tick/playhead/ruler functions) | Functions drive the rendered ruler/playhead. |
| VERIFY | `verify/R22_test.txt` | `timeline_view::tests` green; the first mutation targeted `timeline_view::tests` and stayed green (**vacuous**) — rebuilt against the constant owner `geometry::tests::timeline_constants_match_react_source`, where `PX_PER_SECOND 10→9` reddens; restore green. |
| SUPERIMPOSE | `S001_base.png` ↔ `G000_base_1600x900.png`; `R22_timeline_*` | 94.34% indicative, MAE 14.421. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R01 — Window shell / 3-column split / seams: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R01_check.json` | Shell rect contract, 25/55/20 split, 8px horizontal / 16px vertical handles; seam edges measured at y=300 on both captures. |
| IMPLEMENT | `geometry.rs` (existing typed constants wired into `shell.rs` split layout) | No data rewrite needed; `PANEL_GAP_VERTICAL` drives actual gaps and handle sizes. |
| VERIFY | `verify/R01_test.txt` | 6 tests green; `PANEL_GAP_VERTICAL 16→14` reddens; restore green. |
| SUPERIMPOSE | `S001_base.png` ↔ `G000_base_1600x900.png`; `measurements/R01_seam_compare.json`; `captures/superimpose/R01_seam_blend.png` | 96.89% indicative, MAE 7.926 on the left↔center seam landmark. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R06 — Keyboard Shortcuts dialog: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R06_check.json` | 420×305 dialog, z=10060, six exact rows/keycaps, Close button, source-only controls absent. New React capture via `shortcuts_dialog` scenario. |
| IMPLEMENT | `shell.rs` (`shortcuts_dialog_overlay` absolute backdrop + card) | Exact row strings and keycaps. |
| VERIFY | `verify/R06_test.txt` | `defaults_match_react` was **vacuous** (omitted `shortcuts_dialog_open`); guard rebuilt to assert it. Mutation false→true now reddens; restore green. |
| SUPERIMPOSE | `S099_shortcuts_dialog.png` ↔ `G004_shortcuts_dialog_1600x900.png`; `measurements/R06_shortcuts_compare.json` | 96.13% indicative, MAE 9.866. Rows align but are vertically offset ~15px; recorded, not claimed ≤1px. |
| REGISTER | This row + state | `Unit-tested · Integration-tested`. |

### R05 — Export popover: five-stage evidence (2026-11-24)

| Stage | Artifact | Result |
|---|---|---|
| CHECK | `measurements/R05_check.json` | 240×152 popover, "Export settings", MP4/JSON selector, Export button. New React capture via `export_popover` scenario. |
| IMPLEMENT | `shell.rs` (`export_popover_overlay`) | Fixed a real defect: the overlay was added to the root but never painted. Root cause: GPUI 0.2.2 does not lay out an absolutely-positioned flex child inside a zero-size absolute backdrop; the overlay now uses a full-size flex backdrop (`inset_0` + `w_full`/`h_full`) and an absolutely positioned, explicitly sized card. `cargo build` exit 0. |
| VERIFY | `verify/R05_test.txt` | `ui::navbar::tests::export_label_is_export_never_download` green; mutation reddens; restore green. |
| SUPERIMPOSE | `S100_export_popover.png` ↔ `G003_export_popover_1600x900.png`; `measurements/R05_export_compare.json` | 89.21% indicative, MAE 27.524. GPUI card is larger and offset left/down because the client is 1539×844 at a different scale; recorded, not claimed ≤1px. |
| REGISTER | This row + state | `Unit-tested · Integration-tested` — GPUI absolute-positioning scale offset is a documented approximation. |



