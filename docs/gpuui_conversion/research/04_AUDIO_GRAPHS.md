# 04 — AUDIO GRAPHS: representation, math and interaction (research report)

**Scope.** Exhaustive read of the 12 requested files under
`apps/editor-ui/src/`, plus the four directly-referenced dependency files needed to
answer "how is data fed / what is the cadence / what maps to what":

- Requested: `features/editor/panels/components/audio-effect-graph.tsx` (1748 lines on disk; the brief said 1582 — the file has since grown), `audio-effect-graph-calc.ts`, `audio-fx/eq-response-curve.tsx`, `audio-fx/eq-curves.ts`, `audio-fx/audio-parameter-graph.tsx`, `audio-fx/audio-parameter-meter.tsx`, `audio-graphs/part_01.tsx`, `audio-graphs/part_02.tsx`, `panels/audio-scope.tsx`, `panels/audio-graph-panel.tsx`, `panels/audio-graph-mount.tsx`.
- Dependencies read for provenance/routing: `audio-analysis-engine.ts`, `components/effect-visualization.ts`, `components/audio-fx/tokens.ts`, `bridge/native-audio-transport.ts`.

---

## 1. Headline findings (read these first)

1. **Everything is `<canvas>` 2D.** There is **no SVG and no WebGL** in any of the 11 graph components. One visualization (`ChannelMatrixGraph`) is not a plot at all — it is a 2×2 HTML `<div>` grid. The only SVG elements in the wider panel are `lucide-react` icons (`GripVertical`, `Activity`, `X`) in the window chrome, not in the graphs.
2. **Two distinct data authorities**, deliberately separated:
   - **MEASURED** — the native tap (`AudioAnalysisEngine` ← `octavius_audio_session_tap`) drives "live" graphs. The tap is a **post-rack MIX**: `dryWave`, `drySpec`, `dryPeakDb`, `dryRmsDb`, `dryWetLevelDeltaDb` are **always `null`** and never faked.
   - **MODEL / native-probe** — parameter-derived curves. `useNativeCurve()` calls `nativeAudioTransport.effectCurve(...)` (`octavius_audio_effect_curve`); the **native engine owns all DSP math**, the canvas receives only `[x,y]` points. The exception is `EqResponseCurve`/`eq-curves.ts`, which computes RBJ biquad curves **in JS** (mirrors of the native cookbook) because it is the interactive EQ editor surface.
3. **One rAF loop for the whole app.** `AudioAnalysisEngine` owns the sole `requestAnimationFrame` loop and the sole tap. Native tap cadence is **20 Hz** (`TAP_INTERVAL_MS = 50`); the rAF ticks faster but only fetches every 50 ms, with `pendingTap` guarding overlap and a 1000 ms timeout. `RoomResponseRadar` is the **only** graph with its **own** `requestAnimationFrame` loop (frame-rate-smoothed polygon).
4. **Height is per-graph and fixed** (72 / 84 / 90 / 92 / 104 / 120 / 132 / 150 / 156 / 312 px). Width is always `100%` of the parent. There is **no generic graph padding wrapper**; insets are `PAD_X = 6px`, `PAD_Y = 3px` applied inside the canvas draws.
5. **Interactive dragging exists in exactly one place**: `EqResponseCurve` (band handles, pointer capture, 14 px hit radius). The EQ nodes drawn in `EqCurveGraphV2` **look draggable but have no pointer handlers** — they are purely decorative handles. No keyframe graph, no keyframe node dragging, and no hover tooltips/crosshair readouts exist in any of these files.
6. **All fonts in canvases** are `9px ui-monospace, monospace` (a few `8px` and one `7px`), except the waveform-panel HTML text. Axis label strings are hard-coded: `"20" "100" "1k" "10k" "20k"`.

---

## 2. File-by-file inventory

| File | Role | Rep | Data source | rAF |
|---|---|---|---|---|
| `audio-effect-graph.tsx` | 16 effect renderers + router | canvas | tap + `effectCurve` + `sessionClipPreview` | engine (own loops only for radar) |
| `audio-effect-graph-calc.ts` | Reshape native DTOs; dB→color LUT | — | native preview arrays | — |
| `audio-fx/eq-response-curve.tsx` | Interactive EQ editor curve + draggable nodes | canvas | JS biquad math | none (resize/deps repaint) |
| `audio-fx/eq-curves.ts` | RBJ biquad math, GEQ tables, compressor transfer | — | pure functions | — |
| `audio-fx/audio-parameter-graph.tsx` | Thin wrapper / null-gate for the router | DOM | — | — |
| `audio-fx/audio-parameter-meter.tsx` | 24-segment presentational bar | DOM | props | — |
| `audio-graphs/part_01.tsx` | `useTapSubscription`, vectorscope, phase scope | canvas | tap | engine |
| `audio-graphs/part_02.tsx` | 6-axis room-response radar | canvas | params | **own rAF** |
| `panels/audio-scope.tsx` | Observational waveform/spectrum probe | canvas | tap | engine |
| `panels/audio-graph-panel.tsx` | Draggable floating window + peak readouts | DOM+canvas | tap | engine |
| `panels/audio-graph-mount.tsx` | Mounts panel + health notice | DOM | — | — |

---

## 3. How graph data is fed from the audio engine

### 3.1 The tap pipeline (MEASURED)

```
Rust AudioSession::tap / octavius_audio_session_tap
        │  NativeSessionTap { left[], right[], spectrumDb[], peakDb, rmsDb,
        │                     leftPeakDb, rightPeakDb, leftRmsDb, rightRmsDb,
        │                     correlation, stereoWidth, sampleRate, playing, hasSignal }
        ▼
AudioAnalysisEngine.frameFromTap()  → AudioAnalysisFrame
        ▼
one rAF tick → emitFrame() → every subscriber of every clipId
        ▼
useFrameSubscription / useTapSubscription / AudioScope / MeterGraph / SpectrogramGraph
```

**`AudioAnalysisFrame` exact fields** (all persistent `Float32Array`s — draw synchronously in the listener):
`dryWave`, `wetWave`, `drySpec`, `wetSpec`, `spectrumBinHz`, `dryPeakDb`, `wetPeakDb`, `dryRmsDb`, `wetRmsDb`, `dryWetLevelDeltaDb`, `dryLWave`, `dryRWave`, `wetLWave`, `wetRWave`, `dryLRmsDb`, `dryRRmsDb`, `wetLRmsDb`, `wetRRmsDb`, `correlation`, `stereoWidth`, `wetLPeakDb`, `wetRPeakDb`, `playing`, `sampleRate`, `minDb`, `maxDb`, `hasSignal`.

`frameFromTap()` mapping rules:
- `[min,max]` columns from `tap.left`/`tap.right` are interleaved into `wetLWave`/`wetRWave` by `columnsToWave()` (`out[i*2]=min, out[i*2+1]=max`).
- `wetWave = wetL ?? wetR` (mono-summed envelope, misnamed — it is min/max pairs, not sample values).
- `wetSpec = Float32Array.from(tap.spectrumDb, db => Number.isFinite(db) ? db : -100)`.
- `minDb = -100`, `maxDb = 0` on live frames; `emptyFrame()` uses `minDb = -100`, `maxDb = -30`.
- `wetPeakDb = tap.peakDb`, `wetRmsDb = tap.rmsDb`, `wetLPeakDb = tap.leftPeakDb`, `wetRPeakDb = tap.rightPeakDb`, `wetLRmsDb = tap.leftRmsDb`, `wetRRmsDb = tap.rightRmsDb`, `correlation`, `stereoWidth` — all via `finiteOrNull()`.
- All dry fields + `dryWetLevelDeltaDb` are hard-coded `null`.

### 3.2 Cadence constants (exact)

| Constant | Value | Meaning |
|---|---|---|
| `TAP_INTERVAL_MS` | `50` | Native tap polled at 20 Hz ("smooth on screen and cheap on IPC") |
| `TAP_TIMEOUT_MS` | `1000` | Stalled IPC ⇒ unsupported error + empty frame, never a freeze |
| `TAP_FRAMES` | `2048` | request param |
| `TAP_COLUMNS` | `256` | request param |
| `TAP_FFT` | `1024` | request param |
| drag throttle | `66.6` ms | Per-canvas paint throttle in `useFrameSubscription` while `isEffectDragGestureActive()` — ~15 fps, and **per canvas** (an old global budget starved other graphs) |
| radar smoothing | `k = 0.22` | τ ≈ 0.12 s at 60 Hz, in `RoomResponseRadar`'s own rAF |
| debounce | `150` ms | `StaticWaveformGraph` re-render after last param change |
| unavailable timer | `2000` ms | `useTapSubscription` flips status to `"unavailable"` if no frame arrives |

`subscribe(clipId, cb)` paints immediately with `lastFrame` (no one-frame gap), starts the lone rAF on first subscriber, stops it when the last subscriber leaves. `emitFrame()` fans one frame out to all clip states. Off-shell / no-session / timeout all emit `emptyFrame()` and report a `NativeAudioUnsupportedError` once per code (`no-session`, `tap-timeout`).

### 3.3 Subscription hooks (exact behaviour)

- **`useFrameSubscription(clipId, onFrame, frozen?)`** — 2D context; DPR `Math.max(1, Math.min(2, devicePixelRatio||1))`; `canvas.width = floor(cssW*dpr)`, `height = floor(cssH*dpr)` where `cssW/H = max(1, floor(getBoundingClientRect()))`; `ResizeObserver` (fallback `window.resize`); sets transform before each callback; `frozen` skips all paints (holds last frame).
- **`usePaint(draw, deps)`** — for MODEL graphs that do **not** subscribe to the tap ("the curve IS the data"). Repaints on prop/hash change and on resize; DPR clamped 1–2, `Math.floor` sizing.
- **`useTapSubscription(clipId, draw)`** — same DPR/resize as above, plus `status: "idle"|"live"|"unavailable"` and the 2 s timer.
- **`useNativeCurve(kind, params, xMin, xMax, points=160)`** — `params` are hashed with `fnv1a32(stableStringify(params))` (numbers rounded to 4 dp, keys sorted); effect only re-requests when `[kind, xMin, xMax, points, paramsHash]` change. Returns `[number,number][] | null`; on failure logs `[audio-graph] native curve probe failed for ${kind}:` and returns `null`. Loading/failure draws `"Curve probe unavailable (native engine)"`.
- **`StaticWaveformGraph`** calls `sessionClipPreview(clipId, effect|null, 240)`; `chain:"full"` passes `effect = null` (whole rack), otherwise `{ id: effectId ?? \`wf-${kind}\`, kind, params, enabled: true }`.
- **`AudioScope`** and `usePeakReadout` subscribe directly to the same engine — no `AnalyserNode`, no `AudioContext`, no Web Audio graph anywhere in TypeScript.

### 3.4 Curve probe signatures (`native-audio-transport.ts`)

```ts
effectCurve(kind, params, xMin, xMax, points): Promise<[number,number][] | null>
sessionClipPreview(clipId, effect?, columns?): Promise<NativeClipPreview | null>
```
Probe contract: EQ/filter kinds → x = frequency Hz (log-spaced), y = response dB; dynamics kinds → x = input dB (linear), y = output dB; `audio-saturation` → x = input [-1,1], y = output [-1,1]. Resolves `null` off-shell.

---

## 4. Shared drawing primitives (`audio-effect-graph.tsx`)

### 4.1 Geometry constants (exact)

```ts
FMIN = 20;  FMAX = 20000;  PAD_X = 6;  PAD_Y = 3;
freqToCurveX(f,w) = PAD_X + (ln(max(20,f)/20) / ln(1000)) * (w - 2*PAD_X)
freqAtX(x,w)      = 20 * (1000)^(x/w)          // note: x is INNER width (w - 2*PAD_X)
xAtFreq(hz,w)     = clamp(ln(max(20,hz)/20)/ln(1000) * w, 0, w)
```
`PAD_X/PAD_Y` keep curves off the hairline border and rounded corners; **grid and axis labels stay full-bleed**. `freqToCurveX` uses natural log with `ln(1000)` (three decades) — mathematically identical to the log10 form in `EqResponseCurve`.

### 4.2 `drawGrid(ctx,w,h,xFrac,yFrac,xLabels?)`
- `lineWidth = 1`, `font = "9px ui-monospace, monospace"`.
- Verticals: `x = round(f*w)+0.5`, from `(x,0)` to `(x,h)`.
- Horizontals: `y = round(f*h)+0.5`, from `(0,y)` to `(w,y)`.
- x labels: `fillStyle = LABEL_COLOR`, `textAlign="center"`, clamped to `x ∈ [11, w-11]`, drawn at `y = h-2` (so `"20"`/`"20k"` never clip or collide with corner labels).

### 4.3 Label helpers
- `LOG_FREQ_LABELS = [ {20,"20"}, {100,"100"}, {1000,"1k"}, {10000,"10k"}, {20000,"20k"} ]`.
- `labelCorners(w,h,title,sub?)` — `9px`, left title at `(4,10)`; right sub at `(w-4,10)` **only if** `4+titleW+12+subW <= w-4` (otherwise sub is dropped, never squeezed).
- `drawBottomLabels(w,h,left,right?)` — left at `(4,h-12)` in `LABEL_COLOR`; right at `(w-4,h-12)` in `WET_COLOR`; left is skipped on collision.
- `drawEmpty(msg = "Play clip to see live signal")` — fill `BG`, log grid + `[0.25,0.5,0.75]` horizontals, centered message.
- `drawCurveUnavailable()` — centered `"Curve probe unavailable (native engine)"`.
- `cornerTag()` (part_01) — `7px`, title `(5,10)`, tag `(w-5,10)`; `MODEL` → `rgba(197,160,255,0.95)`, `HOLD` → `rgba(133,132,154,0.8)`, else `rgba(168,139,250,0.85)`.
- `idleOrUnavailableNote()` — `8px` centered at `y=h-7`; `HOLD` → `rgba(133,132,154,0.75)`, `TAP UNAVAILABLE` → `rgba(133,132,154,0.95)`.

### 4.4 Signal plotters
- **`plotSpectrum(data,binCount,fftSize,sr,w,h,minDb,maxDb)`** — `dbToY(db)=h-clamp((db-minDb)/(maxDb-minDb),0,1)*h`; `iw=w-12`; for each pixel `px∈[0,iw]`: `f=freqAtX(px,iw)`, `b0=floor(f*fftSize/sr)`, `b1=floor(freqAtX(px+1,iw)*fftSize/sr)`, take **max** dB in `[b0,b1]`. Filled polygon in `WET_FILL`, then contour: `shadowColor="rgba(198,167,255,0.85)"`, `shadowBlur=7`, `strokeStyle="rgba(222,201,255,0.95)"`, `lineWidth=1.4`.
- **`plotWaveform(data,w,top,height,color,lineWidth=1)`** — `mid=top+height/2`, `amp=max(1, height/2-PAD_Y)`, `iw=w-12`, index `floor((px/iw)*(n-1))`, `y=mid-data[i]*amp`; glow `rgba(198,167,255,0.55)` blur `5`.

---

## 5. Every graph: dimensions, axes, grids, math, labels, controls

All graphs sit in an outer `<div className="pb-1">` (**padding-bottom 4px**) unless noted. All canvases use `FX_GRAPH_CANVAS_CLASS` = `"w-full block rounded-[6px] bg-[#0D0E14] ring-1 ring-white/[0.045]"` → `width:100%; display:block; border-radius:6px; background:#0D0E14; box-shadow: 0 0 0 1px rgba(255,255,255,0.045)`.

### 5.1 `SpectrumGraph` — 92 px
- Canvas height `SPEC_HEIGHT = 92`.
- Grid: log-x `LOG_FREQ_LABELS` + y `[0.25,0.5,0.75]`, x labels shown.
- Data: `binCount = frame.wetSpec?.length ?? 1024`, `fftSize = binCount*2`, `sr = frame.sampleRate ?? 48000`, `minDb/maxDb` from frame. No signal ⇒ `drawEmpty()`.
- `plotSpectrum(...)` then `labelCorners("SPECTRUM")`, `drawBottomLabels("MIX", "post-rack")`.
- No controls, no handlers.

### 5.2 `WaveformGraph` — 90 px
- `WAVE_HEIGHT = 90`; grid x `[0.25,0.5,0.75]`, y `[0.5]`.
- `plotWaveform(frame.wetWave, w, 0, h, WET_COLOR, 1.4)`; no signal ⇒ `drawEmpty()`.
- Labels: `"WAVEFORM"`, bottom `"MIX"` / `"post-rack"`. No controls.

### 5.3 `MeterGraph` — 84 px (amplify-gain)
- `METER_HEIGHT = 84`; state `mode: "mono"|"stereo"` default `"stereo"`; three `useRef` holds (`holdRef`, `holdLRef`, `holdRRef`) with peak-hold decay `0.25 dB per frame`.
- Grid: x `[]`, y `[0, 0.25, 0.5, 0.75, 1]`. `MIN_DB = -60`; `frac(db)=clamp((db+60)/60,0,1)`.
- `bar(y,barH,peakDb,rmsDb,label)`: `x0=26`, `x1=w-44`, `bw=x1-x0`. dB marks `[-60,-48,-36,-24,-12,-6,0]` as vertical hairlines; numerals **only** at `0`, `-24`, `-48` (`8px`, at `x0-3`). Background `rgba(255,255,255,0.07)`; RMS fill `rgba(180,148,255,0.55)`; peak sliver `rgba(180,148,255,0.95)` width `max(2, bw*0.006)` at `x0 + bw*max(0,pF-0.006)`; label at `(4, y+barH-2)`; peak text at `x1+4` = `"—"` or `toFixed(1)`.
- Stereo: `wetLPeakDb ?? wetPeakDb`, `wetLRmsDb`, `wetRPeakDb ?? wetPeakDb`, `wetRRmsDb`; `bar(8,22,…,"L")`, `bar(40,22,…,"R")`, corner `"dB · STEREO"`.
- Mono: `wetPeakDb`, `wetRmsDb`; `bar(16,26,…,"MONO")`, corner `"dB · MONO"`.
- If `!hasSignal`, `drawEmpty()` is called **after** the bars (overdraws the message).

**Controls (exact labels & handlers):**
| Label | Handler | Active class | Inactive class |
|---|---|---|---|
| `Mono` | `onClick={() => setMode("mono")}` | `border-[rgba(167,139,250,0.45)] text-[#A78BFA] bg-[rgba(167,139,250,0.12)]` | `border-white/10 text-white/45` |
| `Stereo` | `onClick={() => setMode("stereo")}` | same | same |

Button classes: `px-1.5 py-0.5 text-[8px] rounded border ui-monospace`; wrapper `flex items-center gap-1 pb-1`.

### 5.4 `StaticWaveformGraph` — 72 px
- `STATIC_WAVEFORM_HEIGHT = 72`, `STATIC_WF_COLUMNS = 240`.
- Native `sessionClipPreview` debounced 150 ms; status `"idle"|"rendering"|"ready"|"error"`; messages: `"Native clip preview requires the desktop app."`, `"No native audio session is active for clip preview."`, `"Native clip preview failed: ${raw}"`.
- Draw: BG, grid x `[0.25,0.5,0.75]` y `[0.5]`. `cols = peaks.length/2`, `half=h/2`, `y0=half-max*(half-4)`, `y1=half-min*(half-4)`, `fillRect((c/cols)*w, y0, max(1,w/cols-0.5), max(1,y1-y0))` in `WET_COLOR`.
- Exact values top-right in `MEAS_COLOR`: `metaRef.current.lines.join("  ·  ")` at `(w-6, 11)`; corner `"AFTER EFFECT"`.
- Empty: centered `"Rendering post-effect waveform (native)..."`, or `message`, or `"No native preview"`.
- No controls/handlers.

### 5.5 `SpectrogramGraph` — 120 px
- `SPEC_COLS = 160`, `SPECTROGRAM_HEIGHT = 120`; history buffer `Float32Array[]`, capped 160; `historyRef.current.push(frame.wetSpec.slice())` per tap frame; `zoom ∈ {1,2,4}`.
- Draw: `cols=max(1,floor(160/zoom))`, `colW=w/cols`; for each column and each pixel row `y`: `fpos=1-y/h`, `f=20*1000^fpos`, `bin=floor(f*fftSize/sr)`, `fillStyle=dbToColor(col[bin],minDb,maxDb)`, `fillRect(x,y,ceil(colW),1)`. Corner: `kind.toUpperCase()` + `"⏸ FROZEN"` or `"● LIVE"`.
- `frozen` suppresses history append (still redraws).

**Controls:** wrapper `flex gap-2 px-1 pb-1 text-[9px] ui-monospace items-center`; `<span className="text-white/40">Zoom</span>`; buttons `{1,2,4}` labelled exactly **`1×` `2×` `4×`**, `onClick={() => setZoom(z)}`; active `border-[rgba(167,139,250,0.45)] text-[#A78BFA] bg-[rgba(167,139,250,0.12)]`, inactive `border-white/10 text-white/45 hover:text-white/70`, all `px-1.5 py-0.5 rounded-[5px] border transition-colors`.

### 5.6 `EqCurveGraphV2` — 104 / 156 / 312 px
- Height: `variant === "compact" ? 104 : expanded ? 312 : 156`.
- `useNativeCurve(kind, params, 20, 20000, 200)`. Optional spectrum underlay subscription when `overlay` is on (`setOverlayTick` per frame): `specTop=h*0.45`, `globalAlpha=0.55`, `plotWaveform(normalizeSpecToWave(wetSpec), w, specTop, h-specTop, "rgba(170,139,255,0.30)", 1)`.
- Grid: log-x with labels + y `[0,0.25,0.5,0.75,1]`.
- dB axis labels (`9px`, `LABEL_COLOR`, left): `"+18"` at `(2,10)`, `"0"` at `(2,h/2-2)`, `"-18"` at `(2,h-13)`. Zero line `rgba(255,255,255,0.18)` at `y=h/2+0.5`.
- Curve points: `x = freqToCurveX(f,w)`, `y = h/2 - (db/18)*(h/2-PAD_Y)` ⇒ **±18 dB axis**. Fill polygon `rgba(168,139,250,0.14)`; glow `rgba(198,167,255,0.6)` blur `9`; stroke `rgba(178,143,255,0.95)` lineWidth `1.6`.
- **Nodes (variant `full` only, NOT interactive):** 7 handles — `HPF(80,0)`, `Low(lowShelfFreq?120, lowShelfGain?0)`, `1(band1Freq?500, band1Gain?0)`, `2(band2Freq?1500, band2Gain?0)`, `3(band3Freq?2500, band3Gain?4.9)`, `4(band4Freq?9000, band4Gain?0)`, `High(highShelfFreq?12000, highShelfGain?0)`. Each: outer halo `arc r=5` fill `rgba(168,139,250,0.35)` stroke `#D8B4FE` lw `1.5`; inner `arc r=2` fill `#FFFFFF`. **No `onPointer*` handlers on this canvas.**
- `usePaint` deps: `[kind, variant, curve, paramsHash, height, overlay, overlayTick]`.

**Controls (rendered only when `variant === "full"`):** row `flex items-center gap-1.5 pb-1 text-[9px] ui-monospace`.
| Label | Handler | Note |
|---|---|---|
| `○ Spectrum` / `◉ Spectrum` | `onClick={() => setOverlay(o => !o)}` | `title="Overlay the live measured spectrum (signal context, not the response)"` |
| `▴ Expand` / `▾ Shrink` | `onClick={() => setExpanded(e => !e)}` | toggles 156↔312 px |
| `Band 3 · {f} · {gain} dB · Q {q}` | — | `text-[#D8B4FE] font-medium`; f = kHz if ≥1000 (`toFixed(2)`) else Hz (`toFixed(0)`); gain signed `toFixed(1)`; Q `toFixed(2)`; defaults 2500 / +4.9 / 1.20 |
| `curve from native probe` | — | `text-white/25 ml-auto` |

Buttons: `px-1.5 py-0.5 rounded-[5px] border transition-colors`, active/inactive colors as in 5.5.

### 5.7 `DynamicsCurveGraphV2` — 104 px
- `isMultiband = variant==="multiband" || kind==="multiband-compressor"`; `PROBE_KINDS = ["compressor","tube-compressor","limiter","noise-gate","expander","gate-expander"]`; `useNativeCurve(probeKind, params, -60, 0, 160)`.
- **Multiband view:** log-x grid with labels, y `[0.25,0.5,0.75]`. Crossovers `crossoverLowHz?120`, `crossoverMidLowHz?1500`, `crossoverMidHighHz?5000`. Four fills `rgba(168,139,250,0.06)` / `rgba(139,92,246,0.12)` / `rgba(168,139,250,0.18)` / `rgba(192,132,252,0.10)`; dashed dividers `rgba(216,180,254,0.65)` lw1 `setLineDash([3,3])`; band labels `8px rgba(255,255,255,0.45)` centered at y=12: **`LOW` `LOW-MID` `HIGH-MID` `HIGH`**.
- **Transfer view:** grid x `[0.25,0.5,0.75]` y `[0.25,0.5,0.75]`; `RANGE=60`, `toX(db)=(db+60)/60`, `dbToY(db)=1-(db+60)/60`. Labels `"OUT"` at `(2,10)` left, `"IN"` at `(w-2,h-4)` right. Identity reference dashed `rgba(255,255,255,0.14)` `setLineDash([3,3])` from `(PAD_X,h)`→`(w-PAD_X,0)`. Threshold marker: `markDb = limiter?ceilingDb?-1 : thresholdDb?-18`; vertical line at `tx=PAD_X+toX(markDb)*(w-2PAD_X)`, `MARK_COLOR`, `setLineDash([4,3])`. Curve pts `x=PAD_X+toX(inDb)*(w-2PAD_X)`, `y=dbToY(outDb)*h`; fill `rgba(168,139,250,0.12)`; glow `rgba(198,167,255,0.6)` blur9; stroke `rgba(178,143,255,0.95)` lw1.6.
- One inert control row: `flex items-center gap-2 pb-1 text-[9px] ui-monospace` with `curve from native probe` (`text-white/25 ml-auto`). Height 104.

### 5.8 `ReverbSpatialGraph` / `RoomResponseRadar` — 150 px
- `ReverbSpatialGraph` = `<div className="pb-1"><RoomResponseRadar params height={150}/></div>`.
- Radar default height is 168, overridden to 150. `ROOM_SIZE_NORM = { room:0.18, studio:0.32, chamber:0.45, plate:0.55, hall:0.68, cathedral:0.92 }`.
- Six normalized targets: `decay=(decaySec?1.8-0.1)/7.9`, `size=ROOM_SIZE_NORM[roomSize]??0.18`, `damping=damping?40/100`, `preDelay=preDelayMs?20/200`, `wet=wetPct?25/100`, `dry=dryPct?100/100`.
- **Own rAF loop** with `k=0.22` smoothing. Geometry: `cx=w/2`, `cy=h/2+2`, `R=min(w*0.42,h*0.4)`, `axis(i)=-π/2 + iπ/3`.
- Hex rings at `f ∈ [1,0.75,0.5,0.25]` (`#62516f` if 1 else `#383346`); spokes `#3c3549`. Polygon `r = max(0.06,v)*R`; radial gradient `rgba(217,178,255,0.5)`→`rgba(166,92,255,0.22)`→`rgba(139,67,220,0)` + `rgba(169,93,240,0.13)`, stroke `#bd83ff` lw1.7; vertex nodes `arc r=3` fill `#e2c4ff` stroke `#b16aff`; center glow r8 `#e9d5ff`→`rgba(189,131,255,0.5)`→transparent. Axis labels `8px #9c96ad`: **`DECAY SIZE DAMPING PRE-DELAY WET DRY`**. `cornerTag("ROOM RESPONSE","MODEL")`.
- Footer readout grid `grid grid-cols-3 gap-x-2 gap-y-0.5 px-0.5 text-[8px] ui-monospace text-[#85849a]`: `Decay`, `Size`, `Damping`, `Pre-delay`, `Wet`, `Dry` with `<b className="text-[#e7d8ff] tabular-nums">` values `toFixed(1) s`, room string, `toFixed(0)%`, `toFixed(0) ms`, `toFixed(0)%`, `toFixed(0)%`. No handlers.

### 5.9 `DeHumGraph` — 156 px
- `useNativeCurve("de-hum", params, 20, 20000, 200)`; grid log-x with labels + y `[0,0.25,0.5,0.75,1]`.
- Curve stroke `rgba(168,139,250,0.95)` lw1.5, same `±18 dB` mapping.
- Harmonic markers: `baseFreq?60`, `harmonics?4`; for `k=1..harmonics`, `hf=baseFreq*k`, break if `>18000`; `arc r=2` at `(xAtFreq(hf,w), h/2+0.5)` fill `rgba(216,180,254,0.7)`, `8px`. No controls.

### 5.10 `DeEsserGraph` — 156 px
- `useNativeCurve("de-esser", params, 20, 20000, 200)`; same grid/curve as 5.9.
- `freqHz?6500`, `reductionDb?-8`; sibilance marker dashed `rgba(216,180,254,0.5)` `setLineDash([3,3])` vertical at `xAtFreq(freqHz,w)`.
- Labels: left `Sibilance: ${(freqHz/1000).toFixed(1)} kHz` at `(6,12)`; right `Max Cut: ${reductionDb.toFixed(1)} dB` at `(w-6,12)` in `WET_COLOR`. No controls.

### 5.11 `DelayTapGraph` — 104 px
- No curve probe (hash only). Grid x `[0.25,0.5,0.75]` y `[0.5]`.
- `timeMs?250`, `feedback=feedbackPct?35/100`, `pingPong?false`. Initial impulse `rgba(255,255,255,0.7)` lw2 from `(10,h-8)`→`(10,10)`.
- `maxTaps=8`; `amp` starts at `feedback`, break `<0.02`; `x=10+(t/8)*(w-24)`, `tapH=(h-20)*amp`; stem stroke `pingPong && t%2===1 ? "#818CF8" : "#A78BFA"` lw2; top dot `arc r=2` fill `"#C7D2FE"`/`"#DDD6FE"`; `amp *= feedback`.
- Labels: `Delay: ${timeMs.toFixed(0)} ms` (left), `Feedback: ${(feedback*100).toFixed(0)}%` (right, WET_COLOR). No controls.

### 5.12 `ModulationGraph` — 104 px
- Props `mode: "chorus"|"flanger"|"phaser"`. `rateHz = clamp(num("rateHz", chorus?1.5:flanger?0.5:0.8), 0.05, 8)`; `depth = clamp(depthPct?/(30|50|60)/100,0,1)`; `waveform = str("waveform","sine")`; `stages = str("stages","")`.
- `WINDOW_SEC=2.5`, `mid=h/2`, `amp=depth*h*0.38`; LFO: `triangle=(2/π)asin(sin(ph))`, `square=sign(sin(ph))`, default `sin(ph)`, `ph=2π·rateHz·t`.
- Fill `rgba(168,139,250,0.13)` between LFO and mid; stroke `rgba(190,150,255,0.95)` lw1.5.
- Labels: `${MODE} LFO · ${rateHz.toFixed(2)} Hz · ${Math.round(depth*100)}% depth` (left); `waveform.toUpperCase()` or `${waveform.toUpperCase()} · ${stages} STAGES` (right). No controls.

### 5.13 `WaveshaperGraph` — 104 px
- `useNativeCurve("audio-saturation", params, -1, 1, 200)`; grid x `[0.5]` y `[0.5]`; 45° reference dashed `rgba(255,255,255,0.14)` `setLineDash([3,3])` from `(PAD_X,h-PAD_Y)`→`(w-PAD_X,PAD_Y)`.
- Curve: `px=PAD_X+((x+1)/2)*(w-2PAD_X)`, `py=(1-(y+1)/2)*h`, stroke `rgba(168,139,250,0.95)` lw1.5.
- Labels: `"Saturation Curve"` (left), `DRIVE ${(drive?20/10).toFixed(1)}×` (right). No controls.

### 5.14 `ChannelMatrixGraph` — DOM grid, no canvas
- `<div className="pb-1"><div className="grid grid-cols-2 gap-1 rounded bg-black/40 border border-white/5 p-1.5 text-[9px] ui-monospace">`.
- Four cells: `L → L out` (`leftFromLeftPct?100`), `R → L out` (`leftFromRightPct?0`), `L → R out` (`rightFromLeftPct?0`), `R → R out` (`rightFromRightPct?100`); `out = invertLeft`/`invertRight`.
- `zero = |value| < 0.5` ⇒ class `bg-white/[0.03] text-white/25` and text `0%`; else `bg-[rgba(167,139,250,0.10)] text-[#D8B4FE]` and `${value>0?"+":""}${toFixed(0)}%`.
- Cell wrapper `p-1 rounded flex items-center justify-between gap-1`; `title={out ? "Output polarity inverted" : undefined}`; label span `text-[8px] text-white/35` with appended `" Ø"` when inverted; value span `tabular-nums`. No handlers.

### 5.15 `StereoScopeGraph` — 132 + 64 px
- `<div className="pb-1 flex flex-col gap-1">` → `<VectorscopeGraph height={132}/>` + `<PhaseScopeGraph height={64}/>`.

**Vectorscope (default height 150, here 132):**
- BG `#080911`; `cx=w/2, cy=h/2, R=min(w,h)*0.4`.
- Outer ring `#4b485c` lw1.2; dashed rings at `0.66`, `0.33` `#343347` `setLineDash([2,5])`; diagonals (`d=√½·R`) `#343347` lw0.8; cardinal cross `#666078` `globalAlpha=0.8`.
- Cardinal labels `9px #aaa5bd`: `L` at `(cx,cy-R-3)`, `R` at `(cx,cy+R+11)`, `L` at `(cx-R-11,cy+3)`, `R` at `(cx+R+11,cy+3)`.
- Center glow ellipse `rx=R*0.24, ry=R*0.17` radial gradient `rgba(232,202,255,0.9)`→`rgba(189,120,255,0.45)`→`rgba(155,82,255,0)`.
- Cloud from `wetLWave`/`wetRWave` (`n=min(l,r,128)`, step 2): `mid=(l+r)/2`, `side=(l-r)/2`, `x=cx+side*R*0.95`, `y=cy-mid*R*0.95`, `a=0.35+0.4*(1-min(1,hypot/R))`, dot `arc r=1.6` `rgba(215,161,255,a)` with `globalCompositeOperation="lighter"`.
- Fitted ellipse `rx=clamp(sideRms*R*1.6,4,R)`, `ry=clamp(midRms*R*1.6,4,R)`, stroke `rgba(199,138,255,0.55)` lw1.1.
- `cornerTag("VECTORSCOPE", playing?"LIVE":"HOLD")`; idle note `"HOLD"`.
- Footer: dot span + `Mid / Side`; right `TAP UNAVAILABLE` or `Correlation <b>live</b>`.

**Phase scope (default height 84, here 64):**
- BG `#0C0E14`; `corr=clamp(frame.correlation,-1,1)`; `rx=w*0.38`, `ry=h*0.32`.
- Dashed mid/side axes `#393448` lw0.8 `setLineDash([3,4])`; labels `7px #5b5870`: `"SIDE →"` right at `(w-5,cy-3)`, `"MID ↑"` left at `(cx+4,9)`.
- Trace from `wetLWave`/`wetRWave` (`n=min(...,96)`, step 2), `m=mid*ry*0.9`, `s=side*rx*0.9`, path `(cx+s,cy-m)`; stroke `rgba(216,180,254,0.85)` lw1.3, glow `rgba(189,120,255,0.6)` blur4. Center node `arc r=2.2` `#e3c8ff`.
- `cornerTag("PHASE · MID/SIDE", tag)`; corr readout right `(w-5,h-6)` `8px #e7d8ff`: `"corr —"` or signed `toFixed(2)`; idle note `"HOLD"`.
- Footer: `"Stereo phase correlation"` + `—`/`live`. No handlers.

### 5.16 `DeReverbGraph` — 104 px
- `WINDOW_SEC=3.0`; grid x `[0.25,0.5,0.75]` y `[0.5]`; `rt60=max(0.1,num("rt60",1.2))`, `reductionDb=max(0,num("reductionDb",6))`, `att=10^(-reductionDb/20)`, `decay(t)=exp(-6.9078t/rt60)`, `xAt(t)=PAD_X+(t/3)*(w-2PAD_X)`, `yAt(a)=h-8-a*(h-20)`.
- Original tail dashed `rgba(255,255,255,0.28)` lw1 `setLineDash([3,3])`; suppressed tail `#A78BFA` lw1.5; 90 samples each.
- Labels: `"Dereverberation tail"` (left), `RT60 ${rt60.toFixed(1)} s · −${reductionDb.toFixed(1)} dB` (right). No controls.

### 5.17 `AudioScope` (standalone observational probe)
- Props: `clipId`, `mode="spectrum"|"waveform"` (default `"spectrum"`), `showDry=true`, `showWet=true`, `filled=true`, `className`, `style`.
- Colors: `DRY_COLOR="rgba(148,163,184,0.55)"`, `WET_COLOR="rgba(34,211,238,0.9)"`, `WET_LINE="rgba(34,211,238,0.95)"` — **cyan, distinct from the violet FX token family**.
- Canvas style: `{width:"100%", height:"100%", display:"block", ...style}`. `filled` ⇒ backdrop `rgba(10,12,16,0.55)`; empty state adds a center line `rgba(148,163,184,0.22)` lw1.
- `drawSpectrum`: FMIN20/FMAX20000, `binCount=drySpec?.length ?? wetSpec?.length ?? 1024`, `fftSize=binCount*2`; `binAt(x)=round(f*fftSize/sr)` (**round**, unlike `floor` in the FX graphs); wet filled at `globalAlpha=0.85`, dry outline lw1. It draws **dry and wet** when present — but with the current native tap the dry arrays are `null`, so only wet renders.
- `drawWaveform`: `mapY=h/2-v*(h/2)`, dry lw1, wet lw1.5. No grid, no labels, no tooltips, no handlers.

---

## 6. `EqResponseCurve` — the ONLY draggable nodes (and the only JS DSP curve)

File: `audio-fx/eq-response-curve.tsx`. This is a reusable interactive curve, **not** routed by `AudioEffectGraph`.

- Props: `bands: CurveBand[]` (`{prefix, ty, freq, gainDb, q, enabled, hasGain}`), `midGainDb?`, `height=116`, `rangeDb=18`, `fill=false`, `onBandPatch?(prefix, {freq?, gainDb?})`, `className?`.
- `resolvedHeight() = fill ? max(72, fillHeightRef.current) : height`; fill mode measures `wrap.clientHeight` in a `ResizeObserver`.
- DPR **not clamped** (`devicePixelRatio || 1`); `canvas.width = round(w*dpr)`, and `canvas.style.width/height` are set explicitly in px.
- Mapping: log10 20 Hz–20 kHz (`freqToX`/`xToFreq`); `dbToY(db) = clamp(0.5 - db/(2*rangeDb),0,1)*h`; `yToDb` inverse. Axis is **±18 dB default**.
- Grid: horizontals for `[-rangeDb/2, 0, rangeDb/2]` in `rgba(255,255,255,0.07)`; vertical decades `[100,1000,10000]` in `rgba(255,255,255,0.05)`.
- Curve: `step=max(1,floor(w/160))`; `cascadeResponseDb(activeBands,f)` clamped to ±rangeDb; vertical gradient `rgba(167,139,250,0.30)`→`0.10`→`0.30`; stroke `#A78BFA` lw1.5. Idle (no enabled bands): dashed flat 0 dB `rgba(255,255,255,0.18)` `setLineDash([3,4])`.
- **Nodes:** every enabled band → `arc r=4.5`, fill `#0B0C10`, stroke `#A78BFA` lw1.5. y for non-gain bands (HPF) pinned near the top: `dbToY(rangeDb-2)`.
- **Interaction (every handler):**
  - `hitTest(x,y)`: nearest enabled band within `bestDist = 14` px (`Math.hypot`).
  - `onPointerDown`: requires `onBandPatch`; on hit, `dragRef = {prefix, pointerId}`, `canvas.setPointerCapture(e.pointerId)`, `e.preventDefault()`.
  - `onPointerMove`: `patch.freq = xToFreq(clientX-rect.left, rect.width)`; if `band.hasGain`, `patch.gainDb = clamp(yToDb(clientY-rect.top, resolvedHeight(), rangeDb), -18, 18)`; calls `onBandPatch(prefix, patch)`. **HPF nodes move frequency only.**
  - `onPointerUp` / `onPointerCancel`: clear `dragRef`, `releasePointerCapture(e.pointerId)`.
  - `ResizeObserver` on the wrapper → `measure()` + `redraw()`.
  - `useEffect(() => redraw(), [redraw])`.
- DOM: wrapper `style={fill ? {height:"100%",minHeight:72} : {height}}`; canvas `className="block w-full touch-none select-none"` with the four pointer handlers above. No hover cursor change, no tooltip, no keyboard access.

### 6.1 `eq-curves.ts` math (exact, for the JS curve)
- `BiquadType`: `lowpass | highpass | bandpass | lowshelf | highshelf | peaking | notch | allpass`.
- `biquadCoeffs(ty,freq,q,gainDb,sampleRate=48000)`: `f0=clamp(freq,10,sr*0.45)`, `w0=2πf0/sr`, `a=10^(gainDb/40)`, `q=max(q,1e-4)`; standard RBJ cookbook b/a arrays; normalized by `a0`.
- `biquadResponseDb(c,f,sr=48000)`: evaluates numerator/denominator at `w` and `2w`, returns `10*log10(max(num,1e-12)/max(den,1e-12))`.
- `cascadeResponseDb(bands,f,sr=48000)` = sum of band responses.
- `GEQ31_FREQS` = 31 ISO third-octave centers: `20,25,31.5,40,50,63,80,100,125,160,200,250,315,400,500,630,800,1000,1250,1600,2000,2500,3150,4000,5000,6300,8000,10000,12500,16000,20000`.
- `GEQ31_LABELS` = `"20","25","31.5","40","50","63","80","100","125","160","200","250","315","400","500","630","800","1k","1.25k","1.6k","2k","2.5k","3.15k","4k","5k","6.3k","8k","10k","12.5k","16k","20k"`.
- `GEQ_Q = sqrt(2^(1/3))/(2^(1/3)-1)` ≈ 4.318; `graphicEqResponseDb(bands,f)` sums peaking bands with `|gain|≥0.01`.
- `parametricEqBands(params)`: HPF (`hpfEnable` default true, `hpfFreq` 80, `hpfQ` 0.7, `hasGain:false`) + table `lowShelf 120`, `band1 500`, `band2 1500`, `band3 4000`, `band4 9000`, `highShelf 12000`; each reads `<prefix>Enable/Freq/Gain/Q/Type`, `hasGain` true only for lowshelf/highshelf/peaking.
  > **Discrepancy:** `parametricEqBands()` defaults `band3` to **4000 Hz**, while `EqCurveGraphV2`'s node list and "Band 3" readout default to **2500 Hz / +4.9 dB / Q 1.20**. Worth reconciling in a GPUI port.
- `compressorTransferDb(inDb,thresholdDb,ratio,kneeDb)` and `gainReductionDb(levelDb,thresholdDb,kneeDb,ratio)` — soft-knee mirrors of the native compressor.

---

## 7. Color tokens (single source: `audio-fx/tokens.ts`)

| Alias in `audio-effect-graph.tsx` | Token | Value |
|---|---|---|
| `BG` | `FX_GRAPH.bg` / `FX.surface.graph` | `#0D0E14` |
| `GRID_COLOR` | `FX_GRAPH.gridMajor` | `rgba(255,255,255,0.085)` |
| `LABEL_COLOR` | `FX_GRAPH.label` | `rgba(255,255,255,0.42)` |
| `WET_COLOR` | `FX_GRAPH.output` / `FX.signal.output` | `rgba(167,139,250,0.95)` |
| `WET_FILL` | `FX_GRAPH.fill` | `rgba(167,139,250,0.17)` |
| `MARK_COLOR` | `FX_GRAPH.mark` / `FX.signal.reference` | `rgba(184,182,217,0.60)` |
| `MEAS_COLOR` | `FX_GRAPH.measured` / `FX.signal.measured` | `rgba(110,190,180,0.90)` (teal — provenance) |
| (curves) | `FX_GRAPH.model` | `rgba(170,139,255,0.90)` |
| (reference line) | `FX_GRAPH.reference` | `rgba(255,255,255,0.18)` |
| `FX_GRAPH.grid` | `FX.border.secondary` | `rgba(231,232,239,0.045)` |
| accent primary | `FX.accent.primary` | `#A78BFA` |
| accent dark | `FX.accent.dark` | `#7448D8` |
| EQ band accents | `FX.eqBands` | `#A58CFF, #8FA7D9, #9BAE8B, #B99E77, #A98FAE` |
| clipping / warning / active | `FX.signal.*` | `#F06C72` / `#E9B45B` / `#55D6A0` |
| meter segment amber/red | inline (parameter-meter only) | `#F59E0B` / `#EF4444` |
| scope dry/wet | inline (audio-scope only) | `rgba(148,163,184,0.55)` / `rgba(34,211,238,0.9)` |
| radar/scopes backgrounds | inline | `#080910`, `#0C0E14` |

Rule from the token file: **one restrained violet accent + neutral dark surfaces**; semantic signal colors exist only inside graphs where data meaning requires them; no rainbow, no neon.

---

## 8. `audio-effect-graph-calc.ts` — native DTO reshaping (no DSP)

- `exactValueLinesFromNative(kind, params, preview)` → string[]. `fmt(d,unit,signed)`: `— ${unit}` for null/non-finite, else `${signed&&d>=0?"+":""}${d.toFixed(1)} ${unit}`.
  - `loudness-normalize` → `TGT {targetLufs} LUFS`, `OUT {outputLufs} LUFS`, `PEAK {outputPeakDb} dBFS`.
  - otherwise (peak normalize) → `TGT {targetPeakDb} dBFS`, `PEAK {outputPeakDb} dBFS`, `Δ {outPeak-sourcePeak} dB` (signed).
- `peaksFromColumns(columns)` → `Float32Array` interleaved `[min,max,min,max,…]`.
- `SPECTRUM_LUT`: 256-entry `rgb(...)` ramp, stops `[0,(10,8,24)], [0.22,(52,31,112)], [0.45,(114,58,185)], [0.68,(176,89,225)], [0.85,(226,148,240)], [1,(255,236,246)]` (indigo→violet→magenta→ivory).
- `dbToColor(db,minDb,maxDb)`: `v=clamp((db-minDb)/(maxDb-minDb),0,1)`, `idx=round(v^0.75 * 255)` → `SPECTRUM_LUT[idx]` (gamma boosts quiet structure).
- `normalizeSpecToWave(spec)`: min/max normalize to `[-1,1]`, span floor `1e-6`.

---

## 9. Router, wrappers, panel chrome

### 9.1 `AudioEffectGraph` router
`effectVisualization(kind)` (frozen table in `effect-visualization.ts`) decides; switch cases:
| viz type | component | notable flags |
|---|---|---|
| `eqCurve` | `EqCurveGraphV2` | variant full/compact/graphic/scientific/filter/fft |
| `dynamicsCurve` | `DynamicsCurveGraphV2` (+`StaticWaveformGraph` if `withWaveform`) | compressor only has `withWaveform:true` |
| `localWaveform` | `WaveformGraph` | de-click |
| `levelMeter` | `MeterGraph` | amplify-gain |
| `staticWaveform` | `StaticWaveformGraph` | `chain:"full"` for normalize / loudness-normalize |
| `spectralPreview` | collapsed ⇒ `<details>` + `SpectrumGraph`; else `SpectrogramGraph frozen={false}` | noise-reduction collapsed, spectrum-analyzer expanded |
| `deHumCurve` / `deEsserCurve` | `DeHumGraph` / `DeEsserGraph` | |
| `reverbSpatial` | `ReverbSpatialGraph` | |
| `delayTaps` / `modulationGraph` / `waveshaperCurve` | corresponding graphs | |
| `channelMatrix` / `stereoScope` / `dereverbGraph` | corresponding | |
| `null` / default | `null` | speech-focus, pitch-shift, time-stretch, loudness-meter → controls only |

Explicit comment: "No mode buttons, no headings, no chrome — ONE graph." `hasAudioEffectGraph(kind) = hasEffectVisualization(kind)`.

### 9.2 `AudioParameterGraph`
Gates on `hasAudioEffectGraph(kind)`; wrapper `<div className="rounded border border-[#20222D] bg-[#0B0B0E] overflow-hidden">` (radius 4px, 1px `#20222D` border, bg `#0B0B0E`, overflow hidden). No handlers.

### 9.3 `AudioParameterMeter`
`SEGMENTS = 24`; `lit = round(clamp((value-min)/(max-min),0,1)*24)`; default text format: `toFixed(0)` if `≥100`, `toFixed(1)` if `|v|≥10`, else `toFixed(2)`, plus optional unit.
- Root `flex flex-col gap-0.5 min-w-[150px]` → `display:flex; flex-direction:column; gap:2px; min-width:150px`.
- Label row `flex items-center justify-between gap-2 px-0.5`; label `text-[8px] text-[#858A99]`; value `text-[9px] font-mono text-[#D6D6DE]` with `fontVariantNumeric:"tabular-nums"`.
- Bar `flex gap-[2px] h-[9px] items-stretch` (`gap:2px; height:9px`), `role="meter"`, `aria-valuemin/max/now/label`.
- 24 segments `flex-1 rounded-[1.5px] transition-colors duration-75`; zonation by `(i+1)/24`: `>0.92` → red `#EF4444`/`/15`, `>0.78` → amber `#F59E0B`/`/15`, else violet `#A78BFA`/`/12`. No handlers.

### 9.4 `AudioGraphPanel` (floating window)
- `react-draggable` `<Draggable handle=".audio-graph-panel-handle" defaultPosition={savedPos||{x:0,y:0}} onStop={(_,data)=>dispatch(setAudioGraphPanelPosition(data.x,data.y))} bounds="parent">`.
- Panel classes expanded: `absolute top-6 right-6 z-50 w-[560px] max-w-[98vw] h-[560px] max-h-[92vh] overflow-hidden rounded-2xl border border-border bg-card/95 text-card-foreground shadow-2xl backdrop-blur flex flex-col` → `position:absolute; top:24px; right:24px; z-index:50; width:560px; max-width:98vw; height:560px; max-height:92vh; overflow:hidden; border-radius:16px; 1px theme border; background:card at 95% opacity; box-shadow:2xl; backdrop-filter:blur; display:flex; flex-direction:column`; inline `pointerEvents:"auto"`.
- Header `audio-graph-panel-handle flex items-center justify-between gap-2 px-4 py-2.5 border-b border-border cursor-move bg-muted/40 select-none` → `padding:10px 16px; gap:8px; cursor:move; user-select:none`.
- Icons `GripVertical w-4 h-4 text-muted-foreground`, `Activity w-4 h-4 text-primary` (16px), title `<span className="text-[12px] font-semibold tracking-wide text-foreground">Audio Graph</span>`.
- Close: shadcn `Button size="icon" variant="ghost" className="h-7 w-7 text-muted-foreground hover:text-foreground hover:bg-muted"` (28×28), `aria-label="Close audio graph panel"`, `onClick={close}`, `X w-4 h-4`; wrapped in Radix `Tooltip`/`TooltipTrigger asChild`/`TooltipContent side="bottom"` with text **`Close (Esc)`**; `TooltipProvider delayDuration={250}`.
- Body `flex flex-col gap-3 p-4 overflow-auto` (`gap:12px; padding:16px`). Clip line `text-[11px] text-muted-foreground`: `clip.name ?? clip.id` or **`No clip with live audio effects under playhead`**; right `font-mono` sample rate `${(sr/1000).toFixed(1)} kHz`.
- Waveform card: header **`Waveform`** (`px-2 py-1 text-[10px] … border-b`), container `style={{height:90}} className="bg-black/30"` → `<AudioScope mode="waveform" showDry showWet/>`.
- Spectrum card: header **`Spectrum (20 Hz – 20 kHz, log)`** (note the en dash), container `height:180` → `<AudioScope mode="spectrum" showDry showWet/>`.
- Two `Readout`s (`grid grid-cols-2 gap-3`): labels **`Dry Peak`** (`rgba(148,163,184,0.9)` dot) and **`Wet Peak`** (`rgba(34,211,238,0.9)` dot); `Readout` classes `rounded-md border border-border bg-muted/30 px-3 py-2 flex items-center justify-between`; label `text-[10px] text-muted-foreground` with 8px dot; value `text-[12px] font-mono text-foreground tabular-nums`. `fmt(v)`: `"—"` / `"-∞ dB"` (for `-Infinity`) / `${v.toFixed(1)} dB`.
- Footnote `<p className="text-[10px] text-muted-foreground/70 leading-relaxed">`: **`Dry = signal entering the effect rack; Wet = signal leaving it. The graph is passive — adjusting sliders updates it in real time without ever touching playback.`**
- Handlers: `window.keydown` Escape ⇒ `close()` (effect while open); close button; Draggable `onStop`.
- `usePeakReadout(clipId, active=open)` subscribes to engine and sets `{dry:dryPeakDb, wet:wetPeakDb, sr:sampleRate}`.

### 9.5 `AudioGraphMount`
Renders `<AudioGraphPanel/>` + `<SessionHealthNotice/>`; no graph logic.

---

## 10. Tailwind → pixel expansion (all container classes used in these files)

Default Tailwind scale: `1rem = 16px`; fractional utilities: `0.5 = 2px`, `1 = 4px`, `1.5 = 6px`, `2 = 8px`, `2.5 = 10px`, `3 = 12px`, `4 = 16px`, `6 = 24px`.

| Class | Computed |
|---|---|
| `pb-1` / `px-1` / `py-1` / `p-1` / `gap-1` | `padding-bottom/left-right/top/bottom` or `gap` = **4px** |
| `px-1.5` / `py-0.5` / `px-0.5` / `gap-0.5` | **6px / 2px / 2px / 2px** |
| `px-2` / `py-2` / `gap-2` / `gap-x-2` / `gap-y-0.5` | **8px / 8px / 8px / 8px / 2px** |
| `px-3` / `gap-3` / `px-4` / `py-2.5` | **12px / 12px / 16px / 10px** |
| `p-1.5` | **6px** |
| `gap-[2px]` / `gap-[1?]` | **2px** |
| `text-[8px]` / `text-[9px]` / `text-[10px]` / `text-[11px]` / `text-[12px]` | font-size **8 / 9 / 10 / 11 / 12 px** |
| `w-4 h-4` / `h-7 w-7` | icon **16×16** / button **28×28 px** |
| `w-full` / `h-full` | **100%** width / height |
| `min-w-[150px]` | **min-width 150px** |
| `h-[9px]` | **height 9px** (meter bar) |
| `w-[560px] h-[560px]` | **560 × 560 px** |
| `max-w-[98vw]` / `max-h-[92vh]` | **98vw / 92vh** |
| `top-6 right-6` | **24px / 24px** |
| `z-50` | **z-index 50** |
| `rounded` / `rounded-md` / `rounded-[5px]` / `rounded-[6px]` / `rounded-2xl` / `rounded-[1.5px]` | radius **4 / 6 / 5 / 6 / 16 / 1.5 px** |
| `ring-1 ring-white/[0.045]` | `box-shadow: 0 0 0 1px rgba(255,255,255,0.045)` |
| `ring-white/5` / `border-white/5` / `border-white/10` | `rgba(255,255,255,0.05)` / `0.05` / `0.1` |
| `bg-black/30` / `bg-black/40` / `bg-white/[0.03]` | `rgba(0,0,0,0.3)` / `0.4` / `rgba(255,255,255,0.03)` |
| `bg-[#0D0E14]` / `bg-[#0B0B0E]` | solid hex fills |
| `border` | `border-width: 1px` |
| `transition-colors duration-75` | `transition: color/background/border 75ms` |
| `touch-none` / `select-none` | `touch-action:none` / `user-select:none` |
| `tabular-nums` | `font-variant-numeric: tabular-nums` |
| `grid-cols-2` / `grid-cols-3` | `grid-template-columns: repeat(2|3, minmax(0,1fr))` |

Canvas heights (inline `style={{height}}`) are exact per §5: **72, 84, 90, 92, 104, 120, 132, 150, 156, 312 px**.

---

## 11. Interaction & hover audit (exhaustive)

| Interaction | Where | Present? |
|---|---|---|
| Pointer drag of nodes | `EqResponseCurve` only — 14px hit, pointer capture, log-freq + clamped ±18 dB gain; HPF freq-only | ✅ |
| Static (non-interactive) node handles | `EqCurveGraphV2` full variant — 7 circles, no handlers | ⚠️ looks draggable, isn't |
| Hover tooltip / crosshair / value-on-hover | any canvas | ❌ none |
| HTML `title` tooltips | `ChannelMatrixGraph` cell (`Output polarity inverted`), `EqCurveGraphV2` Spectrum button | ✅ 2 |
| Radix tooltip | panel close button (`Close (Esc)`), delay 250 ms | ✅ |
| Buttons | Meter `Mono`/`Stereo`; Spectrogram `1×/2×/4×`; EQ `○/◉ Spectrum`, `▴ Expand/▾ Shrink`; panel `X` | see §5/§9 |
| Keyboard | `Escape` closes the floating panel; no arrow-key/keyboard graph editing | ✅/❌ |
| Native `<details>` disclosure | collapsed `spectralPreview` with summary **"Spectral view"** (`cursor-pointer text-[8px] text-white/40 ui-monospace select-none`) | ✅ |
| Window drag | `react-draggable` handle `.audio-graph-panel-handle`, `bounds="parent"`, position persisted | ✅ |
| Zoom | spectrogram only (1/2/4×) | ✅ |
| Keyframes / keyframe nodes | **absent** in all 12 files (no keyframe graph, no keyframe drag). The only keyframe reference in the repo is the *transport* API `sessionSetClipKeyframes`, not a visualization. | ❌ |

---

## 12. Notes for a GPUI port

- Keep the **native-authority boundary**: one subscriber per canvas, one rAF/tap owner; do not move DSP/FFT into the UI. Port `AudioAnalysisFrame` verbatim (including the `null` dry fields — never synthesize a dry trace).
- The canvas draws are all immediate-mode with `setTransform(dpr,…)`; they map cleanly to GPUI's canvas/custom-paint, with `PAD_X=6/PAD_Y=3` insets and `floor()`+`0.5` hairline alignment.
- The radar's **second rAF** with `k=0.22` smoothing is a deliberate exception; replicate as a GPUI animation ticker.
- `plotSpectrum` assumes `wetSpec` is **dB** and `fftSize = binCount*2`; `freqAtX` takes the inner width while `xAtFreq`/`drawGrid` take full width — preserve that distinction or the curve will shift.
- Reconcile the `band3` 2500 vs 4000 Hz default mismatch before porting EQ readouts.
- Preserve the METRIC-vs-MODEL labeling discipline (`MIX / post-rack`, `curve from native probe`, `MODEL`, `LIVE`/`HOLD`, `MEAS` teal readouts) — it is load-bearing UX, not decoration.
