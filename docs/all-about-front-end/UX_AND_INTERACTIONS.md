# Volume 2 — UX & Interactions (the "how it feels and behaves" layer)

Companion to `ALL_ABOUT_FRONTEND.md` (geometry) and the other volumes in this folder.
Everything here was read from the current React source and, where possible, confirmed
in a live capture. All coordinates are CSS px at the 1600 × 900 Tauri default.

---

## 1. The same panel in two forms: default (docked) vs. expanded (floating/fullscreen)

Every `ResizablePanelWrapper` has **two visual identities**. This is the single most
important thing to understand about panel behaviour.

| Panel id | Default form | Expanded form (double-click) | Capture |
|---|---|---|---|
| `source` (Source Monitor) | docked in left column, 396 × 486 | floating centred rect **800 × 700** max (formula below) | source double-click not separately captured; formula is exact |
| `project` (Project/Media) | docked in left column, 396 × 338 | floating centred rect **800 × 700** max | same |
| `sidepanel` (Keyframe Panel) | docked top-right of centre, 259 × 497 | floating centred rect **800 × 700** max | same |
| `scene` (Program Monitor) | docked centre-left, 604 × 497 | **popover top layer**, `max-w-800 / max-h-700`, padded `px-7 pb-12 pt-[60px]` | same |
| `timeline` | docked centre bottom, 871 × 331 | **fixed (80, 100) 1440 × 700**, z 9999 | `screenshots/expansion-timeline.png`, crop `panels/17-timeline-expanded.png` |
| `effectControls`, `keyframePanel` etc. (non-floating ids) | docked | `fixed inset-0` — fills the entire workspace, navbar still on top (z 200) | — |
| `aiChat` | 305 × 844 right column when toggled | not part of the double-click system | `screenshots/panel-ai-chat-open.png` |

**Exact expansion math** (`panels/panel-expand-animation.ts`):
```
maxW     = 800  (timeline 1440)
sideMargin = 56  (timeline 32)
maxH     = 700
vMargin  = 120
w = min(maxW, max(360, vw - sideMargin))
h = min(700, max(320, vh - 120))
left = (vw - w) / 2
top  = max(60, (vh - h) / 2)
```
At 1600 × 900:
- timeline: w = min(1440, 1568) = 1440; h = min(700, 780) = 700; left = 80; top = max(60,100) = 100 → **(80,100,1440×700)** — exactly what was measured.
- other floating panels: w = min(800, 1544) = 800; h = 700; left = 400; top = 100 → **(400,100,800×700)**.

**What changes when expanded:**
1. A scrim appears: `fixed inset-0 z-[9998] bg-black/40 backdrop-blur-[6px]`, opacity animated over **480 ms** with `cubic-bezier(0.16,1,0.3,1)`.
2. The panel is portalled to a top expansion layer (or kept mounted for monitors via the native `popover` API) and becomes `fixed z-[9999]` with bg `#18181D`, 1 px white/10 border, three-part shadow (`0 0 0 1px rgba(255,255,255,0.03), 0 24px 64px rgba(0,0,0,0.55), 0 12px 28px rgba(0,0,0,0.35), inset 0 1px 0 rgba(255,255,255,0.04)`), 8 px radius.
3. A 24 × 24 px close button appears at `absolute top-2 right-2 z-[10000]`, bg `rgba(0,0,0,0.5)`, 14 px X icon, hover → `rgba(167,139,250,0.4)`.
4. A same-size placeholder stays in the original slot so the layout does not jump.
5. The content is hidden during flight with `clip-path` + opacity + `translateY(-8px)` over 180/200 ms.
6. Flight duration **420 ms**, easing `cubic-bezier(0.16,1,0.3,1)`. Escape or scrim click closes; double-click on the expanded panel closes it.

**Panel *hide/show* is a different animation** (genie): hide 420 ms, show 380 ms, 15-keyframe bow/scale/skew path, FLIP of the remaining panels, geometry-stability gate (1 px / 2 frames / 900 ms), `prefers-reduced-motion` honoured. Implemented in `panels/genie-animation.ts`, `panels/panel-animation-layer.tsx`, `panel-visibility-context.tsx`.

---

## 2. Buttons — how they look, what they do

### 2.1 Visual language (Tailwind classes → pixels/colours)

| Button family | Size | Background | Border | Icon | Radius | Hover / active |
|---|---|---|---|---|---|---|
| Navbar menu header | auto, `px-2.5 py-1`, 11 px text | open `bg-white/15`, closed transparent | none | none | 2 px (`rounded-sm`) | closed hover `bg-white/5` |
| Workspace pill | ~76–97 × 28, `px-3 py-1.5`, 12 px | active `#A78BFA`/15 | none | 14 px lucide | 6 px | active `text-primary`, inactive hover `text-foreground` |
| Agent X | 76.3 × 32, 12 px | ghost, 1 px `border-border/60` | `#34343E` | none | 6 px | `hover:bg-white/5`, 150 ms colour transition (`.agentx-btn`) |
| Export | 75.3 × 32, 13 px | **solid `#A78BFA`** | `rgba(27,20,48,0.4)` | none | 6 px | hover `#B4A0FB`, 150 ms background transition |
| Media toolbar tool | **32 × 32** | `#1B1B22` | `rgba(255,255,255,0.06)` | 14 px | 8 px | hover `#25252D`; active `#292932` + `rgba(167,139,250,0.4)` ring; 200 ms |
| Editing rail tool | **32 × 32** | transparent | none | 16 px | 8 px | active `#292932` + violet ring; idle hover `rgba(255,255,255,0.04)`; 150 ms |
| Timeline header button | **28 × 28**, 11–13 px icons | `#202027` | `#34343E` | 11–13 px | 6 px | hover `#292932`/`#3F3F4B` |
| Transport play | 28 × 28 ghost | transparent | none | custom SVG 14 px | 6 px | `text-[#9A9AA3]` → foreground |
| Source transport | 28 × 28 (main), 24 × 24 (extras) | ghost | none | 12–14 px | 6 px | hover `rgba(255,255,255,0.04)` |
| Track header icon button | ~16 × 16 (`p-0.5`) | transparent | none | 12 px | 2 px | hover white |
| Panel header close (expanded) | 24 × 24 | `rgba(0,0,0,0.5)` | white/10 | 14 px X | 6 px | hover violet/40 |
| Modal primary | 150–168 × 34 | `#A78BFA` or provider violet | none | optional 12–16 px | 6–9 px | hover darkens, disabled opacity 50 |
| Modal secondary | 84–150 × 34 | `#1E1E26`/ghost | subtle | none | 6–9 px | hover lighter |

**Gradients actually present in the frontend:**
- Source meter / vertical waveform meter: `linear-gradient(to top, #22c55e 0%, #22c55e 50%, #eab308 75%, #ef4444 100%)` (green→yellow→red).
- Menu-list edge fades: `bg-linear-to-r from-card to-transparent` (left) and `to-l` (right), 32 px wide, `z-10`, pointer-events none.
- Marker pins: per-marker linear gradient from the marker colour to 70% opacity (`grad-{id}`).
- Fade-curve SVG fill: `rgba(197,174,255,0.15)` with `#C4B5FD` stroke.
- Caption per-word gradients: user-defined colour A/B, linear or radial, angle 0–360°.
- Background box "Glass" and gradient fill: colour A/B + angle.
- Video Scopes histogram uses multi-colour RGB fills on canvas; vectorscope uses a CIE locus/709 triangle. No CSS gradient there, all canvas 2D.
- Caption preset chips and active workspace pills use translucent accent fills, not gradients.

### 2.2 Button behaviour patterns

- **One gesture = one undo entry** is enforced everywhere via `engineStore.beginBatch()` → `endBatch(label)` plus `nativeContentRouter.batchBegin()/batchEnd()`. Examples: volume drag (`"Volume"`), effect-param drag (`beginEffectDrag/tickEffectDrag/endEffectDrag`), track add/delete, auto-cut silence, zoom-region drag.
- **Coalescing:** numeric/param updates are coalesced to at most one dispatch per animation frame (keyed by `clipId|effectId|paramKey`); drag previews use RAF throttling; keyframe stopwatch click is debounced 220 ms.
- **Stop propagation:** the keyframe stopwatch and keyframe diamonds call `stopPropagation` on all events so a double-click never bubbles to `ResizablePanelWrapper` (which would expand the panel).
- **Disabled buttons** are greyed at 40% opacity with `cursor-not-allowed`; menu items additionally have a `title` tooltip plus a custom hover popover reading `Currently not available`.
- **Tooltips:** Radix tooltips use a 250 ms delay, bg `#1E1E24`, 10 px text; native `title` attributes are used on most toolbar buttons and show after the OS delay.
- **Keyboard shortcuts:** registered centrally through `useShortcut(key, handler, {description})`; the Help dialog enumerates the registry. The global ones: `mod+z` undo, `mod+shift+z` redo, `mod+y` redo, `mod+alt+k` shortcuts, `Ctrl+S` native save-version, `Ctrl+F` find clips, `M` add marker, `I`/`O` mark in/out, `Space` play/pause, arrows step frames, `V/A/B/C/P/R/H/T` tools, `z` add zoom region (recording), `a` add annotation (recording), `Shift+Delete` ripple delete preview, `Escape` close overlays.

---

## 3. Menus — every item, submenu and what it actually does

The nine navbar menus are a **custom** system (not Radix). Container:
`absolute left-0 top-full z-[10000] mt-0.5 min-w-[260px] bg-popover border border-border rounded-md shadow-2xl py-1 animate-in fade-in duration-100`, row height **28 px**, text 12 px (`text-xs`), right-aligned checkmark 12 px violet, submenu arrow 12 px.
- Opens on **click**, on **mouse-enter** (if closed), and on **right-click** on the menu header.
- Disabled row: `text-muted-foreground/40 cursor-not-allowed`, tooltip `Currently not available`.
- Checkbox items (Window menu) **stay open** when clicked so several panels can be toggled in one visit; non-checkbox items close via `queueMicrotask`.
- Submenus open on click or hover, are placed `absolute left-full top-0` with `min-w-[220px]`, same styling, and can nest arbitrarily (no real menu goes deeper than one level).
- Only two items have icons: View ▸ Zoom In (`ZoomIn` 13 px) and Zoom Out (`ZoomOut` 13 px).

### 3.1 File menu (container x=340, 260 × 857, 32 rows)
`New ▸` (Project… †, Production… †, Team Project… †, Sequence… †, ──, **Add Track…** → Add Track modal); ──; **Open Project…** `Ctrl+O` (native file picker → hydrate); Open Production… †; Open Team Project… †; **Open Recent ▸** (`No recent files` † only); ──; Close †; Close Project †; Close All Projects †; ──; **Save** `Ctrl+S` (native save, cached path); **Save As…**; Save a Copy… †; Save as Template… †; Save All †; Revert †; ──; Link Media †; Make Offline †; ──; **Import…** `Ctrl+I` (hidden file input); Import Recent File †; Search Adobe Stock †; **Export ▸**: **Media…** `Ctrl+M` (export runner), Send to Adobe Media Encoder †, Captions †, EDL †, OMF †, AAF †, Final Cut Pro XML †, ──, **Octavius → Premiere Pro…**, **Octavius → DaVinci Resolve…** (connector export modal); ──; Get Media File Properties †; Project Settings †; Production Settings †; Project Manager †; ──; Exit †.

### 3.2 Edit menu (x=380.3, 260 × 486, 18 rows)
**Undo** `Ctrl+Z` · **Redo** `Ctrl+Shift+Z` · ── · **Cut** `Ctrl+X` (needs active clip; clipboard + delete) · **Copy** `Ctrl+C` · **Paste** `Ctrl+V` (native paste → hydrate, local fallback) · **Clear** `Delete` · ── · **Duplicate** `Ctrl+Shift+/` · **Select All** `Ctrl+A` · **Deselect All** `Ctrl+Shift+A` · ── · **Mark In** `Shift+I` · **Mark Out** `Shift+O` · **Clear In and Out** `Shift+P` · ── · **Find** `Ctrl+F` (Find Clips overlay) · **Preferences ▸** (General, Audio, Auto Save, Captions, Labels, Media, Memory, Playback, Timeline, Trim — all †).

### 3.3 Clip menu (x=421.9, 260 × 297, 11 rows)
**Unlink** `Ctrl+Shift+L` (needs linked clip) · **Link** `Ctrl+L` (needs ≥2 selected) · ── · **Speed/Duration…** `Ctrl+R` (enabled but only shows a notice — no-op) · ── · **Nest…** (enabled no-op notice) · ── · **Enable** (checkbox; toggles `details.enabled` on clip + link group) · **Label ▸** (14 colour entries: Aqua, Blue, Cyan, Green, Magenta, Olive, Orange, Purple, Red, Rose, Sky Blue, Tan, Yellow, None — writes `setClipLabel`) · **Rotoscope Subject…** (opens rotoscope panel) · **Add Track…** (Add Track modal).

### 3.4 Sequence menu (x=464, 260 × 269, 10 rows)
Sequence Settings… † · ── · **Add Tracks…** (creates the next `V#` directly, no modal) · **Delete Tracks…** (opens Delete Track modal unless no clips) · ── · **Render Previews In-to-Out** `Enter` (event `preview-render-in-to-out`) · **Cancel Preview Render** (event) · ── · Remove Edit † · Remove All Edits †.

### 3.5 Markers menu (x=538.3, 260 × 248, 9 rows)
**Add Marker** `M` · **Clear Selected Marker** `Alt+M` · **Clear All Markers** · ── · **Go To Next Marker** `Shift+M` · **Go To Previous Marker** `Ctrl+Shift+M` · ── · **Edit Marker** · **Delete Selected Marker** `Delete`.
Note: in this build only `M`, `Delete`, `I` and `O` have global handlers; the other displayed marker shortcuts are display-only.

### 3.6 Graphics & Titles menu (x=603.5, 260 × 164) — entirely non-functional
`New Layer ▸` (Text, Rectangle, Ellipse, Legacy Titler — all †) · ── · Track Matte Key † · Essential Graphics † · ── · Captions †. The working Auto Caption modal is reached from the timeline header button, not this menu.

### 3.7 View menu (x=713.6, 260 × 220, 8 rows)
**Zoom In** (13 px `ZoomIn` icon; `zoom × 1.5`, max 1) · **Zoom Out** (`ZoomOut`; `× 0.75`, min 0.01) · **Fit in View** (`2000 / durationMs`) · **100%** (`zoom = 1`) · ── · **Show/Hide Rulers** (checkbox; `toggle-rulers` event) · ── · **Full Screen** (`requestFullscreen`/`exitFullscreen`).

### 3.8 Window menu (x=761.1, 260 × 353, 13 rows)
`Workspace ▸` → Editing ✓ / Agenting / Color / Effects † / Assembly † / Audio / Learning † / ── / Reset to Saved Layout †; **Source Monitor** ✓ · **Project Panel** ✓ · **Preview** ✓ · **Effect Controls** ✓ · **Keyframe Panel** ✓ · **Timeline** ✓ · ── · **Video Scopes** · ── · **Rotoscope Panel** · ── · **Browser** ✓ (native-only; toggles the browser-agent surface). Every toggle dispatches the animated visibility change and the menu deliberately stays open.

### 3.9 Help menu (x=825.2, 260 × 143, 5 rows)
**Keyboard Shortcuts** `Ctrl+Alt+K` → modal · User Guide † · System Requirements † · ── · About † (no About dialog exists).

**Total menu items across all nine menus ≈ 96**, of which roughly **50 are disabled stubs**; this is intentional prototype scope, not a rendering bug.

---

## 4. Context menus — complete option lists

### 4.1 Timeline clip / empty-area context menu
`fixed z-[10001] min-w-[220px] max-h-[70vh]`, observed at (931, 276, 220 × 604), 8 px gutter clamping, 28 px rows, `animate-in fade-in slide-in-from-top-1 duration-100`. Complete order, with icons:

| # | Item | Icon | Enabled / checked | Action |
|---|---|---|---|---|
| 1 | Cut | `Scissors` | ✓ | native clipboard copy + delete |
| 2 | Copy | `Copy` | ✓ | clipboard copy |
| 3 | Paste | `Clipboard` | ✓ | native/local paste at playhead |
| 4 | Paste Attributes… | `Clipboard` | ✗ | — |
| — | separator | | | |
| 5 | Remove Attributes… | — | ✗ | — |
| 6 | Clear | `Trash2` | ✓ | delete clip |
| 7 | Ripple Delete | `Move` | ✓ | opens Ripple Delete Preview (760 px, z 9999) |
| — | | | | |
| 8 | Render Previews In-to-Out | — | ✓ | event with markIn/markOut |
| — | | | | |
| 9 | Auto Cut Silence | `Scissors` | disabled for text/image/caption | opens analysis panel |
| 10 | Rotoscope Subject… | `Scissors` | disabled unless video | opens rotoscope |
| — | | | | |
| 11 | Enable | `Eye`/`EyeOff` | ✓ checkable | toggles clip + linked clips |
| 12 | Link | `Link2`/`Unlink` | ✓ checkable | needs ≥2 selected |
| 13 | Group | `Layers` | ✓ | `linkClips(ids)` |
| 14 | Ungroup | `Unlink` | ✓ | `unlinkClips` |
| — | | | | |
| 15 | Select Track Clips | `Layers` | ✓ | selects whole lane |
| 16 | Add Track… | `Plus` | ✓ | **Add Track modal** |
| — | | | | |
| 17 | Synchronize | — | ✗ | — |
| 18 | Merge Clips… | `Merge` | only 2 adjacent same-type clips | merge |
| 19 | Unmerge | `Merge` | only merged clips | unmerge |
| 20 | Nest… | `Layers2` | ✓ | currently closes menu only |
| 21 | Make Subsequence | — | ✗ | — |
| — | | | | |
| 22 | Label ▸ | — | ✓ | submenu `min-w-[140px] z-[110]`, flips left near edge; Aqua/Blue/Cyan/Green/Magenta/Olive/Orange/Purple/Red/Rose/Sky Blue/Tan/Yellow/None with colour swatches |
| — | | | | |
| 23 | Speed/Duration… | `Clock` | ✓ | **Speed / Duration dialog** (0.1×–4×) |
| — | | | | |
| 24 | Scale to Frame Size | — | ✓ | `applyScale("cover")` |
| 25 | Fit to Frame | — | ✓ | `applyScale("contain")` |
| 26 | Fill Frame | — | ✗ | — |
| 27 | Adjustment Layer | — | ✗ | — |
| — | | | | |
| 28 | Rename… | — | ✓ | **Rename Clip dialog** |

Enabled rows have `text-foreground hover:bg-white/10`; disabled rows `opacity-40 cursor-not-allowed`; checkmarks are 12 px violet `Check`; separators are 1 px `bg-border/50 my-1`. Right-click on a clip also selects it (plus its link group) first.

### 4.2 Track-header / empty-lane context menu
`min-w-[160px] z-[10001]`, icons 12 px:
- **Add Track** (`Plus`) → Add Track modal
- **Delete Track** (`Trash2`) → Delete Track modal
- ──
- **Toggle Video Output** (`Eye`) → toggles `hidden` on all video/overlay tracks
- **Toggle Audio Output** (`Volume2`) → toggles `hidden` on all audio tracks

### 4.3 Effect context menu (per applied-effect row)
Portal backdrop `z-[10001]`, menu `z-[10002] min-w-[120px] p-1`, items 16 px icons:
**Cut** (`Scissors`), **Copy** (`Copy`), **Paste** (`Clipboard`, dimmed with empty clipboard), ──, **Delete** (`Trash2`, red). Escape closes; menu is clamped 8 px from viewport edges.

### 4.4 Menus that do NOT exist
There is **no** marker context menu, no ruler context menu (right-click bubbles to the empty-area menu), and no right-click menu in the Effect Controls panel beyond the per-effect menu above.

---

## 5. Dialogs and modals — all captured states

| Dialog | Trigger | Geometry (1600×900) | Capture |
|---|---|---|---|
| Add Track | File ▸ New ▸ Add Track…, Clip ▸ Add Track…, context menus, `opentrackmodal` event | card (590, 245.5, **420 × 409**), overlay `z-[10050]`; five dashed sections; OK (732.9,621.5,49.5×24) / Cancel (794.4,621.5,72.7×24) | `modal-add-track.png`, crop `22` |
| Delete Track | Sequence ▸ Delete Tracks…, `opendeletetrackmodal` | same 420 px shell, 4 sections, V1/A1 protected, red Delete | source-documented |
| Auto Caption | timeline header **Generate Captions** button (618, 628.8, 38 × 28) | **panel (410, 210, 780 × 480)**, radius 16, `#101014`, shadow `0 24px 60px rgba(0,0,0,.55)`; backdrop rgba(0,0,0,.58)+blur(10px) | `modal-auto-caption.png`, crop `28` |
| Marker Editor | double-click marker pin | card (630, 239.3, **340 × 421.5**), `#1A1A22`, radius 12; 10 colour swatches 28–31 px at y≈428 | `marker-editor.png`, crop `23` |
| Find Clips | Edit ▸ Find / `Ctrl+F` | overlay `z-[10060]`; panel width 360, `pt-20`; input (633,117,224×28) placeholder `Clip name…`; Find (865,117,49×28), Next (922,117,45×28), Close | `dialog-find-clips.png`, crop `29` |
| Keyboard Shortcuts | Help ▸ Keyboard Shortcuts / `Ctrl+Alt+K` | overlay (0,0,1600,900) z 10060; card (590, 297.5, 420 × 305) | `dialog-keyboard-shortcuts.png`, crop `18` |
| Ripple Delete Preview | Ripple Delete / `Shift+Delete` | portal z 9999, backdrop blur 4; panel 760 px, radius 14, header 48 | source-documented |
| Auto Cut Silence | clip context menu | Dialog `max-w[min(960px,100vw-3rem)]`, `max-h-90vh`, bg `#121216` | source-documented |
| Rename / Speed | clip context menu | small centred dialogs; speed slider 0.1–4 step 0.1 | source-documented |
| Connector Export | File ▸ Export ▸ Octavius → Premiere/Resolve | modal from `connector-export-modal.tsx` | source-documented |

### 5.1 Add Track modal — full option map
Five dashed sections, each with a 12 × 12 checkbox at x=620 (y = 326, 387, 448, 501, 562):
1. **Add Video Tracks** — Amount input (1–10, 48 px) + Placement `<select>`: `At End`, then `After {track.name}` for every existing video track.
2. **Add Audio Tracks** — same + Type select: `Stereo` (default), `5.1`, `Adaptive`, `Mono`.
3. **Add Audio Submix Tracks** — same four types; placement uses the audio track list.
4. **Add Text Tracks** — Amount + Placement (prefix `T`).
5. **Add Subtitle Tracks** — Amount + Placement (prefix `S`, type `caption`).
OK batches all additions into one undo entry and renumbers track names contiguously.

### 5.2 Auto Caption modal — full option map
- Header (411, 211, 778 × 78): violet `Cc` icon in a 42 × 42 box, title 18 px semibold, subtitle 12 px, close button 32 × 32 at (1133, 233.5).
- **Language** segmented control at y=318.5: English (785.4,318.5,127.2×32), Hindi (911.6,…), Hinglish (1037.8,…); active = violet border 1.5 px `#A970FF`, bg `rgba(167,112,255,0.12)`, text `#DCC8FF`; ends rounded 9 px.
- **Words per Sentence**: range 1–8 default 3, track at (785.4,400,291.7×16), endpoints `1` / `8`, value chip `3 words`.
- **Power Level**: range 1–3 default 1, track at (785.4,485.3,329.6×16), dots labelled **Light / Medium / Aggressive**.
- Footer at y=640.5: **Reset to Default** (435,150×34), **Cancel** (903,84×34), **Generate Captions** (997,168×34, `#A78BFA`, sparkle icon).
- Generation maps power 1/2/3 → `light`/`medium`/`aggressive`, uses languages `en`/`hi`/`hinglish`, posts to the Python caption backend (`http://localhost:8000/api/jobs`), polls every 1500 ms, creates `S1` caption clips with highlight `#A0D83E`, `Inter-Bold` 32 px, and a progress overlay (`z-[10050]`, 360 px, percent bar).

---

## 6. Markers — every visual detail

- **Pin:** 10 × 20 px SVG (viewBox `0 0 10 20`), a fused rounded-rect + downward triangle, wrapper `absolute z-30`, `left = xPx − 5`, `top = 0`, `pointer-events: auto` (layer itself is none). Measured live pin at (583, 692.8, 10 × 20), holder z 30.
- **Colours (10):** Red `#FF6B6B`, Orange `#FFA94D`, Yellow `#FFD43B`, Green `#69DB7C`, Teal `#38D9A9`, Blue `#4DABF7`, Purple `#9775FA`, Pink `#F783AC`, Gray `#868E96`, Mint `#20C997` — each has a matching 50%-alpha glow. Gradient from colour → 70% opacity.
- **States:** selected = solid fill + double drop-shadow (`0 0 4px glow`, `0 0 8px glow`) + white stroke; hover = single `0 0 3px glow`, transition `filter 0.2s ease`; unselected = colour fill + inner highlight `rgba(255,255,255,0.3)` 0.4 px stroke.
- **Label pill** (hover/selected): `top: 22`, `px-2 py-0.5`, `text-[9px]`, white on the marker colour, rounded-full, shadow, `z-50`, pointer-events none.
- **Interactions:** click selects; drag (3 px threshold, RAF-throttled) moves time; double-click opens the editor dialog; `Delete`/`Backspace` deletes the selected marker. Navigation uses 0.5 ms hysteresis.
- **Editor dialog:** see §5; fields Label (autofocused/selected, placeholder `Enter marker label…`), Color (10 swatches 28–31 px, active `Check` + `scale-110`), Notes (`rows=3`, placeholder `Add notes…`), footer Delete (red) / Cancel / Save (marker colour). `Ctrl/Cmd+Enter` saves, `Escape` closes.
- **Creation defaults differ by source:** Markers menu `M` → label `Marker`, colour `color1`; header toolbar Bookmark → label `Marker {Date.now()}`, colour `color4`; AI tool → optional label, colour index 1–10.

---

## 7. Keyboard shortcut reference (as shown in the app)

| Shortcut | Action | Shortcut | Action |
|---|---|---|---|
| Ctrl/Cmd+Z | Undo | M | Add marker |
| Ctrl+Shift+Z / Ctrl+Y | Redo | Shift+M | Next marker (display only) |
| Ctrl+O | Open project | Ctrl+Shift+M | Previous marker (display only) |
| Ctrl+S | Save version (native) | Alt+M | Clear selected marker (display only) |
| Ctrl+I | Import | I / O | Mark In / Mark Out |
| Ctrl+F | Find clips | Shift+I / Shift+O / Shift+P | Mark In / Out / Clear (menu) |
| Ctrl+X / C / V | Cut / Copy / Paste | Space | Play / Pause |
| Delete | Clear selection | ← / → | Step one frame |
| Ctrl+A / Ctrl+Shift+A | Select / Deselect all | Enter | Render previews in-to-out |
| Ctrl+L / Ctrl+Shift+L | Link / Unlink | S | Split at playhead (tool-tip) |
| Ctrl+R | Speed/Duration (notice) | V A B C P R H T | Tools |
| Ctrl+M | Export media | Shift+Delete | Ripple delete preview |
| Ctrl+Alt+K | Keyboard shortcuts | Esc | Close overlay / exit expanded panel |
| Z | Add zoom region (recording) | A | Add annotation (recording) |

---

## 8. State graphs / interaction chains (what calls what)

1. **Toggle a panel:** Window menu row → `togglePanelAnimated(key)` → genie snapshot → visibility flag flip → FLIP of siblings → `data-genie-panel` wrapper → panel mounts/unmounts. Video Scopes/Rotoscope wrappers additionally mirror the flag into engine state (`setShowVideoScopes`, `setRotoscopePanelOpen`).
2. **Change workspace:** navbar pill / Window ▸ Workspace → `setWorkspace` command → engine store → `EditorShell` picks a completely different subtree (edit / color / audio / agenting). Navbar remains mounted.
3. **Apply an effect:** Effects tab card double-click or drag → `APPLY_EFFECT` command → engine store → native mirror → Applied Effects section re-renders → custom panel router picks the effect's bespoke UI → preview updates through the native frame chain.
4. **Edit an effect slider:** pointerdown → `beginEffectDrag` → RAF `tickEffectDrag` (preview follows) → `UPDATE_EFFECT` coalesced → pointerup `endEffectDrag(label)` closes one undo batch → native `fx-param` log → keyframe auto-add if stopwatch is on.
5. **Generate captions:** header button → Auto Caption modal config → `handleAutoCaption` → backend jobs API → segments → grouped caption clips on `S1` → selection → Subtitle panel available for per-word styling.
6. **Add track:** any of four entry points → `opentrackmodal` event → Add Track modal → config → batched `addTrack` commands → track headers renumber → native batch mirror.
7. **Ripple delete:** context menu / Shift+Delete → plan regions → preview panel (Before/After, affected items) → confirm → `rippleDelete` command → toast with seconds removed.

---

## 9. Honest UX limitations of this build

- Graphics & Titles is entirely disabled; Preferences (10 items) is entirely disabled; ~50 menu items show `Currently not available`.
- Clip ▸ Speed/Duration… and Clip ▸ Nest… show informational notices instead of performing the action (the context-menu versions *do* work).
- `File ▸ Export ▸ Media…` from the menu bar omits the setup-modal callback, so off-shell it can silently do nothing; the navbar Export popover path is correct.
- SFX/AI-Voice/VoiceOver generation only logs results; they do not insert clips. VoiceOver and Elements panels are unreachable from any menu.
- Rotoscope opens below the viewport (documented in Volume 1 §6.3).
- `CaptionReviewPanel`, `caption-settings-section`, `caption-colors-section`, and five Recordly sections are implemented but never mounted.
- `Alt+M`, `Shift+M`, `Ctrl+Shift+M` are displayed in the Markers menu but have no global key handlers.
- The `timeline-toolbar.tsx` component (9 tools + delete) is an orphan — the mounted rail is `editing-toolbar.tsx`.
