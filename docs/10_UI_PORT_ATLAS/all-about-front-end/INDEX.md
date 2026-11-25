# Index — `docs/10_UI_PORT_ATLAS/all-about-front-end`

Everything about the TypeScript / React / Next.js frontend wrapped by Tauri.

## Read in this order

1. **`ALL_ABOUT_FRONTEND.md`** — master geometry: exact x/y/w/h of every panel at 1600×900 and 1536×864, z-index stack, panel inventory, control-size table, sync map, caveats.
2. **`UX_AND_INTERACTIONS.md`** — default vs expanded panels, buttons/icons/gradients/animations, all 9 menus + submenus, all context menus, dialogs, markers, shortcuts, state graphs.
3. **`EFFECTS_CATALOG.md`** — all 122 video / 45 audio effects, 112 transitions, 12 animations, 10 custom panels with every control, shared control math, applied-effects stack, masks, keyframes, presets.
4. **`CAPTIONS_RECORDING_AND_DIALOGS.md`** — Auto Caption, Subtitle/Text/Recording tabs, Add/Delete Track, marker editor, Find Clips, every dialog.
5. **`MISSED_AND_STUBS.md`** — what was missed, disabled/no-op controls, orphaned components, native-shell-only surfaces, observed quirks, coverage verdict.
6. **`IMAGE_ATLAS.md`** — every screenshot and crop, grouped by area, with the exact source rectangle for each crop.
7. **`AUTONOMOUS_GPUI_PORT_PROMPT.md`** — copy-paste autonomous prompt that makes an AI agent use this whole folder (docs, screenshots, crops, measurements) to recreate the identical UI/UX in GPUI + Rust, with architecture rules, known GPUI traps, phased plan, verification and acceptance criteria.
8. **`DEEP_UI_AUDIT_AND_GPUI_GAP.md`** — hands-on audit with real video/audio/text/caption clips: every tab, sub-tab, drawer, dropdown and context menu reachable in an edited project, plus a panel-by-panel React ↔ GPUI gap matrix and an ordered refinement backlog. **Read this first when working on GPUI refinements.**
9. **`AUTONOMOUS_REFINEMENT_TO_PARITY_PROMPT.md`** — the in-depth autonomous prompt that folds in the honest 25–35% parity assessment, drift sources and risks, and drives an agent to fix both missing **and inaccurate** implementations through 10 ordered work packages, a parity ledger and fresh dual-viewport verification. **Copy this into a refinement agent.**

> **For the single, unified end-to-end comparison** — live scenario-driven captures of both apps, superimposed visual evidence, per-component technical profiles, colour/gradient/motion atlases and the remediation register — see **`../UI_PARITY_ATLAS/00_MASTER_INDEX.md`**. It synthesises this folder with `docs/10_UI_PORT_ATLAS/gpuui_conversion/` into one dedicated, reproducible registry.

## Folders

### `screenshots/` - 99 full-screen captures
1600×900 unless named. Golden Edit view, laptop 1536×864, all nine navbar menus + workspace
submenu, five media-toolbar dropdowns, export popover, context menu, expansion, scopes modes,
keyframe strip, rotoscope, AI chat, all dialogs (Add/Delete Track, Speed, Auto Caption, marker
editor, Find, Connector Export, AI Provider, Media Sources), right-sidebar tabs, caption
animations/presets, effects browser, and the three other workspaces.

### `panels/` — 63 crops at exact measured source rectangles
Numbered `01`–`49`. Each crop is the panel/drawer/dialog at its real pixel size, e.g.
`03-source-monitor.png` = 396×486 at (0,56); `12-video-scopes-window.png` = 600×500 at
(80,80); `16-timeline-context-menu.png` = 220×605 at (931,276);
`34-connector-export-modal.png` = 720×620 at (440,140).

### `measurements/` - 87 machine-readable JSON files
Live DOM geometry from CDP (`getBoundingClientRect()` / `getComputedStyle()`) at DPR 1:
layouts for both screen sizes, one file per menu with every row rect, and one per
panel/dialog/dropdown with element rects, z-index, colours and text.

## How the captures were made
- `apps/editor-ui/out` (static export, newer than layout source) served on `localhost:3000`.
- Microsoft Edge headless, exact 1600×900 / 1536×864 viewport, `deviceScaleFactor = 1`.
- Real pointer/keyboard events via CDP for menus, tabs, expansion and context menus.
- Crops produced with .NET `System.Drawing` from the measured rectangles.

## Caveats
- Browser mode (no Tauri shell): native-only content (live frames, VCS cluster, browser host,
  native meters) is absent; layout and controls are identical. See `MISSED_AND_STUBS.md` §3.
- `verify/n1-react-golden.png` is stale — never use it for geometry or strings.
- All coordinates are CSS pixels at DPR 1.
- Images that could not be captured (and why) are listed at the end of `IMAGE_ATLAS.md`.
