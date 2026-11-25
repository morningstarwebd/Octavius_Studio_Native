# 10 — Element-by-element implementation protocol

**CHECK → IMPLEMENT → VERIFY → SUPERIMPOSE → REGISTER**

> This is the execution playbook for turning the atlas into code. It works at the level of a
> **single UI element** — one button, one tab, one slider, one menu row — so that no element can be
> marked done because "the panel looks close". Every element passes through five stages, and each
> stage produces a named artifact. An element is not finished until all five artifacts exist.

---

## 0. The one-sentence rule

> **Never implement an element from memory.** For every element: read its React source and measured
> rect (`CHECK`), write a typed Rust DTO + renderer (`IMPLEMENT`), prove it with a test whose guard
> reddens when broken (`VERIFY`), prove it visually with a rect-matched blend/diff against a fresh
> capture of both apps (`SUPERIMPOSE`), and write the row with the evidence paths (`REGISTER`).

---

## 1. The five-stage loop

| Stage | Input | Action | Output artifact | Gate to advance |
|---|---|---|---|---|
| **1 · CHECK** | Registry row Rxx; volume 02 scenario; `measurements/*.json`; React source | Measure + classify the element | `measurements/<element>_check.json` + a delta spec table | Every cell of the check card (§3.1) filled; class assigned |
| **2 · IMPLEMENT** | Delta spec | Typed DTO + GPUI renderer + handler | Rust diff in ≤320-line module | `cargo check` green; no static literal remains |
| **3 · VERIFY** | Rust diff | Unit + contract + mutation tests | `verify/<element>_test.txt` with verbatim tail | Guard reddens when broken, greens when restored |
| **4 · SUPERIMPOSE** | Fresh GPUI build + fresh React capture | Rect-matched blend/diff | `captures/react/<s>_<el>.png`, `captures/gpui/<g>_<el>.png`, `measurements/<el>_compare.json`, blend + diff | Rect ≤1 px; strings/counts exact; MAE explained |
| **5 · REGISTER** | All four artifacts | Update the ledger row | `PARITY_LEDGER.md` + registry 06 row | Eight-state classification + evidence paths present |

A stage is **never skipped**. A failing gate means the element goes back to the stage where the
evidence was missing — never forward with a note.

---

## 2. The unit of work: what counts as "an element"

An **element** is one renderable control with a stable id that can be individually measured,
string-checked, tested and screenshotted. Examples: the `Text` tab button, one `Slide Up` animation
card, one `Cross Dissolve` transition row, the `Enable` row in the clip context menu, the
`Import media` button, the timeline playhead.

A **panel** is a container of elements; a panel passes only when every element in it passes.

### 2.1 Element taxonomy

| Class | React source anchor | GPUI target module | Instances in base state (measured) |
|---|---|---|---|
| Button (icon-only 32 px) | `media_toolbar.json`, `editing_toolbar.json` | `timeline_view.rs`, `ui/media_panel.rs` | 10 + 8 + separators |
| Button (text/pill) | `navbar.json`, `08_MENUS_TOOLBARS.md` | `ui/navbar.rs` | 4 pills, Agent X, Export |
| Tab (with underline highlight) | §2 tab rects in registry 06 | `ui/effect_controls.rs`, `ui/transitions_panel.rs`, `ui/subtitle_tab.rs` | 7 + 3 sub-tabs |
| Icon | `research/08_MENUS_TOOLBARS.md` (Lucide names) | inline glyph / path renderer | ~40 |
| Numeric / slider | `text.json`, `effect_controls.json`, `research/07_CONTROLS.md` | `ui/effect_controls.rs`, `ui/text_tab.rs` | 7 in Effect Controls base |
| Text input / textarea | `text.json`, `subtitle.json` | `ui/text_tab.rs`, `ui/subtitle_tab.rs` | 2 base, ~53 viewport-wide |
| Checkbox / toggle | `text.json` (5), effect rows | `ui/text_tab.rs`, `ui/effect_controls.rs` | 5 base |
| Select / combobox | `effect_controls.json` (Blend Mode, blurDimensions) | `ui/effect_controls.rs` | 1+ base |
| Menu / menuitem | `window_menu.json`, `research/08` | `ui/menu_rails.rs`, `ui/context_menus.rs` | 9 headers, 29 clip rows, 14 swatches |
| Drawer / section | `research/03`, `16_PANEL_DRAWER_RESEARCH.md` | `ui/effect_controls.rs`, `ui/keyframes_panel.rs` | MOTION…APPLIED EFFECTS (7) |
| Panel (frame + z) | `panel-spec.schema.json`, registry 06 §2 | `shell.rs`, `ui/*` | 8 |
| Scroll container | `05_ANIMATION_AND_MOTION_ATLAS.md §scroll` | `.overflow_y_scroll().id(...)` | timeline, panels, effect list |
| Animation / motion | `05_ANIMATION_AND_MOTION_ATLAS.md` | `shell.rs` (approximation) | expansion, genie, hover |
| Colour / gradient | `04_COLOR_AND_GRADIENT_ATLAS.md` | `design_tokens.rs` | every element |

---

## 3. STAGE 1 — CHECK

### 3.1 The universal check card (fill for every element, no blanks)

```yaml
element_id:        R13_text_fontsize_input        # stable, used in all 5 stages
class:             numeric | button | tab | ...
react_source:      apps/editor-ui/src/features/editor/.../file.tsx:123
built_export_evidence: captures/react/S004_text_tab.png
measured_rect:     { x: ..., y: ..., w: ..., h: ... }   # from measurements/*.json
strings:           ["Size", "px", "80"]                 # verbatim, exact casing
control_model:     { min: 1, max: 500, step: 1, default: 80, unit: "px" }
state:             { default: ..., selected: false, checked: false, disabled: false, hidden: false }
z_layer:           ...                                  # re-measured, not assumed
colours:           { bg: "#...", text: "#...", border: "#...", hover: "#...", active: "#..." }
interconnections:  opens: [...], reads: [...], writes: [...], command: "EditorCommand::..."
animation:         { duration_ms: ..., easing: "...", trigger: "...", gpuifeasible: ... }
gpi_current:       { file: panels.rs:NNN, code: "static '80' literal" }
classification:    Placeholder | Wrong model | Wrong geometry | Missing | Near | Correct
quirk_to_preserve: none | "16px seam" | "stub disabled" | ...
native_only:       false | true (with blocker)
```

If any field cannot be filled, the element is **not checked** — go read the source / re-measure /
re-capture. "Unknown" is not an acceptable value.

### 3.2 Per-class checklists

**Buttons (icon-only and text/pill)**
- [ ] Exact width/height (`32×32` for icon buttons; measure pill buttons).
- [ ] Exact icon: Lucide component name and `size` prop from source; note that GPUI uses a glyph or
      path — record the closest achievable glyph and the deviation.
- [ ] `aria-label` / `title` / tooltip string, verbatim (e.g. `Currently not available` on stubs).
- [ ] States: default, hover (colour/opacity), active/pressed, disabled (dimmed + no handler),
      selected/focused (ring).
- [ ] Handler/command fired (`EditorCommand::...` from `research/09_BACKEND.md`).
- [ ] Group context: is it one of a 10-button toolbar, 8-tool rail, or 4-pill navbar? Siblings'
      gap and separator positions matter.

**Tabs**
- [ ] Exact rect from registry 06 §2 (e.g. Text `1376.3,59,73.2×29`).
- [ ] Active underline: colour `#A78BFA`, height `2 px`, full tab width.
- [ ] Inactive text colour (`muted_foreground`) vs active (`foreground`), font weight
      (`SEMIBOLD` vs `NORMAL`).
- [ ] Default selected index. Radix tabs need a real pointer sequence — see §4.2.
- [ ] Sub-tab bar offset (y=103, h=36 for subtitle sub-tabs).

**Numerics / sliders**
- [ ] Value model: min, max, step, default, unit, decimal places (`Position X`: −…, `0`, `px`).
- [ ] Track and thumb geometry, filled portion colour, stopwatch/keyframe diamond affordance.
- [ ] Drag behaviour and keyboard increment.
- [ ] Whether a keyframe can be attached (stopwatch) — this changes the element's model.

**Inputs / textareas**
- [ ] Placeholder string verbatim (`Enter text...` is a GPUI placeholder defect; React's real text
      is data-bound, e.g. `Title Text`).
- [ ] Live character count format: `N characters` (14 for `Title Text`).
- [ ] Font, size, line-height, padding, border, focus ring.

**Checkboxes / toggles**
- [ ] Count (Text tab has exactly 5), checked state, label string, hit area.

**Menus / menuitems**
- [ ] Menu rect and z (`clip_context` 670,262,220×623.5 z=10001; Label z=110 suspect).
- [ ] Every row string verbatim + state (checked/disabled/has-submenu).
- [ ] 1 px separators; hover background; submenu trigger (hover) and rect.
- [ ] Order must match the DOM exactly — row order is an acceptance check.

**Drawers / sections**
- [ ] `default_open` (Effect Controls sections open; Keyframe TIMELINE collapsed **true**; Curve
      Presets **false**).
- [ ] Chevron glyph `▾`/`▸`, header height (26 px), body conditional render.

**Panels**
- [ ] Rect at both viewports; z-layer; expansion formula; visibility flag; resizable seams.

**Scroll containers**
- [ ] Direction, `.id(...)` requirement, sticky/fixed behaviour, coupled scroll to other panels.

**Animations**
- [ ] duration, easing, trigger, properties, `ui_chrome` flag, GPUI feasibility
      (implementable / approximation / impossible).

### 3.3 Classification decision tree

```
Is there any code for it in apps/native-gpui?
├─ NO  → Missing
└─ YES
   ├─ Is it a hardcoded literal where React binds data? → Placeholder
   ├─ Is the interaction model different (e.g. Apply-at vs plain list)? → Wrong model
   ├─ Is the rect/count/z off by >1px or wrong? → Wrong geometry
   ├─ Is it within 1px but wrong colour/string nuance? → Near
   └─ Strings, counts, rect, state, behaviour all exact → Correct (then prove with stages 3–4)
```

---

## 4. STAGE 2 — IMPLEMENT

### 4.1 DTO-first rule

Before touching a renderer, define the typed datum. Example for the Text tab font-size input:

```rust
// apps/native-gpui/src/ui/text_tab.rs (or a dedicated dto module)
#[derive(Clone, Debug, PartialEq)]
pub struct NumericFieldDto {
    pub id: &'static str,       // stable element id, also GPUI element id
    pub label: &'static str,    // verbatim React string, e.g. "Size"
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub unit: &'static str,     // "px", "%", "°"
    pub decimals: u8,
    pub disabled: bool,
    pub keyframable: bool,      // stopwatch affordance
}
```

Rules: enums for closed sets; no `HashMap<String, String>` as authoritative state; one owner per
property; invalid DTO → typed error → keep last good state → publish nothing.

### 4.2 GPUI renderer patterns (grounded in the current source)

**Tab bar with underline** (pattern from `ui/effect_controls.rs::render_effect_tabs`):

```rust
pub fn render_tab_bar<T: 'static>(
    tabs: &[TabDto],
    active: usize,
    cx: &mut Context<T>,
    on_tab: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let mut bar = div()
        .id("tab-bar")
        .w_full().h(px(35.5))
        .flex().items_center()
        .border_b_1().border_color(design_tokens::border())
        .bg(design_tokens::muted()).px(px(4.0));
    for (i, t) in tabs.iter().enumerate() {
        let on = i == active;
        bar = bar.child(
            div()
                .id(SharedString::from(format!("tab-{}", t.id)))
                .px(px(8.0)).py(px(4.0)).cursor_pointer()
                .text_size(px(10.0))
                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if on { design_tokens::foreground() }
                            else { design_tokens::muted_foreground() })
                .border_b_2()
                .border_color(if on { design_tokens::primary() }
                              else { gpui::rgba(0x00000000) })  // 0xRRGGBBAA!
                .child(t.label)
                .on_click(cx.listener(move |this, _e, _w, cx| on_tab(this, i, cx))),
        );
    }
    bar.into_any_element()
}
```

**Button (icon-only 32 px)** (pattern from `ui/media_panel.rs`):

```rust
div().id(SharedString::from(id))
    .w(px(32.0)).h(px(32.0))
    .flex().items_center().justify_center()
    .rounded(px(4.0))
    .text_size(px(12.0))
    .text_color(design_tokens::muted_foreground())
    .hover(|s| s.bg(gpui::rgba(0xFFFFFF15)).text_color(design_tokens::foreground()))
    .child(glyph)
    .on_click(cx.listener(move |this, _e, _w, cx| on_click(this, cx)))
```

**Property row / numeric with stopwatch** (pattern from `ui/effect_controls.rs::render_property_row`):

```rust
// value→fraction, clamped; track + filled portion + thumb; unit label; stopwatch id
let pct = ((dto.value - dto.min) / (dto.max - dto.min)).clamp(0.0, 1.0);
// render a div().id(dto.id) with a filled bar of width pct and a numeric label
// showing `format!("{:.decimals$} {}", dto.value, dto.unit)` — exact decimals matter.
```

**Collapsible section** (pattern from `ui/effect_controls.rs::render_section_header`):

```rust
div().id(id).w_full().h(px(26.0)).px(px(10.0))
    .bg(gpui::rgba(0x202027FF)).border_y_1().border_color(design_tokens::border())
    .flex().items_center().gap(px(6.0)).cursor_pointer()
    .child(div().text_size(px(9.0)).text_color(design_tokens::muted_dim())
                .child(if open { "▾" } else { "▸" }))
    .child(div().text_size(px(9.0)).font_weight(FontWeight::BOLD)
                .text_color(design_tokens::foreground()).child(title))
// body is conditionally rendered ONLY when `open` is true
```

**Radix-style tab click in React capture harness** (not GPUI, but needed for stage 4):
`.click()` alone does **not** switch Radix tabs. Use the `window.__CLK` pointer sequence in
`tools/react_capture.mjs` (pointerdown → mousedown → mouseup → pointerup → click). This was
discovered by probe and must not be forgotten when adding new scenarios.

### 4.3 Known GPUI 0.2.2 traps (re-check before every implementation)

- `rgba()` is `0xRRGGBBAA` (cyan borders came from `0x10FFFFFF`).
- No `on_double_click`; use `on_mouse_down` with `event.click_count == 2`.
- `Rgba` has no `.opacity()`; use a literal (`gpui::rgba(0xA78BFA26)`).
- `.overflow_y_scroll()` / `.overflow_x_scroll()` need `.id(...)`.
- `viewport_size()` is logical, `px()` is logical × `scale_factor()` — never alter documented
  geometry to hide a mismatch.
- Video surface must be an owned `WS_POPUP`; `WS_CHILD` hides behind the D3D surface.
- No `backdrop-blur`, `clip-path`, FLIP — record approximation, never claim pixel-exact.

### 4.4 File ownership (one responsibility, ≤320 lines)

| Element class | Owns |
|---|---|
| `ui/navbar.rs` | Navbar buttons, pills, menus trigger |
| `ui/menu_rails.rs` | 9 rails, submenus, stubs, dropdown rows |
| `ui/context_menus.rs` | clip/Label/track menus, rects, z |
| `ui/effect_controls.rs` | 4 tabs, sections, property rows, applied effects |
| `ui/text_tab.rs`, `ui/subtitle_tab.rs`, `ui/subtitle_catalog.rs` | right-sidebar content DTOs |
| `ui/transitions_panel.rs`, `ui/keyframes_panel.rs` | centre panel models |
| `ui/media_panel.rs` | Media/Effects tabs, footer, Create New |
| `timeline_view.rs` | timeline toolbar, ruler, playhead, keyframe strip |
| `shell.rs` | shell, splits, overlays, expansion, z painter order |
| `design_tokens.rs`, `geometry.rs` | colours and geometry constants (single source) |

Grandfathered files >320 lines (`shell.rs` 1,912; `panels.rs` 984; `timeline_view.rs` 700) must be
**decomposed**, never expanded.

### 4.5 Quirk and build-fidelity rules

- Reproduce, never fix: 16 px seams; Rotoscope at `(396,924,1180,820)`; ~50 stubs disabled with
  `Currently not available`; Label submenu z=110 (re-measure first).
- Match the **deployed build**: Keyboard Shortcuts Change/Reset and the AI model picker are
  absent — do not restore them.

---

## 5. STAGE 3 — VERIFY

### 5.1 Test tiers (run in this order; do not run the full suite on a one-line edit)

1. `cargo check -p octavius-gpui` — per edit.
2. Targeted test binary for the touched behaviour.
3. Affected crate tests at the end of the work package.
4. Workspace suite only at acceptance boundaries.

### 5.2 What each element class must assert

| Class | Unit assertions | Contract assertions | Mutation to perform |
|---|---|---|---|
| Button | rect 32×32; glyph string; hover/active colour; handler called | command id equals React handler | change width to 30 → rect test reddens |
| Tab | rect; active underline 2 px `#A78BFA`; default index | tab-switch command + DTO update | swap active index → underline test reddens |
| Numeric | min/max/step/default/unit/decimals; clamped fill % | drag/keyboard updates DTO | change step → value test reddens |
| Input | placeholder/live text; `N characters` count | text writes to DTO, not ignored | change text → count test reddens |
| Checkbox | exact count; checked state; label | toggle writes DTO | flip checked → state test reddens |
| Menu | row count; strings in order; states; rect/z | selecting row fires correct command | delete a row → count test reddens |
| Section | default_open; chevron; body conditional | visibility flag wired | flip default_open → body test reddens |
| Panel | rect at both viewports; z | visibility flag toggles | change rect → geometry test reddens |
| Scroll | `.id(...)` present; direction | scroll coupling | remove `.id` → overflow test reddens |
| Animation | duration/easing/trigger; approximation flag | motion DTO emitted | change duration → motion test reddens |
| Colour | exact `0xRRGGBBAA` token | token referenced, no literal | swap alpha → colour test reddens |

### 5.3 Mutation-check recipe (mandatory for every guard)

```
1. run targeted test                     → GREEN (record tail)
2. break the guard (e.g. set step=2)     → run same test → must be RED
3. restore the guard                     → run same test → must be GREEN
4. save all three tails to verify/<element>_test.txt
```

A guard whose test stays green when broken asserts the wrong thing — rebuild it. Suspiciously clean
numbers (exact 0 delta, perfect parity) get root-caused, never explained away.

### 5.4 Verbatim tail template

```
$ cargo test -p octavius-gpui <element>_test -- --nocapture
running 1 test
test ui::text_tab::tests::fontsize_dto_exact ... ok
test result: ok. 1 passed; 0 failed; 0 ignored
# mutation: step 1→2
test ui::text_tab::tests::fontsize_dto_exact ... FAILED
test result: FAILED. 0 passed; 1 failed
# restored
test ui::text_tab::tests::fontsize_dto_exact ... ok
test result: ok. 1 passed; 0 failed
```

Never report a killed or incomplete run. Never claim green without this tail.

---

## 6. STAGE 4 — SUPERIMPOSE

### 6.1 Fresh captures (order is binding)

```powershell
# 1. serve deployed React export
python -m http.server 3000 --bind 127.0.0.1 --directory apps/editor-ui/out
# 2. headless Chromium with CDP
& 'C:\Users\jishu\AppData\Local\Chromium\Application\chrome.exe' --headless=new --no-sandbox `
  --window-size=1600,900 --remote-debugging-port=9222 `
  --user-data-dir="$env:TEMP\atlas-chrome" about:blank
# 3. React: run the scenario that exposes the element
node docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/react_capture.mjs <scenario> <Sxx_element> 1600 900
# 4. GPUI: rebuild fresh, then capture the matching verify state (or manual state)
cargo build -p octavius-gpui
& docs\UI_PARITY_ATLAS\tools\gpui_capture_all.ps1
```

Both viewports: **1600×900** and **1536×864**, DPR 1. GPUI client captures are ~1539×844 — record
that offset, never hide it.

### 6.2 Rect pair and comparison

Pick the element's rect on each side (from `measurements/*.json` and a visual landmark on the GPUI
capture), then:

```bash
python docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/compare_manual.py \
  docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/captures/react/<Sxx_element>.png \
  docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/captures/gpui/<Gxx_element>_1600x900.png \
  <element_id> <rx> <ry> <rw> <rh> <gx> <gy> <gw> <gh> <element_id>
```

Produces: `_blend.png`, `_diff.png`, `_diff_x3.png`, both rectified crops, and
`measurements/<element_id>_compare.json` with MAE, indicative parity and colour delta.

### 6.3 How to read the evidence

| Observation in blend | Diagnosis | Action |
|---|---|---|
| Single crisp image, no ghosting | geometry + content aligned | proceed to register |
| Two offset copies of text | text geometry/font drift | fix rect/font in IMPLEMENT |
| Ghosted borders, correct text | 1–2 px geometry drift | adjust rect, re-check ≤1 px |
| One side empty/placeholder | element still Placeholder/Missing | back to IMPLEMENT |
| Colour fringe | token mismatch | fix `design_tokens.rs` / `0xRRGGBBAA` |
| Large MAE on preview | known native-only gap | register as `Deferred`, not a defect |

**Indicative parity is triage, not proof.** Geometry ≤1 px is proven by the measurement JSON; the
percentage is never the sole acceptance criterion. Reject any automatic phase-correlation number
(the tool `compare.py` recorded a false peak score 0.013 — do not use it).

---

## 7. STAGE 5 — REGISTER

Append/update one row in `docs/10_UI_PORT_ATLAS/all-about-front-end/PARITY_LEDGER.md` and registry 06:

```markdown
| R13/E07 | Text tab · Font Size numeric input | CHECK: measurements/S004_text_tab.json + text.tsx:NN | IMPLEMENT: ui/text_tab.rs::render_numeric, NumericFieldDto{id:"text-size",label:"Size",value:80,min:1,max:500,step:1,unit:"px",decimals:0} | VERIFY: verify/text_fontsize_test.txt (green; mutation step→2 reddens; restored green) | SUPERIMPOSE: captures/react/S004_text_tab.png ↔ captures/gpui/G000_base_1600x900.png, rect (…)/(…), MAE …, parity …%, blend … | REGISTER: Implemented · Unit-tested · Contract-tested · Integration-tested | evidence: … |
```

Status vocabulary (use exactly): `Implemented · Unit-tested · Contract-tested · Integration-tested ·
E2E-tested · Independently audited · Deferred · Not implemented`.
Implementation class (from CHECK): `Missing · Placeholder · Wrong model · Wrong geometry · Near ·
Correct`. Report both when they differ.

---

## 8. Worked examples

### E1 — Text tab Font Size input (WP-1)
- CHECK: rect from `S004_text_tab.json`; label `Size`; value `80`; unit `px`; `research/01_TEXT.md`
  gives min/max/step. Current GPUI: `panels.rs` static `80` literal → **Placeholder**.
- IMPLEMENT: `NumericFieldDto` + `render_numeric`; remove literal; bind DTO from bridge.
- VERIFY: assert DTO equality; mutate step → test reddens; restore → green.
- SUPERIMPOSE: React `S004_text_tab.png` vs GPUI Text-tab state; crop the input; confirm no
  ghosting and exact `80 px` string.
- REGISTER: `R13/E07`, class `Placeholder → Correct`, status through `Integration-tested`.

### E2 — Transitions list row `Cross Dissolve` (WP-3)
- CHECK: string `Cross Dissolve`, group `DISSOLVE`, row rect, plain list (no duration, no
  `Apply at`); current GPUI `transitions_panel.rs` has invented `Apply at Auto/Start/End/Between`
  → **Wrong model**.
- IMPLEMENT: `TransitionEntry { id, name, group }`, 112 entries, grouped order; delete invented
  controls; keep sub-tab bar rects.
- VERIFY: assert exactly 112 entries, group order, and absence of `Apply at`.
- SUPERIMPOSE: crop transitions list (React rect `(1018,100,258×300)`); blend should show one
  crisp list.
- REGISTER: `R18`, class `Wrong model → Correct`.

### E3 — Clip context menu `Label ▸` row (WP-5)
- CHECK: rect `(670,262,220×623.5)` z=10001; row order; `Label` has submenu; submenu 14 swatches
  rect `(893,834,140×355)` z=110 **re-measure** before encoding; current GPUI rows incomplete →
  **Missing/partial**.
- IMPLEMENT: `ContextMenuDto`, 29 `MenuItemDto`s with `checked`/`disabled`/`has_submenu`;
  `ZLayer` enum; submenu enum of 14 colours.
- VERIFY: row count 29, order exact, submenu count 14, z ladder correct; mutate a row order →
  reddens.
- SUPERIMPOSE: React `S011_clip_context.png` ↔ GPUI `G009_clip_context_1600x900.png`; crop menu.
- REGISTER: `R24/R25`, class `Missing → Correct`, z note recorded.

---

## 9. Batch orchestration (WP → element batches)

| WP | Element batch | Count anchor |
|---|---|---|
| WP-1 | Text/Subtitle/Recording tab elements | 791 chars / 44 buttons / 5 checkboxes / 2 inputs / 1 slider |
| WP-2 | Subtitle Animation cards + Preset templates | 12 cards; 24+ templates |
| WP-3 | Transition entries + sub-tabs | 112 entries; 6 groups |
| WP-4 | Keyframe lanes + controls | 7 properties |
| WP-5 | Context menu rows + swatches | 29 rows; 14 swatches; 4 track rows |
| WP-6 | Toolbar icons + strip visibility + transport | 10 + 8 + 2; strip hidden |
| WP-7 | Expansion/scrim/motion | formula + durations (approximation) |
| WP-8 | Effects catalogues + custom panels | 122/45/112/12 + 10 panels |
| WP-9 | Native boundary DTOs + messages | exact unavailable strings |
| WP-10 | Verification harness + checklist correction | all rows |

Within a WP, elements are processed in **DOM order** so shared state is stable. Close an element's
five stages before starting the next.

---

## 10. Acceptance gate and stop rules

An element is green only when:
1. CHECK card complete with source citations.
2. IMPLEMENT uses typed DTOs, no static literal, ≤320-line module, `cargo check` green.
3. VERIFY has a verbatim green tail **and** a reddening mutation.
4. SUPERIMPOSE has fresh dual-viewport captures, a rect pair ≤1 px, exact strings/counts, and an
   explained MAE.
5. REGISTER row carries all eight-state classifications and evidence paths.

Stop-forward (root-cause before continuing) when: a guard fails to redden; a suspiciously clean
number appears; a rect cannot be matched within 1 px after two attempts; a string/count cannot be
reconciled with source; an animation requires a GPUI-impossible feature (record approximation and
continue with that recorded deviation).

Never claim `Implemented` merely because code compiles, a function exists, an image "looks close",
or the checklist says so. The checklist is an intent register — the source, the test tail and the
blend are the evidence.
