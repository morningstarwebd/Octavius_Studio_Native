# Volume 5 — Things I missed, dead controls, and honest gaps

This volume exists so that the documentation does not silently overstate what the UI does.
It lists (a) things the first geometry-only pass missed, (b) controls that are present but
non-functional in this build, (c) surfaces that are implemented but never mounted, and
(d) things that only exist inside the packaged Tauri shell.

---

## 1. What the first (geometry-only) pass missed — now added

These were absent from `ALL_ABOUT_FRONTEND.md` and are now covered in Volumes 2–4:

1. The **two identities of every panel** (docked vs. double-click expanded/floating) and the exact expansion formula — Volume 2 §1.
2. The **animation timing/easing** of panel show/hide (genie 420/380 ms), expansion flight (420 ms), scrim (480 ms), content clip (180/200 ms), menu fade (100 ms), FX toggle (150 ms) — Volume 2 §§1–2.
3. **Gradients**: source/waveform meter green→yellow→red, menu rail edge fades, marker pin gradients, fade-curve fill, caption text/box gradients — Volume 2 §2.1.
4. **Every menu item and submenu chain** with real actions, shortcuts, icons and disabled stubs — Volume 2 §3 (≈96 items, ≈50 stubbed).
5. **Complete context-menu option lists** (clip 28 items, track 4 items, effect 5 items) with icons, checked/disabled states and actions — Volume 2 §4.
6. **Marker system**: 10 colours with hex values, pin SVG 10 × 20, glow filters, label pill, 3 px drag threshold, dialog with 10 swatches, three creation defaults — Volume 2 §6 / Volume 4 §6.
7. **Effects catalogue**: 122 video effects / 21 categories, 45 audio definitions (32 shown), 112 transitions, 12 animations, 10 custom panels with every control — Volume 3.
8. **Custom effect controls** for Lumetri (58), ASC CDL, Color Balance, Tint, Extract and the five blur/sharpen panels — Volume 3 §3.
9. **Shared control math**: NumericField 3 px dead-zone, Shift ×0.1 / Alt ×10, EffectParam coalescing, stopwatch 220 ms debounce, gesture batching — Volume 3 §4.
10. **Auto Caption modal** with language / words-per-sentence / power-level options and the Python jobs pipeline — Volume 4 §1.
11. **Subtitle, Text and Screen Recording tabs**: every section, switch, slider, select, button and empty-state string — Volume 4 §§2–4.
12. **Add Track modal** with five sections, amount/placement/type selects and how each entry point reaches it — Volume 4 §5.
13. **Find Clips** and **Marker Editor** dialogs with measured rects — Volume 4 §§6–7.
14. **State graphs** showing which controls share state and what the native boundary does — Volume 2 §8 / Volume 3 §6.

---

## 2. Disabled / stub controls you should not expect to work

### 2.1 Menu-level stubs (≈50 items)
- **Graphics & Titles** — the entire menu (New Layer ▸ Text/Rectangle/Ellipse/Legacy Titler, Track Matte Key, Essential Graphics, Captions).
- **File** — Open Production…, Open Team Project…, Open Recent (only `No recent files`), Close, Close Project, Close All Projects, Save a Copy…, Save as Template…, Save All, Revert, Link Media, Make Offline, Import Recent File, Search Adobe Stock, eight Export sub-items (AME, Captions, EDL, OMF, AAF, FCP XML), Get Media File Properties, Project/Production Settings, Project Manager, Exit.
- **Edit ▸ Preferences** — all ten children (General…Trim).
- **Sequence** — Sequence Settings…, Remove Edit, Remove All Edits.
- **Help** — User Guide, System Requirements, About (no About dialog exists).
- **Window ▸ Workspace** — Effects, Assembly, Learning, Reset to Saved Layout.
- **Context menus** — Paste Attributes…, Remove Attributes…, Synchronize, Make Subsequence, Fill Frame, Adjustment Layer are hard-disabled.

### 2.2 Enabled but no-op
- **Clip ▸ Speed/Duration…** and **Clip ▸ Nest…** only call `showEditorNotice`; the context-menu versions work (real Speed dialog; Nest just closes the menu).
- **File ▸ Export ▸ Media…** omits the setup-modal callback; off-shell it can silently do nothing. The navbar Export popover path is correct.
- **SFX** search items call a local `console.log` dispatch — never added to the timeline.
- **AI Voice** generation posts to `/api/generate-voice`, toasts success, but a `TODO` says the result is never inserted.
- **VoiceOver** panel (unreachable) only logs the generated URL.
- **Elements ▸ All** button has no handler; **View all ▸ Stickers/Shapes** renders `ControlAllItems`, which returns `null`.
- **Audios / SFX Clear** buttons have their `onClick` commented out.
- **texts.tsx** defines `handleAddAudio` and `handleAddImage` but attaches neither.
- **basic-caption.tsx** `handleModalAnimation` is `() => {}`.
- Disabled menu items' `tooltip` metadata on *enabled* rows (e.g. Render Previews) is dead — enabled rows render no tooltip.

### 2.3 Implemented but never mounted (orphaned components)
- `CaptionReviewPanel` (caption list with seek buttons, `Review (n)` header).
- `components/caption-settings-section.tsx` (Lines 1–5, Words, Show, Anim selects).
- `components/caption-colors-section.tsx` (Appeared/Active/Fill/Emphasize colours).
- Recordly: `caption-section.tsx` (cues + SRT/VTT sidecar), `webcam-section.tsx`, `preset-section.tsx`, `region-section.tsx`.
- `timeline-toolbar.tsx` (9 tools + delete) — the mounted rail is `editing-toolbar.tsx`.
- `AppliedEffectsContextMenu` is a stub wrapper (`<div className="effects-list">`), not a real menu.
- `EffectReorderList` (drag-and-drop + Drag/Arrows toggle) is unused; `SimpleEffectList` is used instead.
- VoiceOver and Elements panels cannot be selected from any menu list.

### 2.4 Shortcuts shown but not bound
`Alt+M`, `Shift+M`, `Ctrl+Shift+M` in the Markers menu are display-only; only `M`, `Delete`, `I`, `O` have global handlers. Tool-tip shortcuts such as `S` for Split at Playhead are not bound in `header.tsx` (the tool rail binds `C` twice-press instead).

---

## 3. Things that only exist in the packaged Tauri shell

The captures ran the exact static export over HTTP, so `isNativeShell()` was false. The
following are present in code but inert/absent in the screenshots:

1. **Real preview frames** — a native WebView2/D3D preview surface delivers frames to the Program Monitor, scopes and HSL eyedropper. In web mode the monitor shows the empty drop state and scopes paint an empty gridded surface.
2. **VCS cluster in the navbar** — branch badge, version pill, Saved/Unsaved dot, Save Version and History buttons only render when `nativeVcsClient.getCurrentState()` returns state. History Workspace Modal, Save Version dialog and Recovery dialog therefore never appeared in the captures.
3. **Browser agent window** — `BrowserAgentWindow` is a geometry-reporting hole for a native Chromium HWND; without the shell it has no visible chrome by design (and the Window ▸ Browser checkmark reflects a different visibility store).
4. **Native file pickers** — File ▸ Open/Save/Save As call `nativePersistenceClient.pickProjectPath`, which returns `null` off-shell; notices say `Save is unavailable outside the desktop app.`
5. **Media import into the native store** — `DOM.setFileInputFiles` + a dispatched `change` event did not create a clip because the native media store is unavailable; a text clip was used instead to populate the inspector.
6. **Audio graphs/meters/loudness** — the Audio workspace rack graphs, spectrum and session-health HUD need native taps; the layout is identical but the data is absent.
7. **Export runner, connector export, preview render jobs** — require the Rust side.
8. **Screen capture** — the Record screen dialog only shows controls when `capabilities.nativeCapture` is true.

**What this means for the blind-user mental picture:** the *shape, position, size, layering and
control inventory* documented here are the same in both modes; only the *live content* of
native-backed surfaces differs.

---

## 4. Known quirks / defects observed (not corrected)

1. **Rotoscope opens at (396, 924, 1180 × 820)** — below the 900 px viewport, because its
   `GeniePanel` wrapper is a 0-height flex item after the shell content. Documented as observed.
2. **Vertical panel resize handles are 16 px**, not the nominal `h-2` = 8 px, because the
   library's `data-[panel-group-direction=vertical]:h-4` variant wins. Horizontal handles are 8 px.
3. **A CDP session that emulated 1600 × 900 after load** produced a 40/40/20 split because
   `useMinSizePx(300)` initially saw a smaller window. All authoritative captures were taken
   after a reload at the target size.
4. **Auto Caption modal props `mediaName` / `mediaType` are declared but unused** — the
   generation pipeline re-discovers the media clip from the engine store.
5. **Lumetri Creative Saturation default differs** between the catalogue (100) and the UI (0).
6. **`boxShadow2` ("Background Shadow") UI was removed** by product decision; native parsing retained.
7. **Outline text-effect UI was removed** by product decision; native parsing retained.
8. **Markers menu enablement reads `window.__timelineMarkerSelectedId` and store state at
   render time without subscribing**, so disabled states can go stale until another render.
9. **A mojibake arrow** (`â†’`) appears in `CaptionReviewPanel` time-range buttons.
10. **The stale `verify/n1-react-golden.png`** disagrees with current strings; never use it for geometry.

---

## 5. Coverage summary (what is and is not in this documentation folder)

| Area | Covered | How |
|---|---|---|
| Default Edit workspace geometry | ✅ | live DOM rects + golden screenshot + 11 crops |
| Laptop 1536 × 864 geometry | ✅ | live DOM rects + screenshot |
| Expanded panel state | ✅ (timeline measured; other panels by exact formula) | screenshot + crop + math |
| Navbar menus (9) | ✅ | 9 JSON files + screenshots |
| Window ▸ Workspace submenu | ✅ | JSON + screenshot |
| Media-toolbar dropdowns (5) | ✅ | JSON + screenshots |
| Export popover | ✅ | JSON + screenshot |
| Timeline context menu | ✅ | JSON with 39 entries + crop |
| Effect context menu | ✅ | source-documented (icons + 5 items) |
| Keyboard shortcuts dialog | ✅ | JSON + screenshot/crop |
| Add Track modal | ✅ | JSON + screenshot/crop |
| Marker editor + pin | ✅ | JSON + screenshot/crop |
| Auto Caption modal | ✅ | JSON + screenshot/crop |
| Find Clips dialog | ✅ | JSON + screenshot/crop |
| Right-sidebar tabs (4) | ✅ | JSON + screenshots |
| Effects tab / catalogue | ✅ | JSON + screenshot/crop + full catalogue |
| Colour / Audio / Agenting workspaces | ✅ | screenshots + 2 extra crops |
| Delete Track, Speed/Duration, Connector Export, AI Provider, Media Sources | ✅ | live-captured (screenshots + crops + JSON); see Volume 6 §D |
| Menu submenus (all five), Rename, Ripple Delete Preview, Record screen dialog, slash palette, hover/disabled states, expansion animation frames | ✅ | live-captured; see Volume 6 §G–H |
| Custom effect panels (Lumetri + 7 others), effect context menu, Auto Cut Silence dialog | ✅ | live-captured after injecting a `video`-type clip; see Volume 6 §I |
| Crop dialog, media result cards, Auto Cut Silence *analysis result* | ⚠️ | need native Recordly data / Pexels key / native audio engine |
| Keyboard-shortcut Change/Reset, AI model picker popup | ⚠️ | present in source but absent from the deployed static build (verified in captured dialogs) |
| Native-shell-only surfaces | ⚠️ | source-documented; no live capture possible off-shell |

**Verdict:** the documentation folder is a complete behavioural and dimensional description of
the frontend that can be captured in a browser, plus an honest inventory of everything that
requires the native shell or is not functional in this build.
