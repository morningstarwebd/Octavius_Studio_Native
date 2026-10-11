# Manual Testing — Effects & Transitions (desktop)

Reproducible in-app verification. Run with the desktop app (Tauri):

```
cd apps/editor-ui && npm run tauri:dev      # or the packaged app
```

Use any two video clips on the same track (a still image works for effects).

---

## A. Effects — new donor-adopted kinds

The **Effect Control Panel** (right sidebar) shows an effect's name and its
real controls when a clip is selected.

### A1. Apply + panel wiring (repeat per effect below)

1. Select a clip on the timeline, open the **Effects** tab.
2. Search the effect name, double-click (or click) to apply.
3. Confirm the **Effect Control Panel** now lists the effect with its name.
4. For each visible control: drag / type / pick a value.

**Expected:** the preview updates on the next frame; the value box shows the
new number; the control does not reset when you move the playhead.

**Failure symptoms:** control missing (registry/controls mismatch), value
snapping back to default (param key mismatch between UI and evaluation),
preview unchanged (dispatch arm missing), or the panel showing "coming soon"
(category gate).

### A2. Neutral + boundary values

| Check | How |
|---|---|
| Neutral | Set every control to its default (the round-arrow reset in the panel header). Frame must match the untreated clip within 1/255 per channel. |
| Max | Push each slider to max; verify change and no black/white clipping crash. |
| Min | Push each slider to min; verify change or documented no-op. |
| Enum | Cycle each select through every option; verify each renders differently (or is a documented no-op). |
| Colour | Pick an extreme colour (#ff0000, #0000ff); verify the effect uses it. |

### A3. Keyframes

1. With the clip selected, put the playhead at frame 0.
2. Click the stopwatch next to a range control in the panel.
3. Change the value, move the playhead 1s, change it again.
4. Scrub back and forth.

**Expected:** the value animates smoothly; the Keyframe Panel shows two keys.

**Failure symptom:** the value jumps between the two static values only, or
the stopwatch is missing for a range control.

### A4. Undo/redo + save/reopen

1. Apply an effect, change three parameters.
2. `Ctrl+Z` ×4 → effect gone; `Ctrl+Shift+Z` ×4 → effect back with values.
3. Save the project, close, reopen.
4. Re-select the clip.

**Expected:** all parameters survive byte-identical, keyframes still animate.

---

## B. Transitions — existing Transition panel

Apply between two clips on the same track (or at a clip edge).

### B1. Apply + edit

1. Select the clip on the **left** of the cut.
2. Open the **Transition** tab, search the transition, click it.
3. Confirm the toast shows the applied duration and placement.
4. Click the transition badge on the timeline to select it.

**Expected:** the panel switches to the edit view: clip pair, handle warning
(when handles are short), duration, alignment, easing, reverse, and the
per-transition controls.

### B2. Controls actually control

For every control in the transition's edit view:

- **range** → drag; the preview changes as you scrub through the overlap.
- **select** → pick each option; the preview changes.
- **colour** → pick a colour; the transition uses it.
- **toggle** → flip; the preview changes.

**Expected preview:** the transition renders its own algorithm at
0 / 25 / 50 / 75 / 100 % of the overlap as you scrub.

**Failure symptoms:** control visible but preview frozen (uniform never
reaches the shader), a colour control that does nothing (colour was passed
to `uniform1f` instead of the `R/G/B` channels), or the transition renders
as a cross-dissolve (silent fallback — report it).

### B3. Edge cases

| Case | Expected |
|---|---|
| Clip shorter than the transition | Transition clamps to the clip length; no crash. |
| Zero handles (trim at 0) | Bridge uses display duration; transition still renders. |
| Overlapping attempt on the same pair | Toast error, nothing applied. |
| Duplicate attempt on the same pair | Info toast "already applied". |
| Transition removed | Badge disappears; clips keep original positions. |

### B4. Persistence

Apply → change duration + controls → save → close → reopen → select the
transition. Everything must be identical.

---

## C. Effects reference (this adoption)

| Category | Kind | Verify |
|---|---|---|
| stylize | brush-strokes | 7 controls incl. paint-surface select |
| stylize | color-emboss | 4 controls; relief 0 = identity |
| stylize | roughen-edges | 12 controls incl. 8-way edge-type select |
| stylize | mosaic | 3 controls; 10 blocks on a 16px seam = no visible change |
| stylize | find-edges | invert toggle + blend |
| stylize | strobe | period/duration gate toggles on/off |
| utility | stroke | width + position select + only toggle |
| lights | echo-glow | 7 controls |
| lights | edge-glow | 6 controls incl. glow-only |
| lights | glint | 7 controls incl. ray-count select |
| lights | light-leaks | 8 controls incl. blend-mode select + speed |
| lights | rgb-split | 6 controls incl. linear/radial select |
| lights | volumetric-rays | 7 controls incl. rays-only |
| lights | wonder-glow | 7 controls incl. blend-mode select |
| lights | lens-flare | 8 controls incl. lens-type select |
| generate | gradient | 10 controls incl. 4-way shape select |
| generate | four-color-gradient | 6 controls |
| perspective | long-shadow | 6 controls incl. fade toggle |
| perspective | drop-shadow | 6 controls |
| perspective | basic-3d | 3 controls |
| transform | grow / shrink | 5 controls incl. easing select |
| transform | move | 6 controls incl. easing select + motion blur |
| transform | spin | 5 controls |
| transform | wiggle | 6 controls |
| transform | camera-shake | 7 controls |
| transform | rotate-3d | 6 controls incl. hide-back toggle |
| transform | spacer | 8 controls |

### C2. Batch 4 donor ports (added in this adoption)

| Category | Kind | Verify |
|---|---|---|
| color-correction | vignette | negative Amount darkens toward Color; positive lightens toward white; roundness −100..100 |
| utility | cineon-converter | conversion select (Log→Linear / Linear→Log / Log→Log); 10-bit black/white + internal points |
| noise-grain | noise | amount 0 = exact no-op; grain size 1px; color toggle + clipping toggle |
| image-control | rounded-crop | left/top/right/bottom %; radius; feather; border width + border colour |
| utility | clone | columns/rows 1..16; gap; mirror alternate |
| utility | auto-align | horizontal/vertical selects (None/Left/Center/Right, None/Top/Center/Bottom); margins |

Notes specific to Batch 4:

- `noise` amount is per-frame seeded from clip time, so the SAME frame always
  produces the SAME grain (never wall clock). Scrub away and back: identical.
- `auto-align` moves the layer's **visible content** (its alpha bounding box)
  to the chosen edge. On a fully-opaque, full-frame clip the translate is 0
  and the frame is byte-identical — that is correct, not a no-op bug.
- `rounded-crop` with a full-frame rect (all four percentages 0, feather 0,
  border 0) is byte-identical to the source.
- `clone` with columns=1 AND rows=1 is the donor's early-out: the frame is
  byte-identical to the source.

---

## D. Export gates (run before any MP4 export)

Two independent gates run before the first frame is rendered. Both are fatal
if a shipped feature is missing from them, so verify both per effect:

### D1. Phase 0 — `runtime/src/job.rs:305` (`with_currently_supported`)

1. Apply each effect below to a clip, then export.
2. Confirm the export **starts** (no `PIPELINE_ERROR` at submission).

| Kind to test | Was broken before this adoption |
|---|---|
| mosaic, bokeh-blur, ultra-key | missing from Phase 0 |
| vignette, noise, rounded-crop, clone, auto-align, cineon-converter | missing from Phase 0 |
| corner-pin | had no `EffectKind` at all |

**Failure symptom:** export fails instantly with
`Preflight check failed with N blocking issue(s): [UNSUPPORTED] … effect:mosaic …`
and no frames are rendered.

### D2. Backend selection — `runtime/src/job.rs:789` (`cpu_supported`/`gpu_supported`)

1. Apply an audio-rack effect (e.g. **Compressor**) to an AUDIO clip.
2. Export.

**Expected:** the log shows
`[BACKEND] GPU executor insufficient for project features — forcing CPU backend`,
and the export completes on CPU.

**Failure symptom (the shipped defect):** export aborts with
`Export unsupported: no backend can handle this project. GPU: … Effect 'compressor'
not supported on GPU … CPU: … Effect 'compressor' not supported on CPU`.

Audio kinds to test: `compressor`, `limiter`, `parametric-eq`, `reverb`,
`chorus`, `flanger`, `phaser`.

### D3. Genuinely unsupported still fails loud

Apply a donor kind that has no host kernel (a donor-authored project), export,
and confirm the export **rejects** it rather than degrading:

`warp-stabilizer`, `track-matte`, `auto-reframe`, `vr-blur` → must fail with a
named reason. If any of these silently exports, that is a regression.

---

## E. Automated companions

```
cd apps/editor-ui
node --import tsx --test tests/effect-panel-contract.test.ts
node --import tsx --test tests/transition-params.test.ts
node --import tsx --test tests/transition-family-coverage-contract.test.ts
node --import tsx --test src/features/editor/transitions/__tests__/family-parity.test.ts
node --import tsx --test src/features/editor/transitions/__tests__/combination.test.ts
```

```
cd rust/export/crates
cargo test -p ner-preflight                     # + export_capability_parity
cargo test -p integration-tests --test phase0_export_gate_guard
```

`export_capability_parity` proves every CPU-dispatchable kind (including all
audio-chain kinds) is visible to the live export preflight and to the
backend-selection analyser.
`phase0_export_gate_guard` reproduces the real Phase 0 gate, verifies the
effect actually changes rendered pixels, and round-trips a real MP4
(ffmpeg encode → decode) to prove the effect survives the codec.

These cover registry→panel wiring, typed defaults per control type, the
public-gate derivation, transition param encoding (colour→R/G/B,
select→index, toggle→0/1), and that no TS family kind silently falls back to
cross-dissolve.
