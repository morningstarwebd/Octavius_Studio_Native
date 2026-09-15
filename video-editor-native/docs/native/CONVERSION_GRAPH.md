# Conversion work graph — agent navigation only (never ships)

> Plan §1.5: parity docs = audit/checklist evidence only. This file is the
> agent's node map (N0–N15). Golden reference `../video-editor/` is FROZEN.

- [x] **N0 Harness** — scaffold + per-node checklists + failing-first parity tests.
  Evidence: `cargo test` green on scaffold; `verify/N*_*.md` checklists exist.
- [x] **N1 Shell** — import-tree doc + `ui/main.slint` (Rust-owned absolute px,
  window pinned via set_size) + navbar/menubar/timeline/toolbars/notices +
  app_state/shell_bindings + apps/desktop. Logical geometry @1600×900 is
  proven by `tests/render.rs`; post-resize contract is proven by
  `shell_bindings`; shortcuts mod+z/shift+Z/y wired. Original OS pixel
  measurements are superseded by scale-1 headless evidence after the cycle-04
  DPI audit; gaps N1-F6/F9/F10 remain, N1-F7 icons closed.
  Gate verdict: PASS (verify/N1_SHELL.md), with headless logical evidence.
- [ ] **N2 UI kit** — IN PROGRESS. Done: theme tokens EXACT (globals.css),
  primitives batch 1 (button/input/checkbox/switch/slider/tabs/tooltip/dialog/
  separator/kbd/label/badge), toolbars.slint (rail/media/meter TS colors),
  notices TS-exact, color utils ported (colorpicker.rs incl. tinycolor-min +
  validGradient + DEFAULT_COLORS/RADIALS_POS), ui_tokens.rs contract,
  N2-ICONS for every currently-mounted shell/toolbar icon (Lucide/custom
  vectors + headless raster tests).
  Remaining: color-picker visual UI, ui batch 2 (drawer/dropdown/popover/
  select/scroll/resizable/accordion/textarea/toggle*/sonner/avatar/…),
  shared/drag-data payloads, uploads.tsx.
- [ ] **N3 Engine core** — port ALL reducer cases + command factories +
  selectors + history from `engine/engine-core.ts` / `commands.ts` /
  `selectors.ts` / `keyframe-engine.ts` / `snap-engine.ts` / `trim-logic.ts`
  (case count + behavior read from the TS switch itself, never assumed).
  Seeded done: TS model (display/trim, trackId, linkGroupId, transitions
  records, sequences, uploads/fonts/grading, UiState), wire tags, core ops
  (add/move/split/trim/effects/selection/history). Acceptance: every TS
  `case "<X>"` has a named test against TS-observed output.
- [x] **N4 Timeline** — `timeline/*` rulers/lanes/snap/drag/razor/ripple/
  trim/zoom/markers/waveforms/fades + `use-timeline-events` + genie flights
  (N1-F9) wired to interaction. Acceptance: scripted edits → project JSON
  identical to TS engine output + undo depth parity.
  - CLOSED cycle-12 (evidence: `docs/native/CHECKPOINTS/cycle-12-n4-closure.md`,
    `MIGRATION_AUDIT.md` N4 closure section): live batched drag, trim
    handles, track controls, ruler scrub/ticks/pins, pan, trackSelect,
    clipboard/marks keys, snap+guideline, preview-lane, batch undo parity.
    Preserved out-of-node boundaries: transition visuals N7, menus/dialogs
    N14, waveform peaks N12/N10, text creation N8, transport N5,
    keyframes/curves N11, persistence N12, motion N1.
- [ ] **N5 Scene+Player** — `scene/*` + `player/*` → wgpu program monitor +
  source monitor + playback frame path + N1-F6 center empty band.
- [ ] **N6 Effects** — transcribe `data/video-effects.ts` registry EXACTLY
  (count = TS entries) → Effects Browser → add → controls → command → eval.
- [ ] **N7 Transitions** — transcribe `data/video-transitions.ts` + shader
  registries EXACTLY → picker → bridge → inspector (placement/align/easing)
  → render → serialize → undo.
- [ ] **N8 Text/captions/fonts/animations** — transcribe `data/fonts.ts`,
  `font-definitions.ts`, caption templates, animation registries EXACTLY
  (categories + counts from the TS arrays themselves) → font library UI +
  text inspector + per-word + presets.
- [ ] **N9 Color+scopes** — color workspace zones + Lumetri modules (count +
  params from `engine/lumetri-types.ts` / grading files) + ner-gpu passes.
- [ ] **N10 Audio** — graph/monitor/scope UI bound to ner-audio (DSP reused,
  WebAudio scheduling replaced by native sink).
- [ ] **N11 Keyframes/curves/masks/crop** — keyframe lane + curve graph +
  mask/crop tools (curves/*, crop-modal/*, masks).
- [ ] **N12 Media/import/probe** — native pipeline + registry + thumbnails +
  probe; extension/kind set read from `media/*` at node time; rfd dialogs.
- [ ] **N13 Render/export bridge** — bind UI to frozen ner-* export pipeline.
- [ ] **N14 Menus/shortcuts/drag/drop/resize** — full shortcut matrix +
  context menus + clipboards + pointer state machines (winit).
- [ ] **N15 Harden+pack** — `.exe` + installer, cold-open→edit→preview→
  export loop, timeline interaction perf, `cargo test` + verify/ green.

## Rule: registry numbers come FROM the TS source at node time
Any count (effects/transitions/fonts/caption presets/audio cases/reducer
cases) MUST be extracted from the actual `data/*.ts` / `engine/*.ts` files
and asserted `native == ts` by test. Checklists never invent or round numbers;
if a node changes the TS inventory, re-audit before implementing.

## Strict TTR migration phase — first graph checkpoint

Generated evidence:

- `MIGRATION_GRAPH_RAW.json` — actual AST import/dependency graph.
- `MIGRATION_GRAPH_SUMMARY.md` — engine closure and hub inventory.
- `MIGRATION_MANIFEST.csv` — one row for every relevant source file with a
  disposition and migration status.
- `TTR_COMPATIBILITY_SELF_CONTAINED.json` — actual TTR lowering scan for all
  155 self-contained files; only 5 pass lowering, and after TTR module-name +
  prelude corrections only silence-types and captions pass cargo currently.
- `TTR_COMPATIBILITY_ENGINE.json` — engine closure scan: 67 files, 1 lowers
  without dialect adaptation.

Verified N3 command gap from source AST:

- web `engine-core.ts` reducer has **85** `case "<COMMAND>"` strings;
- native `octavius-core::EditorCommand` currently has **40** command variants;
- therefore at least **45** TS reducer command families are not yet represented
  or are represented only by an incomplete Rust equivalent.

First dependency-safe TTR conversion chunk:

```text
Chunk 001 — silence type contracts
  src/features/editor/engine/silence-types.ts
    ↓ ttr + minimal serde/Rust adaptation
  crates/octavius-core/src/silence_types.rs
```

Chunk 001 status: `TTR_LOWERED`, `CARGO_CHECK_PASS`, `UNIT_TESTED`,
`PARITY_VERIFIED` for data contracts only, `WIRED = NOT YET`,
`INTEGRATED = NOT YET`, `COMPLETE = NO`.

N3 subchunk status after the N3 closure pass:

```text
Command inventory: 85 web commands
TS reducer cases: 85
Exported factory functions: 98
Factory command emissions: 98
Rust handlers: 83 commands
Blocked runtime-boundary commands: 2
  - SET_PLAYER_REF
  - SET_SCENE_MOVEABLE_REF
COMPLETE command-contract behaviors: 1
  - RIPPLE_DELETE
PARTIAL command-contract behaviors: 80
  - IMPLEMENTATION_INCOMPLETE: 39
  - TEST_INCOMPLETE: 26
  - WIRING_INCOMPLETE: 14
  - DEPENDENCY_NOT_MIGRATED: 1
DIVERGENT command-contract behaviors: 2
  - UNDO
  - REDO
Tests: octavius-core 55 passed; octavius-app 90 passed (incl. 46 timeline_ops
+ 5 timeline_view tests); desktop timeline_wiring 19/19 headless Slint scenarios
N3 status: PARTIAL
UI dispatch status: BRIDGE LIVE — Store dispatch authority (now with TS batch
parity) + TimelineController (single Slint wiring authority). LOAD_PROJECT
stays N12; player/scene refs stay N5.
```

`docs/native/PARTIAL_COMMAND_AUDIT.json` is the second-level evidence map for all
80 PARTIAL commands. `docs/native/N3_PARTIAL_DEPENDENCY_MAP.md` gives the actual
behavioral dependency ordering and next chunk.

`docs/native/COMMAND_PARITY_MATRIX.md` is the authoritative command-level
status map. `COMPLETE` now means the command contract/reducer behavior has been
verified; it explicitly does **not** mean the command is UI-wired or the browser
runtime boundary exists. `tools/migration/extract-command-inventory.cjs` and
`tools/migration/generate-command-matrix.cjs` regenerate this evidence from
actual TS and Rust source.
