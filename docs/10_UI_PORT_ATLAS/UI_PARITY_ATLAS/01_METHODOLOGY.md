# 01 — Comparison methodology

This document defines exactly how a claim in the atlas is produced. It exists so that a number in
the registry can be challenged and reproduced, and so that no one mistakes an indicative metric
for proof of pixel parity.

---

## 1. The reference (what "correct" means)

| Source | Authority | Why |
|---|---|---|
| `apps/editor-ui/out` (deployed static export) | **Visual source of truth** | It is what actually ships. It already differs from source: Keyboard Shortcuts `Change`/`Reset` and the AI model picker exist in TSX but not in the built export. |
| `apps/editor-ui/src/**` | Behavioural / structural arbiter | Explains how a component is built, its classes, handlers, default state and connections. Never overrides the built export on appearance. |
| `docs/10_UI_PORT_ATLAS/all-about-front-end/measurements/*.json` | Authoritative geometry | 87 machine-readable DOM measurements captured from the live export. |
| `docs/10_UI_PORT_ATLAS/gpuui_conversion/research/*.md` | Deep source research | ~7,310 lines of verbatim Tailwind→px, strings, icons, commands; used to write volumes 02–05. |
| `apps/native-gpui/src/**` | The implementation under test | What we are judging. |

**Rule:** if a doc, a screenshot, and source disagree, re-derive from a clean built-export state.
Injection artifacts are not app behaviour (see §4).

---

## 2. Viewports, DPI and the capture geometry problem

Two reference viewports: **1600×900** and **1536×864**, both **DPR 1**.

| Capture side | Dimensions actually produced | Reason |
|---|---|---|
| React (CDP `Emulation.setDeviceMetricsOverride`) | exactly 1600×900 or 1536×864 | Full viewport, no OS chrome. |
| GPUI (`capture-native.ps1`) | client area ≈ 1539×844 at "1600×900", 1536×844 at "1536×864" | Captures the window **client** rect, excludes OS title bar; GPUI logical px are device-scaled. |

Consequences that must be respected:

1. **Never subtract full frames.** A naive React−GPUI full-image diff reports a large false delta
   because of the chrome offset and the different panel proportions. The automatic
   phase-correlation attempt in `tools/compare.py` produced a weak peak (score 0.013) and a false
   origin `(0,0)`; that metric is rejected and the tool is retained only to document the failure.
2. **Align by logical surface, not by pixel coordinate.** `tools/compare_manual.py` takes an
   explicit rect for the same logical surface on each side, resamples the GPUI crop to the React
   crop size, and computes metrics. The rect pair is recorded in every result JSON.
3. **`viewport_size()` is logical; `px()` is logical × scale.** The earlier scaling fix removed a
   redundant `/ scale` division. Do not reintroduce it to "fix" a measured mismatch.
4. Geometry parity is verified **separately** against `measurements/*.json` (≤1 px), not inferred
   from the pixel metric.

---

## 3. Capture pipelines

### 3.1 React — CDP against the deployed export
`tools/react_capture.mjs`:
1. Connect to Chromium CDP on `127.0.0.1:9222`.
2. Set device metrics (viewport + DPR 1).
3. Navigate to `http://127.0.0.1:3000/` (the static export).
4. Inject a realistic project into `localStorage['acs_project_v1']` and **reload** (the reload is
   mandatory — the app loads state into memory at boot; injecting after boot without reloading
   produces an empty editor).
5. Run the named scenario action via `Runtime.evaluate` (awaitPromise, returnByValue).
6. `Page.captureScreenshot` → `captures/react/<name>.png`.
7. Record DOM rects, tab states, button/input counts into `measurements/<name>.json`.

`tools/react_capture.mjs` was verified with a base capture: injection produced 4 clips (2 video,
1 audio, 1 text), 2 media videos + 1 audio asset, 3 markers, 3 applied effects on clip 1
(Lumetri Color, Gaussian Blur, Crop), and a selected clip — confirmed visually in
`captures/react/S001_base.png`.

### 3.2 GPUI — native window capture
`tools/gpui_capture_all.ps1` wraps `verify/capture-native.ps1`, launching
`D:\octavius-tauri-target\debug\octavius-gpui.exe` with the environment variable
`OCTAVIUS_GPUI_VERIFY=<state>`. `main.rs` applies `shell.apply_verify_state()` and
`timeline_view.apply_verify_state()` before the first frame, which makes captures reproducible.

14 states × 2 viewports = 30 captures, all successful:

`base, menu, menu-rails, export, shortcuts, no-source, no-right, expand-source, expand-timeline,
clip_context, label_submenu, track_context, scopes, keyframes, both`

The native video surface is an owned `WS_POPUP`; `capture-native.ps1` captures the client rect by
`CopyFromScreen` with a `PrintWindow` fallback. Fail-closed behaviour hides the surface whenever
an overlay/menu/dialog/drawer is active.

---

## 4. Injection caveats — artifacts to never mistake for behaviour

The synthetic project must satisfy storage-validation quirks to be accepted:
- `details.src` must be **non-`blob:`** (a plain `http://` URL is used);
- `mediaAssets` must be an **array**;
- text clips need a `text://` token.

Known artifacts observed in earlier captures, explicitly excluded from verdicts:
- one clip displaced to `x = 1443`;
- some captures show the **second** video clip (0 effects) rather than the first (3 effects);
- thumbnails, waveforms, preview frames and silence-analysis results are absent because native
  ingest (`octavius_ingest_blob_*`) cannot run off-shell. The Program Monitor correctly says
  `Preview is available in the desktop app`.

When a measurement looks odd, re-derive it from React source and a clean state before recording it.

---

## 5. The six comparison dimensions

Every surface is judged on all six. A pass on one is never reported as a pass on the surface.

| Dimension | Source of truth | Pass condition |
|---|---|---|
| **Geometry** | `measurements/*.json`, panel specs | x/y/w/h within **1 px** at both viewports; z-order matches the documented ladder (Label submenu z re-measured before encoding — observed `110` is suspect). |
| **Strings** | Built export + `research/*.md` | Exact text, including casing, `Frame --/--`, `00:00:00:00`, `0 animated`, empty-state copy, disabled tooltips. No "close enough". |
| **Controls** | DOM counts + component profiles | Exact button/checkbox/input/slider/card counts and exact value models (min/max/step/default/unit). |
| **State/behaviour** | Scenario matrix | Default open/closed, hover-reveal, disable/checked, click path, keyboard/Escape, drag outcomes. |
| **Animation** | Motion atlas | Duration, easing, trigger, properties; GPUI 0.2.2 approximations recorded with deviation. |
| **Colour** | Colour atlas | Exact hex/rgba; `0xRRGGBBAA` notation in GPUI; gradients approximated explicitly. |

---

## 6. Superimposition metrics (and what they are NOT)

`tools/compare_manual.py` produces, for a rect pair on the same logical surface:
- `captures/superimpose/<name>_blend.png` — 50/50 alpha blend (misalignment shows as ghosting);
- `captures/diffmaps/<name>_diff.png` and `_diff_x3.png` — absolute difference, ×3 amplified;
- `<name>_react_crop.png` and `<name>_gpui_crop.png` — the rectified inputs;
- `measurements/<name>_compare.json` — MAE (0–255), **indicative** parity
  `100 × (1 − MAE/255)`, dominant-colour means and delta, rect pair, and the alignment note.

**These parity percentages are indicative only.** They are sensitive to the manual rect choice and
to resampling. They are a triage tool for *where to look*, never a proof of ≤1 px geometry and
never a substitute for the string/control/state checks. Any "suspiciously clean" score (an exact
0 delta, or a too-perfect number) must be root-caused, not reported as success.

Baseline superimposition results recorded in this pass (manual rect alignment, 1600×900):

| Surface | MAE | Indicative parity | Dominant-colour delta |
|---|---:|---:|---:|
| source_content | 1.459 | 99.43% | 0.49 |
| program_content | 17.513 | 93.13% | 17.61 |
| transitions_list | 11.048 | 95.67% | 3.75 |
| navbar | 21.937 | 91.40% | 5.84 |
| media_panel | 11.469 | 95.50% | 0.75 |
| timeline_header | 11.592 | 95.45% | 1.32 |

The high colour delta on `program_content` is the known native-preview gap
(`Preview is available in the desktop app` vs a black/empty preview frame), not a theme error.

---

## 7. Classification states (use exactly these eight)

`Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested ·
Independently audited · Deferred · Not implemented`

Additionally, implementation classification (from the per-surface loop):
`Missing · Placeholder · Wrong model · Wrong geometry · Near · Correct`.

Example: a hardcoded 5-lane keyframe panel where React has 7 is `Implemented` in the code sense
but `Wrong model` in the parity sense — report both, never just "Implemented".

---

## 8. Guard/mutation discipline

For every automated check added to the comparison tooling:
1. Break the check deliberately (e.g. swap a rect, corrupt a string, change a count).
2. Confirm the check **reddens**.
3. Restore, confirm it greens.
4. Record the mutation result.

A check that stays green when broken asserts the wrong thing and must be rebuilt. This applies in
particular to the ≤1 px geometry checks and the exact string/count comparisons.

---

## 9. Quirks that must be preserved (parity means faithful to a flawed build)

- 16 px vertical resize seams between panels.
- Rotoscope panel at `(396,924,1180,820)` — off-viewport.
- ~50 stubbed menu items with disabled styling and `Currently not available` tooltips.
- Label submenu observed z-index `110` (re-measure before encoding).
- Source-only controls absent from the built export (Keyboard Shortcuts Change/Reset, AI model
  picker) — do not "restore" them.

Reproducing a quirk is a **pass**; fixing it is a regression against the target.

---

## 10. Verification sequence (order is binding)

1. `cargo check` per edit; 2. targeted test; 3. affected crate at end of a work package;
4. fresh build + run of `apps/native-gpui`; 5. capture at both viewports, DPR 1;
6. per-panel geometry/string/count check, then superimposition; 7. mutation-check guards;
8. record in `PARITY_LEDGER.md` and this atlas with verbatim test tails.

Never count killed or incomplete runs. Never claim green without verbatim output.
