# 08 — Schema, JSON representation and typed data contracts

> The React editor is a large state machine with a bridge to native Rust. Reproducing its UI
> faithfully requires reproducing its **data shape** and its **command surface**, not just its
> pixels. This volume indexes the machine-readable contracts and defines the typed Rust DTO
> contract the GPUI port must satisfy.

---

## 1. Existing machine-readable contracts (authoritative)

| Path | Purpose |
|---|---|
| `docs/10_UI_PORT_ATLAS/gpuui_conversion/schema/panel-spec.schema.json` | JSON Schema (draft 2020-12) for one panel: geometry, tabs, recursive element tree, states, animations, commands, acceptance checks. |
| `docs/10_UI_PORT_ATLAS/gpuui_conversion/schema/editor-topology.schema.json` | Schema for the four workspaces, panel list and resizable split tree. |
| `docs/10_UI_PORT_ATLAS/gpuui_conversion/schema/editor-topology.json` | Concrete topology instance (Edit split `25/55/20`, 8 px handles). |
| `docs/10_UI_PORT_ATLAS/gpuui_conversion/schema/panels/*.json` | 19 concrete panel specs — the per-panel checklist. |
| `docs/10_UI_PORT_ATLAS/gpuui_conversion/schema/validate.py` | Validates all instances (`PASS [..] — 19 panel specs + topology validated`). |
| `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/measurements/*.json` | Fresh live DOM measurements and superimposition metrics for this atlas. |

19 panel specs: `navbar, window_menu, source_monitor, program_monitor, media_project,
media_toolbar, editing_toolbar, timeline, effect_controls, text, subtitle, keyframe_panel,
keyframe_strip, video_scopes, agent_x, menu_rails, color_workspace, audio_workspace,
agenting_workspace`.

Validation command:

```bash
python docs/10_UI_PORT_ATLAS/gpuui_conversion/schema/validate.py
```

---

## 2. The element model (from `22_SCHEMA_INDEX.md`)

A panel is a tree. Every node has a stable `id` (derive the GPUI element id from it) and a `kind`
from the schema enum:

`container, row, column, grid, overlay, scroll, list, separator, toolbar, text, label, button,
icon, input, textarea, slider, numeric, toggle, select, checkbox, tab, collapsible, canvas, image,
popover, menu, menuitem, drawer, handle, progress, badge`.

A node may carry:
- `classes` — **verbatim Tailwind classes** from React (never paraphrase);
- `geometry` — logical px `x/y/w/h`, `min_*`/`max_*`, `pad*`, `gap*`, plus `raw` and
  `source` (`file:line`);
- `label` / `text` / `icon` / `icon_size_px` — exact strings and Lucide names;
- `state` — `default_open`, `default_selected`, `selected_index`, `checked`, `disabled`, `hidden`,
  `hover_reveal`, `value`;
- `options` / `min` / `max` / `step` / `value` / `unit` — control value model;
- `colors` — token hex values from `design_tokens.rs`;
- `actions` — EditorCommand / handler names (`research/09_BACKEND.md`);
- `animations` — `duration_ms`, `delay_ms`, `easing`, `trigger`,
  `ui_chrome` (true = recreate as GPUI motion, false = video-content data);
- `acceptance` — `text`, `pixel`, `behavior`, `state`, `command`, `order` checks;
- `spec` — cross-reference to another panel spec.

Status semantics: `implemented → partial → not_implemented → deferred`. `partial` means chrome
exists but actions/animations/data are missing — it never implies pixel parity.

---

## 3. The authoritative project shape (from live injection + storage analysis)

The synthetic project accepted by the built export has this shape (captured in
`tools/react_capture.mjs` `INJECT`; corroborated by
`docs/40_ARCHITECTURE_SURVEYS/system_INFO/native-engine/media-storage-analysis.md` and
`docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/Saving_mechanism/save.md`):

```
Project
├── tracks: { [id]: { id, type: video|audio|text, name, clipIds[] } }
├── clips:  { [id]: { id, trackId, type, name,
│                     display:{from,to}, trim:{from,to},
│                     transform:{x,y,scaleX,scaleY,rotate,opacity,
│                                flipX,flipY,anchorX,anchorY},
│                     appliedEffects:[{id,kind,enabled,params:{…}}],
│                     effectIds[], keyframeIds[],
│                     details:{ src, previewUrl | text, fontSize, color,
│                               fontFamily, textAlign } } }
├── sequences: { [id]: { trackIds[] } }
├── mediaAssets: [ { id, name, type, sourceUrl, nativePath,
│                    duration, width, height } ]      ← MUST be an array
├── uploads: [ { id, fileName, filePath, fileSize, contentType, type,
│               objectUrl, nativePath, status, progress, createdAt,
│               duration, width, height } ]
├── timelineMarkers / markers: [ { id, time, color, name } ]
└── ui: { selection:[clipId], playheadTime }
```

Storage-validation quirks that must be reproduced in test fixtures:
- `details.src` must be **non-`blob:`** (use a plain `http://` URL);
- `mediaAssets` must be an **array** (not an object map);
- text clips need a `text://` token in `details.src`.

---

## 4. Typed Rust DTO contract the GPUI port must satisfy

The implementation principle: **Rust owns state; UI renders DTOs.** One owner per persistent
property. Invalid DTO → typed error → preserve last good state → publish nothing.

Required DTO families (map to the WPs in register 07):

| DTO family | Covers | Rust home | WP |
|---|---|---|---|
| `PanelId`, `WorkspaceId`, `TabId` | Panel/tab identity; panel-visibility flags | `ui/panel_visibility.rs` | WP-6 |
| `TextTabDto`, `CaptionTabDto`, `RecordingTabDto` | Right-sidebar tab content and control models | `ui/text_tab.rs`, `ui/subtitle_tab.rs` | WP-1 |
| `TextAnimation` (12 variants), `CaptionPreset` (24+ variants) | Typed animation/preset catalogues | `ui/subtitle_catalog.rs` | WP-2 |
| `TransitionEntry`, `TransitionGroup` (6 groups, 112 entries) | Transitions model | `ui/transitions_panel.rs` | WP-3 |
| `KeyframeProperty` (7 variants), `KeyframeDto`, `CurveDto` | Keyframes + curve | `ui/keyframes_panel.rs` | WP-4 |
| `ContextMenuDto`, `MenuItemDto`, `ZLayer` | Clip/Label/track menus, rects, z | `ui/context_menus.rs` | WP-5 |
| `EffectKind`, `ControlDescriptor`, `PresetDto`, `CustomPanelDto` | Effects catalogues and custom panels | `ui/effect_controls.rs` | WP-8 |
| `MediaAssetDto`, `ClipDto`, `MarkerDto`, `ProjectDto` | Ingest/bridge boundary | `bridge.rs` | WP-9 |
| `AnimationDto`, `Easing`, `ScrimDto` | Expansion/motion with approximation flags | motion/animation module | WP-7 |

Rules:
1. Define enums, not loose strings, for closed sets (tabs, effects, menu rows, colour labels).
2. Derive GPUI element ids from the schema node `id` so DOM↔UI traces are stable.
3. Validate DTOs at the bridge boundary; a malformed `acs_project_v1` must preserve last good state.
4. Keep each module ≤320 lines; decompose the grandfathered files.
5. Publish DTOs through a single bridge surface (`apps/native-gpui/src/bridge.rs`) so the React
   and GPUI sides can be diffed field by field.

---

## 5. Command / IPC surface

The EditorCommand union and IPC channels are indexed in
`docs/10_UI_PORT_ATLAS/gpuui_conversion/research/09_BACKEND.md` (467 lines). The GPUI side mirrors them through
`bridge.rs`. When adding a control to a GPUI panel, the corresponding command name must be
recorded in the DTO's `actions` field and matched against the React handler — a button that
renders but fires the wrong (or no) command is `Wrong model`, not `Implemented`.

Bridge wiring is itself gated by `verify/bridge-wiring-gate.mjs` and
`verify/bridge-wiring-allowlist.json`; changes to the bridge surface must keep that gate green.

---

## 6. JSON schema representation of a comparison result

Every superimposition result (e.g. `measurements/source_content_compare.json`) is itself a typed
record:

```json
{
  "surface": "source_content",
  "react_rect": [8, 82, 390, 340],
  "gpui_rect": [28, 110, 470, 380],
  "gpui_crop_resampled": true,
  "alignment_note": "manual landmark match ... MAE is indicative only",
  "metrics": {
    "mae_0_255": 1.459,
    "indicative_pixel_parity_percent": 99.43,
    "dominant_color_react": [15.2, 15.2, 18.9],
    "dominant_color_gpui": [16.5, 16.5, 19.7],
    "dominant_color_delta": 0.49
  },
  "evidence": { "blend": "...", "diff": "...", "react_crop": "...", "gpui_crop": "..." }
}
```

This makes every claim machine-checkable: the rect pair, the exact metric and the evidence path
travel together. See `01_METHODOLOGY.md §6` for why the percentage is indicative only.
