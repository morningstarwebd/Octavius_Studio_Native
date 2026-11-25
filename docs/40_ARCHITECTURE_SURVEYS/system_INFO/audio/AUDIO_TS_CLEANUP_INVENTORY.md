# TypeScript Audio Cleanup Inventory (Milestone 6)

> **Verification addendum — 2026-11-09 (audio engine re-audit).** The P5 end state (Rust sole execution authority) is confirmed in code: audible preview = `AudioSession`; meters tap via `octavius_audio_session_tap` @ 20 Hz; analysis drawer calls `ner_audio::analysis`; `preview-mixer.ts` and the worklet processors remain as dev/test mirrors only. Corrections and untracked facts as of this date:
> - `audio/time-stretch/apply.ts:103` remains the one unimplemented native capability (WSOLA; native time-stretch does not exist).
> - The class table above does not track JS-side audio state: the timeline waveform caches (`audioDataCache` / `nativeAudioDataCache` in `timeline/items/audio-waveform.tsx`) are **unbounded module-level Maps**; native analysis pyramids are transient and never persisted; `octavius_audio_waveform_bytes` is capped at 32 MiB per call and is project-scoped.
> - The P2 blocker "hardware playback verification" has **never been performed** — no on-device test of the native path exists in this repo; treat all hardware claims (this doc and elsewhere) as unverified.
> - `is_supported_kind` vs registry drift (residual-risk #3) has not been re-checked; no parity test enforces it.
> - No performance figures exist anywhere in this inventory; per-effect CPU costs are unmeasured.

> **STATUS (P5 complete): the proposal below has been executed.**
> Rust is now the sole audio execution authority for playback, effect racks,
> automation, live analysis and silence measurement. The removals are:
> `audio/audio-engine.ts`, `panels/audio-monitor.tsx`, `data/audio.ts`,
> `audio/automation/schedule-webaudio.ts`, `engine/audio-preview.ts`
> (deleted); `audio/preview-mixer.ts` reduced to pure transport helpers with
> the `previewAudioMixer` singleton gone; the automation-scheduling block
> removed from `audio/graph/clip-effects.ts`; `registerAudioDspProcessors`
> turned into an explicit refusal. Browser Web Audio that remains is dev/test
> only, unreferenced, or the non-playback media-extraction utility — see the
> P5 report. The table below is the original pre-migration evidence and is
> retained for traceability; where it says a module is "still live", read the
> P5 report for its final disposition.

- Branch: `audio-effect-cleanup`
- Scope: every TypeScript module on, or adjacent to, the editor audio path.
- Method: module graph resolved with a Node script that walks
  `apps/editor-ui/src`, parses `import … from`, dynamic `import()` and
  `require()`, and resolves `@/` + relative specifiers against real files
  (including `index.ts` barrels). "Importers" below is that resolved count,
  not a text match — a shared basename like `types.ts` is not conflated.
- Totals: **46 files, 11,324 lines**. `features/editor/audio/**` alone is
  22 files / 6,157 lines.

## How to reproduce

```bash
cd apps/editor-ui
# resolved-importer count + line count for the whole audio surface
node -e '<the walker described above>' \
  features/editor/audio features/editor/bridge/native-audio \
  features/editor/bridge/native-waveform features/editor/panels/audio- \
  features/editor/engine/silence-detection features/editor/data/audio \
  features/editor/ai/tools/audio-tools features/editor/ai/tools/silence-modes
```

## Classification legend

| Class | Meaning | Action |
| --- | --- | --- |
| **A** | Presentation only — panels, scopes, meters, AI tool definitions. Never in the audio signal path. | Keep. |
| **B** | DSP/logic that now has a native (Rust) equivalent **but is still on the live browser path**. | Move the consumer to native, then delete the TS module. |
| **C** | Unreferenced code — no importer in `src/` or `tests/`. | Safe to delete **after approval**. |
| **D** | Compatibility / persistence code (legacy shapes, migration, serialized contracts). | Keep permanently. |
| **E** | Typed native bridge / IPC surface. | Keep permanently. |
| **F** | Test & verification harness (dev-only, stripped from production bundles). | Keep. |
| **G** | Presentation-only math (graph layout, scale mapping) that is not audio DSP. | Keep. |
| **H** | Blocked: the native capability does not exist yet, so this TS module is still the only implementation. | Keep until the Rust gap closes. |
| **I** | Registry metadata, defaults, presets, catalogs, shared contract types. Single source of truth for the UI and for the project format. | Keep permanently. |
| **J** | Mixed ownership — removal needs a product/design decision first. | Decide, then re-classify. |

## Summary by class

| Class | Files | Lines | Share of lines |
| --- | --- | --- | --- |
| A presentation | 6 | 1,518 | 13% |
| B native-equivalent, still live in TS | 12 | 4,799 | 42% |
| C unreferenced | 3 | 706 | 6% |
| D compatibility | 0 | 0 | — |
| E native bridge | 3 | 493 | 4% |
| F test harness | 4 | 504 | 4% |
| G presentation math | 1 | 251 | 2% |
| H blocked on a Rust gap | 2 | 411 | 4% |
| I registry / types | 15 | 2,642 | 23% |
| J needs a decision | 0 | 0 | — |

**The headline:** only 706 lines (6%) are removable today, and that is code
nothing imports. The 4,799 lines of real DSP are all still wired into the
browser preview: exporting is native, previewing is not. Until the preview
path is switched to the native `AudioSession`, deleting those modules would
break playback.

## The live audio spine (evidence for class B)

```
editor.tsx
  └── audio/test-harness/mount (dev-only, dynamic import, gated)
        └── audio/test-harness/audio-test-api
              ├── audio/time-stretch/{apply,wsola}      ← H (only consumer)
              ├── audio/loudness/normalize              ← B (only consumer)
              ├── audio/measure/fixtures[+runtime]      ← F
              └── audio/graph/clip-effects              ← B

panels/components/analysis-drawer.tsx        (native-first since M3)
  ├── bridge/native-audio-analysis-client     ← E
  └── audio/measure/source-measure            ← B (fallback)

panels/components/audio-effect-graph.tsx
  ├── audio/preview-mixer                     ← B (browser AudioContext mixer)
  ├── audio/measure/analyze                   ← B
  └── audio/dsp/math                          ← G (drawing math)

panels/audio-analysis-engine.ts              ← A (scope drawing)
  └── audio/preview-mixer                     ← B

audio/preview-mixer  →  audio/graph/clip-effects  →  audio/graph/graph-compiler
                     →  audio/automation/resolve-automation → schedule-webaudio
                     →  audio/graph/node-factory           → audio/dsp/processors
```

`audio/audio-engine.ts` (600 lines) sits outside this spine: nothing imports it.

## File-by-file inventory

| # | File (under `apps/editor-ui/src/features/editor/`) | Lines | Importers | Class | Native replacement / notes |
| --- | --- | --- | --- | --- | --- |
| 1 | `audio/audio-engine.ts` | 600 | **0** | **C** | Superseded by `preview-mixer.ts`. Zero references in `src/` and `tests/`; the only mention of its name is inside its own and `dsp/processors.ts`'s comments. Removable now. |
| 2 | `panels/audio-monitor.tsx` | 45 | **0** | **C** | Only file that imports `audio-scope.tsx` from this entry point; nothing imports it. Removable now. |
| 3 | `data/audio.ts` | 61 | **0** | **C** | Hard-coded demo `AUDIOS` catalog with CDN URLs (`IAudio[]`). Unreferenced sample data, not registry. Removable now. |
| 4 | `audio/preview-mixer.ts` | 903 | 3 | **B** | `octavius-playback::AudioSession` + `render_project_audio` (M1). Live browser path: analysis drawer, effect graph, scope engine all call it. Highest-value migration, highest risk. |
| 5 | `audio/dsp/processors.ts` | 947 | 1 | **B** | `ner-audio` rack (28 kinds, `build_rack`, hard-fail on unknown kind). Still the preview implementation via `node-factory`. |
| 6 | `audio/graph/clip-effects.ts` | 307 | 4 | **B** | `octavius-playback::audio_export` (snapshot → native clip chain). |
| 7 | `audio/graph/graph-compiler.ts` | 188 | 1 | **B** | `build_rack` ordering; native refuses unrenderable graphs at export. |
| 8 | `audio/graph/node-factory.ts` | 321 | 1 | **B** | Native `Stage` constructors. |
| 9 | `audio/graph/graph-validator.ts` | 201 | 3 | **B** | Native preflight/refusal gates. Note: validator messages are user-facing, so the UI needs a native diagnostic string before this can go. |
| 10 | `audio/automation/resolve-automation.ts` | 197 | 2 | **B** | M2 native automation evaluator (`octavius-playback`). |
| 11 | `audio/automation/schedule-webaudio.ts` | 191 | 1 | **B** | M2 native scheduling; known issue: `scheduleLane`/`sampleLane` easing mismatch. Fix the mismatch **before** deleting the TS reference behaviour. |
| 12 | `audio/measure/analyze.ts` | 455 | 6 | **B** | `ner-audio::analysis` (M3): levels, waveform pyramid, spectrum, LUFS/true-peak, stereo. Native already wired in the analysis drawer. |
| 13 | `audio/measure/source-measure.ts` | 125 | 4 | **B** | Same as above (`analyze_file` + asset resolution). Currently the drawer's fallback; the effect-graph panels still use it directly. |
| 14 | `audio/loudness/normalize.ts` | 172 | 1 (dev harness) | **B** | Native `normalize` / `loudness-normalize` rack stages with injected `__measuredPeakDb`/`__measuredLufs`. Known issue: the 0..1 volume heuristic must be settled natively first. |
| 15 | `engine/silence-detection.ts` | 792 | 3 | **B** | `ner_audio::analysis::detect` (`silence_regions`, `DetectOptions`, 4096-region cap, M3). Consumers: AI tools + the auto-cut panel, which need a native region→edit mapping before removal. |
| 16 | `audio/time-stretch/wsola.ts` | 285 | 1 | **H** | **No Rust equivalent.** Time-stretch is the one DSP gap in the migration. Keep. |
| 17 | `audio/time-stretch/apply.ts` | 126 | 1 | **H** | Same as above (glue for WSOLA). |
| 18 | `audio/test-harness/audio-test-api.ts` | 227 | 1 | **F** | Dev-only `window.__audioTest`. |
| 19 | `audio/test-harness/mount.ts` | 47 | 1 | **F** | Dynamic import from `editor.tsx`, gated on `DEV` / `__AUDIO_TEST__` / `?audioTest=1`; stripped from production builds. |
| 20 | `audio/measure/fixtures.ts` | 217 | 2 | **F** | Synthetic fixtures for the harness. |
| 21 | `audio/measure/fixtures-runtime.ts` | 13 | 1 | **F** | Runtime fixture glue. |
| 22 | `bridge/native-audio-analysis-client.ts` | 202 | 1 | **E** | Added in M3 — typed report mirroring `AnalysisReport`; 7 contract tests. |
| 23 | `bridge/native-audio-transport.ts` | 212 | 3 | **E** | Typed IPC for the native audio session. |
| 24 | `bridge/native-waveform-client.ts` | 79 | 1 | **E** | Typed waveform IPC. |
| 25 | `audio/diagnostics.ts` | 125 | 3 | **A** | Health banner text/clipping diagnostics for the UI. |
| 26 | `panels/audio-analysis-engine.ts` | 445 | 5 | **A** | Scope drawing engine (canvas), reads mixes from `preview-mixer`. |
| 27 | `panels/audio-scope.tsx` | 233 | 2 | **A** | Scope component. |
| 28 | `panels/audio-graph-panel.tsx` | 166 | 1 | **A** | Audio graph panel shell. |
| 29 | `panels/audio-graph-mount.tsx` | 10 | 1 | **A** | Mount shim. |
| 30 | `ai/tools/audio-tools.ts` | 539 | 1 | **A** | AI tool definitions (agent surface), not DSP. |
| 31 | `ai/tools/silence-modes.ts` | 27 | 2 | **A** | Mode labels/enums for the silence tools. |
| 32 | `audio/dsp/math.ts` | 251 | 2 | **G** | Imported only by the effect-graph panels: layout/curve math. Not audio DSP. |
| 33 | `audio/automation/types.ts` | 118 | 15 | **I** | Shared automation contract types (registry + UI + mixer). |
| 34 | `audio/graph/types.ts` | 141 | 14 | **I** | Shared graph node/edge types. |
| 35 | `data/audio-effects/registry.ts` | 286 | 2 | **I** | Effect registry: ids, kinds, params, defaults. The single source of truth the native rack must stay aligned with (`is_supported_kind`). |
| 36 | `data/audio-effects/types.ts` | 129 | 9 | **I** | Registry types. |
| 37 | `data/audio-effects/presets.ts` | 9 | 1 | **I** | Preset barrel. |
| 38 | `data/audio-effects/index.ts` | 16 | 1 | **I** | Barrel. |
| 39 | `data/audio-effects.ts` | 8 | 20 | **I** | Re-export shim (20 importers). |
| 40 | `data/audio-effects/categories/volume.ts` | 163 | 2 | **I** | Catalog entries + defaults. |
| 41 | `data/audio-effects/categories/eq.ts` | 258 | 2 | **I** | Catalog entries + defaults. |
| 42 | `data/audio-effects/categories/dynamics.ts` | 284 | 2 | **I** | Catalog entries + defaults. |
| 43 | `data/audio-effects/categories/cleanup.ts` | 167 | 2 | **I** | Catalog entries + defaults (also `gate-expander`, `de-hum`, `de-click`). |
| 44 | `data/audio-effects/categories/creative.ts` | 198 | 2 | **I** | Catalog entries + defaults. |
| 45 | `data/audio-effects/categories/delay-reverb.ts` | 606 | 2 | **I** | Catalog entries + defaults. |
| 46 | `data/audio-effects/categories/spatial.ts` | 159 | 2 | **I** | Catalog entries + defaults (`stereo-tools` pan lives here). |
| — | `data/audio-presets.ts` | 73 | 2 | **I** | Preset catalog shared with the UI. |

(46 numbered entries; `data/audio-presets.ts` is the last row and is included in
the per-class totals above.)

## What must be preserved regardless of class

Explicitly protected by the migration brief, and confirmed present in the set
above:

- Audio panels and controls (`panels/audio-*`, `panels/components/analysis-drawer.tsx`,
  `panels/effect-controls/**`, `panels/components/audio-fx/**`).
- Registry metadata, effect ids, parameter definitions and defaults
  (`data/audio-effects/**`) — these define the project format contract.
- Presets (`data/audio-effects/presets.ts`, `data/audio-presets.ts`).
- Keyframe editor and automation UI (keyframe panel + `audio/automation/types.ts`).
- Graph renderers and presentation-only math (`dsp/math.ts`,
  `panels/audio-analysis-engine.ts`, `audio-scope.tsx`).
- Typed native transport bridge (`bridge/native-audio-*.ts`) — including the new
  analysis client from M3.
- Compatibility code (legacy keyframe shapes, `volume` percent semantics) — see
  `docs/40_ARCHITECTURE_SURVEYS/system_INFO/audio/AUDIO_DSP_CONTRACT.md`.

## Proposed sequence (each step is independently reviewable)

**P0 — unreferenced code (3 files, 706 lines).** Delete `audio-engine.ts`,
`panels/audio-monitor.tsx`, `data/audio.ts`. Evidence: resolved importer count
is 0 in both `src/` and `tests/`. No behaviour change is possible, and
`npx tsc --noEmit` + the editor build are the only checks needed.

**P1 — analysis & measurement (B: analyze, source-measure, silence-detection).**
Extend the M3 pattern (native-first with the TS fallback intact) to the
effect-graph panels and the auto-cut/AI tools. Delete the TS modules only after
every consumer calls the native client. Unlocks ~1,372 lines.

**P2 — preview mixer & effect graph (B: preview-mixer, dsp/processors,
graph/*, automation/*).** Requires the browser preview to play through the
native `AudioSession` instead of `AudioContext`. This is the largest and
riskiest step (~3,200 lines) and it is the one that would actually remove DSP
duplication. Blocked on: native WSOLA (for time-stretch parity), the
`scheduleLane`/`sampleLane` easing mismatch, and hardware playback verification.

**P3 — normalize (B).** Only after the 0..1 volume normalization heuristic is
settled natively; the module has no production consumer left at that point and
becomes class C.

**Never** — classes A, E, F, G, I. Deleting registry metadata or presets would
change project compatibility; deleting the bridge or harness would remove the
verification surface.

## Residual risks / open questions

1. **Bundle reality vs. source inventory.** `wsola.ts`, `apply.ts`,
   `loudness/normalize.ts` and `measure/fixtures*.ts` are reachable only through
   the dev/test harness (`F`), so they are already tree-shaken out of production
   builds. They still count as unimplemented native capability (H) and must not
   be deleted while they are the only test reference.
2. **Native diagnostic strings.** `graph-validator.ts` produces user-facing
   messages. Native export refuses with developer-oriented text
   ("… has no native implementation … export refused rather than silently
   dropping the effect"). Before P2, the native refusal needs a user-facing
   message or the UI loses information.
3. **`is_supported_kind` drift.** The native whitelist (29 kinds) and the
   registry (this inventory) are maintained in two places. A parity test that
   compares them is not part of this campaign; it should be added before P2.
4. **No J cases were found.** Every module had an unambiguous owner once the
   resolved import graph was available.
