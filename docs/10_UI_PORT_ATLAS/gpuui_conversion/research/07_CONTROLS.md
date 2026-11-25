# 07 — Control inventory for the GPUI port (React → GPUI)

Scope: exhaustive, source-derived record of how every control in the requested
file set is **drawn** and **manipulated**, so a GPUI reimplementation can match
geometry, colors, strings, event semantics, and pointer/drag math exactly.

Source files read in full (base `apps/editor-ui/src/`):

| # | Requested file |
|---|---|
| 1 | `features/editor/panels/components/slider-input-row.tsx` |
| 2 | `features/editor/panels/components/effect-keyframe-control.tsx` |
| 3 | `features/editor/panels/components/selected-keyframe-detail.tsx` |
| 4 | `features/editor/panels/components/finite-control.ts` |
| 5 | `features/editor/panels/components/audio-fx/rotary-control.tsx` |
| 6 | `features/editor/panels/components/audio-fx/rotary-body.tsx` |
| 7 | `features/editor/panels/components/audio-fx/rotary-scale.ts` |
| 8 | `features/editor/panels/components/audio-fx/primitives.tsx` |
| 9 | `features/editor/panels/components/audio-fx/tokens.ts` |
| 10 | `features/editor/panels/components/audio-fx/fx-param-row.tsx` |
| 11 | `features/editor/recordly/ui/controls.tsx` |

Delegated/shared implementations that were read to recover the real geometry
(the requested files are facades or compose these):

- `components/ui/field-row.tsx` — the real slider row behind `SliderInputRow`.
- `components/ui/slider.tsx` — Radix slider primitive (track/thumb sizes).
- `components/ui/numeric-field.tsx` — numeric input + horizontal scrub math.
- `components/ui/studio.tsx` — `StudioSlider` / `StudioNumericInput`.
- `components/ui/input.tsx` (used in `primitives.tsx` as `Input`).
- `features/editor/panels/components/audio-fx/parameter-value-display.tsx`.
- `features/editor/panels/components/audio-fx/rotary-scaling.ts`.
- `lib/numeric.ts`, `lib/format/time.ts`, `hooks/use-raf-throttle.ts`.
- `features/editor/store/use-keyframe-store.ts` (`PROPERTY_RANGES`,
  `getDefaultValue`, `begin/endKeyframeEdit`),
  `features/editor/panels/keyframe-panel.tsx` (`MOTION_PROPERTIES`),
  `features/editor/engine/property-registry.ts` (`makeEffectPropertyId`).

Conventions used below:

- **Tailwind → px:** numeric spacing utilities are `n × 4px` (`gap-1.5` = 6px,
  `px-3` = 12px, `h-7` = 28px, `w-14` = 56px). Arbitrary values `w-[52px]`,
  `text-[9px]`, `gap-[3px]` are literal px. `size-[9px]` = 9×9px.
- **Colors:** `white/[0.04]` = `rgba(255,255,255,0.04)`; `accent/10` = accent at
  10% alpha; `bg-primary` in this codebase's Studio theme is `#A78BFA`.
- **Accent:** `#A78BFA` (violet). Hover bright `#C4B2FF`.

---

## 1. `slider-input-row.tsx` — compatibility facade

Pure re-export wrapper. `"use client"`. Imports `FieldRow` from
`@/components/ui/field-row` and `React`.

`SliderInputRowProps` (lines 12–25):

| prop | type | required | default at call site |
|---|---|---|---|
| `label` | `string` | yes | — |
| `value` | `number` | yes | — |
| `min` | `number` | yes | — |
| `max` | `number` | yes | — |
| `step?` | `number` | no | `1` |
| `unit?` | `string` | no | `""` |
| `defaultValue` | `number` | yes | — |
| `onChange` | `(v:number)=>void` | yes | — |
| `onReset?` | `()=>void` | no | — |
| `precision?` | `number` | no | `2` |
| `icon?` | `React.ReactNode` | no | (API-compat only — **not forwarded / not rendered**) |

Component body destructures with defaults `step = 1`, `unit = ""`,
`precision = 2` and renders:

```
<FieldRow label value min max step unit unitPlacement="suffix"
          defaultValue onChange onReset precision />
```

Notes for GPUI: `icon` is dead; `ariaLabel`, `className`, `variant`,
`commitOnRelease`, `labelWidth`, `numericWidth` are not exposed by the facade.
The real row is `FieldRow` (§2).

---

## 2. `components/ui/field-row.tsx` — the actual slider row

`"use client"`. `"[label] [slider] [number] [unit] [reset]"`. Two modes:
`panel` (default; slider dispatches every tick, RAF-throttled) and
`compact + commitOnRelease` (local draft, dispatch only on release).

### 2.1 `FieldRowProps` defaults (lines 44–62)

| prop | default |
|---|---|
| `min` | `0` |
| `max` | `100` |
| `step` | `1` |
| `unit` | `undefined` |
| `labelWidth` | `"w-14"` → **56px** |
| `numericWidth` | `"w-[52px]"` → **52px** |
| `variant` | `"panel"` |
| `unitPlacement` | `undefined` → resolved `variant === "panel" ? "suffix" : "numeric"` |
| `commitOnRelease` | `false` |
| `precision` | `undefined` → `NumericField` derives from `step` |

`resolvedUnitPlacement = unitPlacement ?? (variant === "panel" ? "suffix" : "numeric")`.
The slider row facade always passes `"suffix"`.

### 2.2 State/throttle behavior

- `draft` state; `useEffect(() => { if (commitOnRelease) setDraft(value); }, [commitOnRelease, value])`.
- `throttledChange = useRafThrottle((v) => onChange(v))`: at most one call per
  animation frame, always with the **latest** args; exposes `cancel()`.
- `handleSliderChange(v)`: `commitOnRelease ? setDraft(v) : throttledChange(v)`.
- `handleSliderCommit(v)`: `commitOnRelease ? onChange(v) : no-op` (wired to
  Slider `onValueCommit`).
- `handleNumericChange(v)`: always `onChange(v)`; also `setDraft(v)` when
  `commitOnRelease`.
- `shown = commitOnRelease ? draft : value`.
- `hasChanged = defaultValue !== undefined && Math.abs(value - defaultValue) > 0.001`
  (drives reset-button opacity).

### 2.3 Panel/compact layout (the mode the slider row uses)

Container class (line 137–140):

- `panel`: `flex items-center gap-1.5 px-1.5 py-0.5 hover:bg-white/5 rounded group`
  → gap **6px**, padding-x **6px**, padding-y **2px**, hover `rgba(255,255,255,0.05)`, group.
- `compact`: `flex gap-1 items-center` → gap **4px**.

Children in order:

1. **Label** `<span class="text-[10px] text-muted-foreground shrink-0 truncate {labelWidth}">`
   → font **10px**, width **56px** (default `w-14`), shrink 0, truncate.
2. **Slider wrapper** `<div class="flex-1 min-w-0">` containing
   `<Slider class="h-0.5" …>` → slider track height **2px** (Radix track, see §3).
3. **NumericField** `<NumericField class="{numericWidth} flex-none justify-end" …>`
   → width **52px** (`w-[52px]`), passed `precision`, and `unit` **only** when
   placement is `numeric` (for the slider row it is `suffix`, so the number box
   has no unit).
4. **Unit suffix** (only if `unit` and placement `suffix`):
   `<span class="text-[9px] text-muted-foreground w-3 shrink-0">{unit}</span>`
   → font **9px**, fixed width **12px** (`w-3`).
5. **Reset**: if `onReset` provided:
   `<button type="button" onClick={onReset} title="Reset to default"
     class="shrink-0 w-4 h-4 flex items-center justify-center rounded transition-opacity
            {hasChanged ? 'opacity-60 hover:opacity-100' : 'opacity-0 group-hover:opacity-40'}">`
   → **16×16px**, radius 4px; icon `<RotateCcw class="w-2.5 h-2.5" />` → **10×10px**
   (lucide-react `RotateCcw`). If no `onReset`, an aria-hidden `<span class="shrink-0 w-4" />`
   keeps alignment (**16px**).

### 2.4 `spread` variant (not used by `SliderInputRow`, documented for completeness)

`<div class="flex gap-2">` (gap 8px) → label `<div class="flex flex-1 items-center text-sm text-muted-foreground">`
(14px) → grid `<div class="w-32" style={{ display:'grid', gridTemplateColumns:'1fr 80px' }}>`
(width **128px**, columns **1fr + 80px**) with `NumericField class="w-[44px]"` (**44px**)
and a plain `Slider`. No unit suffix, no reset in this variant.

### 2.5 `useRafThrottle` (`hooks/use-raf-throttle.ts`)

At most one invocation per frame; `latestArgs` ref so the queued callback uses
the newest values; `cancel()` cancels a pending frame. No trailing duplicate.

---

## 3. `components/ui/slider.tsx` + `StudioSlider` — slider geometry

### 3.1 Radix `Slider` wrapper

- Root `data-slot="slider"`, defaults `min=0 max=100`.
- Root class: `relative flex w-full touch-none items-center select-none
  data-[disabled]:opacity-50 data-[orientation=vertical]:h-full
  data-[orientation=vertical]:min-h-44 data-[orientation=vertical]:w-auto
  data-[orientation=vertical]:flex-col` → vertical min-height **176px**.
- Track `data-slot="slider-track"`: `bg-muted relative grow overflow-hidden rounded-full
  data-[orientation=horizontal]:h-0.5 data-[orientation=horizontal]:w-full
  data-[orientation=vertical]:h-full data-[orientation=vertical]:w-0.5`
  → horizontal track **2px** tall, vertical **2px** wide.
- Range `data-slot="slider-range"`: `bg-primary absolute …` fills the active portion.
- Thumb `data-slot="slider-thumb"`: `border-primary bg-background ring-ring/50 block
  size-[7px] shrink-0 rounded-full border shadow-sm transition-[color,box-shadow]
  hover:ring-2 focus-visible:ring-2 focus-visible:outline-hidden
  disabled:pointer-events-none disabled:opacity-50` → **7×7px** circle.
- `thumbCount` derived from `value` / `defaultValue` array length; default 1.

**Important for GPUI:** all slider drag/keyboard math is Radix-internal —
value = min + normalized-pointer-position × (max−min), rounded to the nearest
`step`; `onValueChange` fires continuously during drag, `onValueCommit` fires
once on release. No project code reimplements it.

### 3.2 `StudioSlider` (`components/ui/studio.tsx`)

`STUDIO_SLIDER_CLASS` overrides the primitive:

```
h-0.5
[&_[data-slot=slider-track]]:h-[3px]
[&_[data-slot=slider-range]]:bg-[#A78BFA]
[&_[data-slot=slider-thumb]]:size-[9px]
[&_[data-slot=slider-thumb]]:border-[#A78BFA]
[&_[data-slot=slider-thumb]]:bg-[#1B1430]
```

→ track **3px**, thumb **9×9px**, filled range `#A78BFA`, thumb fill `#1B1430`,
thumb border `#A78BFA`. `StudioNumericInput = NumericField` (re-export).

---

## 4. `components/ui/numeric-field.tsx` — numeric box + scrub math

Used by `FieldRow` and `StudioNumericInput`. `"use client"`.

### 4.1 Defaults & formatting

- `min = -Infinity`, `max = Infinity`, `step = 1`, `disabled = false`.
- `digits = precision ?? precisionFromStep(step)`.
  `precisionFromStep`: decimals in `String(step)`, capped at 4 (step `1`→0,
  `0.1`→1, `0.01`→2).
- `formatNumber(v, digits, min, max)`: non-finite → `"0"`; clamp to bounds;
  digits 0 → `String(Math.round(v))`; else `v.toFixed(digits).replace(/\.?0+$/, "")`
  (trailing zeros trimmed).
- `shown = draft ?? external`, where `external = format(value)`.

### 4.2 Pointer/drag math (the "scrub" gesture) — recreate in GPUI

State `scrubRef = { startX, startVal, pointerId, active }`.

- **Pointer down:** only if `!disabled && e.button === 0` (primary). Reset
  `dirtyRef = false`, call `onGestureBegin()`, record
  `startX = e.clientX`, `startVal = Number(shown) || 0`, `pointerId`, `active = false`.
  No capture yet — a plain click still focuses/places the caret.
- **Pointer move:**
  - `dx = e.clientX - startX`.
  - **Dead zone:** if `!active && |dx| < 3` → return. Scrub starts only after
    **3px** of horizontal travel.
  - On activation: `active = true`, `setPointerCapture(pointerId)`, collapse text
    selection to end (`setSelectionRange(len,len)`), `blur()` the input,
    `setDraft(null)`.
  - `factor = e.shiftKey ? 0.1 : e.altKey ? 10 : 1` (Shift fine, Alt coarse;
    Shift wins if both).
  - `next = clamp(Math.round((startVal + dx * step * factor) / step) * step, min, max)`;
    `dirtyRef = true`; `onChange(next)`; `e.preventDefault()`.
- **Pointer up:** capture `wasScrubbing = active`; clear ref;
  `endGesture(wasScrubbing)` → calls `onGestureCommit` only if a scrub occurred.
- **Pointer cancel:** clear ref.
- **Blur:** `setDraft(null)`, `endGesture(dirtyRef.current)`, reset dirty.
- **Typing:** `onFocus` sets draft to `external` and selects all; `onChange`
  stores raw draft and `onChange(clamp(parseFloat(raw), min, max))` when parseable;
  `onKeyDown`: `Enter` → blur (commit), `Escape` → `setDraft(null)` + blur
  (cancel). `onBlur` clears draft.

Net GPUI rule: **horizontal drag**, 3px threshold, value snaps to
`step` multiples via `round((start + dx·step·factor)/step)·step`, clamped to
[min,max], with Shift ×0.1 and Alt ×10.

### 4.3 Numeric box drawing

Wrapper: `flex min-w-0 items-center`.

Input:

```
h-7 w-full min-w-0 cursor-ew-resize rounded-[4px] border border-transparent
bg-transparent px-1.5 text-right text-[11px] tabular-nums text-foreground/90
outline-none transition-[background-color,border-color,color]
hover:bg-white/[0.04] hover:text-foreground
focus:cursor-text focus:border-[rgba(167,139,250,0.55)]
focus:bg-[rgba(167,139,250,0.08)] focus:text-foreground
disabled:cursor-not-allowed disabled:text-white/30 disabled:hover:bg-transparent
```

→ height **28px** (`h-7`), radius **4px**, padding-x **6px**, font **11px**,
right-aligned tabular numerals, transparent until hover, focus border
`rgba(167,139,250,0.55)` and fill `rgba(167,139,250,0.08)`. `type="number"`,
`inputMode="decimal"`, `aria-label`, `step/min/max` (min/max omitted when infinite).

Unit span (only if `unit`): `w-6 shrink-0 select-none text-[9px] text-muted-foreground/70`
→ fixed **24px** wide, font **9px**.

---

## 5. `effect-keyframe-control.tsx` — stopwatch + keyframe hook

### 5.1 `isControlAnimatable(control)`

`return control.animatable !== false;` (animatable unless explicitly `false`).

### 5.2 `resolveAudioEffectClipId(clipId, effectKind)`

For audio effects on a **video** clip shadowed by a split **audio** clip, both
reads and writes must use the audio sibling id so preview == export:

1. If no `clipId` or no `effectKind` → return `clipId`.
2. If `!isAudioEffectKind(effectKind)` → return `clipId`.
3. Look up `engineStore.getState().clips[clipId]`; if missing, `type !== "video"`,
   or no `details.src` → return `clipId`.
4. First pass: for each other clip with `type === "audio"` and same `details.src`,
   prefer one whose `display.from === clip.display.from && display.to === clip.display.to`
   (exact window match) → return its `id`.
5. Second pass: any audio sibling with same `src` → return its `id`.
6. `try/catch` swallows errors → return `clipId`.

### 5.3 `useEffectParamKeyframes(clipId, effect)` → API

Subscribes to `fps` (`selectFps`), the playhead
(`useEngineSelector((s) => s.ui?.playheadTime ?? 0)` — this subscription is what
re-renders every panel on scrub), and `clipFrom`
(`clips[clipId].display.from ?? 0`). Uses store fns `hasKeyframes`, `addKeyframe`,
`removeKeyframe`, `getTrack`, `getValue`. `effectiveClipId` is memoized from
`resolveAudioEffectClipId(clipId, effect.kind) ?? clipId`.

| API method | Exact behavior |
|---|---|
| `propertyId(paramKey)` | `makeEffectPropertyId(effect.id, paramKey)` = **`effect.${effectId}.${paramKey}`** (prefix constant `EFFECT_PROPERTY_PREFIX = "effect."`) |
| `localTimeMs()` | `effectiveClipId ? getClipLocalTimeMs(effectiveClipId) : 0` |
| `isAnimated(paramKey)` | `effectiveClipId ? hasKeyframes(effectiveClipId, propertyId(paramKey)) : false` |
| `keyframeAtPlayhead(paramKey)` | get track; if none/empty → `null`; `eps = kfEpsilon(fps)`; find first `k` with `abs(k.time - local) <= eps`; return `{id, value}` or `null` |
| `displayValue(paramKey, staticFallback)` | if no clip or no keyframes → `staticFallback`; else `getValue(effectiveClipId, propertyId, getClipLocalTimeMs(effectiveClipId))` (the evaluated value) |
| `addAtPlayhead(paramKey, value)` | `addKeyframe(effectiveClipId, propertyId, getClipLocalTimeMs(effectiveClipId), value)` |
| `removeAtPlayhead(paramKey)` | `beginKeyframeEdit()`; find hit within `eps`; `removeKeyframe(effectiveClipId, pid, hit.id)`; `finally endKeyframeEdit(\`remove keyframe ${effect.id}.${paramKey}\`)` |
| `toggleAnimation(paramKey, currentValue)` | legacy: if keyframes exist, remove **all** in track; else `addKeyframe` at playhead + `requestKeyframePanelFocus(effectiveClipId, pid)`; `finally endKeyframeEdit(\`toggle ${effect.id}.${paramKey} animation\`)` |
| `removeAllKeyframes(paramKey)` | remove all keyframes in track; `finally endKeyframeEdit(\`clear keyframes ${effect.id}.${paramKey}\`)` |
| `autoKeyframeIfAnimated(paramKey, value)` | if `!effectiveClipId \|\| !isAnimated` → no-op; else add/write KF at playhead with `value` |

`kfEpsilon(fps) = Math.max(8, 1000 / Math.max(1, fps) / 2)` ms — half a frame,
floored at **8ms** (30 fps → 16.667ms; 60 fps → 8.333ms; 120 fps → 8ms floor).

`beginKeyframeEdit()/endKeyframeEdit(desc)` are thin wrappers around
`engineStore.beginBatch()/endBatch(desc)` — one undo entry per interaction.

### 5.4 `ParamStopwatch` — diamond geometry & click/double-click

Props: `atPlayhead: boolean`, `animated?: boolean`, `disabled?: boolean`,
`onAdd: () => void`, `onRemove: () => void`.

- **Button:** `w-[18px] h-[18px] flex-none flex items-center justify-center
  rounded-[4px] transition-colors shrink-0` → **18×18px**, radius **4px**.
- **Color states:**
  - `atPlayhead`: `text-[#A78BFA] hover:text-[#C4B2FF] bg-[#A78BFA]/10 hover:bg-[#A78BFA]/15`
  - `animated`: `text-[#A78BFA]/60 hover:text-[#A78BFA] hover:bg-white/[0.04]`
  - neither: `text-white/25 hover:text-white/45 hover:bg-white/[0.04]`
  - `disabled`: `opacity-40 pointer-events-none`
- **Icon:** lucide-react `<Diamond className="w-[9px] h-[9px]" fill={atPlayhead ? "currentColor" : "none"} strokeWidth={atPlayhead ? 1.6 : animated ? 1.8 : 1.6} />`
  → **9×9px** diamond; **filled ⇔ keyframe at playhead**; stroke widths
  1.6 / 1.8 / 1.6.
- **Title strings (exact):**
  - `atPlayhead` → `"Keyframe at playhead — click to remove"`
  - `animated` → `"Animated — click to add keyframe at playhead"`
  - else → `"Enable keyframing — click to add first keyframe"`
- **Gesture (debounce, both handlers `e.stopPropagation()` to avoid ancestor
  double-click-to-fullscreen in `ResizablePanelWrapper`):**
  - `handleClick`: if a 220ms timer is pending → `clearTimeout`, null, **return**
    (second click of a double-click). Else set `setTimeout(…, 220)`; when it
    fires: `if (atPlayhead) onRemove(); else onAdd();` → **single click toggles**
    (add if absent, remove if present).
  - `handleDoubleClick`: clear pending timer; `if (atPlayhead) onRemove();`
    → **double-click always removes** the KF at the playhead.
  - `useEffect` cleanup clears the timer on unmount.

---

## 6. `selected-keyframe-detail.tsx` — selected keyframe editor

### 6.1 Constants, options, defaults

- `AUTO_KEYFRAME_STORAGE = "octavius.autoKeyframe"`. Auto Keyframe is **ON by
  default** (`localStorage.getItem(...) !== "0"`); toggling writes `"0"` when on
  and `"1"` when off. All access wrapped in `try/catch`.
- `INTERPOLS` (id → label, exact): `linear→"Linear"`, `bezier→"Bezier"`,
  `hold→"Hold"`, `ease-in→"Ease In"`, `ease-out→"Ease Out"`,
  `ease-in-out→"Ease In/Out"`.
- `INTERP_LABELS` = the above plus `preset→"Preset (Easing)"`.
- `fps = useEngineSelector(selectFps) || 30`; `playheadTime` read with
  `{ skipPlayhead: false }`; `localPlayhead = Math.max(0, playheadTime - clipFromMs)`;
  `keyframeEps = kfEpsilon(fps)`.
- `selectedRef = selected.find(r => r.clipId === clipId) ?? null`;
  `propPath = selectedRef?.property ?? selectedProperty ?? null`;
  `target = selectedKf ?? keyAtPlayhead` (nearest within `keyframeEps`);
  `animated = !!track && track.keyframes.length > 0`;
  `readonly = !target && !(autoKeyframe && animated)`;
  `value = target ? Number(target.value) : Number(getValue(clipId, propPath, Math.round(localPlayhead))) || 0`.

### 6.2 `metaFor(path)` — min/max/step/default/unit resolution

- If path is in `MOTION_PROPERTIES`, take its label/min/max/step/unit and
  `defaultValue = getDefaultValue(path)`.
- Else `def = resolvePropertyDefinition(path)`;
  `[min,max] = PROPERTY_RANGES[path] ?? [def.min ?? 0, def.max ?? 100]`;
  `label = def.label`; `step = def.step ?? 1`; `unit = def.unit ?? ""`;
  `defaultValue = Number(def.defaultValue) || 0`.

**`MOTION_PROPERTIES` (exact table):**

| key | label | min | max | step | unit |
|---|---|---:|---:|---:|---|
| `positionX` | Position X | -4000 | 4000 | 1 | px |
| `positionY` | Position Y | -4000 | 4000 | 1 | px |
| `scale` | Scale | 1 | 500 | 1 | % |
| `rotation` | Rotation | -360 | 360 | 0.1 | ° |
| `anchorX` | Anchor X | 0 | 100 | 1 | % |
| `anchorY` | Anchor Y | 0 | 100 | 1 | % |
| `opacity` | Opacity | 0 | 100 | 1 | % |

`PROPERTY_RANGES` is derived from the registry `BUILTIN_PROPERTIES`:
`[d.min ?? 0, d.max ?? 100]`; `getDefaultValue` returns the built-in default or
the registry default (`Number(v) || 0`). The literal built-in property ids are
`opacity, positionX, positionY, scale, scaleX, scaleY, rotation, anchorX, anchorY,
volume, blur, brightness, contrast, saturation, cropLeft, cropRight, cropTop,
cropBottom, timeRemap, frameBlend`.

### 6.3 Write semantics

- `commitValue(v)`: `clamped = min(max, max(min, v))`;
  `local = Math.max(0, Math.round(localPlayhead))`.
  - If `target` exists → `beginKeyframeEdit()` → `updateKeyframeValue(clipId, propPath, target.id, clamped)` → `finally endKeyframeEdit("edit keyframe value")`.
  - Else if `autoKeyframe && animated` → `beginKeyframeEdit()` → `addKeyframe(clipId, propPath, local, clamped)` → `finally endKeyframeEdit("add keyframe")`.
- `commitInterpolation(interp)`: requires `target`; `updateInterpolation(...)` inside
  begin/end with label `"edit keyframe interpolation"`.
- `reset()`: guarded by `!propPath || !meta || readonly`; calls
  `commitValue(meta.defaultValue)` (registry default, same edit path).
- `frame = target ? round(target.time / (1000/max(1,fps))) : round(localPlayhead / (1000/max(1,fps)))`;
  `timeMs = clipFromMs + (target ? target.time : localPlayhead)`.
- Timecode string: `` `${formatTimecode(timeMs, fps)} · f${frame}` `` with a
  middle dot `·`. `formatTimecode` → `HH:MM:SS:FF` (`padStart(2,"0")` each field;
  safe fps falls back to 30; `totalFrames = floor(totalMs/1000 * fps)`;
  `frame = totalFrames % round(fps)`).

### 6.4 Drawing / exact strings

**Container:** `flex-none border-t border-white/[0.06] bg-[#16161B] panel-expand-group`
with `style={{ "--peg-delay": "48ms" }}` → bg `#16161B`, top border
`rgba(255,255,255,0.06)`, peg delay **48ms**.

**Row 1 — header:** `flex h-7 items-center gap-1.5 border-b border-white/[0.04] px-3`
→ height **28px**, gap **6px**, padding-x **12px**, bottom border
`rgba(255,255,255,0.04)`.

- `<Diamond class="h-3 w-3 shrink-0 text-primary" fill="currentColor" strokeWidth={1.6} />`
  → **12×12px**, filled.
- `<span class="text-[9px] font-medium uppercase tracking-[0.08em] text-white/40">Selected keyframe</span>`
  → exact string **"Selected keyframe"**, font 9px, letter-spacing 0.08em.
- Spacer `<div class="flex-1" />`.
- **Auto toggle button:** `onClick={toggleAutoKeyframe}`, `aria-pressed={autoKeyframe}`,
  `title` = `autoKeyframe ? "Auto Keyframe on — edits create keyframes while animated" : "Auto Keyframe off — edits only modify keyframes under the playhead"`.
  Class `flex h-5 items-center gap-1 rounded px-1.5 text-[8px] font-semibold uppercase tracking-[0.08em] transition-colors`
  → height **20px**, gap **4px**, px **6px**, font **8px**; on
  `bg-primary/15 text-primary`, off `text-muted-foreground/50 hover:text-foreground`.
  Icon `<Zap class="h-3 w-3" strokeWidth={2} fill={autoKeyframe ? "currentColor" : "none"} />`
  (**12×12px**); label exact **"Auto"**.

**Empty state** (no `propPath || !meta`): `flex h-[86px] flex-col items-center
justify-center gap-1 px-4 text-center` → height **86px**, gap **4px**, px **16px**;
`<Diamond class="h-4 w-4 text-white/12" strokeWidth={1.5} />` (**16×16px**);
`<p class="text-[10px] leading-snug text-muted-foreground/60">Select a property track, then a keyframe, to edit it here.</p>`
(exact string; font 10px).

**Body** (when meta exists): `px-3 pb-2.5 pt-2` → px **12px**, pb **10px**, pt **8px**;
`data-keyframes-version={keyframesVersion}`.

- **Row 2 — property + timestamp:** `flex min-w-0 items-baseline justify-between gap-2` (gap 8px).
  - label `min-w-0 truncate text-[11px] font-medium text-white/85`, `title={meta.label}` (font 11px).
  - timecode `shrink-0 whitespace-nowrap font-mono text-[9px] tabular-nums text-muted-foreground/70`.
- **Row 3 — value + reset + interpolation:** `mt-1.5 flex min-w-0 items-center gap-1.5` (mt 6px, gap 6px).
  - `StudioNumericInput` (= `NumericField`, §4): `className="min-w-[64px] flex-1"`,
    `value` finite or 0, `min/max/step/unit = meta.*`, `ariaLabel="Keyframe value"`,
    `disabled={readonly}`, `onChange={commitValue}`. Min width **64px**.
  - **Reset button:** `onClick={reset}`, `disabled={readonly}`,
    `title="Reset to default"`, `aria-label="Reset to default"`;
    `flex h-6 w-6 shrink-0 items-center justify-center rounded text-muted-foreground/60 transition-colors hover:bg-white/[0.05] hover:text-foreground disabled:pointer-events-none disabled:opacity-25`
    → **24×24px**; icon `<RotateCcw class="h-3 w-3" strokeWidth={1.8} />`
    (**12×12px**).
  - **Interpolation `<select>`:** `aria-label="Interpolation"`,
    `disabled={!target}`, `value={target?.interpolation ?? "linear"}`,
    `onChange={(e) => commitInterpolation(e.target.value)}`,
    `title={target ? "Keyframe interpolation" : "Move the playhead onto a keyframe to edit interpolation"}`.
    Class `h-7 w-[92px] shrink-0 cursor-pointer appearance-none rounded border border-[#34343E] bg-[#202027] px-1.5 text-[10px] text-white/70 outline-none transition-colors focus:border-[rgba(167,139,250,0.6)] disabled:cursor-not-allowed disabled:opacity-40`
    → height **28px**, width **92px**, border `#34343E`, bg `#202027`, px **6px**,
    font **10px**, focus border `rgba(167,139,250,0.6)`.
    Options: an extra leading `<option>` for a non-standard `target.interpolation`
    (label via `INTERP_LABELS[id] ?? id`), then all six `INTERPOLS`.
- **Row 4 — compact slider:** `mt-1.5 flex items-center gap-1.5`.
  `<StudioSlider aria-label="Keyframe value" disabled={readonly} min/max/step
  value={[clamp(finiteValue)]} onValueChange={([v]) => commitValue(v)}
  className="flex-1" />` → uses the 3px-track/9px-thumb Studio style (§3.2).
- **Readonly hint** (only when `readonly`):
  `<p class="mt-1 text-[8px] leading-snug text-muted-foreground/55">…</p>` (mt 4px, font 8px):
  - animated → `"Auto Keyframe off — move the playhead onto a keyframe, or enable Auto."`
  - not animated → `"Not animated yet — toggle the stopwatch in the Inspector or press +."`

---

## 7. `finite-control.ts` — finite/discrete numeric resolver

Leaf pure module (no React/DOM), for contract tests. Single export:

```
finiteControlValue({ raw, defaultValue?, min?, max? }): number
```

`isFiniteNumber(v) = typeof v === "number" && Number.isFinite(v)`.

**Priority (exactly):** finite `raw` → finite `defaultValue` → finite `min` → `0`.
Then clamp: if finite `min`, `value = Math.max(min, value)`; if finite `max`,
`value = Math.min(max, value)`. Guarantees a finite, in-bounds number from the
caller's own bounds — **never** silently clamps to `[0,100]`.

Discrete/option controls in this file set are the `select`/`SegmentedControl`/
`OptionRow` renderers in §10, §11, §13: their "options" are arrays of
`{ value, label }`; the value shown is the option whose `value` equals current
state (fallback `"Default"` / `""` where noted).

---

## 8. `audio-fx/rotary-scale.ts` — rotary math

```
SIZE_PX = { compact: 52, regular: 68, expanded: 88 }   // diameter px
RotaryScaling = "linear" | "log"
START_DEG = -135
END_DEG   =  135
SWEEP     = END_DEG - START_DEG = 270 degrees
```

- `clamp(v, lo, hi) = Math.max(lo, Math.min(hi, v))`.
- `defaultFormatValue(v, unit?)`: `abs = |v|`; `digits = abs>=100 ? 0 : abs>=10 ? 1 : 2`;
  `formatted = v.toFixed(digits)`; return `unit ? \`${formatted} ${unit}\` : formatted`.
- `valueToUnit(v, min, max, scaling)`:
  - `log`: `lo = max(min, 1e-6)`; `hi = max(max, lo*1.001)`;
    `clamped = clamp(v, lo, hi)`; `return Math.log(clamped/lo)/Math.log(hi/lo)`.
  - `linear`: `(v - min)/(max - min)`.
- `unitToValue(u, min, max, scaling)`: `t = clamp(u, 0, 1)`;
  - `log`: `lo = max(min, 1e-6)`; `hi = max(max, lo*1.001)`; `return lo * (hi/lo)^t`.
  - `linear`: `min + t*(max-min)`.
- `polar(cx, cy, r, deg)`: `rad = (deg - 90)·π/180`;
  `x = cx + r·cos(rad)`, `y = cy + r·sin(rad)` — **0° points straight up**,
  angles increase clockwise.
- `arcPath(cx, cy, r, fromDeg, toDeg)`:
  `start = polar(...,fromDeg)`, `end = polar(...,toDeg)`;
  `large = |toDeg-fromDeg| > 180 ? 1 : 0`;
  `return \`M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${r} ${r} 0 ${large} 1 ${end.x.toFixed(2)} ${end.y.toFixed(2)}\``
  — SVG arc, sweep-flag fixed `1` (clockwise).

---

## 9. `audio-fx/rotary-body.tsx` — knob drawing

All interaction injected from parent (§10); this component is presentational.

- `px = SIZE_PX[size]`; `cx = cy = px/2`;
  `bodyR = px/2 - 6`; `trackR = px/2 - 3`.
- `unit = valueToUnit(value,min,max,scaling)`;
  `valueDeg = START_DEG + unit·SWEEP`;
  `zeroUnit = bipolar ? valueToUnit(0,min,max,scaling) : null`.

**Ticks:** `tickCount = 27` (**every 10°**, since 270/27 = 10). For `i = 0..27`:
`deg = START_DEG + (i/27)·SWEEP`; `major = i % 5 === 0`;
`inner = trackR - (major ? 5 : 2.5)`;
`p1 = polar(cx,cy,inner,deg)`, `p2 = polar(cx,cy,trackR,deg)`;
`isZero = zeroUnit !== null && |deg - (START_DEG + zeroUnit·SWEEP)| < 1`.
Each `<line>`: `stroke = isZero ? "rgba(230,230,236,0.85)" : major ? "rgba(255,255,255,0.28)" : "rgba(255,255,255,0.13)"`,
`strokeWidth = major ? 1.4 : 1`.

**Arc:** `arcFrom = bipolar ? START_DEG + (zeroUnit ?? 0)·SWEEP : START_DEG`;
`showArc = bipolar ? |value| > 1e-9 : unit > 0.001`;
`pointer = polar(cx, cy, bodyR - 5, valueDeg)`.

**Container `<div>`:** `role="slider"`, `tabIndex={disabled ? -1 : 0}`,
`aria-valuemin/max/now`, `aria-disabled`,
`relative select-none touch-none outline-none focus-visible:ring-1
 focus-visible:ring-[#A78BFA]/60 rounded-full` plus
`disabled ? "opacity-35 pointer-events-none" : "cursor-ns-resize"`;
`style={{ width: px, height: px }}`. Handlers: `onPointerDown`, `onWheel`,
`onKeyDown`, `onDoubleClick`, `onContextMenu`.

**SVG** (`width=px height=px`, `absolute inset-0`), draw order:

1. `<defs>` radial gradient `id="rot-body-${px}"`, `cx="38%" cy="34%" r="75%"`;
   stops `0% #33343B`, `55% #232329`, `100% #141419`.
2. **Track:** `arcPath(cx,cy,trackR,START_DEG,END_DEG)`, `fill=none`,
   `stroke="rgba(255,255,255,0.08)"`, `strokeWidth=2.4`, `strokeLinecap="round"`.
3. **Value arc** (if `showArc`): `arcPath(cx,cy,trackR,arcFrom,valueDeg)`,
   `stroke="#A78BFA"`, `strokeWidth=2.4`, `strokeLinecap="round"`.
4. **Ticks** (lines above).
5. **Recessed body:** `<circle r={bodyR} fill="url(#rot-body-${px})" stroke="rgba(255,255,255,0.10)" strokeWidth=1 />`.
6. **Inner ring:** `<circle r={bodyR-3.5} fill="none" stroke="rgba(0,0,0,0.55)" strokeWidth=1.4 />`.
7. **Pointer:** `<line x1=cx y1=cy x2=pointer.x y2=pointer.y stroke="#E9E9EE" strokeWidth=2.1 strokeLinecap="round" />`.
8. **Center hub:** `<circle r=2.1 fill="#0C0C0F" stroke="rgba(255,255,255,0.22)" strokeWidth=0.8 />`.
9. **Animated indicator** (if `animated`): `<div class="absolute rounded-full bg-[#34D399]"
   style={{ width:5, height:5, top:1, right:1, boxShadow:"0 0 0 2px rgba(52,211,153,0.25)" }}
   title="Automated (evaluated at playhead)" />` → green **5×5px** dot,
   top/right 1px, 2px halo `rgba(52,211,153,0.25)`.

---

## 10. `audio-fx/rotary-control.tsx` — knob interaction (drag math)

### 10.1 Props & defaults

| prop | default |
|---|---|
| `label`, `value`, `defaultValue`, `min`, `max`, `onChange` | required |
| `step` | `(max - min) / 100` |
| `unit` | `undefined` |
| `scaling` | `"linear"` |
| `bipolar` | `false` |
| `size` | `"regular"` (68px) |
| `disabled`, `animated` | `undefined` |
| `onGestureBegin`, `onGestureEnd`, `onReset`, `formatValue` | optional callbacks |

Derived: `range = max - min`; `safeStep = step > 0 ? step : range/100`;
`fineStep = safeStep / 10`.
`dragRef = { startY, startValue, pid }`; `wheelTimer` ref; `menu` state `{x,y}`.

**`quantize(v)`** (critical): `clamped = clamp(v, min, max)`; if `safeStep > 0`,
`steps = Math.round(clamped / safeStep)`, return `clamp(steps * safeStep, min, max)`;
else `clamped`. **Note it snaps to absolute `safeStep` multiples from zero, not
from `min`** — with e.g. min=20, step=1 it still lands on integers; with a
step that doesn't divide `min` the grid is offset.

### 10.2 Pointer drag (vertical)

`handlePointerDown(e)`:

1. If `disabled` return. `e.preventDefault()`, `e.stopPropagation()`.
2. `(e.target as HTMLElement).setPointerCapture?.(e.pointerId)`.
3. `dragRef = { startY: e.clientY, startValue: value, pid: e.pointerId }`.
4. `onGestureBegin?.()`.
5. Register **window** listeners with capture `true`: `pointermove`, `pointerup`,
   `pointercancel`.

`onMove(me)`: `if (!drag) return`;
`pixels = drag.startY - me.clientY` (**upward drag = positive**);
`pxRange = range / 150` (**full range over 150px of vertical travel**);
`scale = me.shiftKey ? 0.12 : 1` (**Shift = 12% fine control**);
`onChange(quantize(drag.startValue + pixels * pxRange * scale))`.

`onUp()`: remove all three window listeners, `dragRef = null`, `onGestureEnd?.()`.

### 10.3 Wheel

`handleWheel(e)`: if disabled return; `preventDefault`, `stopPropagation`,
`onGestureBegin?.()`; `direction = e.deltaY < 0 ? 1 : -1`;
`increment = e.shiftKey ? fineStep : e.ctrlKey ? safeStep*10 : safeStep`;
`onChange(quantize(value + direction*increment))`;
reset a **150ms** debounce timer that calls `onGestureEnd?.()` on settle.
(Shift wins over Ctrl.)

### 10.4 Keyboard (`role="slider"`, focusable `tabIndex=0`)

`big = e.shiftKey ? 10 : 1`:

| key | next value |
|---|---|
| `ArrowUp` / `ArrowRight` | `value + safeStep*big` |
| `ArrowDown` / `ArrowLeft` | `value - safeStep*big` |
| `PageUp` | `value + safeStep*10` |
| `PageDown` | `value - safeStep*10` |
| `Home` | `min` |
| `End` | `max` |
| `0` (only when `bipolar`) | `0` |

If a key matched: `preventDefault`, `stopPropagation`, `onGestureBegin?.()`,
`onChange(quantize(next))`, `onGestureEnd?.()` (synchronous batch).

### 10.5 Reset, double-click, context menu

- `resetToDefault()`: `onReset ? onReset() : onChange(quantize(defaultValue))`.
- `handleDoubleClick()`: if disabled return; begin → reset → end.
- `handleContextMenu(e)`: if disabled return; `preventDefault`, `stopPropagation`,
  `setMenu({ x: e.clientX, y: e.clientY })`.
- Menu closes on window `pointerdown` (capture) or window `blur`; menu's own
  `onPointerDown` stops propagation.

### 10.6 Layout & readout

Outer `<div class="flex flex-col items-center gap-0.5 select-none" style={{ width: Math.max(px + 14, 72) }}>`
→ gap **2px**; width = `max(diameter+14, 72)`.

- `<RotaryBody …>` (all handlers wired).
- `<ParameterValueDisplay value min max unit disabled onCommit={(v) => { begin; onChange(quantize(v)); end; }} onReset={resetToDefault} format={formatValue} />`.
- Label `<span class="text-[9px] font-medium text-[#A9ACB9] text-center leading-tight max-w-[88px] truncate" title={label}>{label}</span>`
  → font **9px**, color `#A9ACB9`, max width **88px**.

**Context menu:** `fixed z-50 min-w-[168px] rounded-md border border-[#292C37]
bg-[#1B1E28] shadow-2xl py-1 text-[10.5px]`; position
`left = min(menu.x, innerWidth - 180)`, `top = min(menu.y, innerHeight - 170)`.
Each button `block w-full text-left px-2.5 py-1 hover:bg-[#A78BFA]/15 text-foreground/90`
→ px **10px**, py **4px**, font **10.5px**. Exact items:

1. `Reset to {defaultFormatValue(defaultValue, unit)}` → close + `handleDoubleClick()`.
2. `Set to minimum ({defaultFormatValue(min, unit)})` → close + begin + `onChange(quantize(min))` + end.
3. `Set to maximum ({defaultFormatValue(max, unit)})` → close + begin + `onChange(quantize(max))` + end.
4. `Copy value` → close + `navigator.clipboard?.writeText(String(value)).catch(()=>{})`.
5. `Paste value` → close + `navigator.clipboard?.readText().then(t => { parsed = Number.parseFloat(t); if finite → begin + onChange(quantize(parsed)) + end }).catch(()=>{})`.

---

## 11. `audio-fx/parameter-value-display.tsx` — rotary readout

- `defaultFormatValue` duplicated here identically to `rotary-scale.ts` (§8).
- `ParameterValueDisplay({ value, min, max, unit, disabled, onCommit, onReset, format })`.
- `editing`, `text` state; `useEffect` focuses + selects the input when editing.
- **`commit()`:** `setEditing(false)`;
  `parsed = Number.parseFloat(text.replace(/[^\d.+-]/g, ""))` — strips every
  char except digits, dot, `+`, `-`; if finite → `onCommit(clamp(parsed, min, max))`.
- **Editing input:** `w-16 bg-[#0B0B0E] border border-[#A78BFA]/50 rounded px-1 py-0.5
  text-[10px] font-mono text-center text-[#C4B5FD] focus:outline-none`
  + `fontVariantNumeric: tabular-nums` → width **64px**, px **4px**, py **2px**,
  font **10px** mono, bg `#0B0B0E`, border `rgba(167,139,250,0.5)`, text `#C4B5FD`.
  `onBlur={commit}`; `onKeyDown`: `Enter` → commit, `Escape` → `setEditing(false)` (cancel).
- **Display button:** `px-1 py-0.5 rounded text-[11px] font-mono text-[#EDEEF3]
  hover:text-white hover:bg-white/5 border border-transparent min-w-[52px] text-center`
  + tabular-nums → min width **52px**, px **4px**, py **2px**, font **11px** mono.
  `title="Click to type an exact value · double-click to reset"`.
  `onClick`: `setText(value.toFixed(2)); setEditing(true)` (starts from exactly 2 decimals).
  `onDoubleClick`: `e.stopPropagation(); onReset()`.
  Content: `format ? format(value) : defaultFormatValue(value, unit)`.

---

## 12. `audio-fx/rotary-scaling.ts` — parameter → knob mapping

- `scalingForControl(ctrl)`:
  - `unit.toLowerCase() === "hz"` → `"log"`.
  - key lowercase `endsWith("hz")` or `includes("freq")` or `includes("cutoff")`
    or `includes("crossover")` → `"log"`.
  - else → `"linear"`.
- `isBipolarControl(ctrl)`:
  - key lowercase includes `gain`, `pan`, `boost`, `cut`, equals `balance`, or
    includes `offset` → `true`.
  - label lowercase includes `gain`, `pan`, or `boost` → `true`.
  - else `def = ctrl.default`; return `ctrl.min !== undefined && ctrl.max !== undefined && def === 0 && ctrl.min < 0 && ctrl.max > 0`.

---

## 13. `audio-fx/tokens.ts` — FX design tokens (exact values)

```
surface: card #151720, cardElevated #1B1E28, graph #0D0E14,
         input #1B1E28, meterBg #14151D
border:  card rgba(231,232,239,0.07), secondary rgba(231,232,239,0.045),
         field rgba(231,232,239,0.06)
accent:  primary #A78BFA, bright #A78BFA, dark #7448D8,
         soft rgba(167,139,250,0.16), softBorder rgba(167,139,250,0.28),
         softBgHover rgba(167,139,250,0.12)
signal:  input rgba(133,138,153,0.70), output rgba(167,139,250,0.95),
         waveform rgba(154,150,184,0.85), reference rgba(184,182,217,0.60),
         warning #E9B45B, neutral #858A99, clipping #F06C72,
         active #55D6A0, measured rgba(110,190,180,0.90),
         dsp rgba(130,180,140,0.90)
eqBands: [#A58CFF, #8FA7D9, #9BAE8B, #B99E77, #A98FAE]
text:    primary #E7E8EF, label #A9ACB9, meta #858A99, value #EDEEF3,
         axis #767B89, group #6F7480, disabled #565B68
space:   cardGap 6, cardPadX 10, graphToParams 8
size:    headerH 38, paramRowH 26, advancedH 28, labelMinW 64,
         toggleW 30, toggleH 18, thumb 12
```

`FX_GRAPH`: `bg #0D0E14`, `grid rgba(231,232,239,0.045)`,
`gridMajor rgba(255,255,255,0.085)`, `label rgba(255,255,255,0.42)`,
`input/signal.input`, `output/signal.output`, `wave/signal.waveform`,
`fill rgba(167,139,250,0.17)`, `model rgba(170,139,255,0.90)`,
`mark/signal.reference`, `measured`, `dsp`, `reference rgba(255,255,255,0.18)`.

`FX_GRAPH_CANVAS_CLASS = "w-full block rounded-[6px] bg-[#0D0E14] ring-1 ring-white/[0.045]"`.

---

## 14. `audio-fx/primitives.tsx` — FX card controls (exact drawing)

### 14.1 `FxBadge` (28×22 identity chip, **not** a toggle)
`flex-none flex items-center justify-center rounded-[5px] text-[10px] font-semibold tracking-wide select-none`;
`width:28, height:22`; bg `muted ? rgba(255,255,255,0.05) : FX.accent.soft`;
border `1px solid (muted ? FX.border.secondary : FX.accent.softBorder)`;
color `muted ? FX.text.disabled : FX.accent.bright`. Text exact **`FX`**.

### 14.2 `FxToggle` (30×18 — the only switch design)
Button `type="button"`, `role="switch"`, `aria-checked={checked}`, `title`, `disabled`;
`onClick(e) { e.stopPropagation(); if (!disabled) onChange(!checked); }`.
Class `relative flex-none rounded-full transition-colors duration-150 disabled:opacity-40`;
style `width:30, height:18`, bg `checked ? #A78BFA : #272A32`.
Thumb span `absolute top-[3px] rounded-full transition-[left] duration-150`,
`width:12, height:12`, `left = checked ? 30-12-3 = 15 : 3`, bg `#F7F5FA`,
`boxShadow: "0 1px 2px rgba(0,0,0,0.4)"`. Transition **150ms**.

### 14.3 `FxParamRow`
`flex items-center gap-1.5 px-1 py-1 rounded-md group/row transition-colors
 hover:bg-[rgba(255,255,255,0.025)]` + `disabled && "opacity-45"`;
`minHeight:26` (gap 6px, px 4px, py 4px). Keyframe slot
`<span class="w-[18px] flex-none flex items-center justify-center">{keyframe}</span>`
(**18px**). Label `<span class="flex-none truncate text-[10px] font-light
 tracking-wide text-[#858A99]" style={{width:64}} title={label}>{label}</span>`.

Geometry contract documented in the file:
`[ParamStopwatch 18px] [label 88px] [slider flex-1] [Input w-12] [unit 26px] [reset hover-reveal]`
— note the comment says label 88px but the actual style uses `FX.size.labelMinW = 64`.

### 14.4 `FxSliderValue` (canonical range content)
- Slider wrapper `<div class="flex-1 min-w-0">` with shared Radix `Slider`
  `value=[value] min max step disabled`,
  `onValueChange={([v]) => !disabled && onChange(v)}`,
  `onPointerDown={() => onGestureBegin?.()}`,
  `onValueCommit={() => onGestureEnd?.()}`, `className="h-0.5"` (**2px** track).
- `<Input type="number" value={Math.round(value*100)/100} min max step disabled
  onFocus={onGestureBegin} onBlur={onGestureEnd}
  onChange={(e)=>{ v=parseFloat(e.target.value); if(!NaN) onChange(v) }} />`
  class `w-14 h-6 px-1.5 text-[11px] text-center bg-[#202027]
  border border-[#34343E] rounded-md shrink-0 focus:outline-none
  focus:border-[rgba(167,139,250,0.55)]` → **56×24px**, px **6px**, font **11px**.
- Unit `<span class="flex-none text-[9px] text-[#858A99] overflow-hidden
  whitespace-nowrap" style={{width:26}}>{unit ?? ""}</span>` → **26px** wide, font **9px**.
- Reset button: `title="Reset to default"`,
  `disabled={disabled || resetValue === undefined}`,
  `onClick(e){ e.stopPropagation(); if(!disabled && resetValue!==undefined) onChange(resetValue) }`,
  class `opacity-0 group-hover/row:opacity-100 transition-opacity text-[#858A99]
  hover:text-white shrink-0`; icon `<RotateCcw class="w-2 h-2" />` → **8×8px**.

### 14.5 `SegmentedControl` (Mono / Stereo — 24px)
Container `flex rounded-[5px] overflow-hidden`, `height:24`,
`border: 1px solid FX.border.secondary`. Each button `flex-1 text-[10px] font-medium
transition-colors disabled:opacity-40`, `onClick={() => !disabled && onChange(opt.value)}`;
style bg `active ? FX.accent.softBgHover : "transparent"`,
color `active ? FX.accent.bright : FX.text.meta`,
boxShadow `active ? \`inset 0 0 0 1px ${FX.accent.softBorder}\` : "none"`.
Label = `opt.label`.

### 14.6 `PresetField` (28px select + clear)
Container `group/preset flex items-center rounded-[5px] px-0.5 hover:bg-white/[0.025]`,
`height:28` (px **2px**). Label span `flex-none text-[11px] pr-2`,
`minWidth:64`, `color:FX.text.label`, text exact **`Preset`** (pr **8px**).
`<select value={appliedId} disabled title={appliedName ? \`Applied: ${appliedName}\` : "Choose a starting point"}
  onChange={(e)=>{ p = presets.find(x=>x.id===e.target.value); if(p) onApply(p.id) }}>`
class `flex-1 min-w-0 text-[11px] rounded-[5px] px-1.5 outline-none cursor-pointer disabled:opacity-40`,
style `height:24, background:FX.surface.input, border:1px solid FX.border.field, color:FX.text.value`.
Options: `<option value="">Default</option>` + `presets.map(p => <option value={p.id}>{p.name}</option>)`.
Clear button (only when `appliedId`): `title="Clear applied preset (keeps current values)"`,
`onClick={onClear}`, class `flex-none w-5 h-5 ml-0.5 flex items-center justify-center
rounded text-[11px] opacity-0 group-hover/preset:opacity-100 transition-opacity`
(20×20px, ml 2px), color `FX.text.meta`, content exact **`×`**.

### 14.7 `AdvancedRow` (28px disclosure)
Wrapper `borderTop: 1px solid FX.border.secondary`, `marginTop: 2`.
Button `onClick={onToggle}`, class `w-full flex items-center gap-1 select-none
hover:text-white/80 transition-colors`, style `height:28, fontSize:11, color:"#8C8993"`;
icon `<ChevronDown class="w-2.5 h-2.5" />` when open else `<ChevronRight class="w-2.5 h-2.5" />`
(**10×10px**); label `<span>{label}</span>`. If open, children in
`<div class="space-y-[3px]">` (vertical gaps **3px**).

### 14.8 `GroupLabel`
`<div class="uppercase select-none" style={{ fontSize:10, letterSpacing:"0.08em", color:FX.text.group, paddingTop:4, paddingBottom:2 }}>`.

### 14.9 `FxMoreMenu` (Copy / Remove)
Trigger button `title="Effect actions"`, `onClick(e){ e.stopPropagation(); setOpen(o=>!o) }`,
class `w-5 h-5 flex items-center justify-center rounded transition-colors
text-white/30 hover:text-white/70 hover:bg-white/[0.06]` (**20×20px**);
icon `<MoreVertical class="w-3.5 h-3.5" />` (**14×14px**).
`useEffect` adds document `mousedown` listener: if `!ref.current.contains(e.target)` → close.
Menu `absolute right-0 top-full mt-1 z-50 min-w-[120px] rounded-[6px] py-1 overflow-hidden`
(mt **4px**), style bg `FX.surface.cardElevated`, border `1px solid FX.border.card`,
boxShadow `"0 6px 20px rgba(0,0,0,0.55)"`. Buttons `w-full text-left px-2.5 py-1.5
text-[11px] hover:bg-white/[0.05]` (px **10px**, py **6px**):
- `Copy Effect` — color `FX.text.label` (only if `onCopy`).
- `Remove Effect` — color `FX.signal.warning` (only if `onRemove`).

### 14.10 `EffectHeader` (38px, identical for every effect)
Container `flex items-center gap-2 flex-none`, style `height:38, padding:"0 2px"` (gap 8px).

- Collapse button `w-4 h-4` (**16×16**) `flex items-center justify-center rounded
  text-white/40 hover:text-white/80 hover:bg-white/[0.06] transition-colors`,
  `title={collapsed ? "Expand effect" : "Collapse effect"}`; icon
  `<ChevronRight class="w-3 h-3" />` when collapsed else `<ChevronDown class="w-3 h-3" />`
  (**12×12px**).
- `<FxBadge muted={muted} />`.
- Name span `flex-1 min-w-0 truncate`, style `fontSize:13, fontWeight:500,
  color: muted ? FX.text.disabled : FX.text.primary`, `title={name}`.
- `Bypass` span `flex-none text-[10px] select-none`,
  color `muted ? FX.text.disabled : FX.signal.neutral` — exact string **`Bypass`**.
- `<FxToggle checked={muted} onChange={onToggleMuted}
  title={muted ? "Enable effect" : "Bypass effect"} />`.
- Reset button `w-5 h-5` (**20×20**) `title="Reset all parameters"`, `onClick={onReset}`;
  inline `<svg width=12 height=12 viewBox="0 0 24 24" fill="none" stroke="currentColor"
  strokeWidth=2 strokeLinecap="round" strokeLinejoin="round">` with paths:
  `M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8` and `M3 3v5h5`.
- `<FxMoreMenu onCopy onRemove />`.

---

## 15. `audio-fx/fx-param-row.tsx` — parameter row renderer

`FxCardPresentation = "sliders" | "rotary"`.

Props: `ctrl` (`AudioEffectControl`), `params`, `disabled`, `presentation`,
`rotarySize? = "compact"`, `kf`, `automation? = true`, `onParamChange`,
`onGestureBegin?`, `onGestureEnd?`.

Resolution:
- `value = params[ctrl.key] ?? ctrl.default`.
- `animatable = automation && ctrl.type === "range" && isControlAnimatable(ctrl)`.
- `animated = animatable ? kf.isAnimated(ctrl.key) : false`.
- `shownValue = animated ? kf.displayValue(ctrl.key, typeof value === "number" || typeof value === "string" ? value : ctrl.default) : value`.
- `keyframe = animatable ? <ParamStopwatch atPlayhead={!!kf.keyframeAtPlayhead(ctrl.key)} animated={animated} disabled={disabled} onAdd={() => kf.addAtPlayhead(ctrl.key, typeof value === "number"||"string" ? value : ctrl.default)} onRemove={() => kf.removeAtPlayhead(ctrl.key)} /> : null`.

**`ctrl.type === "range"`:** `numericValue = typeof shownValue === "number" ? shownValue : Number(shownValue)||0`; `min = ctrl.min ?? 0`; `max = ctrl.max ?? 100`.
- **rotary:** `<div class="relative flex flex-col items-center w-[68px]" key={ctrl.key}>` (68px);
  stopwatch wrapper `<div class="absolute left-0 top-0.5 z-10">{keyframe}</div>`
  (top **2px**); `ProfessionalRotaryControl` with
  `defaultValue = typeof ctrl.default === "number" ? ctrl.default : 0`,
  `step = ctrl.step ?? (max-min)/100`, `unit`, `scaling=scalingForControl(ctrl)`,
  `bipolar=isBipolarControl(ctrl)`, `size=rotarySize`, `disabled`, `animated`,
  `onChange=(v)=>onParamChange(ctrl.key,v)`, gesture hooks,
  `onReset={() => onParamChange(ctrl.key, typeof ctrl.default === "number" ? ctrl.default : 0)}`.
- **sliders:** `FxParamRow > FxSliderValue` with `step = ctrl.step ?? 1`,
  `resetValue = typeof ctrl.default === "number" ? ctrl.default : undefined`.

**`ctrl.type === "toggle"`:** `FxParamRow > <span class="flex-1" /> + <FxToggle checked={!!shownValue} title={ctrl.label} … />`.

**`ctrl.type === "select" && ctrl.options`:** `FxParamRow > <select value={String(shownValue)} onChange={(e)=>onParamChange(ctrl.key, e.target.value)}>`
class `flex-1 min-w-0 text-[11px] rounded-[5px] px-1.5 outline-none cursor-pointer disabled:opacity-40`,
style `height:24, background:FX.surface.input, border:1px solid FX.border.field, color:FX.text.value`;
options `ctrl.options.map(o => <option value={o.value}>{o.label}</option>)`.

**Fallback:** `FxParamRow disabled` with `<span class="flex-1" style={{color:FX.text.meta,fontSize:11}}>{String(shownValue)}</span>`.

`automation = false` hides the stopwatch entirely (range FX lanes are not honored
by the engine, so no fake record button).

---

## 16. `recordly/ui/controls.tsx` — screen-recording form primitives

`"use client"`. Composes Radix `Select`/`Slider`/`Switch`.

### 16.1 Shared
- `AdvancedContext = createContext(false)`; `AdvancedProvider`; `useAdvanced()`.
- `AdvancedGate` renders children only while advanced is on.
- `GroupLabel`: `<span class="text-[13px] font-medium text-foreground">` → font **13px**.
- `Section`: `<section class="flex flex-col gap-3">` (gap **12px**); header
  `flex items-center justify-between gap-3`; optional `<Switch checked={Boolean(active)}
  onCheckedChange={onToggleActive} aria-label={\`${title} enabled\`} className="scale-90" />`
  (scaled 0.9); children `flex flex-col gap-3`. `defaultOpen` prop is kept for
  compatibility but **ignored — groups are always expanded**.
- `formatSliderValue(value, unit)`: `rounded = Number(value.toFixed(2))`;
  return `unit ? \`${rounded}${unit}\` : String(rounded)` — **no space before unit**
  (contrast with FX `defaultFormatValue`, which inserts one).

### 16.2 `SliderRow`
Props `label, value, min, max, step?=1, unit?="", disabled?, onChange, onCommit?`.
- Local `local` state synced from `value` via `useEffect(() => setLocal(value), [value])`.
- Container `flex flex-col gap-2` (gap **8px**) + `disabled && "opacity-50"`.
- Header `flex items-center justify-between gap-2`:
  label `text-xs text-muted-foreground` (**12px**); value `text-xs tabular-nums
  text-foreground/80` → `formatSliderValue(local, unit)`.
- `<Slider value=[local] min max step disabled
  onValueChange={([next])=>{ setLocal(next); onChange(next) }}
  onValueCommit={([next])=>{ setLocal(next); onChange(next); onCommit?.() }} />`
  — uses the **default Radix** slider styling (no `h-0.5` override here):
  2px track / 7px thumb from §3.1. `onChange` fires both during drag and on commit.

### 16.3 `ToggleRow`
`flex items-center justify-between gap-2` + disabled opacity-50; label `text-xs`;
`<Switch checked={value} disabled onCheckedChange={onChange} aria-label={label} className="scale-90" />`.

### 16.4 `OptionRow` (finite/discrete)
`flex items-center justify-between gap-2` + disabled opacity-50; label `shrink-0 text-xs text-muted-foreground`;
`<Select value={value} disabled onValueChange={onChange}>` with
`<SelectTrigger aria-label={label} className="h-7 w-[144px] border-transparent bg-foreground/[0.06] px-2 text-xs">`
→ height **28px**, width **144px**, px **8px**, font **12px**; `<SelectValue />`;
`<SelectContent>` mapping `options.map(o => <SelectItem key={o.value} value={o.value} className="text-xs">{o.label}</SelectItem>)`.
Source comment says Radix Select cannot carry an empty string value and options
are keyed by index, but the code actually uses `option.value` directly (stale comment).

### 16.5 `ColorRow`
`flex items-center justify-between gap-2` + disabled opacity-50; label `text-xs`;
`<input type="color" value={/^#[0-9a-fA-F]{6}$/.test(value) ? value : "#ffffff"}
  disabled onChange={(event)=>onChange(event.target.value.toUpperCase())}
  className="h-6 w-10 cursor-pointer rounded border border-border/60 bg-transparent p-0.5"
  aria-label={label} />` → **24×40px**, padding **2px**, radius 4px; invalid
values fall back to `#ffffff`; onChange uppercases the hex.

### 16.6 `TextRow`
`flex items-center justify-between gap-2` + disabled opacity-50; label
`shrink-0 text-xs`; `<input type="text" value disabled placeholder
  onChange={(event)=>onChange(event.target.value)}
  className="min-w-0 flex-1 rounded-md border border-transparent bg-foreground/[0.06]
  px-2 py-1 text-xs outline-none focus:border-primary/60" aria-label={label} />`
→ px **8px**, py **4px**, font **12px**, radius 6px, focus border primary/60.

### 16.7 `ActionButton`
`<button type="button" disabled onClick className="h-7 rounded-md px-2.5 text-xs
  font-medium transition-colors disabled:pointer-events-none disabled:opacity-40
  {default|ghost}">` → height **28px**, px **10px**, font **12px**;
- default: `bg-foreground/[0.08] text-foreground hover:bg-foreground/[0.14]`
- ghost: `text-muted-foreground hover:bg-foreground/[0.06] hover:text-foreground`
- `variant? = "default"`.

### 16.8 `EmptyHint`
`<p class="rounded-lg bg-foreground/[0.03] px-2.5 py-4 text-center text-xs
  text-muted-foreground">` → radius **8px**, px **10px**, py **16px**, font **12px**.

---

## 17. GPUI recreation — pointer/drag math cheat sheet

1. **Radix slider (panel rows, StudioSlider, FxSliderValue, recordly SliderRow):**
   value = `min + clamp((pointer−trackLeft)/trackWidth,0,1)·(max−min)` snapped to
   `step` (nearest). Emit continuously while dragging, once on release. Track 2px
   (or 3px for Studio), thumb 7px (or 9px Studio). No project-side custom math.
2. **NumericField scrub:** horizontal only. Primary-button down records
   `startX`,`startVal`; ignore until `|dx| ≥ 3px`; then capture pointer, blur,
   snap `round((startVal + dx·step·(Shift?0.1:Alt?10:1))/step)·step` and clamp to
   [min,max]. Click (<3px) keeps normal text editing; focus selects all; Enter
   commits, Escape cancels.
3. **Rotary drag:** vertical only. Up = increase.
   `value = quantize(startValue + (startY − clientY) · (range/150) · (Shift?0.12:1))`.
   Full range per **150px**. Capture pointer; listen on window with capture;
   release ends the undo batch. `quantize(v)=clamp(round(clamp(v,min,max)/step)·step,min,max)`.
4. **Rotary wheel:** `direction = deltaY<0 ? +1 : −1`;
   `delta = Shift ? step/10 : Ctrl ? step·10 : step`; debounce gesture-end 150ms.
5. **Rotary keys:** arrows ±step (×10 with Shift), PageUp/Down ±10·step,
   Home/End = min/max, `0` = zero when bipolar; begin/end batch around each key.
6. **Diamond stopwatch:** filled ⇔ KF within `kfEpsilon(fps)=max(8, 1000/fps/2)` ms
   of playhead. Single click is **debounced 220ms** then toggles add/remove;
   a second click cancels the timer; double-click removes. Stop propagation on
   both click and double-click (don't trigger ancestor fullscreen).
7. **Rotary geometry:** knob diameters 52/68/88; arc from −135° to +135° (270°
   sweep), 0° = up, clockwise-positive; `polar(r,deg) = (cx + r·cos((deg−90)π/180), cy + r·sin((deg−90)π/180))`;
   27 ticks (10°), majors every 5th (i%5==0), pointer radius `bodyR−5` where
   `bodyR = px/2−6`, track radius `px/2−3`.
8. **Keyframe writes are always batched** `beginKeyframeEdit → mutate → endKeyframeEdit(label)`
   in a `finally`; each interaction is one undo entry. Commit clamps to property
   min/max; auto-keyframe adds a KF at `max(0, round(localPlayhead))` when animated.

---

## 18. Verification / honesty note

This is a source-inventory research document describing **what the React code
does**, not a claim that any GPUI control has been implemented or tested.
All values above were read directly from the listed source files; delegated
components were read to resolve facades. No build, test, or runtime verification
was performed for this report.
