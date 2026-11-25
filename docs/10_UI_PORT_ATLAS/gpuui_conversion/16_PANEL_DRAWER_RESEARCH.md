# 16. Panel drawers, folding and expansion — source research

Date: 2026-11-23. Read-only research against `apps/editor-ui`.

The user clarified that "functionality" means the real panel chrome behaviour:
drawers, folding/sprawling subpanels, and panel show/hide — not just engine
commands. This document records what the React app actually does so the GPUI
port can match it without inventing behaviour.

## What exists in React

### Panel expansion (double-click)

- `src/features/editor/layout/resizable-panel-wrapper.tsx:91-105` — the wrapper
  has `onDoubleClick={toggle}`; double-clicking anywhere in a panel expands it.
- Eligible ids (`editor-context.tsx:47-53`): `sidepanel`, `timeline`, `scene`,
  `source`, `project`. Non-floating panels still get `fixed inset-0 z-[9999]`.
  Monitors expand to a centred top-layer layer capped at 800x700.
- Chrome (`resizable-panel-wrapper.tsx:80-138`): scrim `bg-black/40 backdrop-blur6`
  (480ms fade, click closes), purple selection ring, top-right `X` close button,
  and a 420ms left/top/width/height flight
  (`panels/panel-expand-animation.ts:30-37`).
- Exit: `X`, scrim click, or `Escape` (`editor-context.tsx:32-34`).

### Collapsible sections (the actual "drawers")

- `components/ui/studio.tsx:156-189` `StudioSection` — `defaultOpen = true`,
  chevron `ChevronDown` (open) / `ChevronRight` (closed), body only when open.
- `components/ui/section-renderer.tsx:45-97` `SectionShell` — `defaultOpen = false`,
  same chevron pair, `aria-expanded` on the header button.
- Effect rows: `panels/effect-controls/applied-effect-row.tsx:62,200-217` —
  `collapsed` state, chevron right/down, body conditional.
- Keyframes: `panels/keyframe-panel.tsx:155,461-471` — `timelineCollapsed`
  defaults **true**, header label `TIMELINE`, chevron right/down.
- Curve: `curves/graph/curve-tab.tsx:123,330-344` — `presetsOpen` defaults
  **false**, label `Presets` with `hide`/`show`.
- Transition tabs: `panels/transition-panel.tsx:615-634` — module singleton
  tab store so floating expansion does not reset local state; tabs
  `Transitions / Keyframes / Curve`.

### Panel visibility toggles

- `panel-visibility-context.tsx:8-30` — nine flags; defaults all true except
  `videoScopes`, `rotoscopePanel`, `aiChat`.
- `menu-bar.tsx:631-655` — Window menu check items toggle
  Source Monitor / Project Panel / Preview / Effect Controls / Keyframe Panel /
  Timeline / Video Scopes / Rotoscope Panel. Check indicator is a purple
  `Check h-3 w-3`.
- `togglePanelAnimated` (context `:103-207`) — 420ms hide / 380ms show genie
  animation; `GeniePanel` (`layout/genie-panel.tsx:61-91`) itself has no fold
  button, only reveal opacity.

### Resizable splits

- `components/ui/resizable.tsx:9-62` wraps `react-resizable-panels`.
  Handles are drag-resizable (8px strip, `cursor-col-resize` /
  `cursor-row-resize`), optional `GripVerticalIcon`. No custom double-click,
  collapse snap or min/max logic in the wrapper.
- Layouts: top-level `25/55/20`, left `59/41`, centre `60/40`, top `70/30`.

### Floating tools (closest to "sprawl")

- Video Scopes (`panels/video-scopes-panel/part_01.tsx`) — a `fixed z-[100]`
  window at `(80,80)`, 600x500, draggable by its header (`Move` icon), gear
  settings, `X` close, bottom-right diagonal-hatch resize grip, min 300x250.
- Keyframe Editor strip (`panels/keyframe-editor-strip.tsx:54-353`) — a
  slide-out bottom strip, 5px row-resize pill, `X` close, toggled from the
  Media Toolbar `Diamond` button.

## GPUI port decisions

- Double-click expansion uses `on_mouse_down(MouseButton::Left, ...)` and
  `MouseDownEvent.click_count == 2` (GPUI 0.2.2 has no `on_double_click`).
- Collapsible sections use chevron glyphs `⌄` / `›` with `cx.listener` toggles;
  bodies are conditionally rendered, exactly as in React.
- Panel visibility needs a shared entity so the navbar menu and shell agree.
- Resizable handles and the floating scopes window are a later step; they need
  drag state and are not yet implemented.

## Honest status

Expansion and chevron drawers are implemented in the GPUI port; visibility
toggles, draggable splitters, the floating scopes window and the keyframe strip
remain open. No claim of full behavioural parity is made.
