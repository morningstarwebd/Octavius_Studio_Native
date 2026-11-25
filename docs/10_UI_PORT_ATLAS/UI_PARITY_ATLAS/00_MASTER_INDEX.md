# UI PARITY ATLAS — the definitive React ↔ GPUI editor-UI comparison

> **Mission.** Make it impossible for anyone to claim the React editor UI has not been
> reproduced in GPUI/Rust without first pointing at a measured, evidenced fact in this atlas.
> Every position, size, colour, string, control, state, animation, scroll behaviour and
> interconnection is recorded here, with the React source citation, the GPUI counterpart,
> the capture evidence, and an honest status.

This folder is **documentation and evidence only**. It does not change source code. It is the
single registry that aggregates the deep source research, the browser captures, the native GPUI
captures, the superimpositions and the gap list into one navigable structure.

---

## 1. Read this first (30-second orientation)

1. **What is the target?** The deployed static export at `apps/editor-ui/out` is the visual source
   of truth — not the TypeScript source, not a design file. Source is used only to explain *how*
   something is built. Where source and built export disagree (e.g. Keyboard Shortcuts
   Change/Reset, AI model picker), the **built export wins**.
2. **What is being compared?** The live React editor and the built GPUI/Rust port
   (`apps/native-gpui`), both driven through real-world editing scenarios.
3. **How is comparison done?** See [`01_METHODOLOGY.md`](01_METHODOLOGY.md). Geometry and strings
   are authoritative; superimposed pixel parity is indicative and is never used alone to claim
   success.
4. **Where are the results?** [`06_SUPERIMPOSITION_REGISTRY.md`](06_SUPERIMPOSITION_REGISTRY.md)
   is the dedicated comparison table. [`07_GAP_AND_REMEDIATION_REGISTER.md`](07_GAP_AND_REMEDIATION_REGISTER.md)
   is the work order.
5. **What is the honest baseline?** ~25–35% pixel/UX parity overall at the start of this atlas;
   the shell/navbar/frame geometry was already ~70–90%, but panel *contents* were ~10–25%.
   Post-attribute numbers are recorded in the registry with their evidence.

---

## 2. Folder structure

```
docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/
├── 00_MASTER_INDEX.md                 ← you are here
├── 01_METHODOLOGY.md                  ← how we capture, align, measure, and classify
├── 02_SCENARIO_MATRIX.md              ← 126 real-world interaction scenarios (CDP click paths)
├── 03_COMPONENT_PROFILES.md          ← 1,543 lines: every React component, size, Tailwind→px,
│                                        icons, handlers, interconnections, GPUI counterpart
├── 04_COLOR_AND_GRADIENT_ATLAS.md    ← every token, hex/rgba, gradient, state colour, z-ladder
├── 05_ANIMATION_AND_MOTION_ATLAS.md  ← every duration/easing/trigger, scroll, dock, FLIP/genie
├── 06_SUPERIMPOSITION_REGISTRY.md    ← THE dedicated comparison table + measured results
├── 07_GAP_AND_REMEDIATION_REGISTER.md← every gap → required GPUI change, evidence, priority
├── 08_SCHEMA_AND_DATA_CONTRACTS.md   ← JSON/schema representation, DTOs, bridge contracts
├── 09_CAPTURE_MANIFEST.md            ← every screenshot/crop/measurement with its scenario
├── 10_ELEMENT_IMPLEMENTATION_PROTOCOL.md ← CHECK→IMPLEMENT→VERIFY→SUPERIMPOSE→REGISTER, per element
├── 11_AUTONOMOUS_IMPLEMENTATION_LOOP.md  ← self-driving controller: pick next, recover errors, retry, converge
├── AUTONOMOUS_STATE.json                 ← loop memory (resume after any interruption)
├── SCENARIOS/                        ← per-scenario evidence notes (one file per major workflow)
├── captures/
│   ├── react/       ← fresh CDP captures of the deployed React export
│   ├── gpui/        ← fresh native GPUI captures (both reference viewports)
│   ├── superimpose/ ← 50/50 blends + individual rectified crops
│   └── diffmaps/    ← absolute differences and ×3 amplified differences
├── measurements/    ← JSON: DOM rects, control counts, superimposition metrics
└── tools/           ← reproducible capture + comparison scripts
```

---

## 3. The volumes and what each answers

| # | Volume | The question it answers |
|---:|---|---|
| 01 | Methodology | "How do we know this is accurate, and how do we measure it?" |
| 02 | Scenario matrix | "What do we click, in what order, to exercise the whole editor?" |
| 03 | Component profiles | "How is each React component built, how big is it, and what is its GPUI counterpart?" |
| 04 | Colour & gradient atlas | "What exact colour/gradient/z-index is used here, in every state?" |
| 05 | Animation & motion atlas | "What moves, for how long, with what easing, and how does scrolling tie panels together?" |
| 06 | Superimposition registry | "Where does GPUI match React, where does it not, and by how much?" |
| 07 | Gap & remediation register | "What exactly must change in the Rust code to close each gap?" |
| 08 | Schema & data contracts | "What is the JSON/schema representation and the typed Rust DTO contract?" |
| 09 | Capture manifest | "Which image proves which claim, and where is it?" |
| 10 | Element implementation protocol | "How do I actually fix one button/tab/slider/menu row, end to end?" |
| 11 | Autonomous implementation loop | "How does the loop keep going by itself until the result is appropriate?" |

---

## 4. Evidence classes (read the status of any claim by this legend)

| Class | Meaning |
|---|---|
| `Source` | Verified by reading `apps/editor-ui/src/**` with a `file:line` citation. |
| `DOM` | Measured live in the browser via CDP; recorded in `measurements/*.json`. |
| `Capture` | A screenshot exists in `captures/`; see `09_CAPTURE_MANIFEST.md`. |
| `Superimposed` | A blended/diff image plus a numeric metric exists in the registry. |
| `GPUI-source` | Verified by reading `apps/native-gpui/src/**`. |
| `GPUI-capture` | A fresh native GPUI screenshot exists. |
| `Native-only` | Requires the real Tauri shell (real import, preview frames, waveforms, silence analysis). Cannot be produced in the static browser export. Recorded as `Deferred`, never claimed as done. |
| `Approximation` | GPUI 0.2.2 has no direct equivalent (backdrop-blur, clip-path, FLIP); the closest achievable result is recorded with its exact deviation. |

A surface is **not** "parity" until it is `Source + DOM + Capture + Superimposed + GPUI-capture`.
Anything less is stated honestly.

---

## 5. Relationship to the other documentation sets

- `docs/10_UI_PORT_ATLAS/all-about-front-end/` — the original capture set (99 full screenshots, 63 panel crops,
  87 DOM measurement JSONs, plus the deep audit and the two autonomous prompts). This atlas
  **ingests and cross-links** that evidence rather than duplicating the binaries.
- `docs/10_UI_PORT_ATLAS/gpuui_conversion/` — source-grounded research (`research/*.md`, ~7,310 lines), the panel
  schema specs (`schema/`), and phase progress logs. This atlas **synthesises** those into
  component profiles, colour/motion atlases, and the remediation register.
- `GPUI_PORT_CHECKLIST.md` — an **intent register**, not evidence. Where it says "Implemented"
  but `apps/native-gpui/src/ui/panels.rs` shows a static placeholder, this atlas follows the
  source and records the discrepancy.
- `DEEP_UI_AUDIT_AND_GPUI_GAP.md §4` — the authoritative GPUI gap matrix. This atlas uses it
  as the starting truth and updates from fresh captures.

---

## 6. Reproduction

All capture and comparison tools are checked in under `tools/`:

```powershell
# 1. serve the deployed React export
python -m http.server 3000 --bind 127.0.0.1 --directory apps/editor-ui/out

# 2. start headless Chromium with CDP
& 'C:\Users\jishu\AppData\Local\Chromium\Application\chrome.exe' --headless=new --no-sandbox `
  --window-size=1600,900 --remote-debugging-port=9222 `
  --user-data-dir="$env:TEMP\atlas-chrome" about:blank

# 3. capture a React scenario
node docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/react_capture.mjs file_menu S002_file_menu 1600 900

# 4. capture every GPUI verify state at both viewports
& docs\UI_PARITY_ATLAS\tools\gpui_capture_all.ps1

# 5. superimpose a surface (explicit rects, documented alignment)
python docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/compare_manual.py `
  docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/captures/react/S001_base.png `
  docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/captures/gpui/G000_base_1600x900.png `
  source_content 8 82 390 340 28 110 470 380 source_content
```

---

## 7. Honest scope statement

This atlas documents and compares the **UI shell and editing experience** of the editor. The
following native-only surfaces are explicitly out of scope and are recorded as `Deferred`, not
as missing or as done: VCS, real preview frames, the export runner, screen capture, real media
import (`octavius_ingest_blob_*`), waveform generation and silence-analysis results. GPUI 0.2.2
cannot reproduce CSS `backdrop-blur`, `clip-path` or FLIP natively; those animations are recorded
as `Approximation` with the closest achievable result. No claim in this atlas should be read as
"production-ready" merely because code compiles or an image looks close.
