# Exhaustive React research — Effect Controls panel domain

> Source of truth: the current React/TypeScript code under `apps/editor-ui/src`.
> No inference from stale screenshots. Everything below is recorded verbatim from the
> files listed in §0, plus the shared primitives those files delegate to (recorded
> so the geometry is complete, clearly marked as "delegated").

---

## 0. Files read in full

| # | Path (relative to `apps/editor-ui/src/`) |
|---|------------------------------------------|
| 1 | `features/editor/panels/effect-controls-panel.tsx` (292 lines) |
| 2 | `features/editor/panels/effect-controls/effect-controls-inner.tsx` (142 lines) |
| 3 | `features/editor/panels/effect-controls/applied-effect-row.tsx` (389 lines) |
| 4 | `features/editor/panels/effect-controls/custom-effect-panels.tsx` (137 lines) |
| 5 | `features/editor/panels/effect-controls/sections/motion-section.tsx` (144 lines) |
| 6 | `features/editor/panels/effect-controls/sections/time-opacity-section.tsx` (138 lines) |
| 7 | `features/editor/panels/effect-controls/sections/adjustments-crop-section.tsx` (152 lines) |
| 8 | `features/editor/panels/effect-controls/sections/applied-effects-section.tsx` (281 lines) |
| 9 | `features/editor/panels/components/collapsible-section.tsx` (42 lines) |
| 10 | `features/editor/panels/components/effect-section.tsx` (46 lines) |
| 11 | `features/editor/panels/components/effect-reorder-list.tsx` (213 lines) |
| 12 | `features/editor/panels/components/effect-context-menu.tsx` (154 lines) |
| 13 | `features/editor/panels/components/transform-section.tsx` (326 lines) |
| 14 | `features/editor/panels/components/clip-info-section.tsx` (43 lines) |
| 15 | `features/editor/panels/components/slider-input-row.tsx` (54 lines) |

Delegated primitives read for exact geometry (not in the 15-file list, marked DELEGATED below):
`components/ui/studio.tsx` (`StudioSection`, `StudioEffectCard`, `StudioIconButton`),
`components/ui/field-row.tsx` (`FieldRow`), `panels/components/effect-keyframe-control.tsx`
(`ParamStopwatch`), `features/editor/engine/property-registry.ts` (`BUILTIN_PROPERTIES`),
`features/editor/store/use-keyframe-store.ts` (`PROPERTY_DEFAULTS`).

---

## 1. Tailwind → pixel expansion legend (used throughout this report)

Tailwind v3 default scale, applied to every class string recorded here:

- Spacing (`p*`/`m*`/`gap-*`): `0.5` = 2px, `1` = 4px, `1.5` = 6px, `2` = 8px,
  `2.5` = 10px, `3` = 12px, `4` = 16px. Arbitrary: `px-2` = 8px, `px-1.5` = 6px,
  `px-3` = 12px, `py-1` = 4px, `py-1.5` = 6px, `py-0.5` = 2px, `py-2` = 8px.
- Widths/heights: `w-2`/`h-2` = 8px, `w-2.5`/`h-2.5` = 10px, `w-3`/`h-3` = 12px,
  `w-4`/`h-4`/`h-5` → 16px / 16px / 20px respectively, `h-5` = 20px, `h-6` = 24px,
  `h-7` = 28px, `h-8`/`w-8` = 32px, `w-10` = 40px, `w-12` = 48px, `w-14` = 56px,
  `w-32` = 128px. Arbitrary: `w-[72px]`, `w-[52px]`, `w-[112px]`, `w-[44px]`,
  `w-[112px]`, `min-w-[120px]`, `h-0.5` = 2px, `h-1` = 4px, `h-px` = 1px,
  `h-[3px]`, `size-[9px]` = 9×9px, `w-[18px]`/`h-[18px]`, `w-[9px]`/`h-[9px]`,
  `w-[2.5px]` n/a. `w-6` = 24px, `pl-8` = 32px, `pl-1` = 4px.
- Radii: `rounded-sm` = 2px, `rounded`/`rounded-md` = 4px/6px, `rounded-full` = 9999px,
  `rounded-[4px]` = 4px.
- Type: `text-[7px]`=7px, `text-[8px]`=8px, `text-[9px]`=9px, `text-[10px]`=10px,
  `text-xs`=12px, `text-sm`=14px. `font-normal`=400, `font-medium`=500,
  `font-semibold`=600, `font-mono`=monospace.
- Tracking: `tracking-wide`=0.025em, `tracking-wider`=0.05em, `tracking-[0.08em]`=0.08em.
- Opacity utilities: `opacity-0`/`opacity-40`/`opacity-50`/`opacity-60`/`opacity-70` =
  0 / 0.4 / 0.5 / 0.6 / 0.7; `/5`,`/10`,`/15`,`/20`,`/25`,`/30`, `/35`,`/40`,`/50`,`/60`,`/70`,`/80`
  alpha suffixes are fractional colors (e.g. `hover:bg-white/5` = rgba(255,255,255,0.05)).
- `translate-x-4` = 16px. `z-[10001]`, `z-[10002]` are literal z-index values.
- `space-y-0.5` = 2px vertical gap between children; `space-y-1` = 4px; `space-y-0` = 0.

Colors from `studio.tsx` header comment (design tokens): accent `#A78BFA` (active),
surfaces `#101014` / `#141419` / `#17171C` / `#202027`, borders `#34343E` / `#2E2E37`,
Inter 10–11px controls, tabular numerals.

---

## 2. `effect-controls-panel.tsx` — exported primitives

### 2.1 Module shape
- `"use client"`.
- Re-export: `export { finiteControlValue };` (from `./components/finite-control`).
- Exports: `PropertyRowProps` (interface), `PropertyRow`, `EffectParamRangeControl`,
  `useEffectParamCoalescedGesture`, `EffectControlsPanel`, `default`.
- Final line: `export const EffectControlsPanel: React.FC = EffectControlsInner;`
  and `export default EffectControlsPanel;` — i.e. this file is merely a re-export
  façade for the real panel body in `effect-controls/effect-controls-inner.tsx`.

### 2.2 `PropertyRowProps` (interface, verbatim fields)
`clipId: string`, `property: AnimatableProperty`, `label: string`, `value: number`,
`min: number`, `max: number`, `step?: number`, `unit?: string`, `currentTimeMs: number`,
`onChange: (v: number) => void`, `onGestureBegin?: () => void`,
`onGestureEnd?: (label: string) => void`.

Defaults in destructuring: `step = 1`, `unit = ""`,
`onGestureBegin = () => beginEffectDrag()`, `onGestureEnd = (rowLabel: string) => endEffectDrag(rowLabel)`.

### 2.3 `PropertyRow` — EXACT GEOMETRY (this is the workhorse row; note it differs from the legacy `TransformSection.PropertyRow` in §11)

Root `<div>` classes, verbatim:
`flex items-center gap-1.5 px-2 py-1 hover:bg-[rgba(255,255,255,0.025)] rounded-md group transition-colors`
→ flex row, vertical centering, 6px gap, 8px horizontal padding, 4px vertical padding,
hover background `rgba(255,255,255,0.025)`, 6px radius, `group` marker, animated colors.

Ordered children:

1. `<ParamStopwatch>` (DELEGATED, 18×18px, see §2.6) props:
   `atPlayhead={!!keyframeAtPlayhead}`, `animated={isAnimated}`,
   `onAdd={handleAddAtPlayhead}`, `onRemove={handleRemoveAtPlayhead}`.
2. Label `<span>` classes verbatim:
   `text-[10px] font-normal tracking-wide text-muted-foreground/80 w-[72px] flex-none truncate`
   → 10px, weight 400, 0.025em tracking, muted-foreground at 80% alpha, **fixed 72px width**,
   `flex: none`, ellipsis truncation. Content: `{label}`.
3. Slider wrapper `<div className="flex-1 min-w-0">` containing:
   `<Slider value={[localValue]} min={min} max={max} step={step}
     onValueChange={([v]) => { setLocalValue(v); if (rafRef.current) cancelAnimationFrame(rafRef.current);
       rafRef.current = requestAnimationFrame(() => { onChange(v); tickEffectDrag(); autoKeyframe(v); }); }}
     onPointerDown={() => onGestureBegin?.()}
     onValueCommit={() => onGestureEnd?.(label)}
     className="h-0.5" />`
   → **slider track height 2px** (`h-0.5`); DELEGATED slider primitive style carries
   `h-0.5 [&_[data-slot=slider-track]]:h-[3px] [&_[data-slot=slider-range]]:bg-[#A78BFA]
   [&_[data-slot=slider-thumb]]:size-[9px] [&_[data-slot=slider-thumb]]:border-[#A78BFA]
   [&_[data-slot=slider-thumb]]:bg-[#1B1430]` → 3px inner track, 9px thumb, `#A78BFA` range/border,
   `#1B1430` thumb fill.
4. `<NumericField className="w-[52px] flex-none justify-end" ...>`
   → **numeric box 52px wide**, right-aligned, `flex:none`. Props:
   `value={finiteControlValue({ raw: localValue, defaultValue: PROPERTY_DEFAULTS[property] ?? value, min, max })}`,
   `min={min}`, `max={max}`, `step={step}`, `ariaLabel={label}`,
   `onChange={(v) => { setLocalValue(v); ...requestAnimationFrame(() => { onChange(v); tickEffectDrag(); autoKeyframe(v); }); }}`.
   (Same rAF pattern as slider; both cancel the pending frame first.)
5. Unit `<span>` — rendered **only if `unit` is truthy** — classes verbatim:
   `text-[9px] text-muted-foreground/80 w-6 shrink-0` → 9px, muted at 80%, **24px fixed width**.
6. Reset `<button>` — classes verbatim:
   `opacity-0 group-hover:opacity-100 transition-opacity text-muted-foreground hover:text-white shrink-0`
   → hidden until row hover, then fully visible; muted → white on hover. `title="Reset to default"`.
   Icon: `<RotateCcw className="w-2 h-2" />` → **8×8px** lucide `RotateCcw`.

Summary of the PropertyRow geometry triple: **label 72px / slider 2px-high, flex-1 /
numeric 52px / unit 24px / reset 8px icon, hover-revealed.**

### 2.4 `PropertyRow` — state / handlers (all callbacks verbatim semantics)
- `const fps = useEngineSelector(selectFps);`
- `useEngineSelector((s) => s.ui?.playheadTime ?? 0);` — subscribe so sliders track scrubbing.
- `const playheadLocalMs = getClipLocalTimeMs(clipId);`
- `const { hasKeyframes, addKeyframe, removeKeyframe, getTrack, getValue } = useKeyframeStore();`
- `isAnimated = hasKeyframes(clipId, property)`.
- `rawKfValue = isAnimated ? getValue(clipId, property, playheadLocalMs) : value`.
- `safeKfValue = finiteControlValue({ raw: rawKfValue, defaultValue: PROPERTY_DEFAULTS[property] ?? value, min, max })`.
- `eps = kfEpsilon(fps)`.
- `keyframeAtPlayhead`: if `!isAnimated` → null; else `getTrack(clipId, property)?.keyframes.find(k => Math.abs(k.time - playheadLocalMs) <= eps) ?? null`.
- `localValue` state seeded with `safeKfValue`; `useEffect` re-syncs on `safeKfValue` change.
- `rafRef`, `pendingRef`, `onChangeRef` (latest onChange); unmount cleanup cancels the rAF and flushes any pending value through `onChangeRef.current(pending)`.
- `handleAddAtPlayhead`: if `!isAnimated` → `requestKeyframePanelFocus(clipId, property)`; then
  `addKeyframe(clipId, property, playheadLocalMs, localValue)`.
- `handleRemoveAtPlayhead`: `beginKeyframeEdit()` → find hit within `eps` → `removeKeyframe(clipId, property, hit.id)` → finally `endKeyframeEdit(\`remove ${property} keyframe\`)`.
- `autoKeyframe(v)`: if `!hasKeyframes(clipId, property)` return; else `addKeyframe(clipId, property, playheadLocalMs, v)`.
- `handleReset`: `const def = PROPERTY_DEFAULTS[property]; setLocalValue(def); onChange(def);`
  (**does not** delete keyframe tracks — contrast with legacy TransformSection §11.3; also
  `frameBlend` has no `PROPERTY_DEFAULTS` entry, so its reset value is `undefined`).
- Gesture wiring: `onPointerDown` → `onGestureBegin` (default `beginEffectDrag()`);
  `onValueCommit` → `onGestureEnd(label)` (default `endEffectDrag(label)`); every slider tick or
  numeric edit calls `tickEffectDrag()` inside the rAF.
- **Quirk:** the `currentTimeMs` prop is accepted but never read in the body; the row computes
  `playheadLocalMs = getClipLocalTimeMs(clipId)` instead. Callers still pass `clipLocalTime`.

### 2.5 `EffectParamRangeControl` — exact geometry
Rendered as a fragment (`<>`) meant to sit inside a row that supplies `group`:
1. `<Slider className="flex-1 h-1" ...>` → flex-1, **4px tall**. Props `value={[shown]}`,
   `min`, `max`, `step = 1`, `disabled`, `onValueChange={([v]) => emit(v)}`,
   `onPointerDown={() => onGestureBegin()}`, `onValueCommit={() => onGestureEnd(label)}`.
2. `<NumericField className="w-[52px] flex-none justify-end" ...>` → 52px numeric box.
   `value={shown}`, `min`, `max`, `step`, `ariaLabel={label}`, `disabled`, `onChange={(v)=>emit(v)}`.
3. Reset `<button onClick={onReset} title={\`Reset ${label}\`}
   className="text-muted-foreground/50 hover:text-white opacity-0 group-hover:opacity-100 transition-opacity w-4 shrink-0">`
   → 16px slot, muted-50 → white, hover-revealed. Icon `<RotateCcw className="w-2 h-2" />` (8×8px).

State logic: `draft` + `lastEmittedRef`; `shown = draft ?? value`; `emit(v)` sets
`lastEmittedRef = v`, `setDraft(v)`, `onChange(v)`. `useEffect` on `value`: if `value === lastEmittedRef.current`
return; otherwise clear `lastEmittedRef` and `draft` (so an external value change wins).

### 2.6 DELEGATED — `ParamStopwatch` (`panels/components/effect-keyframe-control.tsx`, lines 268–334)
- 18×18px button: `w-[18px] h-[18px] flex-none flex items-center justify-center rounded-[4px] transition-colors shrink-0`.
- Three visual states:
  - `atPlayhead` → `text-[#A78BFA] hover:text-[#C4B2FF] bg-[#A78BFA]/10 hover:bg-[#A78BFA]/15`,
    title `"Keyframe at playhead — click to remove"`.
  - `animated` → `text-[#A78BFA]/60 hover:text-[#A78BFA] hover:bg-white/[0.04]`,
    title `"Animated — click to add keyframe at playhead"`.
  - idle → `text-white/25 hover:text-white/45 hover:bg-white/[0.04]`,
    title `"Enable keyframing — click to add first keyframe"`.
  - `disabled` → `opacity-40 pointer-events-none`.
- Icon: `<Diamond className="w-[9px] h-[9px]" fill={atPlayhead ? "currentColor" : "none"}
  strokeWidth={atPlayhead ? 1.6 : animated ? 1.8 : 1.6} />` → 9×9px diamond.
- Behavior: single click debounced 220ms then toggle (`atPlayhead ? onRemove() : onAdd()`);
  double-click cancels timer and `if (atPlayhead) onRemove()`. All events `stopPropagation()` so
  panel-level double-click-to-fullscreen never fires.

### 2.7 `useEffectParamCoalescedGesture(clipId, effectId, applyParamChanges)`
- `applyParamChangesRef` keeps latest callback.
- Lazily creates `new EffectParamGesture({ onUpdate: (updates) =>
  applyParamChangesRef.current(updates.map(u => ({ key: u.paramKey, value: u.value }))),
  beginGesture: () => beginEffectDrag(), endGesture: (label) => endEffectDrag(label) })`.
- Cleanup: `owned?.dispose("interrupted effect parameter gesture")`.
- `handleChange(key, value)` → `gesture.change({ clipId: clipId ?? "", effectId, paramKey: key, value })`.
- `handleCommit(label)` → `gesture.commit(label)`.
- Returns `{ gesture, handleChange, handleCommit }`.

---

## 3. `effect-controls-inner.tsx` — the actual panel

### 3.1 Selectors, derived state, callbacks
- `useMaskDrawing()` → `enterDrawingMode`.
- `useEngineSelector(selectActiveClip)` → `clip`; `useEngineSelector(selectSelection)` → `selection`;
  `useEngineSelector((p: any) => p.clips || {})` → `allClips`.
- `activeClip = clip ?? (selection.length > 0 ? allClips[selection[0]] ?? null : null)`;
  `clipId = activeClip?.id ?? null`;
  `selectedClipIds = selection.length > 0 ? selection : (clipId ? [clipId] : [])`.
- `useEngineDispatch()` → `engineDispatch`; `selectCanvasSize` → `canvasSize`.
- `currentTimeMs = useCallback(() => getTimelineTimeMs(), [])`.
- `dispatchEdit(property, value)`: bail if `selectedClipIds.length === 0`;
  `safeValue = typeof value === "number" ? (Number.isFinite(value) ? value : 0) : value`;
  for each id: `engineDispatch({ type: "UPDATE_CLIP", payload: { clipId: id, details: { [property]: safeValue } } })`.
- `dispatchEditRaf = useRafThrottle(dispatchEdit)`.
- `volumeValue = useEngineSelector(...)`: no `selectAudibleVolumeTargets` ids → `100`;
  else `Math.min(200, Math.max(0, (clips[ids[0]]?.details?.volume as number) ?? 100))`.
- `handleVolumeChange(v)`: `ids = selectAudibleVolumeTargets(engineStore.getState() as …)`;
  `targets = ids.length > 0 ? ids : selectedClipIds`; `clamped = Math.min(200, Math.max(0, v))`;
  for each id: `engineDispatch({ type: "UPDATE_CLIP", payload: { clipId: id, details: { volume: clamped } } })`
  **and** `syncAudioClipVolume(id, clamped)`. `handleVolumeChangeRaf = useRafThrottle(handleVolumeChange)`.
- `dispatchTransform(transformUpdate)`: for each id `engineDispatch(updateTransform(id, transformUpdate))`;
  `dispatchTransformRaf = useRafThrottle(dispatchTransform)`.
- `handleAdjustment(key, value)`: guard `selectedClipIds.length === 0 || !isAdjustmentKey(key)`;
  `def = ADJUSTMENT_DEFS[key]`; `safeValue = Number.isFinite(value) ? value : def.defaultValue`;
  for each id: `c = engineStore.getState().clips[id]`; `details = { ...c.details, [key]: safeValue }`;
  `next = syncAdjustmentEffects(details, c.appliedEffects ?? [])`; if `isNativeShell()` →
  `pvLog(\`adjust clip=${id} ${key}=${safeValue} kind=${def.kind}.${def.paramKey} fx=${next.length}\`)`;
  `engineDispatch({ type: "UPDATE_CLIP", payload: { clipId: id, details: { [key]: safeValue }, appliedEffects: next } })`;
  `verifyAdjustmentSync({ ...c, details, appliedEffects: next })`.
- `details = activeClip?.details ?? {}`; `from = activeClip?.display?.from ?? 0`;
  `clipLocalTime = Math.max(0, currentTimeMsValue - from)`;
  `appliedEffects = activeClip?.appliedEffects ?? activeClip?.details?.appliedEffects ?? []`;
  `isAudioClip = activeClip?.type === "audio"`.
- `useEffect` cleanup: `endEffectDrag("interrupted slider gesture")`.

### 3.2 DEFAULT EMPTY STATE (no active clip) — verbatim JSX
```jsx
<div className="flex flex-col items-center justify-center h-full text-muted-foreground text-[9px] gap-1 px-2 text-center">
  <Clock className="w-4 h-4 opacity-40" />
  <p>Select a clip to see properties</p>
</div>
```
→ full-height centered flex column, muted-foreground, 9px text, 4px gap, 8px side padding,
centered text. Icon: lucide `Clock`, **16×16px**, opacity 0.4. Exact string:
`"Select a clip to see properties"`.

### 3.3 Populated root chrome — verbatim JSX
```jsx
<div className="flex flex-col h-full overflow-hidden"
     style={{ color: "var(--pc-text-secondary)", fontSize: "10px", gap: "2px", lineHeight: "12px", padding: "0px 8px" }}>
```
→ full-height column, overflow hidden; inline style: color token `var(--pc-text-secondary)`,
font 10px, **gap 2px**, line-height 12px, **padding 0px 8px**.

Header row, verbatim:
```jsx
<div className="flex items-center justify-between px-1.5 py-1.5 border-b border-border/35 shrink-0 min-w-0">
  <span className="text-[10px] font-medium truncate flex-1 min-w-0" title={activeClip.name ?? "Clip"}>{activeClip.name ?? "Clip"}</span>
  <span className="text-[9px] font-medium text-muted-foreground border border-border/40 rounded px-1.5 py-0.5 shrink-0 ml-1.5">{activeClip.type?.toUpperCase()}</span>
</div>
```
→ header: space-between, 6px padding all round, bottom border at 35% alpha, no shrink.
Name: 10px/500, ellipsis, flex-1, `title` fallback `"Clip"`.
Type badge: 9px/500, muted, 40%-alpha border, 4px radius, 6px/2px padding, 6px left margin,
content = uppercase clip type.

Scroll body, verbatim:
```jsx
<div className="flex-1 overflow-y-auto overflow-x-hidden no-scrollbar">
```
→ flex-1, vertical scroll, horizontal hidden, scrollbar hidden via `no-scrollbar`.

### 3.4 EXACT SECTION ORDER (conditional; this is the render order inside the scroll body)

| # | Component | Rendered when | Default open |
|---|-----------|---------------|--------------|
| 1 | `<ColormatteSection details dispatchEditRaf />` | `activeClip.type === "colormatte"` | open (`defaultOpen`) |
| 2 | `<MotionSection activeClip clipId clipLocalTime details dispatchEditRaf dispatchTransformRaf />` | `!isAudioClip` | open |
| 3 | `<OpacitySection activeClip clipId clipLocalTime details canvasSize selectedClipIds dispatchEdit dispatchEditRaf dispatchTransformRaf enterDrawingMode engineDispatch />` | `!isAudioClip` | open (nested Time Remapping closed) |
| 4 | `<AdjustmentsSection clipId clipLocalTime details handleAdjustment />` | `type ∈ {video, image, adjustment, colormatte}` | closed |
| 5 | `<AudioSection clipId clipLocalTime volumeValue handleVolumeChangeRaf />` | `type ∈ {video, audio}` | open |
| 6 | `<CropSection clipId clipLocalTime details dispatchEditRaf />` | `type ∈ {video, image, adjustment, colormatte}` | closed |
| 7 | `<AppliedEffectsSection clipId selectedClipIds appliedEffects engineDispatch />` | `type ∈ {video, image, adjustment, audio}` | open |
| 8 | `<ClipInfoSection activeClip />` | always (when a clip exists) | closed |

Section visibility matrix by clip type:
- `video`: Motion, Opacity(+Mask, +Time Remapping available), Adjustments, Audio, Crop, Applied Effects, Clip Info.
- `image`: Motion, Opacity(+Mask, +Time Remapping available), Adjustments, Crop, Applied Effects, Clip Info. (no Audio)
- `adjustment`: Motion, Opacity, Adjustments, Crop, Applied Effects, Clip Info. (no Mask — type not in MaskEditor condition; no Audio)
- `colormatte`: **Color** first, then Motion, Opacity(+Mask), Adjustments, Crop, Clip Info. (no Applied Effects, no Audio, no Time Remapping)
- `audio`: Applied Effects, Audio, Clip Info; plus nested **Time Remapping inside OpacitySection is NOT reachable** because the whole OpacitySection is gated by `!isAudioClip`. (Motion and Opacity hidden.)

---

## 4. `sections/motion-section.tsx`

### 4.1 `ColormatteSection` — `<EffectSection title="Color" defaultOpen>`
Wrapper verbatim: `<div className="flex items-center gap-2 px-3 py-2">` → 8px gap, 12px horizontal / 8px vertical padding.
- Native `<input type="color">`: value `typeof details.color === "string" ? details.color : "#3B82F6"`;
  onChange `dispatchEditRaf("color", e.target.value)`; classes `w-10 h-8 rounded border border-border/40 cursor-pointer bg-transparent`
  → **40×32px**, 4px radius, 40%-alpha border, pointer cursor, transparent background.
- `<Input>` (DELEGATED shadcn input): same value expression; onChange `dispatchEditRaf("color", e.target.value)`;
  classes `flex-1 h-8 text-xs font-mono` → flex-1, **32px tall**, 12px monospace.

### 4.2 `MotionSection` — `<EffectSection title="Motion" defaultOpen>`
Six `PropertyRow`s in this exact order (all `step={1}`, `currentTimeMs={clipLocalTime}`):

| label (`property`) | value expression | min | max | step | unit | onChange |
|---|---|---|---|---|---|---|
| Position X (`positionX`) | `activeClip.transform?.x ?? details.left ?? 0` | -4000 | 4000 | 1 | `px` | `dispatchEditRaf("left", v); dispatchTransformRaf({ x: v })` |
| Position Y (`positionY`) | `activeClip.transform?.y ?? details.top ?? 0` | -4000 | 4000 | 1 | `px` | `dispatchEditRaf("top", v); dispatchTransformRaf({ y: v })` |
| Scale (`scale`) | `transform?.scaleX !== undefined ? transform.scaleX * 100 : details.scale !== undefined ? Number(details.scale) : 100` | 1 | 500 | 1 | `%` | `const scaleFactor = v / 100; dispatchTransformRaf({ scaleX: scaleFactor, scaleY: scaleFactor }); dispatchEditRaf("scale", v)` |
| Rotation (`rotation`) | `activeClip.transform?.rotate ?? details.rotate ?? 0` | -360 | 360 | 1 | `°` (degree sign) | `dispatchEditRaf("rotate", v); dispatchTransformRaf({ rotate: v })` |
| Anchor X (`anchorX`) | `transform?.anchorX !== undefined ? transform.anchorX * 100 : 50` | 0 | 100 | 1 | `%` | `dispatchTransformRaf({ anchorX: v / 100 }); dispatchEditRaf("anchorX", v / 100)` |
| Anchor Y (`anchorY`) | `transform?.anchorY !== undefined ? transform.anchorY * 100 : 50` | 0 | 100 | 1 | `%` | `dispatchTransformRaf({ anchorY: v / 100 }); dispatchEditRaf("anchorY", v / 100)` |

Reset defaults come from `PROPERTY_DEFAULTS` (§12): positionX 0, positionY 0, scale 100,
rotation 0, anchorX 50, anchorY 50.

---

## 5. `sections/time-opacity-section.tsx`

### 5.1 `OpacitySection` — `<EffectSection title="Opacity" defaultOpen>`
One `PropertyRow` + optional MaskEditor + nested Time Remapping section.

**Opacity row** (`property="opacity"`, label `"Opacity"`, step 1, unit `%`, `currentTimeMs={clipLocalTime}`):
- value: `transform?.opacity !== undefined ? Math.min(100, Math.max(0, transform.opacity * 100))
  : details.opacity !== undefined ? Math.min(100, Math.max(0, Number(details.opacity) * 100)) : 100`.
- min 0, max 100.
- onChange: `const normalized = Math.min(1, Math.max(0, v / 100));
  dispatchTransformRaf({ opacity: normalized }); dispatchEditRaf("opacity", normalized)`.
- reset default 100.

**Mask block** — when `activeClip.type ∈ {video, image, colormatte}`:
```jsx
<div className="mt-2 pt-2 border-t border-border/30">
```
→ 8px top margin, 8px top padding, top border at 30% alpha. `<MaskEditor>` props verbatim:
`masks={(details.masks as ClipMasks) || null}`,
`blendMode={(details.blendMode as string) || "normal"}`,
`canvasWidth={canvasSize.width}`, `canvasHeight={canvasSize.height}`, `clipId={clipId}`,
`onMaskChange={(newMasks) => dispatchEdit("masks", newMasks)}`,
`onBlendModeChange={(mode) => dispatchEdit("blendMode", mode)}`,
`onEnterDrawingMode={enterDrawingMode}`.

**Nested `<EffectSection title="Time Remapping" defaultOpen={false}>`** — when
`activeClip.type ∈ {video, image, audio}` (but unreachable for `audio`, see §3.4):

| label (`property`) | value | min | max | step | unit | onChange |
|---|---|---|---|---|---|---|
| Speed (`timeRemap`) | `details.timeRemap ?? 100` | 0 | 1000 | 1 | `%` | see below |
| Frame Blend (`frameBlend`) | `details.frameBlend ?? 0` | 0 | 100 | 1 | `%` | `dispatchEdit("frameBlend", Math.max(0, Math.min(100, v)))` |

Speed onChange (verbatim logic):
```
const speed = Math.max(1, Math.min(1000, v));
dispatchEdit("timeRemap", speed);
for (const id of selectedClipIds) {
  const targetClip = engineStore.getState().clips[id];
  if (!targetClip) continue;
  const trimFrom = (targetClip.trim?.from ?? 0) as number;
  const trimTo   = (targetClip.trim?.to ?? 0) as number;
  const sourceDuration = trimTo - trimFrom;
  if (sourceDuration > 0) {
    const newDisplayDuration = Math.round(sourceDuration / (speed / 100));
    const displayFrom = (targetClip.display?.from ?? 0) as number;
    engineDispatch({
      type: "TRIM_CLIP",
      payload: {
        clipId: id,
        display: { from: displayFrom, to: displayFrom + newDisplayDuration },
        trim: { from: trimFrom, to: trimTo },
      },
    });
  }
}
```
→ **EditorCommand `TRIM_CLIP`** with display rewritten to preserve source trim while changing speed.

**Reverse Playback** checkbox, verbatim:
```jsx
<label className="flex items-center justify-between px-2 py-1 text-xs">
  <span>Reverse Playback</span>
  <input type="checkbox" checked={(details.reverse as boolean) || false}
         onChange={(e) => dispatchEdit("reverse", e.target.checked)} />
</label>
```
→ flex space-between, 8px horizontal / 4px vertical padding, 12px text. Exact string `"Reverse Playback"`.

---

## 6. `sections/adjustments-crop-section.tsx`

### 6.1 `AdjustmentsSection` — `<EffectSection title="Adjustments" defaultOpen={false}>`
Four rows, all `step={1}`, `currentTimeMs={clipLocalTime}`, each `onChange={(v) => handleAdjustment("<key>", v)}`:

| label (`property`) | value | min | max | unit | reset default |
|---|---|---|---|---|---|
| Blur (`blur`) | `details.blur ?? 0` | 0 | 100 | *(none — no `unit` prop)* | 0 |
| Brightness (`brightness`) | `details.brightness ?? 100` | 0 | 200 | `%` | 100 |
| Contrast (`contrast`) | `details.contrast ?? 100` | 0 | 200 | `%` | 100 |
| Saturation (`saturation`) | `details.saturation ?? 100` | 0 | 200 | `%` | 100 |

`handleAdjustment` is the effect-syncing callback from §3.1; for each key it dispatches
`UPDATE_CLIP` with both `details[key]` and the resynced `appliedEffects`.

### 6.2 `AudioSection` — `<EffectSection title="Audio" defaultOpen>`
One row: label `"Volume"` (`property="volume"`), `value={volumeValue}`, min 0, max 200,
step 1, unit `%`, `currentTimeMs={clipLocalTime}`, `onChange={handleVolumeChangeRaf}`.
Reset default 100.

### 6.3 `CropSection` — `<EffectSection title="Crop" defaultOpen={false}>`
Four rows, all value `details.<key> ?? 0`, min 0, max 100, step 1, unit `%`,
`onChange={(v) => dispatchEditRaf("<key>", v)}`. Note the **display labels are short**
(`"Left"`, `"Right"`, `"Top"`, `"Bottom"`), even though registry labels are `Crop Left` etc.:

| label | property |
|---|---|
| Left | `cropLeft` |
| Right | `cropRight` |
| Top | `cropTop` |
| Bottom | `cropBottom` |

---

## 7. `sections/applied-effects-section.tsx`

### 7.1 Header / section identity
`<EffectSection title={\`Applied Effects (${appliedEffects.length})\`} actions={…} defaultOpen>`
→ exact title is `Applied Effects (N)` with live count. `defaultOpen` (open).
Optional `actions` node (only when `appliedEffects.length > 0`) is the BYPASS button:

```jsx
<button type="button" onClick={handleToggleBypassAll}
  className={cn(
    "inline-flex items-center gap-1 text-[9px] font-medium px-1.5 h-5 rounded border transition-colors cursor-pointer",
    allBypassed
      ? "bg-orange-500/15 text-orange-400 border-orange-500/30 hover:bg-orange-500/25"
      : "bg-muted/30 text-muted-foreground border-transparent hover:bg-muted/50 hover:text-foreground"
  )}
  title={allBypassed ? "Enable all effects" : "Bypass all effects"}
  aria-pressed={allBypassed}>
  <Zap className="w-2.5 h-2.5" strokeWidth={2} />
  {allBypassed ? "BYPASSED" : "BYPASS"}
</button>
```
→ 6px horizontal padding, 20px tall, 4px radius, 9px/500 text, 4px gap;
icon lucide `Zap` **10×10px**, strokeWidth 2. Labels exactly `"BYPASSED"` / `"BYPASS"`.
Titles exactly `"Enable all effects"` / `"Bypass all effects"`.

`allBypassed` is **derived, not stored**: `appliedEffects.length > 0 &&
appliedEffects.every((eff) => eff?.params?.__muted === true)`. (Code comment: the old local
`useState(false)` lied after unmount/remount.)

### 7.2 Clipboard / handlers
- `useEffectClipboard()` → `{ hasClipboard, clipboardCount, copyEffect, cutEffect, copyAllEffects, pasteEffects }`.
- `handleCopyAllEffects`: guard `!clipId || appliedEffects.length === 0`; `copyAllEffects(appliedEffects, clipId)`.
- `handlePasteEffects`: for each `selectedClipIds`: `newEffects = pasteEffects(id)`; if truthy →
  `currentEffects = targetClip?.appliedEffects ?? targetClip?.details?.appliedEffects ?? []`;
  `pasted = newEffects.map(e => ({ ...e, enabled: true }))`;
  `merged = syncAdjustmentEffects(targetClip?.details ?? {}, [...currentEffects, ...pasted])`;
  `engineDispatch({ type: "UPDATE_CLIP", payload: { clipId: id, appliedEffects: merged } })`.
- `handleRemoveAllEffects`: if native → `pvLog(\`fx-remove-all clips=[${selectedClipIds.join(",")}]\`)`;
  for each id → `removeEffectParamTracks(id)` then `UPDATE_CLIP { appliedEffects: [] }`.
- `removeEffect(index)`: for each id → read target effects; `removedEffect = targetEffects[index]`;
  `newEffects = [...targetEffects]; newEffects.splice(index, 1)`; if native →
  `pvLog(\`fx-remove clip=${id} kind=${removedEffect?.kind ?? "?"} id=${removedEffect?.id ?? "?"} remaining=${newEffects.length}\`)`;
  if `removedEffect?.id` → `removeEffectParamTracks(id, removedEffect.id)`;
  `UPDATE_CLIP { appliedEffects: newEffects }`.
- `handleToggleBypassAll`: `newBypassState = !allBypassed`; for each id →
  `updatedEffects = targetEffects.map(eff => ({ ...eff, params: { ...eff.params, __muted: newBypassState } }))`;
  `UPDATE_CLIP { appliedEffects: updatedEffects }`.
- Keyboard `useEffect` on `window` (only when `clipId` truthy):
  - `Ctrl + Shift + C` (`e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "c"`) → `preventDefault()` + `handleCopyAllEffects()`.
  - `Ctrl + Shift + V` (… `"v"`) → `preventDefault()` + `handlePasteEffects()`.

### 7.3 Empty state (no effects applied) — verbatim JSX
```jsx
<div className="px-1.5 py-1 text-[8px] text-muted-foreground">
  No effects applied. Drag effects from the Effects tab or use keyboard shortcuts.
  <div className="mt-1 text-[7px] opacity-60">Ctrl+Shift+C = Copy | Ctrl+Shift+V = Paste</div>
</div>
```
→ 6px/4px padding, 8px text; exact strings:
`"No effects applied. Drag effects from the Effects tab or use keyboard shortcuts."` and
`"Ctrl+Shift+C = Copy | Ctrl+Shift+V = Paste"` (7px, 60% opacity, 4px top margin).

### 7.4 Non-empty nesting structure
```
<AppliedEffectsContextMenu effects hasClipboard clipboardCount
    onCopyAllEffects onPasteEffects onRemoveAllEffects>       → <div className="effects-list">
  <SimpleEffectList effects onReorder={(fromIndex,toIndex)=>…}>  → arrow buttons, pl-8 (32px)
    <EffectContextMenu effect clipId hasClipboard clipboardCount
        onCutEffect onCopyEffect onCopyAllEffects onPasteEffects onRemoveEffect>
      <AppliedEffectRow key={`${effect.id}-${index}`} effect clipId
          onRemove={() => removeEffect(index)}
          onCopy={() => copyEffect(effect, clipId ?? "")}
          bypassAll={allBypassed} />
    </EffectContextMenu>
  </SimpleEffectList>
</AppliedEffectsContextMenu>
```
- `SimpleEffectList.onReorder(fromIndex, toIndex)`: for each selected id → copy target effects,
  `const [moved] = newEffects.splice(fromIndex, 1); newEffects.splice(toIndex, 0, moved);`
  `UPDATE_CLIP { appliedEffects: newEffects }`.
- `EffectContextMenu` per-row callbacks:
  - `onCutEffect` → `cutEffect(effect, clipId ?? ""); removeEffect(index)`.
  - `onCopyEffect` → `copyEffect(effect, clipId ?? "")`.
  - `onCopyAllEffects` → `handleCopyAllEffects`.
  - `onPasteEffects` → `handlePasteEffects`.
  - `onRemoveEffect` → `removeEffect(index)`.

### 7.5 `AudioHealthBanner` callbacks
Rendered unconditionally inside the section (before the empty/non-empty branch):
- `onBypass={(eid) => { … UPDATE_CLIP payload { clipId, appliedEffects:
  current.map(f => f.id === eid ? { ...f, enabled: false } : f) } }}`.
- `onReset={(eid) => { … UPDATE_CLIP payload { clipId, appliedEffects:
  current.map(f => f.id === eid ? { ...f, params: { ...(f.params ?? {}), _resetAt: Date.now() } } : f) } }}`.

---

## 8. `applied-effect-row.tsx` — one applied effect card

### 8.1 Props / setup
`AppliedEffectRowProps`: `effect: AppliedEffect`, `clipId: string`, `onRemove: () => void`,
`onCopy?: () => void`, `bypassAll?: boolean`.

- `videoDef = getEffectDef(effect.kind)`; `audioDef = videoDef ? undefined : getAudioEffectDef(effect.kind)`.
- `effectDef = videoDef ? { name: videoDef.name, controls: videoDef.controls as AudioEffectControl[] }
  : audioDef ? { name: audioDef.name, controls: audioDef.controls } : undefined`.
- `kf = useEffectParamKeyframes(clipId, effect)`; `canvasSize = useEngineSelector(selectCanvasSize)`.
- `isMuted = bypassAll || !!effect.params?.__muted`.
- `const [collapsed, setCollapsed] = useState(false)` → **expanded by default**.
- `if (!effectDef) return null;`

### 8.2 Handlers / EditorCommands
- `applyParamChanges(entries)`: strip `__preset` from `effect.params` (`__preset: _stalePreset`);
  for each entry `params = setEffectParamValue(params, entry.key, entry.value)`; if native →
  `pvLog(\`fx-param clip=${clipId} kind=${effect.kind} id=${effect.id} ${entry.key}=${number ? Math.round(entry.value*1000)/1000 : typeof entry.value}\`)`
  (numbers rounded to 3 decimals in the log); then
  `engineDispatch({ type: "UPDATE_EFFECT", payload: { clipId, effectId: effect.id, params } })`;
  for each entry: if `audioDef && typeof value === "number"` →
  `syncAudioEffectParam(clipId, effect.id, entry.key, entry.value)`; if value is number|string|boolean →
  `kf.autoKeyframeIfAnimated(entry.key, value)`; finally `tickEffectDrag()`.
- `handleParamChange(key, value)`: numbers → `handleGestureChange(key, value)` (goes through the
  coalescer: ≤1 dispatch/frame, one undo entry per drag); bool/string/color/select → direct
  `applyParamChanges([{ key, value }])`.
- `handleToggleMute`: `handleParamChange("__muted", !isMuted)`.
- `handleApplyAudioPreset(presetId)`: `p = getAudioPresets(effect.kind).find(x => x.id === presetId)`;
  if absent return; `UPDATE_EFFECT { params: { ...effect.params, ...p.params, __preset: p.id } }`;
  if audioDef, for each numeric preset value → `syncAudioEffectParam`.
- `handleClearAudioPreset`: `UPDATE_EFFECT { params: { ...effect.params, __preset: "" } }`.
- `handleReset`: `defaultParams[ctrl.key] = ctrl.default` for every control;
  `defaultParams.__preset = ""`; `UPDATE_EFFECT { params: defaultParams }`; sync numeric values if audioDef.
- `useEffectParamCoalescedGesture(clipId, effect.id, applyParamChanges)` → `{ gesture,
  handleGestureChange, handleGestureCommit }`.
  Gesture begin → `gesture.begin()`, end → `handleGestureCommit(\`${audioDef.name} parameter edit\`)`;
  range onReset → `gesture.flushPending(); handleParamChange(ctrl.key, ctrl.default)`.

### 8.3 Three render branches (in priority order)
1. `if (audioDef)` → return `<AudioFxCard effect def clipId isMuted bypassAll={!!bypassAll} kf
   onToggleMute={handleToggleMute} onReset={handleReset} onParamChange={handleParamChange}
   onGestureBegin={() => gesture.begin()}
   onGestureEnd={() => handleGestureCommit(\`${audioDef.name} parameter edit\`)}
   onApplyPreset={handleApplyAudioPreset} onClearPreset={handleClearAudioPreset}
   onRemove={onRemove} onCopy={onCopy} />`.
2. `const customPanel = renderCustomEffectPanel({ effect, clipId, onRemove, isMuted });
   if (customPanel) return customPanel;` (see §9).
3. Otherwise the generic `<StudioEffectCard>` below.

### 8.4 Generic card header — chevron / enable / reset controls
```jsx
<StudioEffectCard
  title={effectDef.name}
  enabled={!isMuted}
  onToggleEnabled={handleToggleMute}
  onReset={handleReset}
  headerActions={
    <StudioIconButton
      label={collapsed ? "Expand effect" : "Collapse effect"}
      size="sm"
      onClick={() => setCollapsed(!collapsed)}>
      {collapsed
        ? <ChevronRight className="h-3.5 w-3.5" strokeWidth={1.8} />
        : <ChevronDown  className="h-3.5 w-3.5" strokeWidth={1.8} />}
    </StudioIconButton>
  }
  className={cn(isMuted && "opacity-60")}>
```
- **Chevron control**: lucide `ChevronRight` when collapsed / `ChevronDown` when expanded,
  **14×14px** (`h-3.5 w-3.5`), strokeWidth 1.8. Accessible label / title exactly
  `"Expand effect"` or `"Collapse effect"`. DELEGATED `StudioIconButton` (`size="sm"`) =
  24×24px flex-centered button, `rounded-md`, `aria-label` + `title`, muted-70 with hover effects.
- **Enable control**: the DELEGATED `StudioEffectCard` header's first `StudioIconButton` (`size="sm"`,
  `ml-1`) with label `"Bypass effect"` when enabled / `"Enable effect"` when disabled;
  default icon is an inline lightning SVG (`viewBox 0 0 24 24`, `fill=none`, `stroke=currentColor`,
  `strokeWidth=1.8`, path `M13 2L3 14h7l-1 8 11-13h-7l1-7z`, 14×14px);
  `isActive={enabled}` → active styling `bg-[rgba(167,139,250,0.14)] text-[#A78BFA]`.
- **Delete/remove** is NOT in this card header — it is supplied by the caller
  (`AppliedEffectsSection` → `AppliedEffectRow.onRemove`) and by audio/custom cards; for the
  generic card the actual removal affordance comes from the per-row context menu (§10.1)
  `"Delete"` entry → `removeEffect(index)`.
- **Reset control**: DELEGATED `StudioIconButton label="Reset parameters" size="sm"` with inline
  reset SVG (two paths: `M3 12a9 9 0 1 0 3-6.7L3 8` and `M3 3v5h5`), 14×14px.
- **Card geometry (DELEGATED)**: `mx-1 my-1 overflow-hidden rounded-md border border-white/[0.05] bg-white/[0.02]`
  (4px margins, 6px radius, 5%-alpha white border, 2%-alpha white fill); `!enabled` adds `opacity-50`;
  caller's `isMuted` adds `opacity-60`. Header: `flex h-8 items-center gap-1 border-b border-white/[0.04] pr-1`
  (32px tall, 4px gap, 4px right padding). Title span: `min-w-0 flex-1 truncate text-[10px] font-medium text-white/80`. Body: `px-1.5 py-1` (6px/4px).

### 8.5 Card body — param rows (rendered only when `!collapsed`)
- Graph: `!collapsed && hasAudioEffectGraph(effect.kind) && canvasSize` →
  `<AudioEffectGraph clipId effectId={effect.id} kind={effect.kind}
  params={effect.params as Record<string, any>} />`.
- Container: `<div className="space-y-0.5 pl-1">` → 2px vertical stack gap, 4px left padding.

Per-control row (verbatim structure):
```jsx
<div key={ctrl.key} className={cn("flex items-center gap-1 group", isDisabled && "opacity-50")}>
```
→ flex, 4px gap, group marker, 50% opacity when muted. Ordered children:
1. Keyframe stopwatch (DELEGATED `ParamStopwatch`, §2.6) **only when**
   `animatable = ctrl.type === "range" && isControlAnimatable(ctrl)`. Props:
   `atPlayhead={!!kf.keyframeAtPlayhead(ctrl.key)}`, `animated={animated}`, `disabled={isDisabled}`,
   `onAdd={() => kf.addAtPlayhead(ctrl.key, typeof value === "number" || typeof value === "string" ? value : ctrl.default)}`,
   `onRemove={() => kf.removeAtPlayhead(ctrl.key)}`.
   Otherwise a spacer `<span className="w-3 h-3 flex-none shrink-0" />` → **12×12px**.
2. Label `<span className="text-[9px] text-muted-foreground/70 w-14 shrink-0">` → 9px, muted-70,
   **56px fixed width**. Content `{ctrl.label}`.
3. Control by `ctrl.type`:
   - `"range"` → `<EffectParamRangeControl value={typeof shownValue === "number" ? shownValue : Number(shownValue) || 0}
     min={ctrl.min ?? 0} max={ctrl.max ?? 100} step={ctrl.step ?? 1} disabled={isDisabled}
     label={ctrl.label} onChange={(v) => { if (isDisabled) return; handleGestureChange(ctrl.key, v); }}
     onGestureBegin={() => gesture.begin()} onGestureEnd={(label) => handleGestureCommit(label)}
     onReset={() => { if (isDisabled) return; gesture.flushPending(); handleParamChange(ctrl.key, ctrl.default); }} />`
     → slider 4px tall / numeric 52px / reset 16px slot (§2.5).
   - `"color"` → `<EffectColorControl value={String(shownValue ?? ctrl.default ?? "#ffffff")}
     disabled={isDisabled} onCommit={(hex) => handleParamChange(ctrl.key, hex)} />`.
   - `"select"` → `<select value={String(shownValue)} onChange={(e)=> !isDisabled && handleParamChange(ctrl.key, e.target.value)}
     disabled={isDisabled} className="text-[9px] bg-transparent border border-border/40 rounded px-1 py-0.5 flex-1 disabled:opacity-50">`
     → 9px text, transparent bg, 40%-alpha border, 4px radius, 4px/2px padding, flex-1.
     Options: `<option key={opt.value} value={opt.value}>{opt.label}</option>`.
   - `"toggle"` → `<button onClick={() => !isDisabled && handleParamChange(ctrl.key, !shownValue)} disabled={isDisabled}
     className={cn("w-8 h-4 rounded-full transition-colors", shownValue ? "bg-primary" : "bg-muted", isDisabled && "opacity-50")}>`
     → **32×16px** pill, `bg-primary` on / `bg-muted` off. Knob:
     `<div className={cn("w-3 h-3 rounded-full bg-white transition-transform", shownValue && "translate-x-4")} />`
     → 12×12px white circle, translated **16px** when on.
   - `"text"` → `<input type="text" value={typeof shownValue === "string" ? shownValue : String(ctrl.default ?? "")}
     onChange={(e) => !isDisabled && handleParamChange(ctrl.key, e.target.value)} disabled={isDisabled}
     className="flex-1 h-5 text-[10px] px-1.5 py-0 bg-zinc-900/60 border border-border/40 rounded shrink-0 disabled:opacity-50" />`
     → flex-1, **20px tall**, 10px text, 6px horizontal padding, zinc-900/60 background, 40%-alpha border, 4px radius.
4. `value = effect.params?.[ctrl.key] ?? ctrl.default`;
   `isDisabled = isMuted`; `animated = animatable ? kf.isAnimated(ctrl.key) : false`;
   `shownValue = animated ? kf.displayValue(ctrl.key, typeof value === "number" || typeof value === "string" ? value : ctrl.default) : value`.
5. `visible = effectDef.controls.filter(ctrl => bindingRequirementsMet(ctrl.requires, effect.params ?? {}))`;
   `primary = visible.filter(c => !c.advanced)`; `secondary = visible.filter(c => c.advanced)`.

### 8.6 Presets row (video effects that define audio-style presets)
```jsx
{presets.length > 0 && (
  <div className="flex items-center gap-1.5 text-[9px] px-1 py-0.5 rounded group/preset hover:bg-white/5">
    <span className="text-muted-foreground/70 w-14 shrink-0">Preset</span>
    <select value={appliedPresetId}
      onChange={(e) => { const p = presets.find((x) => x.id === e.target.value); if (p) applyPreset(p); }}
      disabled={isMuted}
      title={appliedPreset ? `Applied: ${appliedPreset.name}` : "Choose a starting point"}
      className="flex-1 min-w-0 text-[10px] text-foreground bg-zinc-900/80 border border-border/50 rounded px-1.5 py-1 disabled:opacity-50 focus:outline-none focus:border-amber-400/50 cursor-pointer">
      <option value="">Select...</option>
      {presets.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
    </select>
    {appliedPreset && (
      <button type="button" title="Clear applied preset (keeps current values)"
        onClick={() => engineDispatch({ type: "UPDATE_EFFECT", payload: { clipId, effectId: effect.id, params: { ...effect.params, __preset: "" } } })}
        className="shrink-0 w-4 h-4 flex items-center justify-center text-muted-foreground/50 hover:text-white opacity-0 group-hover/preset:opacity-100 transition-opacity">
        ×
      </button>
    )}
  </div>
)}
```
→ row: 6px gap, 9px text, 4px/2px padding, 4px radius, hover white-5, named group `group/preset`.
Label `"Preset"` 56px. Select: 10px foreground on zinc-900/80, 50%-alpha border, 6px/4px padding,
focus border amber-400/50, cursor pointer; title `"Applied: <name>"` or `"Choose a starting point"`;
first option exact string `"Select..."`. Clear button: 16×16px, text `×`, title
`"Clear applied preset (keeps current values)"`, hover-revealed.

### 8.7 Advanced controls
`secondary.length > 0 && <AdvancedSection label={\`Advanced (${secondary.length})\`}>{secondary.map(renderRow)}</AdvancedSection>`
→ label is literally e.g. `"Advanced (3)"`. DELEGATED `AdvancedSection` (§10.3) is default **closed**.

### 8.8 Mask editor
`isGpuCapable(effect.kind) && canvasSize` → `<EffectMaskEditor effect clipId
canvasWidth={canvasSize.width} canvasHeight={canvasSize.height}
onUpdate={handleParamChange} disabled={isMuted} />` (after the control rows, inside the `space-y-0.5 pl-1` div).

---

## 9. `custom-effect-panels.tsx`

`renderCustomEffectPanel({ effect, clipId, onRemove, isMuted }): React.ReactNode | null`.

Shared wrapper class, verbatim: `cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")`
→ 20%-alpha bottom border, suppressed on last child; whole panel 50% opacity when muted.
Each case returns `<div className={wrapperClass}><Panel effect={effect} clipId={clipId} onRemove={onRemove} /></div>`.

| `effect.kind` | Component |
|---|---|
| `lumetri-color` | `LumetriColorPanel` |
| `asc-cdl` | `ASCCDLPanel` |
| `color-balance` | `ColorBalancePanel` |
| `tint` | `TintPanel` |
| `extract` | `ExtractPanel` |
| `camera-blur` | `CameraBlurPanel` |
| `gaussian-blur` | `GaussianBlurPanel` |
| `directional-blur` | `DirectionalBlurPanel` |
| `reduce-interlace-flicker` | `ReduceFlickerPanel` |
| `unsharp-mask` | `UnsharpMaskPanel` |
| default | `null` |

Imports come from `../components/lumetri-color-panel`, `asccdl-panel`, `color-balance-panel`,
`tint-panel`, `extract-panel`, `camera-blur-panel`, `gaussian-blur-panel`, `directional-blur-panel`,
`reduce-flicker-panel`, `unsharp-mask-panel`.

---

## 10. Section / list / menu components

### 10.1 `collapsible-section.tsx` — `CollapsibleSection`
Props: `title: string`, `defaultOpen?: boolean` (**default `false`**), `children`.
- Root: `border-b border-border/20 last:border-b-0` → 20%-alpha bottom border, none on last.
- Header button: `flex items-center gap-1 w-full px-2 py-1.5 text-left hover:bg-white/5 transition-colors`
  → full width, 4px gap, 8px horizontal / 6px vertical padding, hover white-5.
  - Open: `<ChevronDown className="w-2.5 h-2.5 text-muted-foreground shrink-0" />` (10×10px).
  - Closed: `<ChevronRight className="w-2.5 h-2.5 text-muted-foreground shrink-0" />` (10×10px).
  - Title span: `text-[10px] text-zinc-500 font-semibold uppercase tracking-wider` → 10px,
    zinc-500, weight 600, uppercase, 0.05em tracking.
- Body (only when open): `px-2 pb-2 pt-0.5 flex flex-col gap-2` → 8px sides, 8px bottom,
  2px top, vertical flex, 8px gap.
- Toggle: `onClick={() => setOpen(!open)}`; state seeded from `defaultOpen`.

### 10.2 `effect-section.tsx` — `EffectSection` and `AdvancedSection`
- **`export const EffectSection: typeof StudioSection = StudioSection;`** — a pure alias, NOT a
  custom implementation. Open/closed, geometry and styling therefore come from DELEGATED
  `StudioSection` (§10.4). No caller in this domain passes `open`/`onOpenChange` — all use
  `defaultOpen`.
- **`AdvancedSection`** — `label: React.ReactNode`, `children`, `useState(false)` → **default CLOSED**.
  Marked in source comment as "Phase B card polish: secondary controls collapse behind an
  'Advanced ▸' disclosure (default CLOSED — 'fewer simultaneous controls'). Pure UI grouping."
  - Root: `mt-1 pt-0.5 border-t border-border/20` → 4px top margin, 2px top padding, 20%-alpha top border.
  - Toggle `<div role="button" tabIndex={0} onClick={() => setOpen(!open)}
    onKeyDown={(e) => e.key === 'Enter' && setOpen(!open)}
    className="flex items-center gap-1 text-[8px] ui-monospace text-muted-foreground/60 hover:text-white/80 cursor-pointer select-none py-0.5">`
    → 4px gap, 8px monospace, muted-60 → white-80 on hover, 2px vertical padding.
  - Open: `<ChevronDown className="w-2 h-2" />`; closed: `<ChevronRight className="w-2 h-2" />` → 8×8px.
  - Body when open: `<div className="space-y-0.5 mt-0.5">{children}</div>` → 2px stack gap, 2px top margin.

### 10.4 DELEGATED — `StudioSection` (`components/ui/studio.tsx`, lines 156–189)
Props: `title`, `defaultOpen = true`, `open?`, `onOpenChange?`, `className?`, `children`, `actions?`.
- Root: `cn("border-b border-white/[0.04]", className)` → 4%-alpha white bottom border.
- Header: `flex h-7 w-full items-center` → 28px tall.
- Toggle button: `flex h-7 min-w-0 flex-1 items-center gap-1.5 px-2 text-[9px] font-medium uppercase tracking-[0.08em] text-white/40 transition-colors hover:text-white/70`
  → 28px tall, 6px gap, 8px horizontal padding, 9px/500, uppercase, 0.08em tracking, white-40 → white-70.
  `aria-expanded={isOpen}`. Chevron: `ChevronDown`/`ChevronRight` `h-3 w-3 shrink-0 opacity-60` → 12×12px.
  Title span: `min-w-0 flex-1 truncate text-left`.
- `actions` (never nested inside the toggle button): `<div className="flex h-7 flex-none items-center gap-1 pr-1.5">{actions}</div>`
  → 28px tall, 4px gap, 6px right padding.
- Body when open: `<div className="pb-1.5 pt-0.5">{children}</div>` → 6px bottom, 2px top padding.
- Default `defaultOpen = true` — but every caller in this domain overrides it explicitly (§3.4).

### 10.5 `effect-reorder-list.tsx`
**`EffectReorderList`** (full drag + arrows variant):
- Root `relative`. Toggle bar: `flex items-center justify-end gap-1 px-3 py-1 border-b border-border/20`
  → 12px horizontal / 4px vertical padding, 20%-alpha bottom border.
  - Toggle button: `text-[9px] text-muted-foreground hover:text-foreground transition-colors`,
    title `useArrows ? "Switch to drag & drop" : "Switch to arrow buttons"`.
    Icon when arrows: `<GripVertical className="w-3 h-3" />` (12×12px); otherwise
    `<span className="text-[10px]">↕</span>` (the source contains the `↕` glyph, serialized in the
    file as `â†•`, a UTF-8 mojibake of `↕`).
  - Mode label span: `text-[9px] text-muted-foreground`, content `useArrows ? "Arrows" : "Drag"`.
- List container `space-y-0`. Each item:
  `cn("relative transition-[color,background-color,border-color,box-shadow] duration-150",
     dragIndex === index && "opacity-50",
     dragOverIndex === index && dragIndex !== index && "border-t-2 border-t-primary")`
  → 150ms transition; dragged item 50% opacity; drop target 2px top border in primary color.
  `draggable={!useArrows}`; handlers `onDragStart`, `onDragOver`, `onDragEnd`.
- Handle column: `cn("absolute left-0 top-1/2 -translate-y-1/2 z-10", useArrows ? "flex flex-col gap-0" : "cursor-grab active:cursor-grabbing")`.
  - Arrows: two buttons `p-0.5 hover:bg-white/10 rounded`, disabled at boundaries with
    `opacity-30 cursor-not-allowed`; titles `"Move up"` / `"Move down"`;
    icons `ChevronUp` / `ChevronDown` `w-3 h-3 text-muted-foreground` (12×12px).
  - Drag grip: `<div className="flex items-center gap-0.5 px-1 py-2"><GripVertical className="w-3 h-3 text-muted-foreground/50" /></div>`
    → 2px gap, 4px/8px padding, 12×12px grip.
  - Content column `pl-8` → 32px left padding to clear the handle.
- Empty state: `px-3 py-4 text-center text-[10px] text-muted-foreground` with exact text `"No effects applied"`.
- Handlers: `handleDragStart` sets `dragIndex`, `dataTransfer.effectAllowed = "move"`,
  `setData("text/plain", String(index))`; `handleDragOver` `preventDefault()` and sets
  `dragOverIndex` when different; `handleDragEnd` calls `onReorder(dragIndex, dragOverIndex)` when
  both non-null and different, then clears both; `handleMoveUp/Down` call `onReorder(index, ∓1)` with bounds.

**`SimpleEffectList`** (used by `AppliedEffectsSection`):
- Container `space-y-0`; each item `relative`.
- Arrow column: `absolute left-0 top-1/2 -translate-y-1/2 flex flex-col gap-0 z-10`; two buttons
  `p-0.5 hover:bg-white/10 rounded`, boundary style `opacity-30 cursor-not-allowed`, titles
  `"Move up"`/`"Move down"`, icons `ChevronUp`/`ChevronDown` `w-3 h-3 text-muted-foreground` (12×12px).
- Content `pl-8` → **32px left padding**.
- `onMoveUp`: `if (index > 0) onReorder(index, index - 1)`;
  `onMoveDown`: `if (index < effects.length - 1) onReorder(index, index + 1)`.
- No empty-state, no toggle bar, no drag.

### 10.6 `effect-context-menu.tsx`
**`EffectContextMenu`** — right-click menu rendered via `createPortal(..., document.body)`.
- Trigger wrapper: `<div onContextMenu={handleContextMenu} className="relative">`.
- `handleContextMenu`: `preventDefault()`, `stopPropagation()`, `setMenuPos({ x: e.clientX, y: e.clientY })`, `setClampedPos(null)`.
- Clamping in `useLayoutEffect`: `gutter = 8`; `maxX = window.innerWidth - rect.width - gutter`;
  `maxY = window.innerHeight - rect.height - gutter`; `x = Math.max(gutter, Math.min(menuPos.x, maxX))`;
  `y = Math.max(gutter, Math.min(menuPos.y, maxY))`.
- Escape key (`useEffect`) closes the menu.
- Backdrop: `<div className="fixed inset-0 z-[10001]" onClick={closeMenu} />`.
- Menu: `fixed z-[10002] min-w-[120px] rounded-md border bg-popover p-1 shadow-md` with inline
  `style={{ left: clampedPos ? clampedPos.x : menuPos.x, top: clampedPos ? clampedPos.y : menuPos.y }}`
  → min 120px wide, 6px radius, 4px padding, popover background, shadow.
- **Entries, in exact order** (each button `flex w-full items-center gap-2 rounded px-2 py-1.5 text-sm hover:bg-accent`
  → 8px horizontal / 6px vertical padding, 14px text, 4px gap):
  1. `Cut` — icon lucide `Scissors className="h-4 w-4"` (16×16px) — `onClick={() => handleAction(onCutEffect)}`.
  2. `Copy` — icon lucide `Copy className="h-4 w-4"` (16×16px) — `onClick={() => handleAction(onCopyEffect)}`.
  3. `Paste` — icon lucide `Clipboard className="h-4 w-4"` (16×16px) — class adds `${!hasClipboard ? 'opacity-50' : ''}`;
     `onClick={() => hasClipboard && handleAction(onPasteEffects)}` → disabled (visually and behaviorally) when clipboard empty.
  4. Separator: `<div className="my-1 h-px bg-border" />` → 4px vertical margin, 1px line.
  5. `Delete` — icon lucide `Trash2 className="h-4 w-4"` (16×16px) — class adds `hover:bg-red-500/20 text-red-500`,
     `onClick={() => handleAction(onRemoveEffect)}`.
- `handleAction(action)` calls `action()` then `closeMenu()`.

**`AppliedEffectsContextMenu`** — despite the name it renders no menu at all:
`return <div className="effects-list">{children}</div>;`
(It forwards `effects`, `hasClipboard`, `clipboardCount`, `onCopyAllEffects`, `onPasteEffects`,
`onRemoveAllEffects` props but ignores them.)

---

## 11. `transform-section.tsx` — standalone legacy `TransformSection` (NOT rendered by `EffectControlsInner`)

This file defines its own private `PropertyRow` (distinct from §2.3) and a section that is not
imported by the current effect-controls tree. Recorded for completeness / migration inventory.

### 11.1 Legacy `PropertyRow` — exact geometry
Root: `flex items-center gap-1 px-1.5 py-0.5 hover:bg-white/5 rounded group` → 4px gap, 6px/2px padding, 4px radius.
1. `<ParamStopwatch atPlayhead animated onAdd={handleAddAtPlayhead} onRemove={handleRemoveAtPlayhead} />` (18×18px).
2. Label span: `text-[10px] text-muted-foreground w-12 flex-none truncate` → 10px, **48px fixed width**.
3. Slider wrapper `flex-1 min-w-0`; `<Slider className="h-0.5">` → **2px**.
4. `<NumericField className="w-[52px] flex-none justify-end" value={localValue} min max step ariaLabel
   precision={1} onChange=… />` → 52px numeric, **precision 1** (differs from §2.3).
5. Unit span (only if unit): `text-[9px] text-muted-foreground w-3 shrink-0` → 9px, **12px**.
6. Reset button: `opacity-0 group-hover:opacity-100 transition-opacity text-muted-foreground hover:text-white shrink-0`,
   icon `<RotateCcw className="w-2 h-2" />` (8×8px) — **no `title` attribute** (differs from §2.3).

Geometry triple: **label 48px / slider 2px / numeric 52px / unit 12px / reset 8px icon.**

State: `safeKfValue = Number.isFinite(rawKfValue) ? rawKfValue : (PROPERTY_DEFAULTS[property] ?? value)`;
`emitChange = useRafThrottle((v) => { onChange(v); autoKeyframe(v); })`;
`currentTimeMsValue = useEngineSelector(selectPlayheadTime, { skipPlayhead: false })`.
`handleReset` **also clears the whole keyframe track** for the property inside
`beginKeyframeEdit()` / `endKeyframeEdit(\`reset ${property}\`)`, then `onChange(def)`.

### 11.2 `TransformSection` shell
- `useState(false)` → **default CLOSED**.
- Header: `<div role="button" tabIndex={0} onClick onKeyDown(Enter)
  className="flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer">`
  → 4px gap, 6px/4px padding, 10px/500, muted → white.
  Chevron: `ChevronDown`/`ChevronRight` `w-2 h-2 shrink-0` → 8×8px. Label span `truncate`, text `"Transform"`.
- Body when open: `<div className="pb-1 px-1.5">` → 4px bottom, 6px horizontal padding.

Position preset row (before the six rows):
```jsx
<div className="flex items-center gap-1 px-1.5 py-0.5 hover:bg-white/5 rounded group">
  <span className="text-[10px] text-muted-foreground w-14 flex-none truncate">Position</span>
  <div className="flex-1 min-w-0 flex items-center gap-1">
    {/* Top / Center / Bottom */}
  </div>
</div>
```
Label `"Position"` 56px. Options array verbatim:
`[{ key: "top", label: "Top" }, { key: "center", label: "Center" }, { key: "bottom", label: "Bottom" }]`.
Math: `canvasHeight = (canvasSize as {width,height})?.height ?? 1080`;
`offsetRatio = { top: -0.4, center: 0, bottom: 0.3 }`;
`targetY = Math.round(offsetRatio[opt.key] * canvasHeight)`;
`isActive = Math.abs((clip.transform?.y ?? 0) - targetY) < 4`.
Button:
`"flex-1 h-6 px-1 rounded-sm text-[10px] transition-colors " +
 (isActive ? "bg-emerald-500/20 text-emerald-400 border border-emerald-500/30"
           : "bg-white/5 text-zinc-400 border border-white/10 hover:bg-white/10 hover:text-white")`
→ flex-1, 24px tall, 4px horizontal padding, 2px radius, 10px text. Active = emerald-20/400/30;
inactive = white-5/zinc-400/white-10, hover white-10/white.
`onClick={() => onTransformChange("y", targetY)}`.

### 11.3 Legacy six rows (same ranges as Motion §4.2, but values read only from `clip.transform`)
| label | property | value | min | max | step | unit | onChange |
|---|---|---|---|---|---|---|---|
| Position X | `positionX` | `transform?.x ?? 0` | -4000 | 4000 | 1 | `px` | `onTransformChange("x", v)` |
| Position Y | `positionY` | `transform?.y ?? 0` | -4000 | 4000 | 1 | `px` | `onTransformChange("y", v)` |
| Scale | `scale` | `transform?.scaleX !== undefined ? transform.scaleX*100 : 100` | 1 | 500 | 1 | `%` | `onTransformChange("scaleX", v/100); onTransformChange("scaleY", v/100)` |
| Rotation | `rotation` | `transform?.rotate ?? 0` | -360 | 360 | 1 | `°` | `onTransformChange("rotate", v)` |
| Anchor X | `anchorX` | `transform?.anchorX !== undefined ? transform.anchorX*100 : 50` | 0 | 100 | 1 | `%` | `onTransformChange("anchorX", v/100)` |
| Anchor Y | `anchorY` | `transform?.anchorY !== undefined ? transform.anchorY*100 : 50` | 0 | 100 | 1 | `%` | `onTransformChange("anchorY", v/100)` |

---

## 12. `clip-info-section.tsx`
`<EffectSection title="Clip Info" defaultOpen={false}>` → **closed by default**.
Body: `<div className="px-3 py-2 space-y-1 text-xs text-muted-foreground">` → 12px/8px padding,
4px stack gap, 12px muted text.
Four rows, each `<div className="flex justify-between">` with a muted label and a value span
`text-foreground`:
1. `Type` → `{activeClip.type}`.
2. `Duration` → `activeClip.display ? \`${((display.to - display.from) / 1000).toFixed(2)}s\` : "—"`
   (the source carries the em-dash as `â€”`, a UTF-8 mojibake of `—`).
3. `Timeline In` → `display ? \`${(display.from / 1000).toFixed(2)}s\` : "—"`.
4. `Timeline Out` → `display ? \`${(display.to / 1000).toFixed(2)}s\` : "—"`.

---

## 13. `slider-input-row.tsx` — compatibility façade
`SliderInputRowProps`: `label`, `value`, `min`, `max`, `step?`, `unit?`, `defaultValue`, `onChange`,
`onReset?`, `precision?`, `icon?: React.ReactNode` (icon accepted for API compatibility but
**never rendered**).
Defaults: `step = 1`, `unit = ""`, `precision = 2`.
Implementation verbatim:
```jsx
<FieldRow label={label} value={value} min={min} max={max} step={step} unit={unit}
  unitPlacement="suffix" defaultValue={defaultValue} onChange={onChange}
  onReset={onReset} precision={precision} />
```
DELEGATED `FieldRow` (panel/default variant) geometry:
`flex items-center gap-1.5 px-1.5 py-0.5 hover:bg-white/5 rounded group` → 6px gap, 6px/2px padding, 4px radius.
- Label: `text-[10px] text-muted-foreground shrink-0 truncate` + `w-14` → 10px, **56px**.
- Slider: wrapper `flex-1 min-w-0`, `<Slider className="h-0.5">` → **2px**.
- NumericField: `w-[52px] flex-none justify-end` → **52px**, unit passed only when `unitPlacement === "numeric"`.
- Unit suffix span (only when `unitPlacement === "suffix"`): `text-[9px] text-muted-foreground w-3 shrink-0` → 9px, **12px**.
- Reset button when `onReset`: `shrink-0 w-4 h-4 flex items-center justify-center rounded transition-opacity`,
  `hasChanged ? "opacity-60 hover:opacity-100" : "opacity-0 group-hover:opacity-40"`,
  `title="Reset to default"`, icon `<RotateCcw className="w-2.5 h-2.5" />` → **10×10px**.
  Otherwise a 16px spacer `<span className="shrink-0 w-4" aria-hidden />`.
- `hasChanged = defaultValue !== undefined && Math.abs(value - defaultValue) > 0.001`.
- Modes: `panel` (default) dispatches on every tick via `useRafThrottle`; `compact + commitOnRelease`
  dispatches only on release; `spread` uses a 128px grid `gridTemplateColumns: "1fr 80px"` with a
  44px NumericField and a default-height Slider.

---

## 14. Property default values (reset targets) — from `BUILTIN_PROPERTIES` / `PROPERTY_DEFAULTS`

`PROPERTY_DEFAULTS` is derived via `Object.fromEntries(BUILTIN_PROPERTIES.map(d => [d.id, d.defaultValue]))`.
Verbatim registry table (`engine/property-registry.ts` lines 77–97):

| id | label | default | min | max | unit | step |
|---|---|---|---|---|---|---|
| `opacity` | Opacity | 100 | 0 | 100 | `%` | *(registry default 1)* |
| `positionX` | Position X | 0 | -4000 | 4000 | `px` | 1 |
| `positionY` | Position Y | 0 | -4000 | 4000 | `px` | 1 |
| `scale` | Scale | 100 | 1 | 500 | `%` | 1 |
| `scaleX` | Scale X | 100 | 1 | 500 | `%` | 1 |
| `scaleY` | Scale Y | 100 | 1 | 500 | `%` | 1 |
| `rotation` | Rotation | 0 | -360 | 360 | `°` | 1 |
| `anchorX` | Anchor X | 50 | 0 | 100 | `%` | 1 |
| `anchorY` | Anchor Y | 50 | 0 | 100 | `%` | 1 |
| `volume` | Volume | 100 | 0 | 200 | `%` | 1 |
| `blur` | Blur | 0 | 0 | 100 | *(none)* | 1 |
| `brightness` | Brightness | 100 | 0 | 200 | `%` | 1 |
| `contrast` | Contrast | 100 | 0 | 200 | `%` | 1 |
| `saturation` | Saturation | 100 | 0 | 200 | `%` | 1 |
| `cropLeft` | Crop Left | 0 | 0 | 100 | `%` | 1 |
| `cropRight` | Crop Right | 0 | 0 | 100 | `%` | 1 |
| `cropTop` | Crop Top | 0 | 0 | 100 | `%` | 1 |
| `cropBottom` | Crop Bottom | 0 | 0 | 100 | `%` | 1 |
| `timeRemap` | Speed | 100 | 0 | 1000 | `%` | 1 |

**`frameBlend` is NOT in the registry** — `PROPERTY_DEFAULTS["frameBlend"]` is `undefined`,
so the reset button in `PropertyRow` sets `localValue = undefined` for the Frame Blend row.
Effective UI default for that row is `details.frameBlend ?? 0`.

---

## 15. Complete handler / EditorCommand / side-effect index

### 15.1 EditorCommand dispatches (`engineDispatch({ type, payload })`)
| Command | Where | Payload |
|---|---|---|
| `UPDATE_CLIP` | `dispatchEdit` (§3.1) | `{ clipId, details: { [property]: safeValue } }` per selected id |
| `UPDATE_CLIP` | `handleVolumeChange` | `{ clipId, details: { volume: clamped } }` + `syncAudioClipVolume(id, clamped)` |
| `UPDATE_CLIP` | `handleAdjustment` | `{ clipId, details: { [key]: safeValue }, appliedEffects: next }` |
| `UPDATE_CLIP` | `handlePasteEffects` | `{ clipId, appliedEffects: merged }` |
| `UPDATE_CLIP` | `handleRemoveAllEffects` | `{ clipId, appliedEffects: [] }` (after `removeEffectParamTracks(id)`) |
| `UPDATE_CLIP` | `removeEffect` | `{ clipId, appliedEffects: newEffects }` (after `removeEffectParamTracks(id, removedEffect.id)`) |
| `UPDATE_CLIP` | `handleToggleBypassAll` | `{ clipId, appliedEffects: updatedEffects }` (`params.__muted` flipped) |
| `UPDATE_CLIP` | `SimpleEffectList.onReorder` | `{ clipId, appliedEffects: newEffects }` |
| `UPDATE_CLIP` | `AudioHealthBanner.onBypass` | `{ clipId, appliedEffects: current.map(f => f.id === eid ? { ...f, enabled: false } : f) }` |
| `UPDATE_CLIP` | `AudioHealthBanner.onReset` | `{ clipId, appliedEffects: current.map(f => f.id === eid ? { ...f, params: { ...f.params, _resetAt: Date.now() } } : f) }` |
| `TRIM_CLIP` | `Time Remapping` Speed onChange | `{ clipId, display: { from, to: from + Math.round(sourceDuration / (speed/100)) }, trim: { from, to } }` |
| `UPDATE_EFFECT` | `applyParamChanges` | `{ clipId, effectId, params }` (`__preset` stripped; `setEffectParamValue` applied) |
| `UPDATE_EFFECT` | `handleApplyAudioPreset` | `{ clipId, effectId, params: { ...effect.params, ...p.params, __preset: p.id } }` |
| `UPDATE_EFFECT` | `handleClearAudioPreset` | `{ clipId, effectId, params: { ...effect.params, __preset: "" } }` |
| `UPDATE_EFFECT` | `handleReset` | `{ clipId, effectId, params: defaultParams }` (all `ctrl.default`, `__preset: ""`) |
| `UPDATE_EFFECT` | presets row `applyPreset` (§8.6) | `{ clipId, effectId, params: { ...effect.params, ...p.params, __preset: p.id } }` |
| `UPDATE_EFFECT` | presets row clear `×` (§8.6) | `{ clipId, effectId, params: { ...effect.params, __preset: "" } }` |
| `updateTransform(id, update)` | `dispatchTransform` | command creator from `engine/commands` |

### 15.2 Keyframe store actions
`addKeyframe(clipId, property, playheadLocalMs, value)`, `removeKeyframe(clipId, property, id)`,
`getTrack`, `getValue`, `hasKeyframes`, `beginKeyframeEdit()` / `endKeyframeEdit(label)` (labels:
`` `remove ${property} keyframe` ``, `` `reset ${property}` ``),
`removeEffectParamTracks(clipId[, effectId])`, `requestKeyframePanelFocus(clipId, property)`,
`kf.autoKeyframeIfAnimated(key, value)`, `kf.addAtPlayhead`, `kf.removeAtPlayhead`,
`kf.isAnimated`, `kf.displayValue`, `kf.keyframeAtPlayhead`, `isControlAnimatable(ctrl)`.

### 15.3 Gesture / drag coalescing
`beginEffectDrag()`, `endEffectDrag(label)`, `tickEffectDrag()`; `EffectParamGesture` with
`change/commit/flushPending/dispose`; labels used:
`"interrupted slider gesture"` (inner cleanup),
`"interrupted effect parameter gesture"` (gesture disposal),
`` `${audioDef.name} parameter edit` `` (audio card gesture end), `label` passed straight from control.

### 15.4 Audio / native side-effects
`syncAudioClipVolume(id, volume)`, `syncAudioEffectParam(clipId, effectId, key, value)`,
`setEffectParamValue(params, key, value)`, `bindingRequirementsMet(requires, params)`,
`syncAdjustmentEffects(details, effects)`, `verifyAdjustmentSync({...clip, details, appliedEffects})`,
`ADJUSTMENT_DEFS`, `isAdjustmentKey(key)`, `isNativeShell()` + `pvLog(...)` with exact templates:
- `` `fx-param clip=${clipId} kind=${effect.kind} id=${effect.id} ${entry.key}=${value}` `` (3-decimal rounding)
- `` `adjust clip=${id} ${key}=${safeValue} kind=${def.kind}.${def.paramKey} fx=${next.length}` ``
- `` `fx-remove-all clips=[${ids.join(",")}]` ``
- `` `fx-remove clip=${id} kind=${kind} id=${effectId} remaining=${N}` ``

### 15.5 Keyboard shortcuts
- `Ctrl+Shift+C` → copy all effects of active clip (guarded by `clipId`).
- `Ctrl+Shift+V` → paste effects into every selected clip.
- `Escape` → close effect context menu (global listener while menu open).
- `Enter` on `AdvancedSection` / legacy `TransformSection` header toggles the disclosure.

### 15.6 Icons (complete inventory with sizes)
| Icon (lucide, unless noted) | Size | Where |
|---|---|---|
| `Clock` | 16×16 (`w-4 h-4`), opacity 0.4 | empty state |
| `RotateCcw` | 8×8 (`w-2 h-2`) | `PropertyRow`, `EffectParamRangeControl`, legacy `PropertyRow` |
| `RotateCcw` | 10×10 (`w-2.5 h-2.5`) | DELEGATED `FieldRow` reset |
| `Zap` | 10×10 (`w-2.5 h-2.5`), strokeWidth 2 | BYPASS button |
| `ChevronDown` / `ChevronRight` | 14×14 (`h-3.5 w-3.5`), strokeWidth 1.8 | applied-effect expand/collapse |
| `ChevronDown` / `ChevronRight` | 12×12 (`h-3 w-3`), opacity 0.6 | DELEGATED `StudioSection` header |
| `ChevronDown` / `ChevronRight` | 10×10 (`w-2.5 h-2.5`) | `CollapsibleSection` header |
| `ChevronDown` / `ChevronRight` | 8×8 (`w-2 h-2`) | `AdvancedSection`, legacy `TransformSection` |
| `ChevronUp` / `ChevronDown` | 12×12 (`w-3 h-3`) | `EffectReorderList` / `SimpleEffectList` arrows |
| `GripVertical` | 12×12 (`w-3 h-3`) | `EffectReorderList` drag toggle / grip |
| `Scissors`, `Copy`, `Clipboard`, `Trash2` | 16×16 (`h-4 w-4`) | context menu Cut/Copy/Paste/Delete |
| `Diamond` (custom SVG component) | 9×9 (`w-[9px] h-[9px]`) | `ParamStopwatch` |
| inline lightning + reset SVG paths | 14×14 (`h-3.5 w-3.5`) | DELEGATED `StudioEffectCard` header buttons |

---

## 16. Migration-critical quirks / gotchas (recorded, not inferred)

1. `EffectControlsPanel` is only a re-export of `EffectControlsInner`; there is no separate panel shell.
2. `PropertyRow.currentTimeMs` prop is unused; the row derives playhead-local time from `getClipLocalTimeMs(clipId)`.
3. Two distinct `PropertyRow` implementations exist with different geometry (72/52/24px vs 48/52/12px)
   and different reset behavior (track-clearing vs not). Only the 72px one is live in the effect panel.
4. `EffectSection` is an alias of `StudioSection`; its `defaultOpen` default is `true`, but every
   call site passes an explicit value. Recorded states: Color open, Motion open, Opacity open,
   Time Remapping closed, Adjustments closed, Audio open, Crop closed, Applied Effects open,
   Clip Info closed, Transform (legacy) closed, Advanced closed.
5. `AppliedEffectsContextMenu` is a no-op wrapper (`<div className="effects-list">`); only
   `EffectContextMenu` (per-row) actually renders a menu.
6. `frameBlend` has no `PROPERTY_DEFAULTS` entry → reset sets `undefined`.
7. UTF-8 mojibake present in source comments/JSX: `â€”` (em dash), `â†•` (`↕`), `â€“`/`â€”` in
   `effect-section.tsx` comment ("Advanced ▸"). Preserve the intended glyph, not the mojibake.
8. `bypassAll` (section-level) and `params.__muted` (per-effect) are OR-ed for `isMuted`;
   `allBypassed` is derived from every effect's `__muted === true`, never stored locally.
9. Mute is dispatched as a parameter change (`__muted`), while `AudioHealthBanner.onBypass`
   uses `enabled: false` — two different mechanisms coexist.
10. Numeric edits and slider drags both funnel through a 1-frame `requestAnimationFrame`
    cancellation pattern in the live `PropertyRow` (but through `useRafThrottle` in the legacy
    `TransformSection` and in DELEGATED `FieldRow`).
