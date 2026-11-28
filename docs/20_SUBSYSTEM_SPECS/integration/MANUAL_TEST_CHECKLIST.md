# Manual side-by-side test — web (localhost:3000) vs Tauri shell (same URL, native window)

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Rows A6 ("Audio stays in sync ~10s") and E12/E14 ("Playhead smooth, no jitter/drift") remain valid as **manual** gates, but note: A/V drift has never been measured anywhere; the Tauri shell's native `AudioSession` path has no drift correction of its own (the 8 ms clock re-seeks only the legacy `CpalSink` at > 50 ms, `playback_clock.rs:368-383`); the web reference and the shell therefore use different audio engines and may legitimately differ at the drift you can hear. Any pass here is a human-ear verdict, not a measurement; no dropout/underrun telemetry exists to back it.

> Phase 1 rule: FIRST priority is preserving the exact vis behaviors.
> Do NOT fix, migrate, or rewire anything while testing. Record only.
> The diff report at the bottom decides what gets implemented.

## Setup

`tauri dev` starts the frontend **itself** (`beforeDevCommand: pnpm --dir ../editor-ui dev`,
`devUrl: http://localhost:3000` in `tauri.conf.json`). **Do NOT start the editor-ui dev
server separately** — two `next dev` processes race for port 3000; the loser silently moves
to 3001, so the browser and the shell window can end up on *different* servers and the whole
A/B becomes meaningless.

- [ ] From the repo root: `pnpm --dir apps/desktop dev`
      → builds the shell, starts the editor-ui dev server on http://localhost:3000, and opens
        the Tauri window **already pointed at that URL**.
- [ ] In a normal browser, open **http://localhost:3000** → this is the frozen web reference.
      It is the *same server* the shell is showing — that is the point ("same URL, native window").
- [ ] Wait for BOTH to finish their first compile before comparing. The first `next dev`
      compile is slow; a half-compiled page shows blank and reads as a false parity failure.
- [ ] Same fixture project loaded in both (same clips, tracks, transitions)
- [ ] Same viewport size (1600×900) for both windows — the shell is 1600×900 by config
      (`tauri.conf.json`); size the browser to match.

## What changed since this checklist was written (GATE 1)

Two native surfaces are now wired into the shell. Know which is on before you
attribute a difference to the wrong one:

| Surface | Default | How you control it | What it changes |
|---|---|---|---|
| **Native transport** | **ON in the shell**, automatically | no control | The Rust engine owns the playback clock; the web playhead drivers stand down (I.1). The web build is unaffected. |
| **Native preview** | **OFF**, opt-in | monitor strip → VIEW zone → the **Native** button | The program monitor paints the Rust render pipeline's frames instead of the React composition. |

Two consequences for how you run this:

1. **Sections A–D in the shell already exercise the native transport.** There is no
   switch for it. If playback in the shell is wrong — jitter, double-advance, drift,
   a seek that doesn't land — that is the *transport*, not the preview. Say so in the
   report; they are different subsystems.
2. **The Native button must NOT exist in the browser.** It renders only inside the
   shell. If you can see it at http://localhost:3000, that is an I.6 inertness break —
   record it as **X0** before anything else, because it means the frozen reference
   was modified.

## A. Playback

| # | Flow | Web result | Tauri result | Match? |
|---|---|---|---|---|
| A1 | Play / pause (space + transport buttons) | | | |
| A2 | Scrub playhead on ruler (drag) | | | |
| A3 | Step frame fwd/back | | | |
| A4 | Playback rate change | | | |
| A5 | Loop mark-in/out region | | | |
| A6 | Audio stays in sync ~10s | | | |
| A7 | Preview transport timecode `MM:SS:mmm\|F:N` | | | |

## B. Timeline edits

| # | Flow | Web result | Tauri result | Match? |
|---|---|---|---|---|
| B1 | Select clip (click), multi-select | | | |
| B2 | Drag clip horizontally (move) | | | |
| B3 | Drag clip across lanes / new-track ghost | | | |
| B4 | Trim left/right edge (incl. shift = full recovery) | | | |
| B5 | Razor split at playhead / at click | | | |
| B6 | Ripple delete | | | |
| B7 | Undo / redo (120-step history) | | | |
| B8 | Zoom slider + fit, scroll/pan | | | |
| B9 | Markers add / drag / seek | | | |
| B10 | Track lock / mute / hide, add / delete track | | | |
| B11 | Copy / cut / paste at playhead | | | |

## C. Transitions

| # | Flow | Web result | Tauri result | Match? |
|---|---|---|---|---|
| C1 | Open transition picker, all entries render | | | |
| C2 | Drag/apply transition onto cut | | | |
| C3 | Bridge renders on timeline + resize handles | | | |
| C4 | Inspector: duration / alignment / easing | | | |
| C5 | Preview plays through transition without flash | | | |
| C6 | Undo removes transition cleanly | | | |

## D. Panels / chrome (visual parity sweep)

| # | Area | Web | Tauri | Match? |
|---|---|---|---|---|
| D1 | Navbar / menubar / toolbars | | | |
| D2 | Source + Project panels | | | |
| D3 | Preview + keyframes | | | |
| D4 | Effect Controls / text / subtitle tabs | | | |
| D5 | Transition panel | | | |
| D6 | Notices / dialogs / shortcuts modal | | | |
| D7 | Panel expand (genie) / fullscreen / resize | | | |

## E. Native bridge surfaces (GATE 1) — SHELL ONLY

> Run these in the Tauri window only. Each row states an explicit *expected* result, so a
> failure is unambiguous instead of a matter of taste. Automation cannot certify any of
> this: it is WebView rendering, real pointer input and a real audio device.

### E1–E4 · The preview switch itself

| # | Flow | Expected | Result | Pass? |
|---|---|---|---|---|
| E1 | Find the **Native** control | Present in the monitor strip's VIEW zone, right of the clip-scale control. A small status dot; dim when off | | |
| E2 | Look for it in the browser | http://localhost:3000 shows **no** such control anywhere. Visible there ⇒ **X0** (I.6 broken) | | |
| E3 | Click it with the transport **playing** | Dot lights, playback continues uninterrupted, the monitor changes source | | |
| E4 | Click it with the transport **paused** | A frame appears **without pressing play**. A dead-looking switch here is a defect | | |

### E5–E8 · While paused — the on-demand path

| # | Flow | Expected | Result | Pass? |
|---|---|---|---|---|
| E5 | Preview ON, paused, drag the playhead on the ruler | The monitor follows the drag. Intermediate positions **may be skipped** — it renders the latest, not every step. That is deliberate, not lag | | |
| E6 | Step one frame at a time (arrow keys) | Advances/retreats exactly one frame per press | | |
| E7 | Drag fast, then stop | Settles on where you **stopped**, never on an earlier position | | |
| E8 | Pause during playback | Shows the frame at the pause position, not the last one before the pause landed | | |

### E9–E11 · Turning it off, and judging fidelity

| # | Flow | Expected | Result | Pass? |
|---|---|---|---|---|
| E9 | Click **Native** again | The web renderer returns **exactly** — no frozen native raster left on top, no black frame, no flicker | | |
| E10 | Preview ON; compare a still against the web build at the same timecode | Same framing, same content, same position. **Expect the native one to be softer** — it streams at a 640px longest edge and is upscaled to the monitor. Record **content** differences only; softness is the streaming budget, not a parity defect | | |
| E11 | A portrait or square project (e.g. 1080×1920) | Fills the monitor without letterboxing or stretching — the streamed size follows the canvas aspect | | |

### E12–E15 · Transport authority (native by default in the shell)

| # | Flow | Expected | Result | Pass? |
|---|---|---|---|---|
| E12 | Play ~10s and watch the playhead | Smooth and monotonic. **No jitter, no stutter, no jumping backwards** — any of those means two clocks are writing (I.1) | | |
| E13 | Pause mid-playback | Lands immediately and stays; the timecode stops where the picture stops | | |
| E14 | Drag the ruler during playback | Playhead follows the drag and resumes from the drop point | | |
| E15 | Compare timecode to the web build at the same content position | Same `MM:SS` for the same frame | | |

### E16 · Failure is visible, not silent (best-effort)

| # | Flow | Expected | Result | Pass? |
|---|---|---|---|---|
| E16 | Make the preview command fail (e.g. toggle with the engine in a bad state) | The switch shows the failure — red dot, explanatory tooltip — and **stays where it was**. It must never read "on" for a preview that never started | | |

### E17–E20 · Execution proof (Fix 7) — proving which path actually ran

The playback surfaces fall through to the TypeScript implementation whenever the
native path is unavailable, and the editor keeps working, so "is native actually
running?" cannot be answered by watching the picture. The **Exec** readout (in the
monitor strip's VIEW zone, right of the **Native** button) answers it per surface.

| # | Flow | Expected | Result | Pass? |
|---|---|---|---|---|
| E17 | Look for the **Exec** control in the browser | http://localhost:3000 shows **no** such control. Visible there ⇒ **X0** (I.6 broken) | | |
| E18 | Click **Exec**, read the panel while it says "OFF" | Every surface reads `proof off`, and the panel says **"OFF — nothing is being recorded. This is NOT a pass."** An empty table must never be read as a success | | |
| E19 | Click **turn on**, play for a few seconds, then scrub and step, then reopen the panel | All four surfaces report `native (…, n=…)` — `timeline.transport`, `live.playhead`, `preview.transport`, `player.preview-raster`. Any surface reading `unreached` means it never ran; any reading `typescript` means the native path was **not** taken for that surface | | |
| E20 | Turn the **Native** preview switch **off** (keep Exec on), play again, reopen the panel | `player.preview-raster` flips to `typescript (no-native-frame, …)` while the other three stay `native`. That is the proof working: it distinguishes the two implementations rather than always claiming native | | |

## What section E already has behind it (contract tests, not hardware)

Before you run §E, know which rows are *already* guaranteed by source-level contract tests
(142 assertions across 8 files, all green as of 2026-09-19) and which genuinely need the
GUI/audio device. A row that is contract-covered can only fail here for a hardware/webview
reason — report it as such, not as a logic defect:

| §E row | Behaviour | Contract test that already pins it |
|---|---|---|
| E1 | Control lives in the VIEW zone | `native-preview-toggle-contract`: "the monitor strip renders the toggle in its VIEW zone" |
| E2 | Control is absent in the browser | `native-preview-toggle-contract`: "renders nothing when there is no shell" + hydration test |
| E3 | Toggle while playing doesn't interrupt | `native-preview-toggle-contract`: "mirrors what the shell stored, not what was asked for" |
| E4 | Toggle while **paused** paints a frame | `native-preview-toggle-contract`: "turning it on immediately asks for a frame" |
| E5/E7 | Drag settles on latest, skips intermediates | `native-preview-scrub-contract`: "only the LATEST target survives", "queue is bounded at one" |
| E6 | One frame per key press | `native-transport-driver-contract`: "a single-frame step issues one step_frame call" |
| E8 | Pause lands on the pause frame | `native-transport-driver-contract`: "a tick reporting playing=false hands the playhead back" |
| E9 | Switching off restores the web renderer | `native-preview-overlay-contract`: "renders nothing when no frame has streamed", "stops painting after teardown" |
| E10 | Streaming softness | expected — see the 640px budget note |
| E11 | Portrait/square fills the monitor | **not** contract-covered — visual, hardware-only |
| E12/E14 | Playhead smooth, no jitter/drift | `native-transport-driver-contract`: "while the native clock drives, web drivers cannot write the playhead" |
| E16 | Failure is visible, not silent | `native-preview-toggle-contract`: "a rejected command keeps the previous state and reports the failure" |
| E17 | Exec control is absent in the browser | `native-execution-proof`: "the readout is inert in the browser and mounts in the monitor strip" |
| E18 | "proof off" never reads as a pass | `native-execution-proof`: "the readout reports OFF distinctly, and never as a pass", "unreached is distinct from typescript" |
| E19 | All four surfaces are actually reported | `native-execution-proof`: "all four surfaces are wired at their real decision points" |
| E20 | The proof distinguishes native from TS per surface | `native-execution-proof`: "proofTone distinguishes native, ts, mixed and off" (the `mixed` case is exactly E20) |
| — | The proof cannot change behaviour | `native-execution-proof`: "no gated site reads the proof back to make a decision" (mutation-verified) |

Reproduce the contract layer with:

```
cd apps/editor-ui && ./node_modules/.bin/tsx --test tests/native-preview-*.test.ts \
  tests/native-transport-*.test.ts
```

If a §E row fails here while its contract test passes, the defect is in the **webview or the
device** (real rendering, real pointer, real audio), which is precisely what this gate exists
to catch.

## How to read a failure in section E

Attribute it to the right subsystem before writing it up:

| Symptom | Subsystem | Notes |
|---|---|---|
| Control visible in the browser | I.6 inertness | Hard defect — the frozen reference was modified |
| Switch does nothing while paused | on-demand path | The stream only runs while playing; a paused switch must still paint |
| Switch does nothing at all, while playing | preview stream | `octavius_preview_config` / the render loop, not the scrub path |
| Jitter, drift, backwards jumps in the playhead | **transport**, not preview | Two clocks writing the playhead |
| Picture is soft/blurry | expected | 640px streaming budget — not a defect (E10) |
| Picture has wrong content or framing | render parity | The real thing to chase; note the timecode |
| Stale native raster after switching off | overlay lifetime | The overlay must disappear when no frame is held |

## Diff report (fill AFTER testing — this drives what gets built)

### What's broken (Tauri diverges from web)

| ID | Area | Repro (3 steps max) | Expected (web) | Actual (Tauri) | Screenshot |
|----|------|---------------------|----------------|----------------|------------|
| X1 | | | | | |

### Likely requires native Rust or Tauri API

| ID | Broken item | Native surface needed | Existing crate to reuse | Notes |
|----|-------------|----------------------|-------------------------|-------|
| R1 | e.g. file import via `<input type=file>` | `octavius_pick_media` + `octavius_probe_media` | `octavius-media`, `rfd` | |
| R2 | e.g. export routing | `routeExport` → Tauri command | `ner-*`, `export_manager` | |
| R3 | e.g. project persistence (OPFS/localStorage) | FS + sqlite via Tauri | `persistence_ops` | |

### Verdict

GATE 1 wired the surfaces; this section decides whether GATE 2 passes. The question is
no longer "should we wire read-only bridges" — those are wired and their contract tests
are green. It is whether the **pixels and the clock are right on real hardware**.

- [ ] **GATE 2 PASS** → every row in E has an explicit result, no X0, and no unexplained
      content difference in E10. Proceed to GATE 3 (the three I.6-admitted web fixes +
      the fidelity-audit order).
- [ ] **GATE 2 FAIL** → list the blockers above with their subsystem (see *How to read a
      failure*), and fix them before GATE 3. A transport defect and a preview defect go
      to different places.
- [ ] **Partial** → the surfaces that passed are certified; name the rows that were not
      run. An unrun row is **not** a pass — leave it blank and say so.

- [ ] Decision: what to implement next (one line):
