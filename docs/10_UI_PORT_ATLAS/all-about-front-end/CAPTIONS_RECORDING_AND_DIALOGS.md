# Volume 4 — Captions, Text, Screen Recording & the remaining dialogs

Companion to `ALL_ABOUT_FRONTEND.md`. Live captures:
`modal-auto-caption.png` (crop 28), `right-tab-subtitle.png` (crop 26),
`right-tab-text.png` (crop 27), `right-tab-recording.png` (crop 25),
`modal-add-track.png` (crop 22), `marker-editor.png` (crop 23),
`dialog-find-clips.png` (crop 29), `effects-tab.png` (crop 24).

---

## 1. Auto Caption — the full workflow

**Entry point:** timeline header **Generate Captions** button at (618, 628.8, 38 × 28)
(icon 12 px + label hidden below a 1100 px container). It is a real button in the header,
not the disabled Graphics & Titles ▸ Captions menu item.

**Modal** (`screenshots/modal-auto-caption.png`): overlay `rgba(0,0,0,0.58)` + `blur(10px)`;
card **(410, 210, 780 × 480)**, bg `#101014`, radius 16 px, 1 px white/10 border, shadow
`0 24px 60px rgba(0,0,0,.55), 0 10px 28px rgba(0,0,0,.35)`. Header height 78 px with a
42 × 42 violet `Cc` box, title `Auto Caption` (18 px/640) and subtitle
`Turn your speech into accurate, styled captions.`

| Option | Control | Exact geometry / options | Default |
|---|---|---|---|
| Language | segmented buttons | English (785.4,318.5,127.2×32), Hindi (911.6,…), Hinglish (1037.8,…); active bg `rgba(167,112,255,.12)`, border 1.5 px `#A970FF`, text `#DCC8FF`; outer ends rounded 9 px | English (`en`) |
| Words per Sentence | range slider | (785.4,400,291.7×16), min 1 max 8, labels `1` and `8`, value chip `3 words` | 3 |
| Power Level | range slider | (785.4,485.3,329.6×16), min 1 max 3, three dots labelled Light / Medium / Aggressive | 1 |
| Footer | buttons | **Reset to Default** (435,640.5,150×34), **Cancel** (903,640.5,84×34), **Generate Captions** (997,640.5,168×34, `#A78BFA`, sparkle icon) | — |

**Generation chain:** power 1/2/3 → `light`/`medium`/`aggressive`; backend base
`http://localhost:8000`, jobs `/api/jobs`; POST FormData `{file, words_per_line, intensity,
target_lang}`; poll `/api/jobs/{id}` every **1500 ms** for `progress`; GET
`/api/jobs/{id}/segments`, flatten `seg.words`; group by `wordsPerSentence`; create caption
clips on subtitle track `S1` with `fontFamily: "Inter-Bold"`, `fontSize: 32`, highlight
`#A0D83E`, `wordBehavior.mode: "currentWord"`, `activeWordColor`/`highlightBackground:
#A0D83E`, `inactiveWordOpacity: 0.4`, plus glow/stroke/blur defaults; one ordered native
batch; select the new clips. Progress overlay: `z-[10050]`, 360 px, spinner and status
strings `Checking caption engine…`, `Uploading media…`, `Processing audio…`,
`Retrieving segments…`, `Generating captions…`, `Captions added successfully!`, plus a
percent bar.

**Legacy alternate path** (`menu-item/captions.tsx`, not connected to this modal):
media `<Select>`, `POST /api/transcribe` with hardcoded target `ES`, font `theboldfont` 64 px,
button `Generate` → `Generating…`. Empty messages `Add video or audio and generate
captions automatically.` / `Select video or audio and generate captions automatically.`

---

## 2. Subtitle tab (right sidebar, tab at 1449.5,59,73.2×29)

`SubtitlePanel` host: tabs **Edit | Animations | Presets**, `studio-tabbar h-9 px-4`, 11 px text.
Empty state: 16 px Clock at 40% + `Select a caption clip to edit subtitles`. Header shows
`{n} captions` or the clip name and a `SUBTITLE` badge in 10 px `#d2c4b3`.

### 2.1 Edit tab — `SubtitleEditPanel`
Changes are **broadcast to all selected clips** — one slider moves every selected caption.
Section order (all in a `ScrollArea ... no-scrollbar`):
1. **Caption Preview** header + live interactive preview (see below)
2. **Transform** — Position X/Y ±4000 px, Scale 1–500%, Rotation ±360°, Anchor X/Y 0–100%, Opacity 0–100%, each row with a ParamStopwatch; Top/Center/Bottom position presets
3. **Layout** — subtitle-only: Mode select Straight/Break; Power-word button (`Power ?` / `Set Power`); when Break: Break select Centre/Splash, Isolate Power Word switch, Balance Lines switch, Power Size slider 40–100% (default 60)
4. **Format** — Bold/Italic toggles, Underline/Strikethrough, Align left/center/right (default center), Case (As Typed/uppercase/lowercase/capitalize)
5. **Colors** — Fill colour picker 280 px popover with Cancel/OK; Gradient switch with Color A/B, Linear/Radial, angle 0–360°
6. **Background** — switch + Fill solid/gradient/glass, colour + hex, opacity 0–100% (default 80), Pad X 0–120 (16), Pad Y 0–120 (8), linked/unlinked corner radius (single Curve 0–120 or TL/TR/BL/BR), Blur 0–40, Border 0–10 + colour, Reset to defaults
7. **Spacing** — Letter −5..20 step .1, Word −5..20 step .1, Line H 0.5..3 step .1 (default 1.5)
8. **Effects** — Text Shadow (x/y/blur/colour/opacity), Glow (blur/intensity/spread/opacity), Stroke (thickness/opacity), each with `+ Add Layer`

### 2.2 Caption Preview
- Fixed reference width **800 px**, `fontSize` default 64, `lineHeight` 1.2, word spacing 0.
- Click a line gutter (`aria-label="Select line N"`) → line selection; click a word → word
  selection; Shift+click → multi-word; click empty / Escape → whole caption.
- Selected caption outline 2 px `#4ea1ff`; selected word border 1 px `#4ea1ff`.
- Panel height clamped `max(120, min(200, contentHeight))`; fit-to-width scaling; container
  bg `#171a21`, padding 12 px; empty text `Caption preview`.
- Per-word override maps: `wordColors`, `wordWeights`, `wordFontStyles`, `wordFontFamilies`,
  `wordDecorations`, `wordSizes`, `wordLetterSpacings`, `wordWordSpacings`, `wordOpacities`,
  `wordTextTransforms`, `wordTextAligns`, `wordGradients`, `wordXs/Ys/Rotations/Scales`,
  `wordBackgrounds`, `wordShadows/Glows/Strokes/Outlines`.

### 2.3 Animations tab — 12 cards
"None" card (84 px preview, dashed when inactive) + 12 animation cards (Slide Up/Down/Left/Right,
Pop Up/Down, Zoom In/Out, Typewriter, Spin, Flip, Rotation) with 84 px live previews, 15 px
word text, category 8 px, chevron 12 px rotating 180° when expanded. Expanded sliders:
Duration 80–1500/10, Word Delay 0–200/5 (hidden for loops), Impact 0–100%, Motion 0–100%,
plus a Word Selector (click toggle, Shift range, Ctrl/Meta additive; selected border `#4ea1ff`).

### 2.4 Presets tab — caption template gallery
Cards render **live 120 px canvases** with entry previews (fadeIn, slideUp, scalePop,
bounce, pulseGlow, wordReveal, karaoke, staggeredLineReveal). Click applies
`applyCaptionTemplate` to the selected captions.

**Not mounted in this build:** `CaptionReviewPanel` (header `Review (n)`, seek-to-start/end
buttons, keyword colour `#FFD700`, empty `Empty caption`) and the caption-settings /
caption-colors section components. They are implemented but orphaned.

---

## 3. Text properties tab (right sidebar, tab at 1376.3,59,73.2×29)

Empty state: `Select a text or caption clip`. Caption clips are redirected with the exact
message `Subtitle / caption layers are edited in the Subtitle tab.` Header `{n} clips` or
`name` + uppercase type badge. Sections in order:
**Text → Presets → Format → Colors → Effects → Background → Transform → Animation (text only)**.

- **Text section** — collapsible `Edit` (default open), textarea `Enter text` (84 px → 180 px
  expanded), character counter, font popover (search `Search fonts…`, category chips,
  `AaBbCcDd` swatch, star favourites), weight popover 100–900, face popover (regular/italic),
  size row with −/+ 28 px buttons, NumericField 64 px (1–1000, unit px), Slider 8–200.
  Quick styles in the Text tab only: typography chips Title/Heading/Subtitle/Body/Impact/
  Elegant and decorative chips Bold White/Uppercase/Glow Border (`#00ffff` stroke)/Yellow
  Highlight (`#ffde00` box)/Red Border (`#ff3333` stroke).
- **Format** Bold/Italic, Underline/Strike, Align, Case (same as subtitle).
- **Colors** Fill + gradient (same as subtitle).
- **Effects** shadow/glow/stroke with layers.
- **Background** solid/gradient/glass, opacity/padding/radius/blur/border.
- **Transform** (default **closed**) Position presets + six property rows with stopwatch.
- **Animation** (text only) 12 cards, preview words `Your text here`, expanded sliders
  Duration/Word Delay/Impact/Motion + Word Selector.

---

## 4. Screen Recording panel (right sidebar, tab at 1522.8,59,73.2×29)

Host: `ScreenRecordingPanel → RecordlyInspector`. Empty state `Select a single clip to edit
its recording overlays.`; audio/text clips: `{type} clips do not carry recording overlays.`;
no data: `Add recording overlays to this clip`.

**Left icon rail** 64 px wide, four 40 × 40 px icon buttons:
- **Scene** (`Frame`) → Appearance
- **Motion** (`Sparkles`) → Camera regions + timing (banner if keyframes-driven)
- **Cursor** (`MousePointer2`) → Cursor (an **Advanced** switch appears only here)
- **Annotations** (`PenLine`) → Annotations

### 4.1 Scene / Appearance
Aspect ratio select: `native, 16:9, 9:16, 1:1, 4:3, 4:5, 16:10, 10:16` (label `Native` for native).
Link vertical padding switch; padding sliders 0–100% (note `100% padding is
{PADDING_SCALE_FACTOR*100}% of the frame.`); Border radius 0–50%, Shadow 0–1, Background blur
0–100 px, Remove background switch; Crop x/y/w/h sliders + **Edit crop…** button → crop dialog.

### 4.2 Motion / Camera regions
Header `{n} region(s) · {x.x}s zoomed`; buttons **Suggest from clicks**, **Add at playhead**
(shortcut `z`). New region default length 1200 ms, depth from `SUGGESTED_ZOOM_DEPTH`, focus
(0.5,0.5), mode manual. Hints: `No pointer data in this clip, so there is nothing to zoom
on.` / `No clicks were recorded in this clip.` / `Every detected click is already covered by
a zoom region.` Prev/Next buttons; empty `No zoom regions. Move the playhead and add one.`
Per region: label `Zoom N · start–end ms · scale×`, Remove, Depth select `1·1.25×, 2·1.5×,
3·1.8×, 4·2.2×, 5·3.5×, 6·5.0×`, Focus X/Y 0–1, Start/End 0–duration step 10 ms.
Timing toggles: Chain zooms, Follow cursor, Classic mode; easing selects Default(recordly)/
Glide/Smooth/Snappy/Linear; zoom in/out durations 1–5000 ms; presets Motion · Focused /
Motion · Smooth.

### 4.3 Cursor
Enable switch (+ `Enable recording overlays` button); telemetry `{n} sample(s) · {t} ms captured`.
Style select: Tahoe, Tahoe Inverted, macOS, Windows 11, Figma, Dot. Loop to fit clip switch;
Size 0.25–20 step .05. Advanced: Smoothing 0–2, Motion blur 0–1, Sway 0–2, Click bounce 0–10,
Bounce duration 60–500 ms, Click effect None/Spotlight/Ripple/Echo (+ colour/scale/opacity/
duration), spring Stiffness/Damping/Mass 0.25–3.

### 4.4 Annotations
Buttons **Text**, **Arrow**, **Blur**, **Image** (shortcut `a`, default length 2400 ms),
count `{n} annotation(s)`, Selected select, **Add timeline carriers**. Common rows:
Row, Type, Start/End, Position x/y, Width/Height, Layer, Remove. Text adds colour/background/
font size 8–200/weight/style/decoration/align/radius; Arrow adds direction (8 compass
directions), colour, stroke 1–24; Blur adds strength 1–100 + mask colour; Image adds a source
select from completed uploads + path field.

### 4.5 Crop dialog
Fixed overlay `z-[80] bg-black/70 p-6`; dialog `max-w-xl rounded-lg border bg-popover p-3`;
title `Crop recording`, buttons Reset / Done; draggable crop box with four 12 × 12 white
corner handles, `boxShadow: 0 0 0 9999px rgba(0,0,0,0.55)`; helper text `Drag the box to
move it; drag a corner to trim. X {x}% · Y {y}% · {w}% × {h}%`; Escape closes.

### 4.6 Record screen dialog
`DialogContent max-w-md overflow-hidden p-0`; title `Record your screen`; description
`Capture a display or window. Clicks become smooth zoom and pan keyframes automatically when
you stop.` Controls appear only when native capture is available: Source select (`Finding
displays and windows…` / `Choose a source`), Microphone select (`None` + devices), Quality
`High · 60 fps` (default) / `Standard · 30 fps`, Format Native / Landscape 16:9 / Vertical
9:16 / Square 1:1, Countdown Off / 3 seconds / 5 seconds, Motion Subtle / Balanced /
Bold. Countdown overlay shows a big number + `Recording starts at zero.` Status labels
Ready / Starting… / Recording / Paused / Finishing… / Finished / Discarded / Failed; outcome
`Added to your timeline with motion keyframes.` Buttons Close / Cancel / Start recording /
Discard / Pause / Resume / Stop & add. Preferences persist under
`octavius-recording-preferences` (`fps:"60"`, mic none, countdown 3, motion balanced,
aspect native; `systemAudio` and `autoApplyZooms` are model-only, not exposed).

**Orphaned Recordly sections** (implemented but never mounted): Caption cues with `.srt`/`.vtt`
sidecar, Webcam (9 position presets, size/roundness/shadow/margin/time offset, Mirror,
React to zoom), Look presets, and a generic region list.

---

## 5. Add Track / Delete Track modals (fully captured for Add Track)

**Add Track card (590, 245.5, 420 × 409)**, overlay `z-[10050]`, header `Add Track` +
24 × 24 close, content `p-4 space-y-3 max-h-[60vh] overflow-y-auto`. Five dashed sections with
12 × 12 checkboxes at x=620 (y 326/387/448/501/562):
**Add Video Tracks**, **Add Audio Tracks**, **Add Audio Submix Tracks**, **Add Text Tracks**,
**Add Subtitle Tracks**. Enabling reveals an Amount number input (1–10, 48 px) and a
Placement select (`At End`, `After {track.name}`…); audio/submix add Type (Stereo default /
5.1 / Adaptive / Mono). Footer **OK** (732.9,621.5,49.5×24) / **Cancel**
(794.4,621.5,72.7×24). Opens from File ▸ New ▸ Add Track…, Clip ▸ Add Track…, the clip
context menu, the track-header context menu and the `opentrackmodal` event.

**Delete Track** uses the same 420 px shell, four sections (video/audio/text/subtitle),
a scrollable track list, and protects `V1` and `A1` (opacity-40, disabled, `(protected)`),
with a red Delete button disabled until something is checked.

---

## 6. Marker editor dialog (fully captured)

Card **(630, 239.3, 340 × 421.5)**, bg `#1A1A22`, 1 px white/10 border, radius 12 px.
Header: colour dot + `Edit Marker` + 14 px X + `Position: {ms}ms`. Body: **Label** input
(autofocused/selected, placeholder `Enter marker label…`), **COLOR** 10 swatches (28–31 px,
titles Red/Orange/Yellow/Green/Teal/Blue/Purple/Pink/Gray/Mint, active shows a 14 px Check
and `scale-110`), **NOTES** textarea `rows=3` (`Add notes…`). Footer: red **Delete**,
**Cancel**, **Save** (filled with the marker colour). `Ctrl/Cmd+Enter` saves, `Escape` closes.
The marker pin itself is a 10 × 20 px SVG at z 30 with a 9 px label pill on hover/selection
(see `UX_AND_INTERACTIONS.md` §6).

---

## 7. Find Clips dialog (fully captured)

Overlay `fixed inset-0 z-[10060] bg-black/30 pt-20`; panel width **360 px**. Title
`Find Clips (Ctrl+F)`, input (633,117,224.1×28) placeholder `Clip name…`, buttons **Find**
(865.1,117,48.9×28), **Next** (922,117,45×28), **Close** (934.2,153,32.8×16). Opened by
Edit ▸ Find or `Ctrl+F`; searches clip names and selects/seeks to matches.

---

## 8. Other dialogs

| Dialog | Size / style | Evidence |
|---|---|---|
| Speed / Duration | measured (659.6, 634.6, **360 × 199.5**); slider 190 × 4 at (752.6,734.6), min 0.1 max 4 step 0.1; Cancel (862.6,785.1,66.7×32) / Apply (937.3,785.1,65.3×32); text `Original: 5.00s • New: 5000.00s` | **captured** `dialog-speed.png`, crop `33` |
| Rename Clip | small centred dialog, input `Clip name`, Enter confirms / Escape closes | source-documented |
| Ripple Delete Preview | 760 px, z 9999, blur 4 | source-documented (needs native media) |
| Auto Cut Silence | max 960 px, max-h 90vh, `#121216` | source-documented (needs native media) |
| Connector Export | measured (440, 140, **720 × 620**), z 300; text `Export to Premiere Pro … ZIP with XML + manifest + SRT`, `manifest.json`, `project.xml`, `Download ZIP`, `Close` | **captured** `modal-connector-export.png`, crop `34` |
| Native Export Setup | modal | source-documented (native only) |
| Download Progress | modal | source-documented |
| AI Provider | measured (576, 114.3, **448 × 671.4**); provider select 116 × 36, API key field, model `big-pickle`, endpoint `https://opencode.ai/zen/v1`, Clear / Test Connection / Test Agent Path / Save | **captured** `dialog-ai-provider.png`, crop `35` |
| Media Sources | measured (576, 262.6, **448 × 374.8**); session-only Pexels key, Get API key · Tutorial, Clear / Test Connection / Save for session | **captured** `dialog-media-sources.png`, crop `36` |
| Recovery / History / Save Version | modals | native VCS; only appear when `vcsState` is present (native shell) |
