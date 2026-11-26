# R06 — Every effect and transition

**Phase:** P5. **Goal:** enumerate and exercise the *actual* catalog, never a guessed count.

## Effect browser

- Tabs: `Effects`, `Audio`, `Transitions` with counts (`panels/effects-tab/part_02.tsx:410-432`).
- Search: `input[placeholder="Search effects…"]`, `input[placeholder="Search audio effects…"]`; no search on Transitions (`part_02.tsx:434-443`).
- Video card: `data-no-panel-toggle`, `draggable`, `onDoubleClick → onApply`, title
  `${name} — ${description}\n\nDouble-click to apply | Drag to clip`, visible `Apply`
  (`part_01.tsx:42-79`). Disabled suffix `Disabled` (`:71`).
- Audio card: suffix `Analysis|Soon|Preview`; apply dispatches `APPLY_EFFECT`, console
  `[AUDIO EFFECT APPLY]` (`part_02.tsx:264-356`).
- Applied effects: `Applied Effects (N)`, `BYPASS`/`BYPASSED`, `aria-pressed`,
  `title="Bypass all effects"`, empty text, per-row context menu Cut/Copy/Paste/Delete
  (`panels/effect-controls/sections/applied-effects-section.tsx:164-249`,
  `components/effect-context-menu.tsx`).

## Actions

1. Open Effects tab; read live catalog counts and write them into `04_COVERAGE/UI_OPTION_CENSUS.md`.
2. Apply **every** video effect once via real `Apply` click on a selected clip. Record applied/rejected and any toast/error.
3. Apply **every** audio effect once on an audio clip; capture `[AUDIO EFFECT APPLY]` lines.
4. Peak load: 100+ simultaneous effect instances across V1–V20; record heap, DOM, param response, long tasks.
5. Bypass all → enable all → remove all; verify counts and `removeEffectParamTracks` behaviour.
6. Per-row context menu: Cut/Copy/Paste/Delete on sample rows.
7. Effect parameter drags on gaussian blur, directional blur, lumetri, unsharp mask, reduce flicker, colour balance, ASC CDL, tint (`custom-effect-panels.tsx`, `panels/components/*`) — measure coalescing.
8. Effect mask editor on 10 effects (`panels/components/effect-mask-editor.tsx`).

## Transitions

- Panel `role=tab` texts `Transitions`, `Keyframes`, `Curve`; state is a module singleton (`panels/transition-panel.tsx:615-685`).
- Browser search `Search transitions`, hint text, groups from `data/adopted-transitions.ts`;
  `pending-kernel` entries disabled with reason; badges `STATUS_BADGE` (`adopted-transition-panel.tsx:160-344`).
- Apply guards: `Select a video clip`, `Transition already exists`, `Cannot apply transition` (overlap/handles/reducer), success `Applied <name>` with `<dur>s <BETWEEN|OUT>`; native logs `pvLog("adopted-apply …")`, `adopted-stored`, `pvWarn("adopted-rejected …")`; 1.5 s bounded wait (`:66-71,185-318`).
- Detail controls: `Back to transitions list`, `Transition options`, `Reset parameters to defaults`, `Remove transition`, insufficient-handle warning, `Cut alignment Start|Center|End`, `Duration` (100–5000 step 50), `Easing`, `Reverse direction`, `Advanced controls (N)` (`transition-panel.tsx:365-555`).

Actions: apply **every** available transition at a real cut; attempt every pending-kernel
one and record the rejection reason; exercise all detail controls; reset and remove;
verify native `adopted-stored` for each success.

## Acceptance

- Census rows for all effects/transitions have Pass/Fail/Blocked/N-A + evidence.
- No "applied" claim without either UI count change or native readback.

## Evidence

`steps/P05-EFFECT-*.json`, `steps/P05-TRANSITION-*.json`, `captures/P05-*.png`,
`logs/06_renderer.console.log`, `logs/06_runtime.both.log`.
