# Rust Conversion Ledger — Octavius Studio Native

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical ledger (2026-09-17, read-only). Its audio verdicts are superseded or unverified as of this date:
> - "fades consumed TS-only … or record gap" (audio-rack row, ~line 154) — **fades are implemented natively** (`apply_fades`/`apply_fades_block`, `rust/export/crates/audio/src/rack/automation_helpers.rs`); corrected inline.
> - The live preview authority is the native `AudioSession`; "Web Audio mixer" statements in this ledger are dev/test-only history.
> - "AUDIO_DSP_CONTRACT (binding) + CERTIFICATION_REPORT (5 certified effects)" remain binding for the TS mirror; the native rack conforms to the same contract (see `docs/40_ARCHITECTURE_SURVEYS/system_INFO/audio/PREVIEW_EXPORT_PARITY.md` §5, re-verified 2026-11-09).
> - All performance figures in this ledger are single-capture logs with hardware unrecorded; nothing in this file should be read as measured audio CPU cost.
> - Line numbers throughout are stale by construction; verify against the working tree before citing.

> Purpose: single file preserving every detail gathered on what exists in TypeScript,
> what already exists in Rust, and what must still be created to reach a fully
> native system with zero functionality change.
> Repo root: `D:\Octavius_Studio_Native`. Generated 2026-09-17 from read-only
> code investigation (no builds). Line numbers are as observed; verify before edit.
>
> Objective (locked 2026-09-17, supersedes "zero functionality change" header language):
> **zero unintended behavioral change in the native parity layer, followed by deliberate
> native-only capability expansion.**
>
> Legend — five-level feature status (locked 2026-09-17, replaces prior four-label legend):
> - `CATALOG-PARITY` … registry/model/command exists. Says NOTHING about behavior.
> - `SEMANTIC-PARITY` … state semantics, parameter mapping, execution behavior verified.
> - `RENDER-PARITY` … output behavior verified (pixels/samples/bytes).
> - `WIRED` … called in product through the Native API.
> - `HARDWARE-VERIFIED` … confirmed on device/GPU (WebView, drivers, CPAL output, DnD, installer).
> - `MISSING` … no Rust counterpart; create per "Action" column.
> - `TS-ONLY-BY-DESIGN` … browser/DOM/React concern, stays TypeScript.
> Rule: a feature is production-equivalent only at the appropriate level for its surface —
> never by registry existence. Re-grading rule (App. I.9): every `RUST-OK` row in §§1–7 is
> re-read through these levels in place; rows whose evidence stops at catalog/model are
> CATALOG-PARITY with missing levels named. (Prior labels: `RUST-OK` ≈ SEMANTIC-or-better claimed —
> treat as unverified until re-graded; `RUST-PARTIAL` ≈ named gap at a specific level.)

## 0. Workspace map (where things live)

| Area | Path | Role |
|---|---|---|
| TS editor | `apps/editor-ui/src/` (836 files under `features/editor/`) | Working app today |
| Tauri shell + IPC bridge | `apps/desktop/src-tauri/src/lib.rs` (~1400+ lines, 47 `octavius_*` commands) | Bridge with ZERO callers — verified 2026-09-17: `invoke("octavius_*` / `@tauri` / `octavius://` grep across `apps/editor-ui/src` returns 0 hits. Nothing crosses yet, by held-back design |
| Rust editor state | `rust/engine/crates/octavius-core/src/` (model, commands, reducer, selectors, history, keyframes, masks, registries) | Ported editing model |
| Rust app ops | `rust/engine/crates/octavius-app/src/` (dispatch, timeline_ops, text/audio/keyframe/transition/color/source/media ops, toolbars, export_manager) | Ported behaviors |
| Rust playback | `rust/engine/crates/octavius-playback/src/` (engine, scene, frame_cache, audio_sink, audio_chain/export, export_chain, effect/keyframe/text/transition/color chains) | Preview + export execution |
| Rust media | `rust/engine/crates/octavius-media/src/` (probe, thumb, registry, hash, asset_id) | Import pipeline |
| Native runtime | `native-export-runtime/crates/` (protocol, snapshot, decoder, renderer, gpu, encoder, audio, muxer, evaluation, effects, render-graph, preflight, forensic, capabilities, runtime, bootstrap) | Export + render DSP |
| Transfer (stays TS) | `connector/src/` | Premiere/Resolve XMEML/SRT/packages |
| Caption sidecar | `power-word-detection/` (Python + own Next frontend) | Transcription backend |

---

## 1. Editing model — the 83 `EditorCommand` variants

TS authority: `apps/editor-ui/src/features/editor/engine/engine-core.ts` (reducer cases) +
`engine/commands.ts` (factories). Rust: `rust/engine/crates/octavius-core/src/commands.rs`
(union) + `reducer.rs` (arms) + `history.rs`. Wire: `apps/desktop/src-tauri/src/lib.rs:411-430`
(`octavius_dispatch` takes one `{type, payload}` SCREAMING_SNAKE JSON identical to TS actions).

| # | Command | TS reducer | Rust arm | Status | Notes / Action |
|---|---|---|---|---|---|
| 1 | LOAD_PROJECT | engine-core bulk load | reducer returns false; real path `octavius-app/persistence_ops.rs:79` + `octavius_project_load` lib.rs:347 | RUST-PARTIAL | Wire loader; add missing audio-saturation migration + playhead clamp noted in audit |
| 2 | ADD_TRACK | :72-79 approx | reducer.rs:72-79 | RUST-OK | |
| 3 | REMOVE_TRACK | removes track + its clips | :80-91 | RUST-OK | Narrower than DELETE_CLIP by design |
| 4 | UPDATE_TRACK | locked/muted/hidden/name/order/pairedTrackId | :92-124 | RUST-OK | Backs Add/Delete track modals + track headers |
| 5 | INSERT_TRACK_ABOVE | | :125-127 via insert_track_at :1709 | RUST-OK | |
| 6 | INSERT_TRACK_BELOW | | :128-130 | RUST-OK | |
| 7 | CLONE_CLIP_TO_NEW_LANE | | :131-133 via clone_clip_into_lane :1747 | RUST-OK | Clones keyframes, selects clone |
| 8 | ADD_CLIP | +track.clip_ids, default effects | :134-148 | RUST-OK | Requires existing track |
| 9 | DELETE_CLIP | expands link group + keyframes + touching transitions | :149 via delete_clips_linked :884 | RUST-OK | Rust additionally refreshes sequence duration — keep |
| 10 | CLEAR_ALL | | :150-160 | RUST-PARTIAL | TS clears dead `markers` map, Rust clears live `timeline_markers` — unify: clear both |
| 11 | SPLIT_CLIP | strict-interior guard, linked-group split, keyframe partition (boundary key left) | :161-164 via split_clip :1818 | RUST-PARTIAL | Same logic; unify id format (TS 21-char vs Rust 36-char UUID); transitions at cut untouched in both — add orphan handling |
| 12 | CLONE_CLIP | | :165 via clone :1814 | RUST-OK | |
| 13 | LINK_CLIPS | shared id, needs ≥2 | :166-177 | RUST-PARTIAL | Unify id format (`link-`+UUID vs nanoid) |
| 14 | UNLINK_CLIPS | | :178-185 | RUST-OK | |
| 15 | MERGE_CLIPS | 2 adjacent same track/type; refuses video/audio with effects | :186 via merge_clips :1901 | RUST-PARTIAL | Rust preserves link/asset/meta/rotoscope, TS drops — keep Rust superset; drop dead tautology line in TS |
| 16 | UNMERGE_CLIP | restores children reusing ids | :187 via unmerge :899 | RUST-OK | Watch id-reuse collision in both |
| 17 | MOVE_CLIP | named clip only; lane validated | :188-192 via move_clip :2019 | RUST-OK | Linked fan-out lives in drag layer both sides; unify wildcard lane mapping explicitly |
| 18 | UPDATE_CLIP | partial details/transform/display/trim/name/effects — carrier for transforms, opacity, volume, speed, text, shapes | :193-210 via update_clip :1416 | RUST-OK | |
| 19 | TRIM_CLIP | absolute replace | :212-225 | RUST-OK | |
| 20 | TRIM_CLIP_EDGE | edge trim, soft/full recovery, linked sync, ripple, transition shrink | :226-248 via compute_trim_edge :1170 | RUST-PARTIAL | Same math; unify `.round()` vs `Math.round` on exact .5 deltas; mirror frame-quantize in one helper |
| 21-24 | APPLY/REMOVE/UPDATE/TOGGLE_EFFECT | append+dedupe; deep-merge params; enabled flag | :249-297 | RUST-OK | Reorder via UPDATE_CLIP replace in both |
| 25-27 | APPLY/REMOVE/UPDATE_TRANSITION | validates, infers placement, clamps to handles | :298-354 via apply_transition :990 | RUST-OK | |
| 28-31 | SET_SELECTION / SET_PLAYHEAD / SET_PLAYING / SET_PLAYBACK_RATE | | :355-370 | RUST-OK | Never undoable (both); rate clamped 0.1–4 |
| 32-34 | SET_MARK_IN / SET_MARK_OUT / CLEAR_MARKS | | :371-383 | RUST-OK | |
| 35-36 | SET_ZOOM / SET_SCROLL | | :384-396 | RUST-PARTIAL | Rust stores raw scroll (tests assert negatives kept); TS clamps at emitters — move clamp into reducer for one truth |
| 37-38 | SET_CANVAS / SET_FPS | | :401-414 | RUST-OK | Backs navbar resize popover (16:9/9:16/1:1) |
| 39-40 | UNDO / REDO | via store, never dispatched | Store::undo/redo → history.rs; separate `octavius_undo/redo` endpoints lib.rs:433-452 | RUST-PARTIAL | Rust 120 steps vs TS 10 — keep 120; redo mechanics differ (TS re-reduces LOAD_PROJECT vs Rust history replay) — verify equivalence |
| 41 | SET_CLIP_LABEL | 14 colors + none | :415-421 | RUST-OK | |
| 42 | SET_LAYOUT | whitelisted panel/layout patch | :422-425 | RUST-OK | |
| 43 | SET_GLOBAL_GRADING | enabled + deep-merge params | :426-437 | RUST-PARTIAL | Renderer path exists but preflight blocks it — decide: unblock or remove path |
| 44-47 | rotoscope panel open/position, text-behind flag, per-clip rotoscope flags | | :438-477 | RUST-PARTIAL | Flags only; matte evaluation unported — create `octavius-core/src/rotoscope.rs` or keep mattes TS-side (decision needed) |
| 48-49 | audio graph panel open/position | | :478-485 | RUST-OK | View state |
| 50-55 | crop target/area/src/element/state + CLEAR_CROP | | :486-535 | RUST-OK | Crop modal writes these |
| 56 | SET_EXPORT_STATE | progress/stage/modal/output | :536-587 | RUST-OK | Never undoable; export dialog + progress modal |
| 57 | SET_FOLDER_STATE | | :588-599 | RUST-OK | |
| 58 | SET_TOOL | select/trackSelect/rippleEdit/razor/pen/rectangle/hand/text | :397-400 | RUST-OK | Tool selection only; behaviors live in ops |
| 59-62 | ADD/UPDATE/REMOVE/CLEAR_UPLOADS | | :600-624 | RUST-OK | Upload modal + library |
| 63-66 | ADD/REMOVE/RENAME_FOLDER, MOVE_FILE_TO_FOLDER | | :625-649 | RUST-OK | Project panel folders |
| 67 | ADD_MEDIA_ASSET | | :650-653 | RUST-OK | Used by import pipeline |
| 68-69 | SET_UPLOAD_MODAL / SET_FONTS | | :654-661 | RUST-OK | |
| 70-72 | SET_KEYFRAME_TRACK (whole-track replace) / REMOVE_KEYFRAME_TRACK / CLEAR_KEYFRAMES_FOR_CLIP | | :662-690 | RUST-PARTIAL | No per-key add/update/remove/move commands — create `KEYFRAME_ADD/UPDATE/REMOVE/MOVE` in commands.rs + reducer + `keyframe_ops.rs` helpers (TS composes these via whole-track rewrites; native needs first-class ops for precision editing) |
| 73-74 | SET_BACKGROUND / SET_VIEW_TIMELINE | | :691-698 | RUST-OK | |
| 75-79 | ADD/REMOVE/UPDATE/MOVE/CLEAR_MARKERS | | :699-736 | RUST-PARTIAL | TS MOVE unclamped, Rust clamps at 0 — unify to clamp; AI seek lacks ±0.5ms hysteresis — add |
| 80-81 | APPLY/INVALIDATE_SEGMENT_CACHE | previewCacheId/segmentHash | :737-758 | RUST-PARTIAL | TS segment-bake system (MediaRecorder/OPFS) has no native equivalent — either port bake scheduler or keep TS-side |
| 82 | SET_GUIDES | composition/aspect/safe-zone incl. visibleKinds | :759-798 | RUST-OK | Guides popover |
| 83 | RIPPLE_DELETE | regions × scope × preserveLinkedSync | :799-810 via ripple_delete.rs:455 | RUST-OK | Plan+apply ported line-for-line incl. tolerances; sorts deterministic |

**Missing wire commands to CREATE (logic exists, no command/endpoint):**

| Missing | TS location | Rust logic present | Action — exact place to create |
|---|---|---|---|
| COPY / PASTE / CUT | `timeline/timeline.tsx:516-565`, `timeline/clip-clipboard.ts:5` | `Store.clipboard: Vec<Clip>` + `timeline_ops.rs:741-791` (copy_selection/paste_at_playhead/cut_selection) | Add `COPY_SELECTION / PASTE_AT_PLAYHEAD / CUT_SELECTION` variants in `octavius-core/src/commands.rs`, arms in `reducer.rs`, batch the paste (one history entry), expose `octavius_clipboard_copy/paste/cut` in `apps/desktop/src-tauri/src/lib.rs` + handler list. **CORRECTION 2026-09-18 (GATE 3A.2):** this row claimed "TS writes N entries, fix in both". That was stale — **both sides already batch** (`handlePaste` calls `beginBatch`/`endBatch("Paste clips")`; `paste_from_clipboard` calls `begin_batch`/`end_batch`). The real gap was that the shared contract was never *pinned*; it now is, on both sides. See App. G.3. |
| Per-keyframe ops | `engine/keyframe-engine.ts:407-634` (add/remove/move/update/copy/paste/snap) | Whole-track replace only | Add `KEYFRAME_ADD / KEYFRAME_UPDATE / KEYFRAME_REMOVE / KEYFRAME_MOVE` + extend `octavius-app/src/keyframe_ops.rs`; enables keyframe panel + curve tab natively |
| Mask add/update/remove | `ai/tools/mask-tools.ts`, `control-item/common/mask-editor.tsx` | `masks.rs` canonicalize only | Add `MASK_ADD / MASK_UPDATE / MASK_REMOVE` (clip + effect variants) in commands.rs; parser exists (`parse_mask_bag`) |
| Effect clipboard ops | `hooks/use-effect-clipboard.ts` | None | Add `EFFECT_COPY / EFFECT_COPY_ALL / EFFECT_PASTE` or reuse UPDATE_CLIP from client; simplest: commands that append with fresh ids + force-enabled (mirror TS paste semantics) |
| Mask/rotoscope evaluation | — | Flags only | Create evaluation of matte bytes (or formally keep TS-side; record decision) |
| Fit-to-fill / insert / overwrite / lift / extract / slide / slip / freeze / nest | Absent in TS too (see Part 8) | — | Only if product wants Premiere parity beyond current TS scope — new commands + reducer + ops |

## 2. Toolbar tools (8) + toolbars

TS: `features/editor/editing-toolbar.tsx`, `timeline-toolbar.tsx`, `hooks/use-tool-behavior.ts`.
Rust: `octavius-core/src/model.rs:409-422` (tool union), `octavius-app/src/toolbars.rs` (ENGINE_TOOLS[8] + MEDIA_TOOLS + TIMELINE_TOOLS[9]).

| Tool | What happens (both sides) | Status / Action |
|---|---|---|
| select/trackSelect/rippleEdit/razor/hand | Tool flag + MOVE/TRIM/SPLIT ops | RUST-OK (wire SET_TOOL + ops) |
| rectangle | Creates text-clip-flagged-as-shape; position ignored; dead size/color fields | RUST-PARTIAL — Action: create `SHAPE_ADD` path emitting real `ClipType::Shape` with `backgroundColor/borderRadius/width/height` (fields the native `render_shape` reads); fix click-position + drag-to-size; file: `timeline_ops.rs` (add `add_shape_at`), commands.rs |
| text | 5s clip, T1 mgmt, Inter 80 | RUST-OK (`text.rs` ports payload incl. 5000ms const) |
| pen | No-op on canvas; draws mask polygons on overlay | RUST-PARTIAL — mask commit path exists in TS overlay; add `MASK_ADD` (above) so strokes persist natively |
| cut/slip/zoomIn/zoomOut (timeline toolbar) | Toolbar-local state / unwired | TS-ONLY-BY-DESIGN (slip rejected by engine `toolbars.rs`); zoom is SET_ZOOM |
| Media rail (upload/text/videos/captions/images/audios/snapshot/volume/waveform) | Panel openers + inserts + volume 0–200 + meter toggle | RUST-OK for inserts/volume (ADD_CLIP, volume field); snapshot button is noop everywhere; panels stay TS |
| Shortcuts (full list in Part 3 of analysis) | Dispatch shared commands | No Rust work needed — verify second-C split, T-create, effect clipboard, marker keys resolve to same commands |

## 3. Timeline mechanics (selection/drag/snap/trim/pan)

| Behavior | TS location | Rust location | Status / Action |
|---|---|---|---|
| Click/expand-link/shift-toggle select | `timeline.tsx:906-1002`, `selection-manager.ts` | `timeline_ops.rs:466-508` | RUST-PARTIAL — unify toggle semantics (TS removes single id, Rust removes whole group); unify missing-clip (`[id]` vs `[]`); sort determinism doc |
| Track-forward select | `engine/track-select.ts:31-67` | — | MISSING — port `compute_track_forward_selection` to `timeline_ops.rs` (manifest marks NOT_STARTED) |
| Drag state machine (batch, rAF coalesce, lane switch, virtual lane, linked fan-out, preview commit) | `timeline.tsx:1043-1442`, `new-track-drop-resolver.ts` | `commit_move_full :601-664` | RUST-PARTIAL — snap lane basis differs (origin vs destination); TS lane-change passes current `from` then horizontal next flush — replicate exactly or fix both to destination-lane single pass |
| Snap (20/2/6/8px, hysteresis, lock, collision, guideline) | `engine/subsystems/snap-engine.ts` | `timeline_ops.rs:50-432` | RUST-PARTIAL — identical constants/steps; fix iteration order (sort inputs), return clamped flags, unify `.round()` vs `Math.round` via shared `js_round` (also trim :710, razor :530, grid :417) |
| Trim edge (frame snap, soft/full recovery, linked, ripple, transition shrink) | `timeline/trim-logic.ts`, `timeline.tsx:676-738` | `reducer.rs:944-979,1102-1399`, `commit_trim :696-733` | RUST-OK modulo rounding unification above |
| Pan/scroll/zoom geometry (`ms_to_screen_x`, ppm=zoom/10) | `engine/time-scale.ts`, `timeline/scroll-sync.ts` | `octavius-app/src/timeline.rs:12-40` | RUST-OK; move `max(0)` clamp into reducer; no native pan accumulator needed (client replicates) |
| Selectors (clip-at-playhead, ordered tracks, track clips, audible targets) | `engine/selectors.ts` | `octavius-core/src/selectors.rs` | RUST-PARTIAL — overlap rule differs (first-hit vs latest-start); ordered-tracks drops group-rank sort; track-clips ignores membership — align all three |

## 4. Effects — per-effect ledger (46 video + 20 audio + lumetri + grading)

TS catalog: `features/editor/data/video-effects.ts` (46 entries, `DISABLED_EFFECT_CATEGORIES` → 28 disabled/18 enabled; panel-only gate).
Rust registry: `octavius-core/src/effects_registry.rs` (generated, count/order asserted).
Native execution: `native-export-runtime/crates/effects/` kernels + `renderer/src/lib.rs:1403-1710` (`apply_effects`, array order, fail-loud `_=>Err`).
Audio: `native-export-runtime/crates/audio/src/rack.rs:1724-1930` (20 stages, BLOCK=128).

Per family (params → kernel → gap):

| Family | Kinds | TS controls | Native kernel | Status / Action |
|---|---|---|---|---|
| Blur | blur, gaussian-blur, camera-blur, directional-blur, unsharp-mask, reduce-interlace-flicker | radius/bluriness/dimensions/repeat-edge/angle/length/amount/threshold/softness | `blur.rs` separable gaussian σ=r/3; `color_matrix` gaussian-ex/directional-41-tap/unsharp/flicker/camera-disc | RUST-PARTIAL — unify camera-blur dual scaling (legacy `*.3` vs Ex path); keep kernels |
| Color | brightness, contrast, saturate, hue-rotate, brightness-contrast, levels, procamp, posterize, video-limiter, tint, color-balance, extract, asc-cdl, lighting-effects, glow, sepia, grayscale, invert, sharpen | per-effect ranges in `video-effects.ts` | `color_matrix.rs` per-kernel math (Rec709/601, 3×3 hue, smoothstep balance, SOP+sat CDL, Laplacian sharpen) | RUST-PARTIAL — fix procamp units (TS −100..100 vs Rust 100/0–200), posterize range (2–64 vs 2–32), register `ExtractEffect` (CPU arm exists, registry omits it) |
| Lumetri (7 modules) | basicCorrection, creative, curves, wheels, hslSecondary, vignette, mask | `engine/lumetri-types.ts` (516 lines) | `lumetri.rs` full pipeline order; RGB/HS piecewise curves (PCHIP LUT builder dead — matches live path) | RUST-PARTIAL — `hs_hue` missing out-of-range guards (up to 43% sat error); 10/12 input LUTs state-only (no assets) — record as accepted; `showMask/colorOrGray` absent from params — add |
| Global grading | same params global | inspector + `grading-bridge.ts` | `grading.rs` CPU mirror exists | RUST-PARTIAL — preflight self-blocks it; decision: unblock (then test) or delete path |
| CSS-FX catch-all (24) | lens-distortion, magnify, mirror, offset, spherize, turbulent-displace, twirl, wave-warp, fi-* | mapped params | `apply_css_fx` single chain | RUST-OK (approximations documented; long-shadow/echo-glow never reach pixels in either — record) |
| GPU-only preview kinds | extract, sharpen, asc-cdl, lumetri (+rough CSS fallbacks for balance/directional/levels/unsharp/tint) | `GPU_CAPABLE_EFFECTS` (24) | executed natively | No action — capability routing stays TS (`player.tsx:69-91` skip logic) |
| Audio rack (20) | gain, bass-treble, parametric-eq, compressor, limiter, gate/expander, de-esser, de-hum, delay, stereo-tools, NR, reverb, normalize, loudness, de-click, speech-focus, saturation, pitch-shift, volume, rate | `data/audio-effects.ts` + 33-control bandControls expansion | `rack.rs` per-stage DSP (see analysis) | RUST-PARTIAL — fix saturation mode bug (always soft-clip, `rack.rs:1542-1591` ignores param); verify tail-padding parity (`computeTailPadding` vs native tail); fades consumed TS-only — implement fade ramps natively (`audio-renderer.ts:334-345` math) or record gap **[2026-11-09: fades ARE implemented natively — `apply_fades` in `rust/export/crates/audio/src/rack/automation_helpers.rs` (whole-buffer + `apply_fades_block`); claim stale]** |
| Unknown kinds | skipped silently (preview) | — | `Err` loudly (export) | Intentional divergence — keep; ensure preflight message actionable |

Effect controllers (sliders/params) — full per-effect control inventory (keys, types, defaults, min/max/step, animatable) is being deep-dived in the follow-up investigation (Section 9) and will be appended here per effect.

## 5. Transitions — catalog + systems

TS: `features/editor/data/video-transitions.ts` (67: 31 direct + 36 FI/VR factory; 15 disabled/52 enabled),
`engine/transition-overlap.ts` (presentation vs render windows, handles, alignment),
`engine/transition-context.ts`, `transition-instance.ts`, player `composition.tsx` WebGL gate
(`REGISTERED_TRANSITION_KINDS`), Remotion map (~8 families), canvas fallback (dissolve degrade).
Rust: `octavius-core/src/transitions_registry.rs` (generated), `native-export-runtime/crates/evaluation/src/`
(`transition_eval.rs`, `types.rs:1913-2188` SUPPORTED 71 / VERIFIED 69 / CPU 31), render-graph Transition node,
`apply_transition_pixel` + frame-level WGSL ports, `transition_catalog.rs` families
(blend/wipe-slide-push/iris-clock/3D-flip-spin/VR-fi + overlay).
Counts: SUPPORTED 71, VERIFIED 69 (export gate), CPU 31 (rest degrade to cross-dissolve + warn), Remotion ~8,
stale 38/14/18 report — ignore.

| Area | Status / Action |
|---|---|
| Registry + pair resolution + placement/easing/progress math | RUST-OK |
| Dissolve two-layer opacity vs Transition-node topology invariant | RUST-OK (tests assert topology per kind) |
| CPU fallback degrade list (24 kinds) | RUST-OK by contract; user-visible preview gap remains for unregistered kinds — product decision: register more shaders or gate panel to drawable set |
| Transition inspector (duration/alignment/easing/controls/handles UI) | TS panel; writes UPDATE_TRANSITION — RUST-OK |
| Per-kind descriptions/params/defaults catalog | Being deep-dived category-wise (Section 9) — append |
| Butt-join zero-handle fallback | Fixed; start/end-alignment zero-handle still unrenderable — port fallback or record |
| Boundary p==0/1 suppression, BETWEEN dissolve culling, placement mismatch | Behavior — mirror exactly when wiring preview; add integration tests |

## 6. Keyframes / curves / masks / text / captions / rotoscope

| Area | TS | Rust | Status / Action |
|---|---|---|---|
| Keyframe model + 19 builtins + `effect.*` params | `engine/keyframe-engine.ts`, `property-registry.ts` | `octavius-core/src/keyframes.rs:120-298` (identical ids/defaults/min/max/units) | RUST-OK; create per-key ops (Section 1) |
| Keyframe sampling (binary search, outgoing-wins, hold/discrete/color, remap LUT 16 steps) | keyframe-engine.ts:277-403,653-770 | `clip_eval.rs:399-465`, `keyframe_eval.rs`, `automation.rs:58-113` (linear scan — port binary search for large tracks or record) | RUST-PARTIAL — linear vs binary scan; static-vs-keyframed merge paths verified |
| Curves panel (36 presets, rail, handles, staging, discovery) | `curves/` (13 files), `control-item/keyframes/keyframe-row.tsx` | `automation.rs:115-354` preset table + Newton solver | RUST-PARTIAL — add `circIn/circInOut`, `elasticInOut`; bounce/spring params ignored — wire or record |
| Masks (oval/rect/custom, feather/expansion/opacity/invert, per-effect) | `engine-core.ts:417-470`, `mask-editor.tsx`, overlay commit, `mask-geometry.ts`, `mask-canonicalize.ts` | `masks.rs`, `parse_mask_bag`, `combined_coverage`, blend-back formula, GPU parity | RUST-PARTIAL — fix handle wire shape `{x,y}` vs `[x,y]`; rect corner denominator `w` vs `w'`; per-effect fallback canvas size; create MASK_* commands |
| Text creation + rendering + 12 gallery animations + 61 legacy presets | toolbars, `player/items/text.tsx`, `animated/` | `text.rs`, `text_animations_registry.rs`, `animation_eval.rs`, `text_renderer.rs` (ab_glyph + Inter fallback) | RUST-OK math; shaping differs (browser layout vs glyph advances — ship exact faces, done via snapshot fonts); no text prop keyframeable (both) |
| Captions (generate/review/edit/preview, 30 templates, word styling) | `menu-item/captions.tsx`, `panels/subtitle-*.tsx`, `caption-preview.tsx`, templates data | `caption_templates.rs`, canonical text spec + goldens (71/71 + 30/30) | RUST-OK evaluation; generation pipeline (Python sidecar) stays; wire validator (`validateCaptionDetails` never called in pipeline — call it warn-only) |
| Rotoscope (MediaPipe, matte store, brush, apply, PNG export) | `panels/rotoscope/`, `browser/` engine | flags only in `model.rs` | MISSING evaluation — decision: port matte evaluation or keep TS-side |
| Crop modal (aspect presets, handles, reset/apply) | `crop-modal/` | crop fields + commands | RUST-OK state; modal stays TS |

## 7. Playback / render / export / media / audio pipelines

| Stage | TS implementation | Rust implementation | Status / Action |
|---|---|---|---|
| Transport clock | Remotion + 10Hz store throttle + media-authoritative clock | `PlaybackEngine` + 16ms thread + `octavius_playback_*` commands | RUST-OK logic; WIRE preview (subscribe UI to `octavius://playback-tick`, enable `PreviewConfig`, paint `preview-frame` PNGs) |
| Scene eval → composite | `preview-evaluation.ts`, `compile-scene`, canvas renderer, WebGL mega-shader | `ner-evaluation` + `ner-render-graph` + `ner-renderer`/`ner-gpu` | RUST-OK math (AABB, bilinear zero-pad, 26 blends, dissolve hash, grading post-pass); verify rotation-sign comments vs shaders; decide adjustment +500 z-order |
| Frame cache | IDB/OPFS segments + LRU + hash invalidation + bake schedulers | 60-frame FIFO RGBA + tiers + invalidate + revision | RUST-PARTIAL — port bake scheduler + hash invalidation, or keep TS cache and use native cache for preview loop; no per-frame base64 on cache hits (encode once, cache bytes) |
| Audio preview | WebAudio graph + mixer, meters | cpal sink (48kHz render-once, sample-accurate seek) + NullSink | RUST-OK sink; WIRE load/play/seek; add resampler or constrain devices (documented pitch-shift caveat); implement fades |
| Export (browser) | WebCodecs/FFmpeg-PNG → CRF23/128k MP4 | `export_chain` → CRF18/192k + ProRes4444, progress + cancel | RUST-OK pipeline; WIRE `octavius_export_*`; unify CRF/bitrate defaults or record divergence |
| Export snapshot | `createExportSnapshot` freezer + font shipping | `ner-snapshot` normalize + validate | RUST-OK; call snapshot validator in pipeline (warn-only first) |
| Sidecar runtime | WS adapter + handshake + hashed uploads + progress | runtime binary (hello/submit/cancel/package/bake, file server, lifecycle, diagnostics, forensics) | RUST-OK; keep as backend until Tauri commands take over per surface |
| Media import | browser/MediaInfo probes + OPFS + upload pipeline | ffprobe probe + resolver + thumbnails + registry + hash | RUST-OK; WIRE `octavius_probe_media/import_media/extract_thumbnail`; web duration-unit bug **FIXED 2026-09-18** (GATE 3A.1 — `probe-diff.json` PASS 6/6) |
| Thumbnails/filmstrip/waveform | canvas thumbs + 500-LRU + filmstrip math + 512-sample viz | thumbnails only | MISSING native filmstrip/waveform — create `octavius-media` waveform peaks (from decoded PCM) or keep TS viz (meters stay TS) |
| Audio extraction | Web Audio decode + WAV; FFmpeg full-track | symphonia decode in mixer | TS-side concern; native consumes files — no action |
| Transcription/silence/TTS | Python sidecar + Next routes + TS orchestration | — | TS-ONLY-BY-DESIGN (sidecars); Rust receives edited timeline |

## 8. Premiere-behavior gaps (absent in TS too — only if product scope expands)

Insert/overwrite edit, lift/extract labels, slide, nudge keys, track targeting, 3-point fit-to-fill,
freeze frame, nest/subsequence, track mattes, JKL shuttle, Q/W trim — none exist in TS; each needs
TS UI + new Rust commands + reducer + ops if adopted. Slip chrome exists without engine — either
implement (`SLIP` op adjusting trim window at fixed display) or remove chrome. Do NOT treat as
conversion backlog unless product confirms scope.

## 9. Follow-up deep investigations (append results here)

- [x] 9A. Per-effect controller inventory — DONE, see Appendix A below.
- [x] 9B. Transition catalog category-wise — DONE, see Appendix B below.
- [x] 9C. Navbar/dialogs/modals/panels remainder — DONE, see Appendix C below.
- [x] 9D. Keyframe panel systems — DONE, see Appendix D below.
- [x] 9E. Render engine file inventory — DONE, see Appendix E.3.
- [x] 9F. Player item renderers per kind, transition programs, animated presets — DONE, see Appendix E.1–E.2.
- [x] 9G. Motion presets, control-item files, engine leftovers, small dirs, shell/tests/scripts, docs/tools, runtime tests, issue audits — DONE, see Appendix E.4–E.8.
- [x] 9H. Safety-net pass (coverage audit + stub sweep + recounts) — DONE, see Appendices E/F/G; miss disposition below.
- [x] 9I. Exact test enumeration (feature-wise TDD, H.1–H.12) — DONE, see Appendix H below.
- [x] 9J. Architecture locks + final implementation plan — DONE, see Appendix I below.
  - Coverage method: repo tree (1,744 tracked + 30 untracked files) walked against this file; per-file inventories now in Appendix E.
  - Stub method: repo-wide `unimplemented!/todo!/panic!` (Rust: none in source), `console.log` stubs, `disabled:true` chrome, `TODO/FIXME/HACK`, zero-importer barrels; unrecorded findings now Appendix F.
  - Fully-covered confirmations (no action): delete-track modal, crate lists, preset-barrel-3, all previously recorded stubs, Rust todo/panic hygiene.

## 10. Master MUST-CREATE list (exact)

1. `octavius-core/src/commands.rs` + `reducer.rs`: COPY/PASTE/CUT_SELECTION; KEYFRAME_ADD/UPDATE/REMOVE/MOVE; MASK_ADD/UPDATE/REMOVE (clip+effect); EFFECT_COPY/COPY_ALL/PASTE; CLEAR_ALL marker unification; scroll-clamp in reducer; per-effect fallback canvas fix (scene.rs).
2. `octavius-app/src/`: `compute_track_forward_selection` (timeline_ops.rs); `add_shape_at` + shape drag-size (timeline_ops.rs); fade ramps (audio_ops.rs or ner-audio); validator call in export path; `js_round` shared helper used by snap/trim/razor/grid.
3. `octavius-core/src/`: `rotoscope.rs` decision; `circIn/circInOut/elasticInOut` easings (or improt into ner-audio automation.rs); `showMask/colorOrGray` params; `ExtractEffect` registry entry; merge id-format + link-format unification; selector alignment (overlap rule, group-rank sort, membership).
4. `native-export-runtime/crates/`: saturation mode fix (audio/rack.rs); camera-blur scaling unification (effects); procamp/posterize range unification; `hs_hue` guards (renderer/lumetri.rs); global-grading gate decision (preflight); transition start/end-alignment fallback; rotation-sign shader check; adjustment z-order decision; CRF/bitrate default unification; validator warn-only wiring; string-tolerant numbers + enabled/type honors + outline branch + glow intensity (text export gaps doc).
5. `apps/desktop/src-tauri/src/lib.rs`: expose clipboard/keyframe/mask/effect-clipboard commands; subscribe preview (tick/frame/audio); enable PreviewConfig behind a real toggle; remove per-frame base64 on cache hits; wire probe/import/thumbnail/export commands to UI one surface at a time (transport+scene first); add CI grep gate failing on UI invokes of unwired commands (App. F.6); when wiring persistence, re-enable the greyed Save family rows (App. F.2) instead of leaving them dead.
6. `apps/editor-ui/src` (TS-side fixes required for parity, not Rust): duration-unit bug (`media-info-mapper.ts`); help-dialog mismatches + dead `shortcuts-modal.tsx` (delete or rewire — menu-bar renders live portal); toolbar C/V quirks; source-monitor double-fire; `Roboto` vs `Inter`; omitted validator call + deferred volume/rate/remap carve-out (`snapshot-validator.ts:260-261`) — **CORRECTION 2026-09-18 (GATE 3A.3):** the validator *was* called and enforced; the carve-out was real, but listed three names of which only `playbackRate` was genuinely deferred (the other two are canonical and its branches were dead code); paste history batching; snapshot button noop (`media-toolbar.tsx:621`); SFX add stub + dead Clear button; visualizer `console.log` stubs (`elements.tsx:502-551` — wire to ADD_CLIP or delete); voice-over `ADD_TEXT` stub; AI-voice timeline TODO; resize popover unreachable; dead `handleCreateProject` (`navbar.tsx:150`); motion presets missing from barrel (3); webgl-renderer placeholder + renderer-contract throw (delete — real path is `backends/webgl.ts`); gpu-pipeline shader placeholder comments; fake-curves stub (`video-effects.ts:870-878`); empty preview-evaluation closure (`:792-801` — verify/remove); barrel omissions (`curves/index.ts` incl. zero-importer presets-store, `timeline/items/index.ts` incl. zero-importer `clip-item.tsx`/`preview-drag-item.ts`/`timeline.ts`, `control-item/index.ts`, `player/items/index.ts` — expand barrels or delete dead files); stale transition-panel header comment; legacy dead code (drag-engine updateDrag, selection-manager updateDrag, legacy renderers) — delete or gate.
7. Scope decisions (product): rotoscope evaluation home; segment-bake home; filmstrip/waveform home; Premiere-gap scope; byte-identity vs semantic equality; global-grading fate; second-C vs ⌘B canonical shortcut list; specs 21/21-files vs 71/71+30/30-cases reconciliation (files ≠ cases — confirm mapping); `shortcuts-modal.tsx` dead file (menu-bar renders its own live portal — delete or rewire); Find dialog supersedes old "no find UI" claim (`menu-bar.tsx:1023-1048` is real).

---

## Appendix A — Per-effect controller inventory (all 46 video + 24 audio + Lumetri + transition inspector)

Notation per control: `key["Label"|type|def|min-max/step/unit|A:Y/N]` A=animatable.
`sel:[…]`=options. Rust=`from_browser` read key → canonical field; `NOT-FOUND`=no arm reads it.

### A.1 VIDEO EFFECTS (46 kinds, `data/video-effects.ts` → `evaluation/src/types.rs::from_browser` + `effect_eval.rs`)

**ADJUST**
1. `extract` — `blackInput["Black Input Level"|range|0|0-255/1|A:Y]`→`extract_black` | `whiteInput[…|255|…]`→`extract_white` | `softness[range|0|0-100/1|A:Y]`→`extract_softness` | `invert[toggle|false|A:N]`→`extract_invert(>0.5)`
2. `levels` — `inputBlack[0|0-255]`→`levels_input_black` | `inputWhite[255]`→`levels_input_white` | `gamma["Gamma (Midtones)"|1|0.1-4/0.01]`→`levels_gamma` | `outputBlack[0]`→`levels_output_black` | `outputWhite[255]`→`levels_output_white`
3. `lighting-effects` — `intensity[100|0-300/%]`→`lighting_intensity(/100)` | `ambientLight[30|0-100/%]`→`lighting_ambient(/100)` | `lightType[select|spot|sel:spot/directional/omni|A:N]`→`lighting_light_type(0/1/2)` | `lightColor[color|#ffffff|A:N]`→`lightColorR/G/B`
4. `procamp` — `brightness[0|-100-100]`→`procamp_brightness(1+v/100)` | `contrast[0|-100-100]`→`procamp_contrast` | `saturation[0|-100-100]`→`procamp_saturation` | `hue["Hue Rotate"|0|-180-180/°]`→`procamp_hue`

**BLUR-SHARPEN**
5. `camera-blur` — `blurPercent[0|0-100/%]`→`camera_blur_percent`
6. `directional-blur` — `angle[0|0-360/°]`→`directional_blur_angle` | `blurLength[10|0-200/px]`→`directional_blur_length`
7. `gaussian-blur` — `bluriness[0|0-100/0.5/px]`→`blur_radius(max bluriness,radius)` | `dimensions[select|both|sel:both/horizontal/vertical|A:N]`→`__gb_dimensions(0/1/2)` | `repeatEdgePixels[toggle|true|A:N]`→`__gb_repeat_edge(1/0)`
8. `sharpen` — `sharpenAmount["Amount"|0|0-100]`→`sharpen(/100)`
9. `unsharp-mask` — `amount[0|0-500/%]`→`unsharp_amount(/100)` | `radius[1|0.1-64/0.1/px]`→`unsharp_radius` | `threshold[0|0-255]`→`unsharp_threshold`

**CHANNEL**
10. `invert` — `invertAmount["Invert"|100|0-100/%]`→`invert(/100)`

**COLOR-CORRECTION**
11. `asc-cdl` — `slopeR/G/B[1|0-4/0.01]`→`asc_cdl[0/1/2]` | `offsetR/G/B[0|-0.25-0.25/0.01]`→`[3/4/5]` | `powerR/G/B[1|0.1-4/0.01]`→`[6/7/8]` | `power["Power (Legacy)"|1|0.1-4]`→NOT-FOUND | `saturation[1|0-4/0.01]`→`asc_cdl[9]`
12. `brightness` — `brightness[100|0-200/%]`→`brightness(/100)`
13. `contrast` — `contrast[100|0-200/%]`→`contrast(/100)`
14. `saturation` — `saturation[100|0-200/%]`→`saturation(/100)`
15. `brightness-contrast` — `brightness[0|-100-100]`→`brightness(1+v/100)` | `contrast[0|-100-100]`→`contrast`
16. `color-balance` — 9×RGB `shadow/midtone/highlight R/G/B[-100-100]`→`shadows/midtones/highlights[0/1/2](/100)`; `viewMode`, `highContrastThreshold`, `highContrastSoftness`, `preserveLuminosity`→NOT-FOUND
17. `lumetri-color` — nested→flat via effect_eval. Basic: `whiteBalance.temperature/tint[-100-100]`→`lumetri_temperature/tint`, `saturation[100|0-200]`→`lumetri[6]`, `light.exposure[-5-5/0.01]`→`lumetri[0]`, `contrast/highlights/shadows/whites/blacks[-100-100]`→`lumetri[1-5]`; mask/inputLut/look/colorSpace/intensity/amounts/comparison/faceDetection→NOT-FOUND (state-only); creative `fadedFilm/sharpen/vibrance/saturation/shadowTint/highlightTint/tintBalance`→FOUND; curves→`__lc_rgb_*/__lc_hs_*` via flattener (no sliders); wheels RGB→`wheelShadow/Midtone/HighlightR/G/B` (amounts NOT-FOUND); HSL `hue/sat/luma ranges, denoise/blur, invertMask, colorRGB, temperature/tint/contrast/sharpen/saturation`→FOUND (`showMask/colorOrGray` NOT-FOUND); vignette enabled/amount/midpoint/roundness/feather→FOUND
18. `tint` — `mapBlack[#000000]`→`tintBlackR/G/B` | `mapWhite[#ffffff]`→`tintWhiteR/G/B` | `tintAmount[100|0-100/%]`→`tint_amount`

**DISTORT** (arms FOUND; unlisted keys NOT-FOUND)
19. `lens-distortion` — `curvature[0|±100]`→`fx_scale+fx_corner_radius_pct` | V/Hdecenter→NOT-FOUND
20. `magnify` — `magnification[100|10-600/%]`→`fx_scale` | centerX/centerY/size→NOT-FOUND
21. `mirror` — `reflectionAngle[0|0-360/°]`→`fx_flip_x(90-270)`
22. `offset` — `shiftX/shiftY[0|±2000/px]`→`fx_translate[0/1]`
23. `spherize` — `radius[100|±100/%]`→`fx_scale+corner` | mode→NOT-FOUND
24. `turbulent-displace` — `displacement["Amount"|50|0-500]`→`blur_radius(*0.02)` | size/offset/complexity/evolution→NOT-FOUND
25. `twirl` — `angle[0|±999/°]`→`fx_rotate_deg(*0.1)+fx_scale` | radius/center→NOT-FOUND
26. `wave-warp` — `waveHeight[50|0-500/px]`→`blur_radius(*0.01)` | type/width/direction/speed/phase→NOT-FOUND

**FILM-IMPACT ESSENTIAL** (disabled category; arms FOUND except noted)
27. `fi-alpha-fx` — `alpha[100|0-100/%]`→`fx_opacity` | softness→NOT-FOUND
28. `fi-blur-fx` — `amount["Blur Amount"|0|0-100/0.5/%]`→`blur_radius(*0.3)` | quality→NOT-FOUND
29. `fi-vignette-fx` — `amount[50]`→`fx_vignette_amount` | `midpoint[50]`→`fx_vignette_mid` | roundness/feather/highlight→NOT-FOUND
30. `fi-mosaic-fx` — `blockWidth[20|1-200/px]`→`fx_mosaic_block` | blockHeight→NOT-FOUND (arm uses Width) | sharpColors→NOT-FOUND
31. `fi-rounded-crop-fx` — `radius["Corner Radius"|0|0-50/0.5/%]`→`fx_corner_radius_pct` | feather→NOT-FOUND
32. `fi-stroke-fx` — `size["Stroke Size"|4|0-50/px]`→`fx_ring_size_px` | `color[#ffffff]`→`colorR/G/B` | `opacity[100]`→`fx_opacity`
33. `fi-long-shadow-fx` — arm EMPTY (invisible drop-shadow): angle/length/color/opacity→NOT-FOUND (export no-op)

**FILM-IMPACT LIGHTS**
34. `fi-rgb-split-fx` — `amount[0|0-50/0.5/px]`→`blur(*0.05)+sat(1+a*0.02)` | angle→NOT-FOUND
35. `fi-edge-glow-fx` — `glowIntensity["Intensity"|50|0-100/%]`→`fx_opacity(0.5+i/100*0.5)` | radius/color→NOT-FOUND
36. `fi-echo-glow-fx` — arm EMPTY: layers/glowSize/glowColor/falloff→NOT-FOUND
37. `fi-bokeh-blur-fx` — `amount[0|0-100]`→`blur(*0.2)` | shape→NOT-FOUND | `highlightBoost[0|0-100]`→`brightness(1+h/100*0.3)`
38. `fi-focus-blur-fx` — `amount[0|0-100]`→`blur(*0.1)` | centerX/centerY/focusSize→NOT-FOUND
39. `fi-glint-fx` — arm forces brightness=1.1: threshold/length/rotation/color→NOT-FOUND
40. `fi-light-leaks-fx` — `intensity[50|0-100]`→`brightness+saturation` | `warmth[0|±100]`→`hue_rotate_deg` | leakStyle→NOT-FOUND
41. `fi-volumetric-rays-fx` — `intensity[50]`→`brightness+blur` | rayLength/sourceX/sourceY/color→NOT-FOUND
42. `fi-wonder-glow-fx` — `glowAmount[50]`→`brightness` | `glowRadius[15|0-100]`→`blur(*0.2)` | tint/blendMode→NOT-FOUND

**FILM-IMPACT MOTION**
43. `fi-camera-shake-fx` — `intensity[10|0-100]`→`fx_translate([i*.05,i*.03])` | speed/x/y/rotation→NOT-FOUND (static; speed ignored)

**STYLIZE** (disabled category; arms FOUND)
44. `posterize` — `levels[6|2-64]`→`posterize_levels`
45. `sepia` — `amount[100|0-100/%]`→`sepia(/100)`
46. `glow` — `amount[20|0-100]`→`glow_amount(/100)` | `radius[10|0-50/px]`→`glow_radius`

### A.2 AUDIO EFFECTS (24 kinds, `data/audio-effects.ts` → `audio/src/rack.rs`)

- `amplify-gain` — `gainDb["Linked Gain"|0|-60-24/0.1/dB|req channelLink]` | `channelLink[toggle|true]` | `leftGainDb/rightGainDb[0|-60-24|req !channelLink]`
- `normalize` — `targetPeakDb[-1|-24-0/dBFS]` | `maxBoostDb[24|0-36/0.5]` | `maxCutDb[36|6-60]` | `normalizeChannelsTogether[toggle|true]` (+internal `__measuredPeakDb`)
- `loudness-normalize` — `targetLufs[-14|-36--8]` | `truePeakCeiling[-1|-9-0/dBTP]` (+`__measuredLufs`)
- `bass-treble` — `bassGain[0|±12/0.1/dB]` | `bassFreq[120|40-400/Hz]` | `trebleGain[0|±12]` | `trebleFreq[8000|2000-16000/50]`
- `parametric-eq` — HPF (`hpfEnable[T]`, `hpfFreq[80|20-20000]`, `hpfQ[0.7|0.1-12/0.01]`), lowShelf (enable/type/freq[120]/gain[0±18]/Q[1]), band1-4 (enable/type/freq[500/1500/4000/9000]/gain/Q), highShelf (freq[12000]/gain/Q) — full 33-control `bandControls` expansion ported verbatim natively
- `compressor` — `thresholdDb[-18|-60-0/0.1]` | `ratio[4|1-20/0.1]` | `attackMs[10|0-500/0.1]` | `releaseMs[100|10-2000]` | `kneeDb[6|0-40/0.1]` | `makeupGainDb[0|-12-24]` | `inputGainDb[0|-12-12]` | `mix["Dry/Wet Mix"|100|0-100/%]`
- `limiter` — `ceilingDb[-1|-12-0/dBFS]` | `thresholdDb[-1.5|-24-0]` | `releaseMs[100|10-1000]` | `lookaheadMs[5|0.5-20/0.5]` | `outputGainDb[0|-12-6]`
- `noise-gate` — `thresholdDb[-45|-80-0/0.5]` | `attackMs[5|0.1-100]` | `holdMs[50|0-500]` | `releaseMs[150|5-2000]` | `rangeDb[-60|-80-0]` | `hysteresisDb[3|0-12/0.5]`
- `expander` — `thresholdDb[-40]` | `ratio[select 1:2|1:1.5/1:2/1:3/1:4]` | `attackMs[5]` | `releaseMs[100]` | `rangeDb[-24|-60-0]` | `kneeDb[6|0-24/0.5]`
- `de-esser` — `freqHz[6500|3000-10000/10]` | `bandwidthOct[1|0.25-3/0.05]` | `thresholdDb[-30|-60-0/0.5]` | `reductionDb["Max Reduction"|-8|-24-0/0.5]` | `attackMs[1|0.1-20]` | `releaseMs[60|10-500]`
- `de-hum` — `baseFreq[select 60|50/60]` | `harmonics[4|1-8]` | `reductionDb[12|0-24/0.5]` | `notchQ["Sharpness (Q)"|18|1-30/0.5]`
- `noise-reduction` — `amountDb[-12|-36-0]` | `sensitivity[50|0-100]` | `freqSmoothing[30|0-100]` | `temporalSmoothing[40|0-100]`
- `speech-focus` — `amount[70|0-100]` | `clarity["Voice Clarity"|50|0-100]` | `backgroundSuppression[60|0-100]`
- `stereo-tools` — `pan[0|±100]` | `widthPct["Stereo Width"|100|0-200]` | `swapChannels/monoFold/invertPhaseL/invertPhaseR[toggles|false]`
- `reverb` — `roomSize[select room|room/studio/chamber/hall/cathedral/plate]` | `decaySec[1.8|0.1-8/0.1]` | `preDelayMs[20|0-200]` | `damping[40|0-100]` | `wetPct[25|0-100]` | `dryPct[100|0-100]`
- `delay` — `timeMs[250|10-2000]` | `feedbackPct[35|0-95]` | `pingPong[F]` | `lowCutHz[200|20-2000/10]` | `highCutHz[8000|1000-16000/100]` | `wetPct[20]` | `dryPct[100]`
- `chorus` — **NOT-FOUND natively (hard-fail)**: rateHz[1.5|0.05-8/0.05], depthPct[30], spreadMs[8|0-30/0.5], mixPct[40], waveform[select sine|sine/triangle]
- `flanger` — **NOT-FOUND**: rateHz[0.5|0.05-5], depthPct[50], feedbackPct[45|0-90], phaseDeg[90|0-180/5], mixPct[50], waveform
- `phaser` — **NOT-FOUND**: stages[select 4|2/4/6/8], rateHz[0.8|0.05-6], depthPct[60], centerHz[800|100-4000/10], spread[50], feedbackPct[30|0-80], mixPct[50]
- `audio-saturation` — `mode[select soft-clip|6 modes]` | `drive[20|0-100]` | `toneHz[12000|1000-18000/100]` | `bias[0|±50]` | `mixPct[100]` | `outputGainDb[0|-24-6/0.1]` — BUG: params reader ignores mode, always soft-clip
- `pitch-shift` — `semitones[0|±24]` | `cents[0|±100]` | `preserveFormants[T]` + `quality[select balanced]` accepted, fixed-config
- `time-stretch` — by design NOT-FOUND (host transform): speedPct[100|25-400], preservePitch[T], quality
- `loudness-meter`, `spectrum-analyzer` — by design NOT-FOUND (analysis chains): targetLufs[-14], showTruePeak[T], showLRA[T]; viewMode/fftSize[2048]/smoothing[0.8]/clipThreshold[-0.3]/silenceThreshold[-45]/silenceMinMs[500]

### A.3 LUMETRI 7 modules — key paths (`engine/lumetri-types.ts`)

- mask: `mask.enabled(F)` `mask.feather(0-100,0)` `mask.opacity(0-100,100)` `mask.expansion(-50-50,0)` `mask.inverted(F)`
- basicCorrection: `basicCorrection.enabled(T)` `basicCorrection.inputLut(none|11 opts)` `whiteBalance.temperature/tint(-100-100,0)` `whiteBalance.saturation(0-200,100)` `light.exposure(-5-5,0)` `light.contrast/highlights/shadows/whites/blacks(-100-100,0)`
- creative: `creative.enabled(T)` `look(none|cinematic/vintage/bw/vibrant/muted/film/warm/cool)` `colorSpace(rec709/rec2020/p3-dci/p3-d65/srgb)` `intensity(0-100,100)` `adjustments.fadedFilm/sharpen(0-100,0)` `adjustments.vibrance(-100-100,0)` `adjustments.saturation(-100-100,0; types default 100)` `shadowTint.r/g/b` `highlightTint.r/g/b` `tintBalance(-100-100,0)`
- curves: `curves.enabled(T)` `rgbCurves.enabled(T)` `rgbCurves.master/red/green/blue.{enabled,points[{x0-255,y0-255}]}` `hueSatCurves.enabled(T)` `hueVsSat/hueVsHue/hueVsLuma/lumaVsSat/satVsSat.{enabled,points[]}`
- colorWheelsAndMatch: `enabled(T)` `comparisonView(F)` `faceDetection(F)` `shadows/midtones/highlights.{r,g,b}(-100-100,0)` `shadowsAmount/midtonesAmount/highlightsAmount(-100-100,0)`
- hslSecondary: `enabled(T)` `key.{setColor(null),addColors[],removeColors[]}` `selector.hueRange.{min0,max360}` `saturationRange.{min0,max100}` `lumaRange.{min0,max100}` `refine.{denoise,blur}(0-100,0)` `correction.enabled(T)` `correction.color.{r,g,b}` `correction.{temperature,tint,contrast,sharpen,saturation}` `showMask(F)` `colorOrGray(color|gray|colored)` `invertMask(F)`
- vignette: `enabled(T)` `amount(-100-100,0)` `midpoint(0-100,50)` `roundness(-100-100,0)` `feather(0-100,50)` `invert(F)`

### A.4 Transition inspector (`panels/transition-panel.tsx`)

Chrome (all): `durationMs[slider 100-5000/50/ms + s readout]` | `alignment[segmented center|start|end]` | `easing[select linear/ease-in/ease-out/ease-in-out/ease-in-out-cubic]` (def-level offers spring instead of cubic) | `reverse[checkbox|false]` | per-kind controls as range/select/color/toggle (select stored numeric index). Shared atoms: `duration[0.5|0.1-5/0.05/s]`, `direction[select from-right|4 dirs]`, `easing[select ease-in-out|+spring]`, `softness[0|0-100/%]`. Dissolve extras: `u_exposure "Film Look"[30|0-100/%]`, `dipColor[color #ffffff]`. Iris/clock: softness. Slide/push/wipe: bands[4|2-20], blades[4|2-12], blockSize[20/30|1-200/px], width/height[50|5-200/px], startAngle[-90|±180/°], radial angle[0|0-360/°], sweep splitDirection[H/V], zoomAmount[200|100-500/10/%], blurAmount[30|0-100/%]. FI families: intensity[50|0-100] (+flickerSpeed[5|1-30], blockSize, points[5|3-12], panels[4/8|2-24], slices[8|2-32], orientation[H/V], amplitude[50|0-200/px], cameraMove[6 opts], shape[circle/star/diamond/heart], color, midpoint, roundness, feather, highlight, quality, sharpColors, stroke size/color/opacity, softness). VR: intensity. Disabled smart/transformers render old projects.

## Appendix B — Transition catalog category-wise (all kinds + systems)

Counts (do not conflate): `VIDEO_TRANSITIONS` defs 67 (6 dissolve +8 FI-anim +5 FI-distort +6 FI-ess +3 FI-smart +12 FI-transf +5 VR +4 iris +2 page +5 slide +10 wipe +1 zoom) | shader keys 69 (+2 aliases `cross-dissolve→fade`, `iris-round→circle`) | family map 70 | Rust KNOWN 71 (+`rectangle`,`star` legacy) | TS parity-verified 68 (omits `center-split`) | Rust SUPPORTED ~65 / VERIFIED ~63-66 (export gate) / CPU 32 (rest degrade to dissolve + diagnostic) | legacy Remotion-only `none/flip/star/rectangle` | AI `list_transitions` "104" is stale; real enabled = 67−15 disabled = 52.

Preview routing: WebGL family engine draws all 69 shader keys (family selects diagnostics only — one physical path); Remotion maps only fade/cross-dissolve, wipe/random-wipe, slide/push/band-slide/whip, clockWipe, circle/iris-round, iris-box — everything else throws (no silent fade); unknown kinds raise `UnsupportedTransitionError`, never dissolve. Hash/noise chaos kinds use integer `ihash/iinoise` identical in GLSL+WGSL. Native tiers: SUPPORTED renders; VERIFIED gates export (`UNSUPPORTED_TRANSITION` fails loudly); CPU 32 per-pixel arms, rest fall back to cross-dissolve; `star/rectangle` approximated. Former hash blockers now exportable.

Interval/overlap/handles: `transitionIntervalMs` — IN: from..+dur; OUT: to−dur..to; BETWEEN center: cut±dur/2, start: cut..cut+dur, end: cut−dur..cut. Presentation window (mount/visibility) vs renderWindow (blend geometry) vs handles telemetry. Handles: outgoing `(trim.to−(trim.from+displayDur*rate))/rate`, incoming `trim.from/rate`, rate floor 0.0625. Clamp: IN/OUT→min(req,clipDisplay); BETWEEN center→min(req,2*min(L,R)), start→R, end→L; center zero-handle falls back to display duration; start/end set one side ∞. Easing inspector: linear/ease-in/ease-out/ease-in-out/ease-in-out-cubic (+reverse checkbox); def-level offers spring instead of cubic; engine passes `easing??"linear"`. Duration slider 100–5000ms step 50; timeline resize floor 100ms. Bridge UI: visual width floor 8px, 20–80% vertical band, amber (white+glow selected), kind label + seconds, ⚠ on handle warnings, 4px edge handles → `updateTransition(durationMs)`. Apply: junction (nearest cut within 3000ms → BETWEEN center) or edge (nearest start/end → OUT/IN vs black); panel Apply-at Auto/Start/End/Between; guards disabled-kind/same-track/duplicate/overlap/zero-handle; AI `apply_transition` with alignment/easing/placement/reverse/params. Panel tabs Transition|Keyframes|Curve; TransitionTab edit view (header, A→B/Edge, warnings, Duration, Alignment, Easing, Reverse, per-def controls) vs browser (search, Apply-at, category sections with counts, 53 selectable after verified-minus-disabled gating); KeyframesTab motion rows + on-demand groups + lanes; CurveTab bezier/velocity/accel.

Per-kind table (kind | family | look | dur | controls | disabled | preview | native):

DISSOLVE (blend): fade/Cross Dissolve (gamma-correct cross-blend, 0.5, V+C, WebGL+Remotion); cross-dissolve alias; additive-dissolve (A+B*p bloom, V+C); non-additive-dissolve (max-luminance, no mid flash, V+C); film-dissolve (front-loaded cubic, lifted blacks, −15% sat, warm mid +u_exposure%, V+C); dip-to-black (two-phase, V+C, Remotion fails); dip-to-white (+dipColor, V+C, Remotion fails).
WIPE (+clock): wipe (directional +softness, V+C, R); checkerboard (hash-delayed cells +w/h px, V+C); clockWipe (+startAngle, V+C, R); inset (center box expand, V+C); pinwheel (N blades, V+C); radial-wipe (+angle, V+C); random-blocks (+blockSize, V+C); random-wipe (per-column, V+C, R approx); spiral-boxes (polar spiral inward, 0.75, V+C); wedge-wipe (opposing triangles +feather, V+C); center-split (H/V +soft, V+C Rust; TS parity omits); fi-typewriter-impact (scanline +cursor glow, deterministic hash, V+D); fi-burn-chroma (heat-warp +aberration +burn glow, V+D); fi-chaos (multi-scale scatter, V+D); fi-star-wipe-impact (+points 3-12, V+D); fi-shape-flow (circle/star/diamond/heart matte, DISABLED smart-tools, V+D); fi-panel-wipe (+panels 2-12, DISABLED transformers, V+D); fi-plateau-wipe (flat-top diamond +glow, DISABLED, V+D); fi-stretch-wipe (elastic band +glow, DISABLED, V+D); fi-wave-impact (+amplitude px +distort, DISABLED, V+D); vr-gradient-wipe (360° luminance wipe, 0.75, V+D); vr-iris-wipe (equirect iris, V+D); vr-random-blocks (pole-enlarged, V+D); star/rectangle legacy (Remotion only, approximated natively).
SLIDE/PUSH (transform): slide, push, whip (+blurAmount, 0.3), band-slide (+bands), cross-zoom (+zoomAmount +radial blur +aberration +exposure, 0.4) — all V+C (Remotion slide approx for slide/push/band/whip); FI motion (block/flip/fold/pop/pull/spin/spring/typewriter, dur+E+I, V+D); fi-motion-camera (dolly/pan/tilt +mid cut, DISABLED, V+D); fi-motion-tween (scale/position morph, DISABLED, V+D); fi-film-roll (sprocket wind-on, DISABLED, V+D); fi-mirror-impact (H-mirror +center line, DISABLED, V+D); fi-slice (+slices, DISABLED, V+D); fi-split-impact (+orientation, DISABLED, V+D).
IRIS/CLOCK (wipe renderer, panel iris cat): circle/Iris Round, iris-round alias, iris-box, iris-diamond, iris-cross — all +easing+softness, V+C (Remotion circle/rectangle for round/box).
3D/FLIP/SPIN/PAGE (perspective): page-peel (+direction +shadow toggle, 0.75, V+C); page-turn (+backContent black/matte/transparent, V+C); fi-flip-motion (card flip, V+D); fi-fold-motion (accordion +shadows, V+D); fi-spin-motion (spin out/in, V+D); fi-3d-roll (cylinder +lighting, DISABLED, V+D); fi-3d-spin (cube faces, DISABLED, V+D); fi-louver (+panels, DISABLED, V+D); fi-page-peel-impact (curl +bounce, DISABLED, V+D); flip legacy (Remotion only, native fallback); none legacy (hard cut, no-op).
DISTORT: fi-earthquake (multi-freq shake, mid cut, V+D); fi-flicker (+speed, locks B last 15%, V+D); fi-glitch-2 (+blockSize, peak mid, V+D); fi-liquid-distortion (4-wave warp, V+D); fi-vhs-damage (tracking +bleed +noise, V+D); fi-blur-to-color (disc blur through color, V+D); vr-spherical-blur (radial 9-tap 360°, V+D).
OVERLAY: vr-chroma-leaks (spherical leak +vignette over cross-fade, 0.75, V+D).
FI ESSENTIALS/LIGHTS/MOTION panel cats map to the code families above; essentials blur-to-color/burn/chaos/mosaic/star/stretch (V+D); lights rgb-split/edge-glow/echo-glow(no-op arm)/bokeh/focus/glint(forced 1.1)/light-leaks/volumetric/wonder-glow (V+D); animation block/flip/fold/pop/pull/spin/spring/typewriter (V+D).

Gating: browser shows verified-minus-disabled (53; 15 greyed); timeline drop + AI refuse disabled; GPU export requires VERIFIED; CPU degrades FI/VR/star/rectangle to dissolve with diagnostic; unknown kinds block loudly.

## Appendix C — Navbar, dialogs, modals, shell (control-level)

Navbar (`navbar.tsx:171-477`): 3-col grid h-12 z-200; logo static; Undo/Redo ghost buttons → `engineStore.undo()/redo()` with can-flags; MenuBar fully wired (import→hidden file input→upload store; undo/redo; scopes/color/edit workspace; create-track→`opentrackmodal` event; rotoscope→animated panel toggle; export→routeExport; connector→modal); Edit pill static (no click; real switching lives in MenuBar handlers → `SET_WORKSPACE`, with global-grading toggled edit-off/color-on); Agent X → instant `togglePanel("aiChat")`; Download popover (MP4/JSON → `SET_EXPORT_STATE.exportType`; Export → locked `routeExport` → native/browser/setup-modal); setup modal (idle/connecting spinner; Ready auto-close→onReady; unsupported platform→browser export; download-for-OS via releases; Phase-1 Coming Soon; DEV cargo hint); dual DownloadProgressModal (read-only: %, stage labels, frame counts, elapsed/remaining, build label, bar; X/Cancel only hide, never abort); ConnectorExportModal (auto-start analyze→stage→run→package→done; ZIP download; retry/close); hidden multi file input (video/image/audio → upload store, value reset). DEAD code inside navbar: title edit state (no input rendered), entire ResizeVideo block (16:9/9:16/1:1 → `setCanvas`, never rendered), some unused imports.

Menu-bar REAL items handler→command→reducer: Add Track (modal or direct V-track → ADD_TRACK); Import (file dialog → upload pipeline); Export Media (routeExport → snapshot + runner → SET_EXPORT_STATE); Premiere/Resolve (connector staging/hash/bake/zip); Cut (clipboard + REMOVE_TRANSITION/DELETE_CLIP, needs selection); Copy/Paste (clipboard; paste offsets to playhead, fresh ids, batched ADD_CLIPs + reselect); Clear; Duplicate (CLONE_CLIP at display.to); Select/Deselect All; Marks (SET/CLEAR); Find (real dialog — name filter → select + seek to clip start; Enter cycles, Esc closes); Unlink/Link (UNLINK/LINK_CLIPS with enablement); Speed/Nest (notices only); Enable (UPDATE_CLIP details.enabled on active+linked); 14 Labels; Rotoscope open; Add Tracks (direct video or full modal config: 5 sections × enable/amount/placement/type → multi-track insert); Delete Tracks (modal with V1/A1 protection → REMOVE_TRACK + prune); Markers (ADD at playhead uuid, clear selected/all, next/prev with ±0.5ms hysteresis → SET_PLAYHEAD, edit via event → dialog with label/10 colors/notes/Save/Delete); View zoom (×1.5/×0.75/fit-from-duration/100% → SET_ZOOM; rulers via event; document fullscreen); Window workspace + 7 panel toggles (animated genie except aiChat); Help dialog (live registry list — only 6 registry combos + raw-letter listeners documented separately).

Modals/dialogs: add-tracks (5 sections × enable/amount/placement/type, OK/Cancel/backdrop); delete-track (per-group per-track checkboxes, V1/A1 protected, Delete/Cancel); auto-caption portal (language segmented, words 1-8, power 1-3, reset, Generate→proceed+close) + engine dialog (source select auto-pick, words, intensity, language, progress %, error box, Generate +1s auto-close, empty state); download progress (above); connector (above); static shortcuts modal (DEAD — never mounted; claims ⌘A/C/X/V/⌫/⌘Z/Space/⌘B/⌘±/arrows vs registry reality of 6 combos + raw listeners); editor notices (info/confirm/text-prompt queue, LIFO, backdrop/Enter/Esc); ripple preview (stats, Before/After shared-scale mini timelines, pills, per-track rows, blocked list, Cancel/Confirm, keys); color pickers (generic solid/gradient with format props → caption color fields; gradient stops with validated hex + positions → gradientStops; project color-matte modal with SV square + hue + hex → canvas upload); guides popover (master switch; composition type/enable/opacity/line-width/color; aspect presets + custom prompt + mask opacity + border; safe-zone preset + kind checkboxes + opacity; overlay import <400KB dataURL else blob + replace/remove + opacity/scale/position + reset; Done; all → SET_GUIDES); crop modal (aspect select, ElementCrop handles, Reset, Apply → EDIT_OBJECT crop + clear target; store with area/src/loading/scale/size); marker editor (above + drag pins 3px + Delete key); rename (clip via text prompt → UPDATE_CLIP name; folder inline input); folder picker (context menu → moveFileToFolder); project panel (Media/Effects tabs, search, import, list/grid, groups + folders, asset menu add/move/remove, create folder/adjustment/colormatte, prompt-based folder create — last native prompt in codebase); AI settings (provider/key/model/discovery/test/save/clear, memory-only); media-sources dialog (external module).

Editor shell (`editor.tsx:1656`): providers (Engine/PanelVisibility/MaskDrawing/HSLEyedropper + AudioGraphMount); color vs edit-large vs small-screen branches; edit tree (left 25% source+project / center 55% preview+keyframes over toolbar+timeline / right 20% Effect-Text-Subtitle tabs / ai-chat 24%) with resizable handles + layout events; click-select rings, double-click expand, floating rects in portal layer, non-floating fullscreen hiding peers; genie FLIP show/hide (620ms, reduced-motion instant, exposed toggle hook); per-panel fullscreen with Esc exit; center transport (scrub, ±1 frame, play/pause, clip volume 0-200 batched, live timecode, guides + scale); toolbars (8 tools + media rail + waveform meter with rAF dB). Visibility store (9 flags, default all-on except scopes/rotoscope/aiChat, animated except aiChat, NOT persisted; engine mirrors scopes/rotoscope) vs engine ui (layout/crop/export/folders/tool/workspace/rotoscope/audio-graph/guides with full defaults; project blob persisted debounced 800ms skipping playhead, with upload/asset backfill, NaN heal, volume migration, guides/fonts merge). Other persistence: font favorites, preset custom/favorites, user curve presets, effect clipboard, OPFS bytes, IDB mattes/frames.

## Appendix D — Keyframe systems (control-level + code-level)

Panel (`panels/keyframe-panel.tsx`): 7 always-on motion rows (positionX/Y ±4000px, scale 1-500%, rotation ±360°, anchor 0-100%, opacity 0-100%) reading live transform as static fallback; generic PropertyRow for any registry def (track lookup, playhead-relative time, ±8ms/frame-½ match epsilon, raw vs keyframed value, add-at-playhead in atomic batch, remove + static reset, Premiere-style write-through updating existing keys within 10ms else adding, prev/next navigation with seek, remove-all + reset); zones (prev chevron, stopwatch diamond, next, label, value editor per type — boolean toggle, enum select, color input, slider, numeric input, unit, remove-all); group order motion/adjustments/crop/audio/effects/other; clip fallback to first selection; discovery grouping (effect params labeled `effect·param`); timeline workspace (collapsible, ruler with pointer scrub + fixed 0.5s ticks, clip bar, per-property lanes with 80px gutters, select+seek on keyframe click, empty state); track/clip colors shared with timeline.

Row control (`control-item/keyframes/keyframe-row.tsx`): 80×16 mini strip with playhead line and deletable diamonds; slider stages locally, commits on release (onChange + conditional keyframe add); numeric input clamped; diamond toggles add/remove at clip-local time.

Curves tab (`curves/`): layout (clip row, property select with effect-qualified names, From→To, pair stepper, discrete banner, empty state → focus request); middle (preset grid, mode segmented value/velocity/acceleration/track, 96-sample SVG graph with stitched context + active pair highlight + endpoint/interior nodes + draggable bezier handles with arrow-key nudging + double-click add + Delete, bezier readout with copy/paste, shape sliders for exit/enter time+speed, param strip per preset, each-pair checkbox); footer (Reset/Revert/Apply with staged guard). Staging hook: committed-vs-staged copies, open-batch live preview, single-entry Apply, abort Revert, clip/property-change reset, unmount abort. Preset rail: search, family chips, 68px cards with 28-sample thumbnails, 3-col grid — all 36 ids (24 observed + 12 provisional). Param strip per preset key with sliders/inputs. User preset library in localStorage. Discovery: builtin grouping (crop→adjustments, volume→audio, blur/BCS→adjustments, else motion) + effect params via catalog (unknown never hidden) + skip empty tracks. Copy/paste: relative-time clipboard with domain-compatibility guard, snap preferring candidates else frame grid. Canonicalize: percent scaling, scale expansion, position aliases, adjustment→`effect.{id}.{param}` rewrite, deferred volume/rate/remap passthrough, `effect.*` verbatim, unknown warn+preserve; crop %→fraction with legacy rect support.

Engine (`engine/keyframe-engine.ts`): types (interpolation incl. preset refs, key values number/string/boolean, clip-local ms times, tracks with defaults); value-type inference (bool/color/enum/number); Newton 8-iteration bezier; CSS ease presets; 36-preset evaluator (polynomials, sine, expo, circOut-only — circIn/InOut fall back linear, physics back/overshoot/elastic/bounce/spring); segment progress with outgoing-wins; sampling with sorted fast path + binary search + exact-hit last-wins + discrete/color paths; mutations (add with same-time replace, remove, move with resort, value/interp/handle/preset updates with legacy promotion); copy/paste/snap; speed LUT (trapezoid integration, 16-step bezier subdivision, 40-iteration inversion + LUT build/invert).

Registry (`engine/property-registry.ts`): 19 builtins with ids/defaults/ranges/units (opacity, positionXY, scale/XY, rotation, anchorXY, volume, blur, brightness, contrast, saturation, crop×4, timeRemap); `effect.{id}.{param}` with 3-part dotted parse matching export prefix; control→def mapping (range→number, color→sRGB, toggle→boolean discrete, select→enum discrete); unknown→numeric fallback; legacy permissive scalars.

Stores/playback: singleton keyframe map with versioned subscriptions, engine hydration + external-change detection, direct getters/samplers, track get-or-create with defaults, engine sync dispatch, atomic batch edits, effect-param track cleanup on effect remove; selection refs + panel-focus sequencing; RAF playback driver reading direct samplers and writing transform/effect override refs without re-render (paused bumps for scrub).

AI tools (`ai/tools/keyframe-tools.ts`): property resolution (builtin vs effect id-or-kind), set (playhead-default, bounds-rejected, discrete-coerced, verified write), update nearest, remove nearest/all, get with filters, clipboard copy/paste (no domain guard), clear verified, listable catalog.

Rust parity: model/mutations/binary sampling/outgoing-wins/Newton/builtins match; GAPS — numeric-only sampling (no discrete hold, no color channels), preset table partial (missing quart/quint/sineInOut/expoInOut/circIn/InOut/back/elasticInOut/bounce/spring params), no copy/paste/snap/LUT-invert, canonical adjustment mapping without `effect.{id}` rewrite, value coercion vs preservation; ops helpers cover add-at-timeline/clear/move-sort only (no per-key remove/update/interp/handle/preset, f64-only, deterministic test ids); playback chain tests prove effect-param→pixel bridging + crop/mask fraction conversion; audio automation matches outgoing-wins/handles/easings with fixed preset params, linear scan (not binary), missing circIn/InOut + elasticInOut; evaluation legacy tuple path is linear-scan right-wins (divergent — canonical path is the parity reference).

Tests (6 files, `apps/editor-ui/tests/keyframe-*`): evaluator math identity (defaults, holds, midpoints, bezier, easings, outgoing-wins, discrete/color, duplicates, remap trapezoids); registry completeness (19 + effect round-trips + control mapping + fallbacks); discovery (grouping, effect params, unknown visibility, empty exclusion); editing UX (copy/paste/snap/handles); clip-op lifecycle (split partition, clone ids, trim/move/load/undo/batch/delete); export canonicalization (handles/presets/effect passthrough/bool/scale).

## Appendix E — Per-file inventories (areas previously covered only as groups)

Conventions: `MIRRORED` = Rust counterpart exists (see §4–§7 for math); `TS-ONLY` = browser/DOM/React, stays;
`WIRE` = exists natively, needs IPC wiring; `CREATE` = must be built per §10. One line per file.

### E.1 `player/items/` (31 files) — per-kind renderers

- `video.tsx` (1425 lines) — `video` via Remotion normally, raw `<video>` for remapped speed, `GpuVideoWrapper` for graded/GPU effects, canvas `RotoSubjectVideo` for rotoscope; hold-freeze at boundaries without seeking; effect-mask layering (≤3); CSS filter chain skipping GPU-only kinds; engine identity subscription + per-frame param overrides. MIRRORED (mask union, stack order, seek math); Remotion/GPU-wrapper/canvas/telemetry TS-ONLY.
- `audio.tsx` — `audio` only; driven-by-mixer ducking; rate/volume math. MIRRORED (mixer semantics).
- `image.tsx` — static `<Img>` + filter/mask/GPU wrap. MIRRORED (layer + mask + filters).
- `text.tsx` — Text/MotionText/per-word spans, overlay + per-word animation styles. MIRRORED (animation math via `animation_eval` + gallery goldens); editing DOM TS-ONLY.
- `shape.tsx` — solid div (`backgroundColor||#808080`) + container transform. MIRRORED (solid rect layer).
- `color-matte.tsx` — full-bleed fill. MIRRORED.
- `adjustment.tsx` — invisible semantics + dashed placeholder; effects via context. MIRRORED (accumulation + z-index test); placeholder TS-ONLY.
- `caption.tsx` — words vs plain-text fallback, overlay styles, remount-on-preset key. MIRRORED (timing/color/layout).
- `caption-word.tsx` (296, Emotion legacy) + `caption-animations.ts` (312, legacy math) — superseded systems. TS-ONLY (canonical evaluator is the mirror target).
- `caption-word-renderer.tsx` (1582) — canonical word renderer: layouts (straight/break/doubleLine/stackedLines), per-word color/opacity/background/padding/stroke/shadow/glow/blur/spacing/transforms, container box style, settled-state memo. MIRRORED (headless evaluator + layout + box style + parity fixtures); DOM/ResizeObserver TS-ONLY.
- `caption-word-animations.ts` — re-export shim of shared evaluator. MIRRORED via target.
- `motion-graphic.tsx` — preset registry render + fallback box. TS-ONLY (no native preset runtime).
- `illustration.tsx` — raw SVG injection. PARTIAL (vector layer if snapshotted).
- `roto-subject.tsx` — canvas `destination-in` matte paint loop. TS-ONLY (no native matte eval).
- `progress-bar.tsx` / `progress-frame.tsx` — progress overlays (frame maps to %; frame file has ms/rate unit inconsistency — fix when touching). TS-ONLY.
- `lineal/radial/hill/wave-audio-bars.tsx` wrappers + `audio-bars/audio-utils.ts` (RMS/dB/FFT scaling) + `bars/hill/wave/radial-visualization.tsx` — spectrum visualizers. TS-ONLY (Rust mixes, never maps bars).
- `index.ts` barrel — omits roto-subject + caption-word chain (live via deep imports; fix barrel or record style-only).

### E.2 `player/transitions/` (16) + `player/animated/` (6) + player root utilities

- `transition-series.tsx` (488) — Remotion Sequence/TransitionSeries orchestrator (validation, offsets, Freeze halves). TS-ONLY mechanics; progress math MIRRORED.
- `presentations/transition-map.ts` — kind router: fade/cross-dissolve, wipe/random-wipe, slide/push/band-slide/whip, clockWipe, circle/iris-round, iris-box mapped; everything else throws toward WebGL. Complementary to native (Remotion covers the handful; families cover the rest).
- `presentations/slide/circle/rectangle/star/sliding-doors` — per-kind programs (translate offsets with anti-white-line epsilon; SVG iris/star/door clips). MIRRORED headless except sliding-doors (no native test — WebGL owns it).
- `timings/linear-timing.ts` (used) / `spring-timing.ts` (exported, unused — no spring transitions natively either). `context.tsx`, `flatten-children.ts`, `validate.ts`, `use-transition-progress.ts`, `types.ts`, `index.ts` — React plumbing. TS-ONLY.
- `animated/presets.ts` (689, ~70 legacy presets) + `types.ts` + `index.ts` — gallery metadata; execution in css-keyframes/AnimationOverlay. INDIRECT mirror (resolved names via goldens; legacy property strings unmapped).
- `animated/AnimationOverlay.tsx` — phase pick (in ≤50% / loop / out ≥50%), duration/stagger/impact math, scrub-pure. MIRRORED math.
- `animated/css-keyframes.ts` (546) — gallery keyframes + canonical `computeFrameBasedStyle` (STRONGEST mirror — golden generator imports it). TS-ONLY delivery.
- `animated/HandwritingText.tsx` — per-char DOM stagger. TS-ONLY.
- Root utils: `merge-boundaries.ts` (seam-skip for pacing), `sample-clip-values.ts` (render-time sampler; PARTIAL mirror), `playhead-context.tsx` (RAF live ref + skip diagnostics), `renderer-selector.ts` (live/cached policy), `adjustment-layer-context.tsx` / `effect-param-override-context.tsx` / `transform-override-context.tsx` (ref maps, no re-render; PARTIAL), `media-background.tsx` (backdrop incl. 5-digit hex typo `#00000` — harmless, fix opportunistically), `handoff-telemetry.ts` + `-hud.tsx` (cut/playback diagnostics), `playback-resource-counters.ts` (rAF/rVFC patch), `base-sequence.tsx` (every item's Sequence wrapper — timing PARTIAL), `filter-active-clips.ts` (epsilon windows), `get-clip-source.ts` (DOM registry), `mask-overlay.tsx` + `preview-drawing-overlay.tsx` (drawing/mask commit — needs MASK_ADD), `media-playhead.ts` + `live-playhead.ts` (clocks), `sequence-item.tsx` + `styles.ts` + `index.ts`, `motion-text.tsx`, `incoming-preload.ts` (off-DOM warmup), `clip-transition-visibility.ts` (DOM handoff policy), `use-media-pacing.ts` (seam hold), `lib/audio-data.ts` (AudioDataManager LRU/TTL + frame combine; PARTIAL) + `lib/use-audio-meter-feed.ts` (audible-set registration), `components/hsl-eyedropper-overlay.tsx` (pixel sampler → HSL ranges; needs native HSL param coverage — `showMask/colorOrGray` already listed MISSING), `docs/HANDOFF-cut-telemetry.md` (cut investigation log).

### E.3 `render/shared/` (55) + `render/grading/` (11) + GPU/backends/root

- Spine: `compile-scene.ts` (SceneIR compiler + node cache) → `evaluation-input.ts` (live-vs-snapshot unification) → `preview-evaluation.ts` (CANONICAL evaluator: clips, keyframes, typography, effects, crop, audio, compositing) → `render-instruction-builder.ts` + `render-instruction.ts` (draw ops; mirrors Rust render-graph) → `renderers/canvas-renderer.ts` (crop→transform→opacity→effects→raster→text order; mirrors CPU renderer). All MIRRORED conceptually, TS implementations.
- Text: `canonical.ts` (serializer, key-for-key Rust mirror), `caption-word-evaluator.ts` (headless single truth), `caption-layout.ts`, `caption-box-style.ts`, `clip-box.ts` (TRANSFORM_CONTRACT). Validators: `snapshot-validator.ts` (structural/semantic gate; mirrors `snapshot/validate.rs`; deferred-name carve-out **CLOSED 2026-09-18** — `:260-261` listed 3 names of which only `playbackRate` was live; NOTE the *wired* native validator `preflight/src/validator.rs:70` performs no keyframe-name check at all — **D-14**), `validate-scene.ts`, `caption-details-validator.ts` (fail-closed; never called in pipeline — call warn-only), `caption-feature-registry.ts` (must match JSON exactly, both sides).
- Audio: `compile-audio.ts` (timeline-audio-only contract; mirrors ner-audio). Features plugins: `features/text|video|image|audio|effects-feature.ts` (dispatch architecture; static dispatch natively).
- Caches/perf: `compile-cache.ts`, `evaluation-cache.ts`, `presentation-cache.ts`, `revision-token.ts`, `resource-manager.ts` (LRU media), `frame-cache.ts` (IDB+memory decoded frames). TS-ONLY perf layer (native has own caching).
- Contracts/types: `evaluated-scene.ts`, `scene-ir.ts`, `scene-graph.ts` (legacy), `render-context.ts` (DI), `renderer-interface.ts` (current), `renderer-backend.ts` (legacy), `renderer-contract.ts` (stub CanvasRenderer + THROWING WebGLRenderer — record alongside webgl-renderer.ts placeholder), `encoder-interface.ts` (PngSequenceEncoder; mirrors ner-encoder), `compositor.ts`, `compositors/transition-compositor.ts` (sole transition-opacity owner).
- Observability: `debug-config.ts`, `evaluation-trace.ts`, `export-tracer.ts`, `pipeline-instrumentor.ts`, `render-statistics.ts`, `parity-dashboard.ts`, `parity-validation.ts`, `golden-harness.ts` (bit-for-bit vs Rust golden_capture), `reproducer-capture.ts` (`window.__reproducer` → Rust forensics bridge), `__tests__/parity.test.ts`.
- Deprecated/kept: `evaluate-dynamic.ts`, `frame-evaluator.ts` (rollback only). `webgl-renderer.ts` — WHOLE-FILE PLACEHOLDER (null contexts, "Not yet implemented" warn). `protocol.ts` (mirrors Rust protocol constants).
- Grading (single-source math, TS+GLSL with Rust mirrors): `index.ts` barrel, `color-utils.ts` (spaces/luma/gamma), `asc-cdl.ts`, `extract.ts`, `hsl-secondary.ts`, `migrations.ts` (schema normalizer), `opponent-wheel.ts`, `shader-snippets.ts`, `tint.ts`, `tonal-masks.ts`, `vignette.ts`.
- GPU: `gpu-pipeline/` (index barrel, per-family shaders, ping-pong FBO composer + parity helpers — default off until ≤1 LSB parity; NOTE `shaders.ts:84,145` hue/unsharp placeholder comments), `backends/webgl.ts` (WebGL2 compositor backend), `gpu-renderer.tsx` (preview wiring), `gpu-video-wrapper.tsx` (~4020-line mega-shader reference), `color-grading-engine.ts` + `color-grading-pipeline.ts` (GPU grading; migrating to grading/* snippets), `effect-executor.ts` (dispatcher), `transition-engine.ts` (per-kind GLSL programs), `gpu-demand.ts` (warm hooks), `webgl-tracker.ts` (lifecycle + context-loss), `render/debug-panel.tsx` (GPU status).
- Orchestration/root: `render-orchestrator.ts` (preview path; native runtime orchestrates server-side), `render-graph.ts` (legacy CompositeGraph IR — distinct from SceneIR path), `render-types.ts`, `render.worker.ts` (OffscreenCanvas/WebCodecs/MediaRecorder baker; no `new Worker()` callsite in render/* — spawned by preview-cache bake path; verify wiring), `background-scheduler.ts`, `preview-bake-scheduler.ts`, `queue-monitor.ts`, `raf-monitor.ts`, `phase-timer.ts`, `adaptive-resolution.ts` (preview-only caps), `local-render.ts` (flat-WebM pre-render), `media-source.ts` (OPFS proxy tiers), `export-validator.ts` (cache-vs-live pixel diff), `transition-debug.ts` (execution traces), `render-test.ts` (console suite, excluded from typecheck), `diagnostics.ts`.

### E.4 Motion presets (18) + primitives + param editor — all TS-ONLY (Remotion; no native preset runtime)

`helloWorld, livingSilhouette (multi-file: figure paths, jitter/redraw, paper grain, 5 verify PNGs = golden hold/entry/exit frames), aiBenchmark (+data), progressBar, typewriterHighlight, wordRotation, createdFor, barChart (+variants square/vertical/landscape, spring bars), benchmarkBars, glowingFishLoader (Lottie JSON wrapper), coloredBarChart, dvdBounce (integrated simulation, palette cycling), goldPriceHistogram, counterStats, textVanishingWall (+data), bar-chart family variants, colored variants` + unexported `connected-nodes, chess-pieces (SVG piece set), diamond-counter` (3 missing from `presets/index.ts` barrel — export or delete) + `hello-world/verify.ts` smoke check. `primitives/noise.ts` (seeded Perlin/fbm, silhouette-only). `preset-param-editor.tsx` (Zod-introspected auto-form: fields, colors, sliders, object arrays).

### E.5 `control-item/` files — all TS-ONLY UI writing shared commands (already-mirrored engine)

`common/` (32): aliases (legacy event names), animation-caption, animation-duration, animations (picker shell), aspect-ratio (LOCAL-ONLY stub — writes nothing), blur, brightness, caption-colors, caption-words (753-line word/line ops), flip, mask-editor (631 lines — rect/ellipse/pen, feather/opacity/expansion/invert/blend; needs MASK_ADD), opacity, outline, playback-rate, preset-caption, preset-picker (generic grid), preset-text (floating picker opener), radius, shadow, speed-control (drag/wheel/RAF-throttled), speed, subtitle-animation/background-box/colors/edit/glow/text-effects/transform/typography (each writes its `details` slice), text (655-line style panel), transform (STUB — static inputs, writes nothing), volume. `floating-controls/`: router + font-family-picker + text-preset-picker + caption-preset-picker + animation-picker + animation-caption. `keyframes/keyframe-row.tsx` (slider/number/diamond/mini-strip → keyframe store). `smart.tsx` ("Ai things" header stub), `presets.tsx` ("Presets" header stub). `clip-compat.ts` (Clip→legacy shim, deletion-gated). `animations.tsx` (legacy ADD_ANIMATION path). Assemblers `basic-video/image/audio/text/caption` + `control-item.tsx` router + `index.tsx` (single-export barrel omitting ~50 files — deep-import style; fix or record). NOTE: `control-item-horizontal.tsx` + `control-list.tsx` do not exist on disk (earlier reference was wrong — corrected here).

### E.6 `engine/` leftovers + small dirs

- `engine/subsystems/drag-engine.ts` (mostly dead: updateDrag/endDrag never called by timeline; selection-manager re-snapshots origin per move — delete or fix), `engine/subsystems/snap-engine.ts` (440-line Premiere-style authority — fully mirrored).
- `engine/tests/trim-logic.test.ts` (241) + `tests/source-time-handoff.test.ts` (313, WebGL→DOM continuity) — TS-only tests; mirror cases natively where logic ported.
- `engine/lumetri-types.ts` (516, 7-module model — mirrored), `mappers.ts` (DesignCombo bridge, deletion-gated), `legacy-state-adapter.ts` (468, tolerant proxy), `render-graph-ir.ts` (244, topological IR — mirrors Rust render-graph), `migration-adapter.ts` (82, Clip→ITrackItem), `presentation-clip.ts` (237, frozen per-clip cache), `adjustment-effects.ts` (125, details↔effects sync — mirrored), `audio-preview.ts` (195, keep-region concat + linear fades — port fades natively), `clip-time.ts` (44, player-frame→ms authority), `shallow-equal.ts` (34, selector gate), `index.ts` (facade explicitly NOT exporting legacy bridge/adapters).
- Small dirs (all TS-ONLY unless noted): `utils/` (26 — extraction, probes, fonts, format, filmstrip, thumbnail-cache, timeline math, effect-apply-target rule, legacy event bus); `media/` (26 — types/telemetry/kinds/events/diagnostics, mediainfo runtime, OPFS store, hashing, background jobs, asset resolver, probe providers/manager/mapper (duration-unit bug lives in mapper), browser/native probes, import pipeline (MIRRORED), magic-bytes/extension detect, decode session, capability strategy/profiles/registry); `audio/` (22 — engine singleton, preview mixer, WSOLA stretch, loudness, automation types/scheduler/resolver, test harness, measure suite, graph compiler/factory/validator/clip-effects (MIRRORED logic), DSP processors/math); `hooks/` (21 — all React glue; pacing, playhead advance, shortcuts, ripple action, native-runtime detect, tool behavior); `rotoscope/` (16 — integration bridge, matte store/source, worker + client, mask ops, frame capture, composite, commands, scheduler, MediaPipe engine + compat + temporal + metrics); `data/` (16 — effect/transition/audio/font/caption/motion/upload catalogs); `scene/` (15 — board, droppable, empty, interactions, monitor-grid (reference grid none/thirds/center/grid), preview-transport, scale-control, guides/*); `curves/` (13 — evaluator, math, 36-catalog, presets-store (see barrel gap), staging, graph/* 7 files); `store/` (10 — crop, data, download, folder, font-library, keyframe-selection, keyframe-store, layout, preset, legacy use-store); `transitions/` (8 — diagnostics, family-map, index, parity-verified, pipeline, renderers, 2 tests); `constants/` (5); `interchange/` (3 — connector adapter + runtime client: MIRRORED facade); `interfaces/` (3 — menu/layout/editor/caption contracts; types never inventoried — recorded here); `inspect/` (preview-cache DevTools wrapper); `native-export/` (config rollout gates); `crop-modal/` (dialog + element handles); `debug/` (render overlay).

### E.7 App shell, kit, tests, scripts, public

- `components/` (84): root providers/loaders (`query-provider` singleton config, `theme-provider`, `editor-loader` dynamic import, `loading-screen`, `back-nav`, `store-initializer` — STUBBED to null, still mounted in layout: remove or restore); `uploads/` panel (thumbnail extraction duplication with media-toolbar — dedupe); `shared/` (draggable + drag-data singleton + ghost suppression, portal overlay/menu, Lucide map, custom logos, 379-line bespoke effects icon set); `ui/` (~38 shadcn primitives incl. sonner Toaster, chat/markdown/interrupt AI UI, mode-toggle (unreachable in editor — wire or remove), droppable, file-preview); `color-picker/` (~33 vendored solid+gradient with parse/validate/debounce utils).
- `app/` root: `layout.tsx` (Inter+Geist, metadata, Theme/Query/store-init/Toaster/Analytics nesting), `page.tsx` + `edit/page.tsx` + `edit/[...id]/page.tsx` (dynamic Editor, deep-link ready, sceneId unused), `globals.css` (1036-line design system + `body[data-tool]` cursors), `icon.png`. API routes (16, covered in analysis): ai-proxy allowlist relay, music/sfx/pexels/photos/videos proxies, caption-backend spawner (THE power-word link), media-search + test, render create/status (DesignCombo cloud), research download proxy, transcribe + status, uploads presign/url, voices.
- `lib/` (9): `cn()`, legacy Upload type, media-search contracts/orchestrator/Pexels provider + registry, PCHIP monotone-cubic + 512-sample LUT builder + curve engine (centralized applier). `src/hooks/` (5): pexels videos/images + caches, media queries, clipboard+toast, autosize textarea. `src/utils/` (4): legacy remote upload service, metadata, id gen, anchor download. `src/store/` (2): `use-scene-store` DEPRECATED stub (noop) + 823-line upload-store facade (validation, blob-liveness + OPFS recovery, gap-aware placement, paired audio tracks, import pipeline). `src/constants/api.ts` (service endpoints + caption backend :8000).
- `tests/` (~100): audio DSP/graph/mixer/limiter/loudness/pitch/stretch/NR/speech/gate/meter/viz contract groups (16) + Playwright browser specs (7, SwiftShader, :3100 boot); keyframe evaluator/registry/discovery/editing/clip-ops/canonicalize (6); AI resolvers/slash/approval/transcribe/parity (8); caption word/text/templates/registry (4); transitions goldens (8); canonical/schema/gate/golden-write/export (5); engine/store/upload/import/probe/mapper/magic/asset/hash (9); ripple/track-select/drop-resolver/filter/shallow (5); render curve/keyframes/parity/bake/scheduler/snapshot/adaptive/gpu/harness/hygiene/diagnostics (13); jobs/scheduler/telemetry/strategy/capability/font/conventions/cold-start (8); helpers (4 shims/fixtures). Verdict: TS behavioral coverage is broad; native mirror coverage lives in Rust test files + golden manifests, not 1:1 per TS test — record per-area, no action except porting the trim/source-handoff cases noted in E.6.
- `scripts/`: W-1 browser/native produce/diff/pix/metric/debug scripts (parity pipeline tooling), cert preview + 1767-line native cert, runtime starter ps1, dev-stable wrapper, INTERACTION.md standard (enforced by test), 1284-line pipeline mental-model doc, audio Playwright config, next.config.ts (strict off, build-error ignore, mediainfo alias — do NOT ship ignoreBuildErrors to production build; record).
- `public/`: local ffmpeg-core wasm/js (no COEP need), MediaInfo wasm (bundler workaround), banner.png, 5 Next boilerplate SVGs.

### E.8 Rust docs/tools, runtime tests, audits, sidecar frontend, verify, desktop, packaging, connector extras, specs docs

- `rust/engine/docs/` (45): machine inventories (COMMAND/EFFECT/TRANSITION/TEXT-ANIMATION/FONT/CAPTION/AUDIO/LUMETRI JSON + parity matrix + partial audit + dependency map + runtime-ref boundaries + migration graph/summary/manifest/audit + import tree + conversion graph) + `CHECKPOINTS/cycle-00..22` (N0 scaffold → N13 export, incl. key closure cycles 11/12 N4, 13 N5, 14–21 N6–N13, 22 fidelity audit FAILED with fix order keyframe→ffmpeg→cold-open→panels→easing→degraded→persistence→remainder; 267 findings). FIDELITY GATE IS RED — conversion work must follow its fix order; ledger §10 items map onto it. **UPDATE 2026-09-18:** fix-order item 1 (keyframe timestamp domain, N11 BLOCKER) is **CLOSED** — the audit described the retired slint UI; the Tauri+React architecture already implements the audit's own remedy, and the missing piece was the audit's required boundary test. Item 2 (ffmpeg availability, N13) is **CLOSED** — the deterministic resolver already exists; the gap was unproven precedence, now pinned by tests. Both: see the GATE 3B.1 / 3B.2 / 3B.3 entries below. Item 3 (cold-open defaults, N3/N4) is **CLOSED** — the native `create_empty_project` already mirrors TS `createEmptyProject` exactly (1080×1920, "Main", V1+A1 paired, zoom 0.1, transparent bg); the audit's line numbers pointed at a pre-fix file version. The gap was unproven *TS-drift* protection (the existing Rust test hardcodes values), now closed by a TS-source-scan parity pin. Item 4 (panels, N1/N5/N9/N8) is **CLOSED** — those findings describe a *retired slint UI* (`main.slint` no longer exists; the architecture is Tauri+React where the React editor is the panel UI). The two named left-column panels are real React components, and the native engine implements the panel-*state* commands the audit marked VERIFIED_EQUIVALENT. See the GATE 3B.4 entry below. Item 5 (easing math, N7/CROSS) is **CLOSED** — the audit's "CSS cubic-bezier instead of TS polynomials; ease-in-out-cubic and spring are linear passthroughs" was **already remediated**: both `apply_easing` and its duplicate `apply_transition_easing` implement the exact TS polynomial set, and exact-value tests (1e-12) plus a duplicate-agreement guard pin them. See the GATE 3B.5 entry below. The only remaining easing-adjacent item is **N11** (a narrow keyframe-bezier handle fallback, VERIFIED_EQUIVALENT overall) — recorded as **D-20**. Item 6 (degraded transitions, N8) is **CLOSED as a recorded divergence** — `flip`/`flipEntry` are genuinely 3D `rotateY` in TS with no native geometric equivalent; the engine degrades them to a fade and marks them DEGRADED / `parity_verified: false` (pinned by `capability_registry_never_marks_degraded_as_verified`). The full 2D-projection fix (`scale_x = cos θ`) is deferred behind a `scale_x` render field — recorded as **D-21**. The cycle-16 checkpoint doc now qualifies the "12 gallery actions." See the GATE 3B.6 entry below. Item 7 (persistence envelope, N12/N3) is **CLOSED** — the envelope (N12) was **already** a bare project (stale premise); the real finding was N3's null-vs-omitted serialization (58 shape diffs), now fixed field-selectively with `skip_serializing_if` (**58 → 2**, the 2 being the intentional `playerRef`/`sceneMoveableRef` ref omission, D-22). See the GATE 3B.7 entry below.
- `rust/engine/tools/` (25): `audit/` (aggregate/diff/compare/gap scripts + n3/n4/n5/n6_n7/n8_n9 JSON evidence + ts/rust case lists + backlog; `native/` ABSENT on disk — earlier reference corrected) + `migration/` (9 `.cjs` TS-AST→JSON→Rust generators using `video-editor/node_modules/typescript` — STALE PATH post-restructure to `apps/editor-ui`; fix path or vendor TS).
- `native-export-runtime/tests/tests/` (25): canonical contract/parity, certification export (L0–L6 chain), e2e (1128-line), end-to-end colormatte, executor errors, feature coverage (2030-line sRGB math), integration, interaction torture, manifest parity (browser-kind parse gate), minimal GPU text placement, representation audit (structural asserts), text/caption coverage, transition BETWEEN invariant + export matrix (104×3) + panel parity + parity-18 + native dump, goldens (frames + harness I/O + MSE), typography e2e (preview=L2=L4=luma=L6), W-1 harness (determinism assert), caption template suite, common helpers. Fixtures: torture/simple-video/regression/gpu/av-sync/gallery-goldens/certification-chain/golden frames/transition manifest; parity-fixtures 01–08 shared wire fixtures + native manifest output; `src/golden_capture.rs` helpers. SDK (WS client + protocol types), protocol-schema (snapshot + messages JSON-Schema), docs (TRANSFORM_CONTRACT v4 supersedes old center/anchor claims; SNAPSHOT_AUDIT factor table), config (LocalTrusted origins + 300s idle), scripts (setup ps1, gallery-golden generator importing TS `computeFrameBasedStyle`), strays (build/test/forensic logs — 7 errors in eval_build.txt re: missing trace_evaluator fns — verify fixed or file task; PIPELINE_DIAGNOSIS_AND_PLAN; adapter example; verify-export ps1).
- `system_INFO/` (13 + 9 issues + 11 docx binaries unreadable here): preview-playback architecture, WebGL lag analyses ×2, curve-editor plan, panels property audit, native-export gap audit, media storage/compatibility, AUDIO_DSP_CONTRACT (binding — changes need fixtures+dual suites) + CERTIFICATION_REPORT (5 certified effects), upload_store, agent details/plan, browser-agent plan (locked V1, separate runtime concept), CHUNK_0 baseline, transition-system analysis (overlap/progress/easing anchor), keyframe matrix + 2211-line implementation spec (canonical evaluate + non-negotiables — N11 basis), text-caption parity plan (P1-before-P3, no-silent-default rule), export text/caption gaps (validator never called = biggest missing piece; spacing strings; gradient disables; outline branch; glow; wordBehaviors; legacy anims→STATIC), ripple fix spec (N4 parity basis), nothing_During-cut (media-following arch + instrumentation — N5 mirror basis), WebGL perf root-cause + progressive-prep plan (APPROVED: idle-sliced warmup, per-family split, adaptive cap).
- `power-word-detection/frontend/src/` (18): routes (upload/processing/results/vertical-preview), zustand preview store, types/api/templates/utils libs, 9 components (screens + frame/gallery/header/playback-controller/caption renderer). Backend/topology covered in analysis (FastAPI jobs/health/DB/models/runner/progress + 24-module caption engine + volumes + env template).
- `verify/`: N0–N5 node docs, engine-harness.ts (WebGL oracle via headless Edge), harness.html, capture-preview.mjs + capture-native.ps1 (GDI capturer), diff.mjs (MAE + PNG writer), generate-manifest.mjs (family-map → kind-manifest), promote.mjs (human-gated verified set — never auto/CI), kind-manifest.json (authoritative matrix), n1/n2 PNG + stderr evidence, parity/ sub-harness (24 untracked files: scene/probe captures, RGBA dumps, MP4/mix, diffs, PARITY_REPORT — UNTRACKED, no commit; commit or record intentional).
- `apps/desktop/`: `src-tauri/capabilities/default.json` (window/dialog/fs ACL — audit when wiring), `icons/*` (4), `build.rs`, `tauri.conf.json`, `src/main.rs` shim, `MANUAL_TEST_CHECKLIST.md` (side-by-side A/B record sheet incl. copy/cut/paste + undo-120 + transitions + panels — the manual parity protocol), `README.md` (exact-UI doctrine + D: workaround + out-of-scope prod export note), `package.json` (Tauri 2 CLI only).
- `packaging/`: WiX Product.wxs (perMachine MSI, FFmpeg bundle, .octproj assoc, Start Menu, HKCU flag) + 6-stage release ps1 (build, stage ffmpeg, ZIP, MSI-if-tooling, VERSION+SHA256). No ledger section existed — recorded here.
- `.github/workflows/canonical-parity.yml`: ts-parity + rust-parity + transition-parity + perf-budget (TS ≤1000ms, Rust ≤500ms) gates on schema/evaluator/parity-test paths. No ledger section existed — recorded here.
- `connector/tests/` (6: m1-gate, classifier, compatibility-matrix, xmeml, manifest, bake-helpers) + `fixtures/` (premiere/resolve reference XML) + `dist/` (tsc emit, build output only). `src/index.ts` export surface + classifier rules/bake-groups + package builder/media-map/naming/bake-helpers + writers + utils — covered structurally in analysis; recorded here.
- `specs/`: RENDERING_SPEC (pixel-math authority) + canonical-text-schema (CONTRACT closed F3 decision, 3 schemas, feature-registry, field-inventory, 30-template suite, typography-export-plan, perf-budgets enforced in CI, gap-audit, 21 fixtures + 21 goldens).
- Stale-path note: `agent.md`, `NATIVE_IMPLEMENTATION_PLAN.md`, `Readme.md`, `graft/` index still cite `video-editor/` (renamed `apps/editor-ui`), `crates/{commands,audio_mixer,types}` (now audio/protocol), `video-editor-native/`, `typescript-to-rust/` (retired), `tools/native/` (absent). Migration generator path `video-editor/node_modules/typescript` is stale — fix to `apps/editor-ui`.

## Appendix F — Unrecorded stubs / dead UI / unwired code (safety-net sweep 2026-09-17)

Each item: location → what it is → decision (delete / wire / record). Rust `unimplemented!/todo!`: NONE in
source (only audit JSON) — clean. Rust `panic!`/catch-alls: test-only or intentional guards — no action.

### F.1 Permanently-disabled clip-menu rows (`timeline/clip-context-menu.tsx`, `disabled:true`, no handler ever)

- `:180` Paste Attributes… | `:182` Remove Attributes… | `:205` Synchronize | `:209` Make Subsequence | `:236` Fill Frame | `:237` Adjustment Layer (row dead; creation via elements panel + project panel works). Decision: delete rows, or record as accepted Premiere-gap (cf. §8). Contrast: Scale/Fit-to-Frame beside them are wired.

### F.2 Permanently-disabled menu-bar rows (`menu-bar.tsx`, `disabled:true`, tooltip "na", can never enable)

- File: New Project/Production/Team Project/Sequence (`:286-289`), Open Project/Production/Team/Recent (`:294-298`), Close/Close-Project/Close-All (`:301-303`), Save/Save-As/Save-Copy/Save-Template/Save-All/Revert (`:305-310`), Link Media/Make Offline (`:312-313`), Import Recent/Adobe Stock (`:316-317`), Send-to-Media-Encoder/Captions/EDL/OMF/AAF/FCP-XML (`:320-325`), Media Properties/Project-Settings/Production-Settings/Project-Manager/Exit (`:331-336`).
- Edit → Preferences ×10 (`:417-426`). Sequence → Settings/Remove-Edit/Remove-All-Edits (`:487,500-501`). Graphics-&-Titles → Text/Rectangle/Ellipse/Legacy-Titler, Track-Matte/Essential-Graphics/Captions (`:551-561`). Window → Color/Effects/Assembly/Audio/Learning workspaces + Reset (`:597-603`). Help → User Guide/System Requirements/About (`:618-621`).
- Decision: delete block or keep as declared out-of-scope (§8). NOTE: Save family is greyed in TS but Rust save/load endpoints exist — when wiring persistence, these rows must be re-enabled (record in wiring plan).

### F.3 `console.log` stub dispatches (same pattern as recorded SFX stub)

- `menu-item/elements.tsx:13-20,502-551` — `ADD_LINEAL/RADIAL/WAVE/HILL_AUDIO_BARS` via local `dispatch=(k,p)=>console.log(...)`; 4 visualizer adds never reach engine. Decision: wire to ADD_CLIP (visualizer kinds are TS-only legacy — also decide Rust home: none; keep TS-side permanent).
- `menu-item/voice-over.tsx:10-24` — `ADD_TEXT` via `console.log` stub (vs real dispatch in texts panel). Decision: wire like texts panel or delete panel (rail-unreachable already).
- `menu-item/sfx.tsx:153-162` — Clear button with commented-out onClick + `disabled={isLoading}`: dead chrome beyond recorded SFX-add stub. Decision: delete or wire clear.
- `navbar.tsx:150` — `handleCreateProject` defined, zero callers. Decision: delete.

### F.4 Preview/render placeholders

- `render/shared/webgl-renderer.ts:1-41` — whole-backend placeholder (null contexts, "TODO: Initialize shaders", warn-only render). Decision: delete file (real GPU path is `backends/webgl.ts` + grading engine); keep only if earmarked for a future backend.
- `render/shared/renderer-contract.ts:69-79` — `WebGLRenderer.evaluate/render` throw "not yet implemented". Decision: delete with above.
- `render/gpu-pipeline/shaders.ts:84,145` — hue-shift + unsharp marked placeholder/simplified. Decision: record as accepted approximation or schedule real kernels.
- `data/video-effects.ts:870-878` — CURVES pushes fake `contrast(1.03)+saturate(1.02)` ("placeholder - needs canvas"). Decision: replace with real curve evaluation or remove kind.
- `render/shared/preview-evaluation.ts:792-801` — empty `apply:()=>{}` pipeline closure per effect. Decision: verify harmless; remove if dead.
- `render/shared/snapshot-validator.ts:260-261` — volume/playbackRate/timeRemap accepted WITHOUT validation (Phase 1A deferred). Decision: close carve-out (validate warns) per text-gaps audit. **CLOSED 2026-09-18 (GATE 3A.3)** — carve-out closed warn-only via `classifyKeyframeName` + a `deferred_keyframe_property` semantic warning. **CORRECTION:** only `playbackRate` was ever genuinely deferred. `volume` and `timeRemap` are in `CANONICAL_KEYFRAME_PROPERTIES`, and the carve-out ran *after* the canonical check, so two of its three branches were unreachable dead code — this line's "three properties" grouping came from Rust's *evaluator* (which groups them for value handling), not from the validator. The validator's name-level deferral is one name, now pinned to `snapshot/src/validate.rs:87`. Do not conflate with the writer's `DEFERRED_PASSTHROUGH_PROPERTIES` (3 names, value-level). See App. G.3.

### F.5 Barrel omissions / unreachable code (zero importers verified)

- `curves/presets-store.ts` (`list/save/deleteUserPreset`) — zero importers; `curves/index.ts` also omits all 7 `graph/` files (live via deep import). Decision: export through barrel or delete store.
- `timeline/items/clip-item.tsx`, `preview-drag-item.ts`, `timeline.ts` (items dir) — zero importers; `timeline/items/index.ts` omits live files. Decision: delete dead files; fix barrel.
- `control-item/index.tsx` — single `ControlItem` export for ~50 files (deep-import style works, barrel misleading). Decision: expand barrel or record convention.
- `player/items/index.ts` — omits roto-subject + caption-word chain (deep-imported). Decision: expand barrel (will break future barrel consumers otherwise).
- `panels/transition-panel.tsx:8` — stale "Keyframes — placeholder" header over live tabs. Decision: delete comment.

### F.6 Bridge absolutization (stronger than prior "mostly unwired")

- Zero `invoke("octavius_*")` / `@tauri-apps/*` / `octavius://…` consumers in `apps/editor-ui/src` vs 47 registered commands (`lib.rs:1487+`). Decision: wiring plan proceeds surface-by-surface (transport+scene first per §10.5); add a CI grep gate FAILING if UI invokes unwired commands, and a ledger §11 recount hook.

## Appendix G — Safety-net verification record (2026-09-17)

### G.1 Recounts (re-run to re-verify; PowerShell)

- EditorCommands: parse `rust/engine/crates/octavius-core/src/commands.rs` enum allowing
  `Name {` with space → **83** (naive `Name{`-only regex returns 10 — trap documented).
- Tauri fns: `fn octavius_` in `apps/desktop/src-tauri/src/lib.rs` → **47**.
- Video effects: unique `kind:` in `data/video-effects.ts` → **46** (47 raw hits = 1 duplicate reference).
- Audio effects: unique `kind:` in `data/audio-effects.ts` → **24** (40 raw hits = duplicates).
- Transition literal defs: `kind:` in `data/video-transitions.ts` → **31** (rest are FI/VR factories; total 67).
- Bridge callers: `invoke\("octavius_|@tauri|octavius://` in `apps/editor-ui/src` (`*.ts,*.tsx`) → **0**.
- Barrel checks: `clip-item` importers → 0; `curves/index.ts` → 4 exports (graph/ + store omitted).

### G.2 Corrections applied to this ledger

- §0 bridge row: "mostly unwired" → absolute zero callers (verified).
- §10.7: added specs-count reconciliation, shortcuts-modal dead file, Find-dialog supersession.
- Appendix C premise corrected: Find dialog EXISTS (`menu-bar.tsx:1023-1048`); `control-item-horizontal.tsx` / `control-list.tsx` do NOT exist (earlier reference wrong — struck from E.5 scope).
- Open question retained: specs 21/21 files vs 71/71+30/30 cases mapping (files ≠ cases; confirm which files hold multi-case suites).
- Audit method note: coverage audit + stub sweep agents worked from this file at 398 lines; their miss lists are now Appendices E/F; fully-covered confirmations: delete-track modal, crate lists, preset-barrel-3, all previously recorded stubs (SFX, snapshot, nest, slip, chorus/flanger/phaser, saturation bug, Extract omission, fades, help mismatches, C/V quirks, double-fire, Roboto, validator, paste batching), Rust todo/panic hygiene.

### G.3 Corrections applied 2026-09-18 (Wave 1 implementation)

Three statements in this ledger were stale. The ledger is the plan, so the *statement* is corrected
here; the affected work item is closed in `IMPLEMENTATION_CHECKLIST.md`.

- **§3 (timeline mechanics)**: `compute_track_forward_selection` is listed as missing. It is **not** —
  it already exists as `track_forward_selection` in `octavius-app/src/timeline_ops.rs`. Struck from the
  gap list; no work needed.
- **§4 (effects)**: `ExtractEffect` was recorded as defined-but-unregistered, implying a live gap. It is
  unregistered inside `EffectRegistry`, but that registry has **zero consumers** (verified: no callers
  in the whole workspace). The live `extract` path already works. Registration was still added for
  hygiene, but this was never a user-visible defect — do not carry it as a parity item.
- **`Store` batch API**: an old comment in `timeline_ops.rs` claimed history batching was unavailable.
  `octavius_app::dispatch::Store` already had `begin_batch` / `end_batch` / `cancel_batch`. The stale
  comment is what made paste-batching look like a larger change than it was.

**§6 (keyframes / curves) — additional findings, 2026-09-18:**

- The "36 presets" figure in `easing-catalog.ts` is the count of **pickable catalog entries**. The
  *evaluator* additionally supports `circIn`, `circInOut` and `elasticInOut` via its `circ`/`elastic`
  direction switches. So the evaluatable id set is **39**, the catalog set is **36**. Any parity count
  must state which of the two it means.
- `elasticInOut` had a complete implementation in **both** TS (`curve-evaluator.ts:279`) and Rust
  (`easing_catalog.rs`) but **no dispatch arm in the Rust catalog**, so it silently returned `t`.
  Fixed. This is the exact failure mode I.3 exists to prevent, and it was invisible to any test that
  only checked endpoints.
- All physics `params` overrides (`amount`, `amplitude`, `frequency`, `damping`, `stiffness`) were
  **dropped** on the Rust side — the parameter was named `_params`. Fixed; `resolve_param` now mirrors
  the TS `isFiniteNumber` guard (non-finite override → declared default, never NaN).
- **New divergence found and fixed**: TS `clamp01` = `Math.max(0, Math.min(1, u))` **propagates** NaN,
  while Rust `f64::max`/`f64::min` **collapse** NaN to the other operand. The editor-side mirror
  therefore returned `0.0` where TS returns `NaN`. Added `clamp01_progress` (`f64::clamp`, which
  propagates) for the preset path only.
- **Recorded, not fixed (I.6)**: `curve-evaluator.ts:8-12` documents a "Phase 1 boundary … back /
  overshoot / elastic / bounce / spring are interface + param contract + safe linear fallback" that is
  **factually false** — the Phase-5 formulas are implemented at lines 202-235. A stale comment in the
  frozen web UI is not one of the three admitted fixes.
- **Recorded (contract gap, §10.6 / App. F class)**: the catalog declares `BOUNCE_PARAMS` (`decay`,
  `count`) and spring `mass`, but `curve-evaluator.ts` never reads them (`bounce` ignores `overrides`
  entirely; `spring` reads only `stiffness`/`damping`). Rust parity is correct — it ignores them too —
  but the UI renders sliders with no effect.
- **Lock added**: `octavius-core` now has a **dev-only** `ner-evaluation` dependency plus a 1011-point
  × 39-id parity grid test, so the two Rust easing tables cannot drift apart silently.

**GATE 1.1 tripwire — correction found by wiring the first surface, 2026-09-18:**

The GATE 1.1 gate was *verified* (9 negative tests) but had a latent gap that only appeared when the
first surface was actually wired: **Tauri core plugin commands were un-representable.**

- `invoke("plugin:event|listen", …)` is how any UI subscribes to a native event. The gate's invoke
  regex used the character class `[A-Za-z0-9_:.-]`, which excludes `|`, so the command was **truncated
  to `plugin:event`** and then reported as *"which the shell does not register"*. That message is
  misleading: the shell is never supposed to register plugin commands — they are supplied by Tauri
  (`tauri/src/event/plugin.rs` registers the core `event` plugin).
- Worse, it was **unfixable from the allow-list side**: rule 4 (stale entries) skipped only
  `@tauri-apps/*` and `octavius://*` prefixes, so any `plugin:*` key was checked against
  `generate_handler![]`, failed, and was reported as a stale entry. There was no key that could both
  satisfy rule 2 and survive rule 4.
- Consequence: the ledger's own I.10.2 discipline ("one surface per change, each with a contract test
  + grep-gate entry") was **impossible to satisfy for the first surface**, because the event transport
  is a plugin command. The gate as written would have forced either (a) not wiring, or (b) evading the
  gate — the second of which is exactly what a tripwire exists to prevent.
- **Fixed** (a correction to a verified artifact, not a weakening): `CORE_PLUGIN_RE` models
  `plugin:<plugin>|<command>` as its own allow-listable category — still gated by an explicit entry,
  but exempt from the "shell must register it" check. The invoke regex now captures the command whole.
  A `plugin:x` with no `|` is reported as malformed rather than silently truncated to a valid-looking
  name. A new rule fails any allow-list entry **no UI file references**, so the tripwire cannot rot in
  the other direction either.
- **Lesson worth keeping**: "the gate passes" and "the gate can express the thing you are about to
  build" are different claims. The negative suite proved the gate fires; it could not prove the gate
  had a *reachable passing state* for every legitimate surface. Test the affirmative path, not only
  the denials.

**Transport command layer — a test that restated its subject, 2026-09-18:**

- The shell's only playback-clock test (`playback_clock_mirrors_into_store_on_tick`) re-implemented the
  command body inline. Because a `#[tauri::command] fn` takes `State<'_, AppState>` — unconstructible
  without a Tauri runtime — the body could *only* be tested by duplication, and a duplicated test keeps
  passing while the command drifts. It was asserting the mirror path, not the endpoint.
- Fixed by extracting all nine bodies onto `AppState` (`transport_play` … `transport_sync_from_store`)
  and reducing the commands to wrappers, so tests call the real path. Same precedent as
  `cached_frame_png` (GATE 1.5). **Rule: if a test can only reach the code by copying it, extract the
  code — do not copy it.**
- **Divergence found by the new tests**: `octavius_playback_set_rate` clamped the rate for the engine
  but passed the raw value to the Store. For NaN the two disagreed — `clamp_playback_rate` maps NaN →
  `1.0` (explicit guard); the reducer's `rate.max(0.1).min(4.0)` maps NaN → `0.1` (Rust's `f64::max`
  and `f64::min` return the *other* operand when one is NaN). The UI reads the rate from the Store
  while the clock uses the engine's, so a single action produced two rates. Now clamped once at the
  command; `sync_from_store` had the same trap. This is the **third** instance of the same
  NaN-versus-`max`/`min` trap in this codebase (see the easing mirror in §6 above) — treat "Rust clamp
  differs from JS clamp on NaN" as a standing hazard, not a one-off.
- TS gives yet a third answer here: `Math.max(0.1, Math.min(4, NaN))` = `NaN`, because `Math.max`/
  `Math.min` propagate NaN. Recorded, not "fixed" — NaN is unreachable from the rate UI, and the
  reducer is shared contract.

**W7.1 transport wiring — three traps worth writing down, 2026-09-18:**

- **Tauri renames command arguments to camelCase.** `tauri-macros` defaults to
  `ArgumentCase::Camel` (verified at `command/wrapper.rs:51`), so a Rust `time_ms: f64` parameter must
  be sent from JS as `{ timeMs }`. `#[tauri::command(rename_all = "snake_case")]` opts out. This had
  never bitten because **no UI had ever called these commands** — the entire native surface was
  unwired, so the convention was never exercised. Any future wiring must send camelCase.
- **A wrapper function can blind the grep gate.** The tripwire matched only `invoke(`; the UI reaches
  native commands through an `invokeNative` wrapper, so `invokeNative("octavius_x")` was invisible.
  It only still caught these call sites because the router's *parameter* happened to be named `invoke`
  — renaming that parameter would have silently disabled the tripwire for this whole surface. Fixed by
  matching `invoke(?:Native)?` explicitly, with negative tests both ways (the wrapper is seen; a helper
  taking a variable argument is not flagged). **Generalisation: a text-scanning gate must know every
  name a call site can be written under, and that set must be pinned by a test, not by luck.** The
  driver's contract test now also asserts the gate's own pattern finds its command literals, so routing
  commands through a constants map can never quietly blind it.
- **The safe way to make Rust the transport authority was already in the codebase.** The web editor
  already treats the *media element* — not Remotion's frame clock — as the playhead authority
  (`use-timeline-events.ts`: "during auto-playback the playhead follows the actual decoded video so the
  timeline can't outrun decode"), and the Composition tree renders from `livePlayheadRef`. Promoting
  Rust to that authority is therefore the **same move one level up**, and the integration is additive
  rather than a rewrite: the player element keeps producing pixels while the native clock owns the
  playhead. Reading the existing authority model first turned a risky migration into a single-seam
  change.

**GATE 1.3 scene surface (UI half) — a vacuous test hid two real bugs, 2026-09-18:**

The `octavius://preview-frame` surface was landed the same way as the transport surface (read-only
observer first, native contract pinned before any UI code depended on it). Doing so exposed two real
defects in the **already-shipped and "verified"** transport module, plus the reason they survived:

- **`install*()` returned a half-teardown handle.** The returned function was the raw
  `plugin:event|unlisten` result. It releases the Rust listener but leaves the cached snapshot populated
  and the module's internal `unlisten` non-null — so the *next* `install*()` takes the idempotency
  early-return and **silently never re-subscribes**. The surface reports "installed" forever and receives
  nothing, with no error on any path. Fixed by returning the named uninstall, so the handle and the named
  call are literally the same function.
- **`uninstall*()` never cleared the subscriber set, and the handler had no lifetime guard.** The
  Rust-side unlisten is asynchronous, and `app.emit` broadcasts to *every* listener registered for an
  event — so a previous lifetime's still-registered callback keeps delivering. On the transport surface
  that means a **duplicate playhead write per tick**. Fixed with a **generation** counter: each install
  captures its own, the handler ignores any other, and teardown retires the current one. Teardown now
  also clears the subscriber set, so "torn down" is indistinguishable from "never installed".
- **Why 19 passing tests missed both**: `native-transport-contract.test.ts` asserted *"mirror is
  cleared"* **without ever delivering a tick first**. The assertion passed on an empty mirror and proved
  nothing. It now delivers, asserts the precondition, then tears down. **Lesson: an assertion about state
  after an operation is worthless unless the test first proves the state existed before it.** A green
  test that never establishes its own premise is worse than no test — it manufactures confidence.
- **Two Rust tests were also missing.** `PreviewFrame` had no test at all, because it is only ever
  constructed inside `spawn_render_loop`, which needs a live `AppHandle` — the same
  "unconstructible-in-a-unit-test" shape that produced the restating test in G.3 above. The payload is a
  real cross-boundary contract (the UI paints `data:image/png;base64,${png_base64}`), so it is now pinned
  from the outside: exact key set, nested transport shape, serde round-trip, and that the base64 body
  decodes to a real PNG and carries **no** `data:` prefix (a prefix on both sides paints nothing).
- **Generalisable rule**: when a surface has an *install* and a *teardown*, the tests must cover
  install → teardown → **install again**, and a late event arriving after teardown. The
  install/uninstall round trip is where lifetime bugs live, and it is exactly what a
  "does the happy path work" suite never exercises.

**GATE 1.3/1.4 write half — the same untestable-body trap, twice more, 2026-09-18:**

- `octavius_preview_config` and `octavius_render_frame` had the identical defect as the transport
  commands: their bodies were inlined in `#[tauri::command] fn`s taking `State<'_, AppState>`, so
  nothing could call them. `PreviewConfig`'s *pieces* were tested (`clamp_dimensions`,
  `preview_size_for_canvas`) but not the command that composes them, and the `width == 0 || height == 0`
  canvas-follow branch was covered by **no test at all**. Both bodies were extracted onto `AppState`
  (`preview_configure`, `render_frame_png`) and the commands reduced to wrappers — pure extraction.
- **`RenderedFrameView` had no contract test**, even though it is what the UI paints on the scrub path
  — the same gap `PreviewFrame` had. Pinned the same way: exact key set, round-trip, and the base64 body
  decodes to a real PNG with no `data:` prefix.
- The one behaviour worth stating: the toggle test asserts the config **lands in the managed cell the
  render loop reads**, not merely that it is returned. A config returned-but-not-stored is correct to
  the caller and leaves the loop disabled forever — the same "looks finished, does nothing" shape as the
  half-teardown handle above.

**⚠ `parking_lot::Mutex` is NOT reentrant — a deadlock that masquerades as a stuck build, 2026-09-18:**

- A new test hung for **60s+** and presented as `cargo test` being **SIGTERM'd with no output at all**,
  twice in a row. That reads exactly like a stale build lock (two `cargo` processes contending, nothing
  written to `target/` for minutes), and I initially diagnosed it as one. The actual cause was a single
  assertion:
  ```rust
  // DEADLOCK: the first guard lives until the end of the statement, so the
  // second `lock()` blocks forever on the same thread.
  assert_eq!((800, 450), (app.preview.lock().width, app.preview.lock().height));
  ```
- `parking_lot::Mutex` does not hand the lock back to the same thread, and temporaries inside one
  tuple/argument list drop at the end of the enclosing statement. **Bind the guard to a local first.**
- **Diagnostic worth keeping**: the cargo log contained
  `test tests::preview_config_defaults_and_updates has been running for over 60 seconds`. Grep the log
  tail for `has been running for over` *before* blaming the environment. `grep -n "lock().*lock()"` is
  a fast structural check for the pattern.

**⚠ Prerendering + a client-only control = hydration mismatch, 2026-09-18:**

- `isNativeShell()` reads `window.__TAURI_INTERNALS__`. The editor's `/edit` route is **prerendered as
  static content** (confirmed by the build output: `○ /edit`), so a server render reports "no shell".
  A control that gated itself on `isNativeShell()` **during render** would therefore emit nothing in
  the HTML and a button on the first client render *inside the shell* — a hydration mismatch in exactly
  the environment the control exists for.
- **Rule**: read availability **after mount** (a `clientReady` flag flipped in an effect), so the
  server HTML and the first client render are identical. The existing native surfaces never hit this
  because they install in effects; a *rendered* control does.
- This is a general hazard for every future native-gated control, not a one-off.

**⚠ `renderToStaticMarkup` does not run effects — extract the decision, don't assert the button, 2026-09-18:**

- The mount gate above makes the painted state **unreachable** from a DOM-free test: SSR never runs the
  effect, so the control renders empty in both the browser and the shell. A test asserting "the button
  appears" would have been impossible, and the tempting alternative — assert nothing — leaves the real
  rules unverified.
- The rules that can actually rot were extracted into `applyNativePreviewToggle(current, apply)`, with
  the command call injectable. That is the same **extract, don't copy** move used for the unextractable
  Rust command bodies, applied to a React handler.
- Two rules it pins, both silently wrong if broken: the control mirrors **what the shell stored**, not
  what was asked for; and a **rejected command leaves it exactly where it was** (I.3 — no optimistic
  "on" for a loop that never started).

**⚠ A tripwire that scans raw text counts prose, 2026-09-18:**

- Adding one **doc comment** to a new module pushed the F.6 bridge-caller recount **19 → 20** while
  wiring nothing. The gate scanned raw text, so a backticked `` `octavius://…` `` in a comment matched
  the URL pattern. Every surface module documents its own event name, so the metric drifts upward with
  pure documentation.
- Fixed in `scanUi()` by stripping comments **while preserving newlines**, so the `file:line` the gate
  prints in failures stays accurate (blanking a block comment to a single space would collapse its
  newlines and silently shift every later line). Real call sites: **12**, not 20.
- Commented-out code is deliberately not treated as wired — it is not wired, so it must not need an
  allow-list entry; the stale-entry check then correctly asks for the entry's removal.
- **The same class bit the tests**: the consumer's own doc comment named the `data:image/png` literal
  that a structural guard forbade, so the guard failed on prose. Structural scans in tests strip
  comments first. (Third occurrence of "matched prose, not code" in this wave — treat it as a pattern,
  not bad luck.) A sibling bug in the same file: a Windows `\` path separator compared against a `/`
  expectation.

**I.6 decision recorded — where the native-preview toggle lives, 2026-09-18:**

- The ledger fixed that the toggle must *exist*, not *where it lives*; the placement was deferred to an
  explicit decision and is now taken: **the monitor strip's VIEW zone** in `scene/preview-transport.tsx`,
  beside `GuidesPopover` and `ScaleControl`. That zone is already where "what the monitor shows" lives,
  and the parity protocol needs the switch next to the picture it changes. The menu bar was the
  alternative considered.
- The call site is one gated line, and the control renders **nothing** outside the shell — so the frozen
  web DOM is unchanged. The *painted* behaviour is manual (GATE 2); it cannot be self-certified.

**⚠ The on-demand scrub path: one mirror, not two slots, 2026-09-18:**

- The stream is gated on `preview.enabled && playing`, so pausing left the monitor on the last frame of
  the last playing moment. `octavius_render_frame` exists for exactly this (lib.rs documents it as the
  scrub/seek path), but nothing called it.
- **The design constraint that shaped it**: `PreviewFrame` (stream) carries `transport`;
  `RenderedFrameView` (on-demand) is `{width, height, png_base64}` and has **no** transport. Storing the
  stream payload as-is would have forced either a fabricated `transport` field on scrub frames (a lie)
  or a **second slot** for "the scrub frame" — and a consumer choosing between two slots can show a
  stale scrub frame over live playback. So the mirror now stores `NativePreviewImage` (the part both
  sources share), `NativePreviewFrame` remains the **wire** type, and `publishNativePreviewImage` is the
  single writer. Nothing consumed `transport` anyway.
- **One trigger rule, not four hooks**: request a frame when an applied transport snapshot is **not
  playing**. Fed from `applyNativeTransport` — the one place a transport lands — so pause,
  seek-while-paused, step-while-paused and the clock's own final tick are all covered, with no second
  subscription and no polling.
- **Coalescing is the substance, and it is why the module is a factory.** A drag-scrub emits a seek per
  pointer move; one render per move queues dozens of full renders the user never sees, possibly out of
  order. At most one request is in flight, only the **latest** target is remembered, so the queue is
  bounded at one by construction. Every dependency is injectable so a test actually drives it: 50
  updates → 2 renders; the intermediate position is dropped; a rejection is reported, stops the drain
  (no retry loop) and clears the captured target.
- **Enabling must paint immediately.** A toggle that only flips a flag leaves the monitor blank until
  the user presses play, which reads as a broken switch — so a confirmed enable also requests one frame.
- **Publish-after-teardown is dropped** by the mirror's writer, so a scrub request that outlived the
  surface cannot repaint a monitor the user released — the same class as the retired-lifetime stream
  callback, guarded at the other end.

**⚠ GATE 2's protocol had to be re-framed before it could be run, 2026-09-18:**

- `MANUAL_TEST_CHECKLIST.md` predates the wiring, and its framing ("web vs shell, same URL") now hides
  a trap: **the transport is native in the shell automatically — there is no control for it — while the
  preview is opt-in.** So sections A–D in the shell already exercise the Rust clock. A runner who does
  not know that will file a playback defect (jitter, drift, a seek that doesn't land) against the
  preview, and the two subsystems get debugged as one. The setup section now states which surface is on
  by default, and §E carries a **"how to read a failure"** table mapping symptom → subsystem.
- **The inertness check belongs in the manual protocol too, not only in tests.** The contract tests
  prove the control renders nothing with *no* `window` — stricter than a browser but not a browser. §E2
  is therefore "look at localhost:3000 and confirm the control is absent", and a sighting is filed as
  **X0** (a hard defect: the frozen reference was modified).
- **Set the fidelity expectation before the run, or it gets filed as a bug.** The preview streams at
  640px and is upscaled, so it is visibly softer than the live tree. Without that being stated up front,
  the first honest comparison reports "native is blurrier" as a parity failure. §E10 and the parity
  report now say: compare **content and framing**, not sharpness, and a pixel-diff is not meaningful
  until the I.4 low-copy path raises the budget.
- **An unrun row is not a pass.** The parity report's new GATE 2 section marks all five native surfaces
  **NOT RUN** rather than leaving them implied, and names exactly what automation cannot answer:
  frame *content* at a timecode, real-browser absence, whether coalescing *feels* responsive, and
  hardware smoothness.
- **The Setup steps themselves were a trap — fixed 2026-09-18.** The checklist told the runner to start
  *both* `pnpm --dir apps/editor-ui dev` **and** `pnpm --dir apps/desktop dev`. But `tauri dev` already
  starts the frontend via `beforeDevCommand` (`tauri.conf.json`), and `dev-stable.js` runs `next dev`
  with no explicit port, so it takes 3000 — the same port `devUrl` points at. Starting the frontend
  separately makes the two `next dev` processes **race for 3000**; the loser silently moves to 3001, and
  the browser and the shell window can then be showing *different servers*, silently invalidating the
  A/B. The Setup section now says: run **only** `pnpm --dir apps/desktop dev`, then open
  http://localhost:3000 in a browser (the same server the shell shows), and wait for both first
  compiles before comparing. This is the same class as the framing fix above: a protocol written before
  the wiring, where a step that *looks* harmless destroys the comparison.

**The allow-list's contract-test half was an assertion, not an enforcement — 2026-09-18:**

Closing GATE 1.6/1.7 forced a distinction that the gate's own doctrine had been glossing over.

- I.10.2 requires every wired surface to land "with contract tests (App. H.11 wiring set) + CI grep
  gate". The gate **enforced the grep half and took the test half on trust**: `contractTest` was a
  free-text field. An entry could name any file, or omit the field entirely, and the gate still
  reported PASS. Ten allow-list entries all happened to be correct — which is exactly the condition
  under which an unenforced invariant looks enforced.
- **Fixed by making the claim falsifiable**, not by writing the counts down. `checkEntryProvability`
  now rejects an entry unless it carries a non-empty `reason` + `ledger`, and its `contractTest`
  (a) exists inside the repo, (b) is a **test** file, and (c) references the surface key as a **quoted
  string literal in code**.
- **Two of those conditions exist to block a specific fake, and both are worth stating because they
  generalize:**
  - *"Point at the module under test."* A naive "does the file mention the command?" check is satisfied
    by the implementation, because a module always names its own command. Requiring the **test-file
    shape** is what makes the claim about *proof* rather than *mention*.
  - *"A longer name that starts with the key."* A bare `includes()` would let `octavius_ping_extra`
    certify `octavius_ping`. Requiring a **quoted literal** is both closer to what a contract test
    actually writes (`assert.equal(calls[0].command, "…")`) and immune to prefix collisions.
- **The comment rule is the same rule the gate already applied to call sites, applied to evidence.**
  `scanUi` strips comments because a mention in a doc comment is not an invocation. The identical
  argument holds for tests: a key named only inside a doc comment is not a proof. Both halves now strip,
  and the negative case quotes the key *inside* the comment — otherwise the test would pass merely
  because the literal was absent, and would keep passing if the stripping were removed.
- **Mutation-proved against the real artifact, not only against fixtures.** A copy of the actual
  allow-list (one blanked `reason`, one `contractTest` pointed at a non-existent file) fails with
  exactly those two messages named; the repo's file is untouched and still PASS at 10 surfaces. Fixtures
  alone would have proved the rule fires on data the rule's author invented.
- **A fixture hazard this surfaced**: `contractTest` resolves against ROOT, so the negative fixtures
  must point ROOT at their scratch directory. Without that, a fixture could "prove" a surface using a
  real repo file it never wrote — the test would pass for a reason unrelated to what it claims.
- **Lesson worth keeping**: when a gate has two halves and only one is mechanized, the unmechanized
  half silently degrades into documentation. Writing the count down (`107 contract tests`) reads like
  verification and is not: it cannot fail. Prefer the check that can fail.

**GATE 3A.1 — a test that agreed with the bug, 2026-09-18:**

The media probe had a 1000× duration error (`media-info-mapper.ts` stored MediaInfo's seconds verbatim
into a field named, and consumed as, milliseconds), and it was **found by a parity harness, not by the
test suite** — because the suite had encoded the bug as its expectation.

- The mapper's fixtures fed ms-shaped values (`Duration: 12_345`) and asserted them back verbatim
  (`durationMs.value === 12_345`). A test that agrees with the implementation on a *unit* proves only
  self-consistency. It also explains the shape of the blind spot: every fixture passed, so nothing
  pointed at the field, and no test ever touched a real file. `probe_parity.rs` did — it probed the
  same clip the web script probes, and the two numbers disagreed by exactly 1000.
- **Locating the direction of a unit bug is a code question, not a judgement call.** The naive reading
  ("the web is frozen, so the mapper's unit is the contract") is wrong here, and three independent
  facts settle it: `browser-probe.ts` already did `video.duration * 1000`; `normalize.ts` rounds the
  value; `upload-store.ts` divides it by 1000. Two providers and two consumers all say milliseconds —
  so the mapper was the lone violator, and no consumer was compensating. **Find who already converts
  before deciding which side is wrong**: if anything downstream divides, the field is milliseconds.
- **The "only violator" check is what made this a one-line fix.** Because neither consumer compensated,
  there was no second site to change and no double-conversion risk. Had one consumer multiplied by
  1000, "fixing" the mapper would have created a 1000× error in the other direction — a bug worse than
  the one being fixed, and one that a passing test suite would not have caught either.
- **A conversion applied to only one branch of a fallback chain is still a bug.** The duration falls
  back `General → video → audio`. Converting only the `General` branch would leave containers that
  carry the duration solely on a stream track 1000× wrong, which is precisely the kind of
  half-applied fix that survives review. The regression set pins all three branches.
- **Closing evidence was the harness itself, not a written claim.** `probe-web.json` was regenerated
  from the real clip (`Duration: 2` → `durationMs.value: 2000`) and `probe-diff.json` flipped from
  `DIFFERENCE` to **`PASS`, 6/6**. A fix to a *measurement* bug should be re-measured — the harness
  that found it is the only thing that can say the measurement is now trustworthy.
- **Mutation check on the new tests, not just a green run.** All six new regression tests fail against
  the pre-fix mapper. New tests for an old bug are worthless if they would have passed before the fix;
  a temporary revert is the cheap way to know.
- **Check the persistence question before changing a mapped value.** Correcting a unit changes the
  meaning of anything already stored. Here `probe` rides on the runtime media library (`mediaAssets`)
  and is not part of the persisted project envelope, so no migration and no schema-version bump — but
  that had to be checked, not assumed.

**GATE 3A.2 — a requirement whose premise had gone stale, 2026-09-18:**

The item read "paste history batching — web writes N entries, native must write ONE". The premise was
wrong: **both sides already batched.** `handlePaste` calls `beginBatch()`/`endBatch("Paste clips")` and
`paste_from_clipboard` calls `begin_batch()`/`end_batch()`. Ledger §1 and App. H.2 both said "TS writes
N entries, fix in both", and D-10 asked about "TS single-batch vs Rust multi-entry" — two mutually
contradictory statements about the same code, neither checked. Corrected in place.

- **A recorded finding is a hypothesis, not a fact.** This is the same failure as the allow-list's
  free-text `contractTest`: an unverified claim that reads like knowledge and cannot fail. The
  discipline that catches it is cheap — before implementing an item, read the code it names. Here that
  took two file reads and overturned the requirement. Where a plan and the code disagree, the code is
  the evidence and the plan is the thing to fix.
- **When the premise collapses, look for what the item was really protecting.** The paste-batching item
  was not really about "fixing TS"; it was about a **shared contract that no test pinned**. Two
  implementations agreeing by coincidence will drift, and the drift is invisible because each side's own
  tests pass. So the work became: pin it on both sides.
- **Quantify the stake before deciding how much rigour it deserves.** The contract looked cosmetic until
  the caps were read: web `MAX_HISTORY = 10`, native `MAX_DEPTH = 120`. Unbatched, a 12-clip paste
  would push 12 entries and **evict the web's entire undo stack in one gesture**. That number (12) is
  now a test fixture on both sides, so the boundary case is the one under test rather than a round
  number.
- **Pin the observable consequence, not an internal counter — especially in frozen code.** TS keeps
  `past`/`future` private; adding a `historyDepth` accessor would have been a fourth web change, outside
  I.6's admitted three. Instead the test uses the sequence `marker edit → paste N → undo ONCE` and
  asserts all N pasted clips are gone **and** the marker survives. That one sequence distinguishes 0, 1
  and N entries, and it asserts the user-visible meaning rather than an implementation detail. **Adding
  an accessor to frozen code to make it testable is usually the wrong trade.**
- **A negative control is what makes a contract test falsifiable.** The same fan-out is also run
  *unbatched*, asserting the opposite outcome (one undo removes one clip, the rest survive). Without it,
  the suite could not demonstrate that its assertions can tell the two cases apart — it would pass on
  both a correct and a broken store.
- **Guard the call site without editing it.** The mechanism tests prove `beginBatch`/`endBatch` yield one
  entry; they cannot prove `handlePaste` still calls them. Since extracting the fan-out was not an
  admitted change, the handler is scanned as text — and the scan is written as a **pure function over
  source text**, so the guard is negatively testable by feeding it mutated copies. **The frozen file is
  never modified to prove its guard fires**, which is what made it safe to add this guard at all.
- **The negative tests found a defect in the guard itself.** The original check "`beginBatch` must
  precede the loop" *subsumed* the separate check "no `addClip` before `beginBatch`", leaving the latter
  as unreachable dead code — a branch that could never fire, in a guard whose entire value is that it
  fires. Restructured into two distinct conditions (first `addClip` before `beginBatch`; last `addClip`
  after `endBatch`), each with its own negative case. **A guard with a dead branch is
  indistinguishable from a correct guard until you try to make it fail** — which is the argument for
  writing the negative case in the same sitting as the guard, not later.
- **Mutation-check by disabling the mechanism, and expect some tests to survive.** Removing
  `begin_batch`/`end_batch` failed 2 of the 3 new Rust tests. The nested-batch test correctly survived —
  with the inner batch gone the *outer* batch still absorbs the paste, so that test genuinely cannot
  detect this mutation. Rather than delete it or claim full coverage, it was strengthened with a
  **second edit after the paste**, which makes it sensitive to the depth counter being mismanaged. A
  surviving test is information about what the test actually covers.

**GATE 3A.3 — the third outcome, and a stale premise one level down, 2026-09-18:**

The item read "`snapshot-validator.ts` never called in the pipeline — the contract gate must gate". Of the
four possible outcomes (already correct / called but not enforced / called in one path only /
disconnected) this was **already correct**: `export-controller.ts:68` calls `validateSnapshot` and
**throws** on `!validation.valid`, and `parity-validation.ts:93` calls it too. No wiring change was made.

- **The item was not wrong, but it pointed at the right file for the wrong reason.** The genuine F.4
  finding sat *inside* the validator: keyframe tracks the writer emits but the validator cannot check were
  accepted **silently**, so an unchecked track was indistinguishable from a checked-and-approved one.
  That is the real defect — a *diagnostics* gap, not a correctness bug.
- **The stale premise repeated itself one level down.** The carve-out listed three names
  (`volume | playbackRate | timeRemap`) as "accepted WITHOUT validation", but it ran *after* the canonical
  check and `CANONICAL_KEYFRAME_PROPERTIES` already contains `volume` and `timeRemap`. Two of its three
  branches were **unreachable dead code**; only `playbackRate` was ever deferred. The first cut of the fix
  encoded the same three-name premise and had to be corrected against the code. **The lesson is not just
  "verify the plan" but "verify your own fix against the same code"** — the staleness was *in the artifact
  being fixed*, so copying its framing reproduced the error.
- **Three sets with three different meanings were being conflated, and that is what produced the stale
  grouping.** `CANONICAL_KEYFRAME_PROPERTIES` = the frozen *name* contract (18 names); the validator's
  `DEFERRED_KEYFRAME_NAMES` = *name*-level deferral (1 name, mirrors Rust `snapshot/src/validate.rs:87`);
  the writer's `DEFERRED_PASSTHROUGH_PROPERTIES` = *value*-level deferral (3 names, audio units are Phase
  1A). Rust's *evaluator* groups the three names for value handling, which is why the ledger grouped them
  — but a *validator* can only observe names, so its deferral set is necessarily one name. All three are
  now documented at their definitions and pinned by tests.
- **A warn-only fix is safe only because of an invariant worth pinning on its own.**
  `ValidationResult.valid` is `structural.length === 0`, so a semantic warning can never abort an export —
  no export that works today starts failing. A test now asserts exactly that, so if `valid` ever starts
  counting warnings the warn-only fix silently becomes a breaking change and the test is the alarm.
- **The TS↔Rust boundary is pinned by source scan, not by inspection.** Two tests read
  `native-export-runtime/crates/snapshot/src/validate.rs` as text and assert the TS canonical and deferred
  sets both equal the Rust constants. The parser is a pure function over source text, so it is falsified
  by a mutated copy *and* by renaming the Rust constant — **the Rust file is never edited to prove its
  guard fires.**
- **Mutation-check:** reverting the TS deferred set to the stale three names fails exactly 2 tests (the
  canonical-name staleness pin and the Rust parity pin); the file was restored byte-identically.
- **Two tsc errors were introduced by the fix and then removed.** The enforcement regexes carried a `/s`
  flag that was a **no-op** — both match newlines via `[^}]*` / `[^)]*`, not `.` — yet it tripped TS1501.
  `tsc --noEmit` went 87 → 89; dropping the flag restored 87. A no-op regex flag is easy to write and only
  the typechecker objects, so it is worth confirming a flag actually does something before keeping it.
- **Two gaps were found and recorded rather than fixed** (both outside GATE 3A's admitted-web-fix scope,
  and both would change the behaviour of a working path): **D-13** — `interchange/adapter.ts` builds
  snapshots with **no validation at all**, reachable from `connector-export-modal.tsx`; **D-14** — the
  *wired* native validator (`preflight/src/validator.rs:70`) checks only orphaned clip ids and performs no
  keyframe-name validation, so native preflight is currently **weaker** than the TS validator it mirrors.
  D-14 is the boundary-relevant one: TS catches an unknown keyframe property that native preflight passes.

**GATE 3B.1 — the BLOCKER the re-architecture had already fixed, and the contract nothing pinned, 2026-09-18:**

The audit's N11 BLOCKER ("keyframe timestamp domain") describes `video-editor-native/ui/main.slint:651`
emitting the raw timeline playhead into `add_builtin_keyframe`. **That UI no longer exists.** The repo now
runs the shared React UI inside a Tauri shell, and the audit's own first-choice remedy — "pass
`max(0, playhead_ms - clip.display.from)` into keyframe-add, mirroring `clip-time.ts:39-44`" — is already
the live behaviour (`getClipLocalTimeMs` at every creation site; `octavius_keyframe_add` documents
`time_ms` as clip-local).

- **The audit told us how the defect survived, and that is the lesson worth keeping.** Its
  `test_evidence` reads: the old suite "passes a time value directly into the controller API, **bypassing
  the Slint call site**, so the defect is invisible to the suite." A test that skips a boundary cannot see
  a boundary bug. So the work here is not "correct the code" (nothing was wrong) but **pin the boundary
  and guard the call sites**.
- **The gap was real, not cosmetic.** Nothing pinned creation: `keyframe-clip-ops.test.ts` covers
  split/trim/move/clone/delete/undo/persistence but **not creation**, and `clip-time.ts` had **no test file
  at all**.
- **Two contradictory contracts existed, and the BLOCKER's "regression guard" sat on the dead one.**
  `keyframe_ops::add_builtin_keyframe_at_timeline` takes **timeline** ms and converts;
  `EditorCommand::KeyframeAdd` (the live path) takes **clip-local** ms and stores it verbatim. The
  timeline-domain pair has **zero production callers** — yet one of its tests is named
  `add_builtin_keyframe_at_timeline_converts_to_clip_local`, which reads exactly like the BLOCKER's guard.
  Same failure shape as a guard with a dead branch (3A.2): a green test that proves nothing about the live
  path. Recorded as **D-15** (delete vs keep-and-mark) rather than deleted unilaterally.
- **The double-conversion hazard is the concrete risk, and it is why the Rust half matters.** If N11 is
  "fixed" again *inside* the reducer, a UI-sent 500 on a clip starting at 1000 becomes
  `max(0, 500 − 1000) = 0` and **every keyframe on every offset clip collapses to 0, silently**. The new
  reducer test asserts verbatim storage for precisely that reason.
- **Mutation-verified on both sides; the Rust result is the informative one.** Removing the subtraction in
  `clip-time.ts` fails 3 TS tests. Re-applying the offset in the reducer fails **exactly 1** Rust test —
  the new one — and **no other test in the crate**. A mutation that nothing else catches is the proof the
  gap was real and is now closed.
- **A false doc comment found and left alone.** `clip-time.ts` says "Returns 0 for unknown clips"; the code
  returns the *timeline* value (`clipStart` falls back to 0, so nothing is subtracted). Pinned as-is: the
  case is unreachable (a keyframe needs a real selected clip), Rust agrees (`clip_start_ms` → 0), and
  editing a comment in frozen code needs an I.6 admission entry. **Parity holds even though the comment is
  false** — which is the part that matters for the boundary.
- **One hazard recorded for the wiring wave (D-16).** `getClipLocalTimeMs` derives from
  `playerRef.getCurrentFrame()` — the Remotion player's frame — and `getTimelineTimeMs` has exactly **one**
  consumer. In the shell the Remotion tree stays mounted (the native frame paints *over* it), but while
  `setNativePlayheadAuthority(true)` the authoritative clock is Rust's. So keyframe placement could follow
  the wrong clock once the keyframe surface is wired — which it is not yet: the bridge allow-list holds
  only the 10 GATE 1 transport/preview surfaces, and `octavius_keyframe_add` is not among them.

**GATE 3B.2 — the audit's "ffmpeg not bundled / not deterministic" is largely stale; the gap was unproven precedence, 2026-09-18:**

The audit's N13 (HIGH/BLOCKED) read: *"the export path depends on an external ffmpeg binary that is
neither bundled, nor located deterministically, nor listed among the documented N15 deferred seams."*
Verified against the current repo, the three clauses split as follows.

- **"located deterministically" → STALE.** A single canonical resolver,
  `ner_decoder::resolve_tool` (`native-export-runtime/crates/decoder/src/lib.rs:161`), now centralizes
  FFmpeg/ffprobe discovery with a fixed, inspectable ladder: env var → bundled next to exe
  (`exe_dir/<name>` and `exe_dir/ffmpeg/<name>`) → filesystem **PATH scan** (via `split_path_entries`,
  tolerant of the quoted/glued `PATH` that broke the old `std::env::split_paths`) → well-known install
  dirs (`well_known_dirs`) → unix paths → `where`/`which`. Every consumer delegates to it:
  `octavius-media::find_ffmpeg` → `ner_decoder`; `ner_muxer::find_ffmpeg` → `ner_decoder`. The audit's
  own "divergence #5 (thumbnail resolver drift)" is explicitly closed by that delegation
  (`media_thumb.rs:47-59`). What was missing was **proof of the precedence order**, not the mechanism.
- **"neither bundled" → packaging matter (N15), already implemented.** `packaging/scripts/build-release.ps1`
  stages ffmpeg/ffprobe next to the exe (lines 28-46) and the WiX `Product.wxs` bundles them into the MSI
  (line 492 of this ledger notes the bundle). It degrades gracefully — if ffmpeg is absent at build time it
  warns and the ZIP still ships, expecting `ffmpeg.exe` next to `OctaviusStudio.exe` at runtime, which the
  resolver's bundled-exe step then finds. Not a code defect; recorded as the N15 packaging reality.
- **"add it to the explicit boundary list" → closed here.** FFmpeg/ffprobe is now documented as a
  runtime external-dependency boundary: resolved through `OCTAVIUS_FFMPEG` / `OCTAVIUS_FFPROBE` env
  overrides, falling back to the ladder above, and **must be present or staged for any export to run**
  (the resolver returns a clear `ffmpeg not found` error rather than panicking).
- **"re-run the export test in a clean shell" → standing CI/process gate, not a code fix.** The export
  suites (`integration-tests/e2e_export_test.rs`) shell out to ffmpeg and are therefore environment-
  conditional: they pass when ffmpeg is on PATH (verified 8/8 on this machine) and fail with a clear
  "ffmpeg not found" when it is not. That is the correct contract for a pipeline that legitimately needs
  an external encoder; making them hermetic would mean bundling ffmpeg into the test harness, which is the
  N15 packaging decision, not a native-code change.

- **What I added: the missing precedence proof, not a code change.** `tool_resolution_test.rs` gained
  `bundled_binary_outranks_a_path_scan_match` — a fully hermetic test that writes a uniquely-named probe
  into the exe dir (bundled location) AND into a temp PATH dir, and asserts the bundled copy wins. A unit
  test in `lib.rs` (`well_known_dirs_include_c_ffmpeg_root`) pins the always-present `C:/ffmpeg` step.
- **Mutation-verified.** Dropping `exe_dir/<name>` from the resolver's bundle loop makes the precedence
  test fail (PATH copy wins instead); the file was restored byte-identically. No other test in the crate
  catches that mutation — proof the gap was real.
- **One harmless smell left alone (per "don't clean up architecture"):** `bake_job.rs:103` calls
  `find_ffmpeg().or_else(|_| find_ffmpeg())` — two identical deterministic lookups. It can never change
  behaviour; recorded as D-17, not edited.
- **The audit's claimed failing test no longer exists.** `cargo test -p octavius-desktop --test export_panel`
  references the retired slint/`octavius-desktop` architecture; the Tauri-era equivalent
  (`integration-tests/e2e_export_test`) passes 8/8 when ffmpeg is present. So N13's "undisclosed red target"
  is resolved by (a) the centralized deterministic resolver and (b) packaging that bundles ffmpeg.

**GATE 3B.3 — cold-open defaults (N3/N4) were already fixed; the gap was TS-drift protection, 2026-09-18:**

The audit's N3 ("Cold-open project defaults") and N4 ("default zoom value") claimed the native
`create_empty_project` diverged from TS `createEmptyProject`: landscape canvas (1920×1080), zero tracks,
10x zoom, differently-named sequence. **STALE.** The current `rust/engine/crates/octavius-core/src/model.rs`
`create_empty_project` already mirrors TS exactly: canvas 1080×1920, name "Main", V1+A1 mutually paired by
id, `UiState::default().zoom = 0.1` (via `default_zoom()`), project background "transparent", crop
`[0,0,0,0]`, full guides. The audit's cited line numbers (`model.rs:882/886` asserting `1920×1080`) belong to a
**pre-fix file version** — the function and its parity test (`empty_project_matches_ts_shape`, which asserts
`(1080,1920)`, "Main", zoom 0.1, transparent, paired V1/A1) are already correct and green.

- **The real gap was not correctness but falsifiability.** `empty_project_matches_ts_shape` hardcodes the
  expected values, so it catches a Rust change but **cannot catch a TS change** — exactly the blind spot that
  has let four audit findings go stale. So the fix here is a *source-scan parity pin*, not a code change.
- **What I added:** `apps/editor-ui/tests/cold-open-parity.test.ts` imports the real TS `createEmptyProject`
  (the reference of truth), reads the Rust `create_empty_project` source as text (comments stripped), and
  asserts the extracted literals (canvas 1080×1920, "Main", `default_zoom` 0.1, "transparent", V1/A1) match
  the TS function's actual output. A change to *either* side fails the test.
- **Mutation-verified both ways.** (1) Temporarily changing TS `canvas.width` 1080→1280 makes the pin fail
  (`expected 1080, actual 1280`); TS source restored byte-identically. (2) The negative-control test feeds the
  extractor a Rust-source copy with `default_zoom` 0.1→9.9 and asserts the mismatch is caught — so the pin is
  not vacuous. No Rust/UI behaviour was changed.
- **One latent risk recorded, not fixed (D-18).** `impl Default for UiState` builds via the serde path
  (`{}` → `default_zoom()` = 0.1, correct), but its `unwrap_or_else` fallback hardcodes `zoom: 1.0`
  (`model.rs:627`). Unreachable while the serde round-trip succeeds, yet a future field added without a serde
  default would silently flip cold-open zoom to 10x and reintroduce N4. Left as a decision item, not edited
  (per "don't clean up architecture just because it's inelegant").
- **Lesson for the rest of the migration:** a parity test that asserts *hardcoded constants* only guards one
  side. Read the reference source and compare to the implementation — that is what makes "the recorded finding
  is a hypothesis" enforceable rather than aspirational.

**GATE 3B.4 — the audit's "panels" gate describes a retired slint UI, 2026-09-18:**
The fidelity audit's panel findings (N1 "Left-column panels: Source monitor + Project media panel", N5
"Source monitor panel", N9 "color_panel.rs", N8 "text_panel.rs") describe the **slint native UI**
(`ui/main.slint`, `SourceControlPanel`/`ProjectPanel` as slint stubs). That UI was abandoned: the
architecture is now Tauri+React, where the **React editor IS the panel UI**, and `main.slint` does not
exist anywhere in the repo. So the audit's "panels" gate is a **STALE PREMISE** about a removed UI.

Current reality (verified):
- The two left-column panels the audit named are real React components:
  `apps/editor-ui/src/features/editor/panels/source-control-panel.tsx` (783 lines) and
  `project-panel.tsx` (1037 lines) — full media browsers with import/search/context menus, not labels.
- The native engine implements the panel-*state* commands the audit marked VERIFIED_EQUIVALENT:
  `SetRotoscopePanelOpen/Position`, `SetAudioGraphPanelOpen/Position` in `reducer.rs`, each with a
  reducer.rs test (`set_*_panel_open` / `set_*_panel_position`). Those are the only panel contracts that
  live on the native (Rust) side; everything else panel-related is React reference UI.

Action taken (no behavior change): added `apps/editor-ui/tests/panels-parity.test.ts` (5 tests) that
pins the *current* reality — both named panels exist as real components (with a negative control that a
label-only placeholder is rejected), `main.slint` is gone, and the Rust reducer still handles the four
panel-state commands. This keeps the stale slint-era claim from silently returning. Mutation-verified
via the negative control.

Recorded as **D-19** (scope classification, not a fix): panel visual/interaction parity is reference-UI
scope under the locked architecture; "panels" is not an open native-parity gap. Per Gate 2, the actual
on-screen panel behavior remains a human+hardware check, but nothing in this gate requires a code change.

**GATE 3B.5 — the audit's "easing uses CSS bezier" finding was already remediated, 2026-09-18:**
The fidelity audit's easing finding (N7 "Transition easing math", CROSS "Transition easing mathematics",
plus "ease-in-out-cubic" and "spring" as silent linear passthroughs) describes a **pre-fix** state of
`apply_easing` (`native-export-runtime/crates/evaluation/src/transition_eval.rs`). The current code
**already implements the exact TS polynomial set** the audit's `required_fix` demanded:
- `ease-in` → `t*t`, `ease-out` → `1-(1-t)²`, `ease-in-out` → `3t²-2t³` (smoothstep);
- `ease-in-out-cubic` → `t<0.5 ? 4t³ : 1-(-2t+2)³/2` (piecewise, the TS `transition-overlap.ts:75-78` form);
- `spring` → `1 - cos(t·π·2.5)·e^(-4t)` (from `transition-engine.ts:38-39`, the only TS definition);
- `ease` and unknown easings fall through to `t` (linear), matching TS `default: return raw`.

Its **duplicate** `apply_transition_easing` (`easing_catalog.rs:432`) was likewise fixed, and
`test_transition_easing_duplicates_agree` pins the two stay in sync.

Tests already satisfy the audit's "endpoint-plus-midpoint numeric assertions rather than tolerance-only
checks": `test_transition_easing_matches_ts_polynomials_exactly` asserts exact values at `t∈{0,0.25,0.5,0.75,1}`
(1e-12) and the old loose `0.03` tolerance test the audit cited is gone. So N7's premise is **STALE** — the
defect it diagnoses was already repaired (the doc-comment on `apply_easing` even narrates the old bezier
implementation and why it was wrong). **No code change was required.**

Remaining easing-adjacent item (recorded, not fixed): **D-20** — audit N11's narrow keyframe-bezier handle
fallback. For interpolation=`bezier`, TS resolves the incoming handle as
`k1.inHandle ?? k0.handles?.in ?? [0.58,1]` (`keyframe-engine.ts:284`), but the native `segment_progress`
(`easing_catalog.rs:314-316`) uses only `b.in_handle.unwrap_or([0.58,1])` and drops the `k0.handles.in`
fallback. This diverges only when the incoming keyframe lacks `inHandle` while the outgoing one carries
`handles.in` — a narrow case, and N11 is otherwise VERIFIED_EQUIVALENT. Left as a decision item because
changing keyframe interpolation can shift rendered motion and warrants a manual Gate-2 eyeball, not a silent
patch. (Note: `segment_progress`'s `ease-in/ease-out/ease-in-out` arms correctly use `cubic_bezier` — TS
keyframe interpolation genuinely is `cubicBezierLocal` there; only *transition progress* uses the polynomial
set, per the distinction documented in `transition_eval.rs:627-631`.)

**GATE 3B.6 — degraded transitions (N8 flip/flipEntry) recorded as an honest divergence, 2026-09-18:**
The audit's N8 finding: `flip` / `flipEntry` (and `flipIn`/`flipOut` aliases) are 3D `rotateY` animations in the
TS reference (`player/animated/css-keyframes.ts`: `perspective(600px) rotateY(θ)`, with
`θ = lerp(-35,0,spring(vt))` for flipEntry and `θ = t*360` for flip) which the native engine cannot reproduce
geometrically. This is a **REAL divergence**, but it is **already honestly declared**: `gallery.rs` degrades
those modes to a fade and the capability registry marks them DEGRADED with `parity_verified: false`, and the
Rust test `capability_registry_never_marks_degraded_as_verified` pins that the registry never advertises 3D
parity it does not have.

Action taken: the audit's resolution (b) — "record the divergence" — was applied. Updated
`rust/engine/docs/native/CHECKPOINTS/cycle-16-n8-text.md` to qualify the "12 animation gallery actions" line
(the doc previously listed them without qualification, and also still referenced the retired `ui/main.slint`).
Added `apps/editor-ui/tests/degraded-transitions-parity.test.ts` (3 tests, incl. a negative control) that
links the TS 3D `rotateY` to the native DEGRADED declaration via source scan, so a future "upgrade" of `flip`
to `parity_verified: true` without geometry is caught.

The audit's preferred fix (a) — a faithful 2D projection `scale_x = cos θ` — was **deferred**: `GalleryStyle`/
`FrameStyle` carry only a uniform `scale`, not a non-uniform `scale_x`, so it would require a render-field
addition propagated into the typography transform builder. That is a moderate pipeline change beyond the
"smallest boundary," and the honest DEGRADED declaration is sufficient until true-3D text parity becomes a
product requirement. Recorded as **D-21**.

**GATE 3B.7 — persistence: N12 stale, N3 real (null-vs-omitted), fixed to 58→2 shape diffs, 2026-09-18:**
Two findings in this gate.

**N12 (envelope) — STALE.** The audit claimed the native persistence wrapped the project in an
"invented `{schemaVersion, project}` envelope" that breaks JSON interchange, citing TS files that
don't exist. Verified: `persistence_ops.rs::save_project_to_file` **already writes the bare
`Project`** (`serde_json::to_string_pretty(project)`, no wrapper), matching `editor.tsx:228`
`JSON.stringify(project)`. Proven by `saved_file_is_a_bare_ts_shaped_project` (asserts `clips`/
`tracks`/`sequences`/`rootSequenceId` present, no `schemaVersion`/`project` wrapper) and
`legacy_envelope_still_loads` (old envelope files still load). The fabricated `engine/persistence/*`
citations were already removed from the module docstring. **No code change.**

**N3 (null-vs-omitted) — REAL, now FIXED.** The native model serialised `Option::None` as `null`
and default-false flags as `false`, whereas the frozen TS writer drops `undefined` properties
(`JSON.stringify`). Measured by `verify/parity/diff.mjs`: **58 shape diffs**, `diffCount: 0`
(semantically equivalent, but plan N4's acceptance is *identical* project JSON). Fixed
**field-selectively** — this is the crux: fields the TS type declares `field?: T` are OMITTED when
absent, but fields it declares `T | null` (e.g. `Transition.incomingClipId`, `UiState.markIn`)
must KEEP emitting `null`, so a blanket change would have broken them:
- `Clip` — `skip_serializing_if = "Option::is_none"` on `assetId, metadata, linkGroupId,
  rotoscopeSourceTrackId, rotoscopeMatteSetId, rotoscopeMatteVersion, rotoscopeMatteQuality,
  label, mergedClipData, sourceFps, sourceDuration, insertionIn, insertionOut`; and
  `skip_serializing_if = "is_false"` on the default-false flags `isRotoscopeSubject, isMerged`
  (TS never writes `isMerged: false`).
- `UiState` — same on `activeTrackId, rotoscopePanelPosition, audioGraphPanelPosition`
  (engine-core.ts:341,400,403).
- `GlobalGradingState.params` — now defaults to `{}` (TS initialises it to `{}`,
  engine-core.ts:612) instead of serde's `Value::Null`.

Deserialization is unaffected: `#[serde(default)]` turns a missing key back into the default, so
files written by either editor still load in the other. Re-measured: **`diff.mjs` verdict PASS,
diffCount 0, shapeDiffCount 2**. The 2 remaining are `playerRef`/`sceneMoveableRef` — TS serialises
these non-serializable runtime refs as `null`; native deliberately omits them (`model.rs:845`).
Recorded as **D-22** (intentional divergence — mirroring a TS runtime leak would not be project
data).

Tests: `model.rs` gained 6 (`absent_optional_clip_fields_are_omitted_like_ts_json_stringify`,
`present_optional_clip_fields_are_still_emitted`, `omitted_optional_fields_still_round_trip`,
`null_nullable_fields_are_not_affected`, `absent_optional_ui_fields_are_omitted_like_ts_json_stringify`,
`global_grading_params_serialize_as_empty_object_not_null`). Mutation-verified: reverting
`asset_id` to plain `#[serde(default)]` fails the omission test ("emitted Some(Null)"); reverting
the grading default to `Value::Null` fails the grading test. `octavius-core` 149 pass;
`octavius-app` 155 pass. `PARITY_REPORT.md` updated from "FAIL — 58" to the resolved state.

**GATE 3B.8 — remainder sweep: one engine fix + the rest classified, 2026-09-18:**
Swept every FUNCTIONAL_DISCREPANCY / BLOCKER finding not covered by 3B.1–3B.7 (84 of that class), applying
the same discipline: audit claim → inspect current code → real/stale → prove/fix → record. Classification:

- **Reference-UI scope (not native-parity gaps).** The bulk are about the retired slint UI or the React
  editor's own derivations: selectors (`octavius-core/src/selectors.rs` has 12 `pub fn` vs ~73 TS), keyboard
  shortcuts, snap/collision, drag granularity, zoom, wiring callbacks, and the panels. Under the locked
  Tauri+React architecture the React editor owns all of these (same reasoning as GATE 3B.4 / D-19). Recorded
  as **D-23** (port a selector only when a *native* consumer needs it).
- **Already covered by 3B.1–3B.7:** keyframe timestamp domain (N11 → 3B.1), transition easing (N7/CROSS →
  3B.5), degraded flip (N8 → 3B.6), persistence (N12/N3 → 3B.7).
- **Engine-scope real item — FIXED.** N9 "Hue/sat curve hue interpolation: missing neutral-outside-range
  guard": `renderer/lumetri.rs::hs_hue` omitted the two `return 128.0` guards that `interpolateHueCurveFixed`
  (gpu-video-wrapper.tsx:923-925) and the native sibling `hs_linear` both have. Without them an input hue
  outside the control-point span returned the last point's y instead of neutral 128, shifting hueVsHue /
  hueVsSat / hueVsLuma colours the frozen app leaves untouched. Added the two guards; unit tests
  (`hs_hue_returns_neutral_outside_the_control_range`, `hs_linear_also_returns_neutral_outside_the_control_range`)
  pin both curves. Mutation-verified: removing the guards fails the test with `left: 40.0, right: 128.0`.
- **Engine-scope real items — recorded as decisions (not started):** **D-24** 24 of 52 enabled transitions
  render as a plain cross-dissolve (log-only degradation); **D-25** input LUT is state-only (10/12 inert);
  **D-26** the lumetri clamp surface drops 18 per-channel paths; **D-27** the audio-volume unit contract on
  the keyframed path is heuristic; **D-28** end-of-content pauses at `duration` not `duration − 1000/fps`.
  These are fidelity refinements + scope calls, deliberately not "fixed" unilaterally (per the standing
  "don't manufacture changes / don't start new features" rule).

**GATE 3 EXIT — REACHED 2026-09-18.** All of 3A.1–3A.3 and 3B.1–3B.8 are closed. Verified green: parity
`diff.mjs` PASS (0 value diffs, 2 intentional shape diffs — D-22), probe parity 6/6, bridge gate PASS +
negative suite 30/30, `octavius-core` 149 · `octavius-app` 155 · `ner-renderer` 58 · `ner-decoder` 15 ·
e2e export 8/8, `tsc --noEmit` 87 = baseline. **GATE 2 (manual native-vs-reference) is the next human step
and must be run before native preview parity is declared complete.** GATE 4 stays locked.

**Render parity — identity transforms PROVEN, transform cases BLOCKED by an oracle gap, 2026-09-18:**
`verify/parity/scene-diff.mjs` runs four 64×64 cases (native `render_monitor` vs web golden
CanvasRenderer): **`solid` PASS — MSE 0, 4096/4096 pixels identical**; `scaled` / `offset` / `opacity`
**BLOCKED (D-29)**. Overall status **PARTIAL**. The pre-existing single-case FAIL (MSE 21675, every pixel
differing) was a **harness fixture bug, not an engine divergence**:

- The fixture (`octavius-playback/tests/scene_parity.rs`) built a `colormatte` clip. The web *golden*
  path (`render-instruction-builder.ts` `switch (clip.type)`) handles only `video`, `image`, `text`,
  `caption` — **there is no `colormatte` case** — so the web side fell through and drew nothing while the
  native side correctly drew solid red.
- **Fix:** the shared scenes use **`image`** clips (`details.src = "parity-solid"`, 64×64). Both engines
  key media by `details.src` (native `clip_eval.rs:239`, web `compile-scene.ts:187`); each side is handed
  the *same* solid-red image — native via a `SolidFrameProvider` + `render_monitor_with_providers`, web via
  `resolveMedia` in `scene-harness.ts`.
- **Falsifiability proven, not assumed:** mutating the web colour to blue → FAIL (MSE 43350, 4096
  differing pixels); restoring red → PASS. The native per-case guards are retained so empty frames cannot
  fake a match.
- **D-29 — the transform cases are blocked by the ORACLE, not the engine.** The static value is correct
  through the snapshot (`snapshot.ts:114` copies `transform` → `scaleX` 0.5) and the compiled SceneIR node
  (`compile-scene.ts:203/511` → `tracks.scaleX.staticValue` 0.5), but `evaluateSceneAtTime` returns an
  **identity** evaluated transform (`scaleX` 1). Native applies the transform correctly (renders a 32×32
  centre block). So the web golden/export scene evaluator renders **static, non-keyframed** transforms as
  identity — a gap in the verification oracle inside the frozen web path, with no native impact. Recorded,
  not fixed; the harness marks those cases `BLOCKED` with the reason (a non-declared divergence still
  FAILs the run).
- **Also fixed:** `scene-diff.mjs` read `preview_scene.rgba` *before* checking it existed, so its `SKIP`
  branch was dead code and a missing capture crashed the differ; it now checks both inputs and SKIPs
  cleanly.
- **Scope:** proves **render** parity for identity-transform content. Does **not** replace GATE 2 — real
  media decode, live playback smoothness, audio-device output and the real-browser absence check still need
  the manual run.

## Appendix H — Exact test enumeration (feature-wise TDD, 2026-09-17)

Conventions: Rust → inline `mod tests` in the file under test (factories `track()/clip()`,
`seeded()`, literal ids, `snake_case` verb names, exact `==` on ms, epsilon only for sums).
TS → flat `tests/*.test.ts`, `node:test` + `node:assert/strict`, top fixture factories, run
`node --import tsx --test tests/*.test.ts`. Goldens → existing harness patterns
(`golden_harness_test.rs`, `worklet-node-shim`). DOM-only → Playwright audio-browser pattern or
static `walk()` gates. Every case 5–15 lines, cites its code pin.

### H.1 Editing model — 83 commands (§1)

Per command, 4 cases: **wire-tag** (exact SCREAMING_SNAKE `{type,payload}` string),
**happy-path** (state change incl. side effects), **guard** (bad id/duplicate/edge → unchanged +
`false`, no history), **history** (exactly one entry; selection/playhead/export push none). ~300 cases.
Extra divergence locks: `SPLIT_CLIP` boundary-key-left + edge-cut reject; `MOVE_CLIP` named-only +
lane validation + duration preserved + sibling untouched; `SET_SCROLL` clamp-in-reducer (FAILS today);
`CLEAR_ALL` clears live markers AND dead map (FAILS today); `LINK_CLIPS` id-shape lock
(`link-`+36 vs 21-char — change deliberately); `MERGE_CLIPS` superset preservation + dead-tautology
removal; `TRIM_CLIP_EDGE` exact-.5 `Math.round` half-up; `MARKERS` move-clamp + AI-seek ±0.5ms
hysteresis; `UNDO/REDO` 120-cap + redo-equivalence; `js_round` half-up table + ban-bare-`.round()`
at snap-grid/razor/trim call sites (exact-.5 inputs).

```rust
#[test]
fn split_clip_boundary_key_stays_left() {
    let (mut p, t) = (proj_with_track("t1"), "t1");
    add_clip(&mut p, mk_clip("a", "t1", 0.0, 2000.0, 0.0, 2000.0));
    set_keyframe_track(&mut p, "a", "opacity", vec![kf("k1", 2000.0, 1.0)]);
    assert!(reduce(&mut p, EditorCommand::SplitClip{ clip_id: s("a"), split_time_ms: 2000.0 }));
    assert!(p.clips["a (1)"].keyframes["opacity"].iter().any(|k| k.time == 2000.0));
    assert!(p.clips["a (2)"].keyframes["opacity"].iter().all(|k| k.time > 0.0));
}
#[test]
fn split_clip_rejects_edge_cut() {
    assert!(!reduce(&mut p, EditorCommand::SplitClip{ clip_id: s("a"), split_time_ms: 0.0 }));
    assert!(!reduce(&mut p, EditorCommand::SplitClip{ clip_id: s("a"), split_time_ms: 2000.0 }));
}
#[test]
fn wire_tag_split_clip_matches_ts_action_string() {
    let v: serde_json::Value = serde_json::from_str(r#"{"type":"SPLIT_CLIP","payload":{"clipId":"a","splitTimeMs":800}}"#).unwrap();
    assert!(matches!(serde_json::from_value::<EditorCommand>(v).unwrap(), EditorCommand::SplitClip{..}));
}
```

### H.2 Missing wire commands (§10.1) — TDD, FAIL until implemented

`COPY/PASTE/CUT_SELECTION` (copy stores group; paste offsets/fresh-ids/stripped-links + ONE history
entry — **CORRECTION 2026-09-18 (GATE 3A.2):** the "TS writes N today, flip both" clause was stale;
both sides already batch, so there was nothing to flip. The entry is now pinned by contract tests on
both sides — App. G.3; endpoint invalid-JSON/no-op/round-trip in `lib.rs` tests).
`KEYFRAME_ADD/UPDATE/REMOVE/MOVE` (same-time replace + sort; missing-clip guard). `MASK_ADD/UPDATE/REMOVE`
clip+effect (`<3 points` reject). `EFFECT_COPY/COPY_ALL/PASTE` (fresh ids, order, force-enabled,
`__preset` stripped). `SHAPE_ADD` (real `ClipType::Shape` + backgroundColor/borderRadius/dims;
click-position + drag-size). ~45 cases. Example:

```rust
#[test]
fn copy_paste_cut_round_trip_single_history_entry() {
    dispatch(&mut s, select(["a"]));
    assert!(dispatch(&mut s, EditorCommand::CopySelection{ clip_ids: vec![s("a")] }));
    let h0 = s.history.len();
    dispatch(&mut s, EditorCommand::PasteAtPlayhead{ playhead_ms: 5000.0 });
    assert_eq!(s.history.len(), h0 + 1);
    assert!(s.clips.values().any(|c| c.display.from == 5000.0 && c.id != "a"));
    assert!(s.clips.values().find(|c| c.display.from == 5000.0).unwrap().link_group_id.is_none());
}
```

### H.3 Toolbar tools + shortcuts (§2)

Per tool: SET_TOOL flag + resulting-op test (select→MOVE, razor→SPLIT, ripple→TRIM-with-ripple,
text→5s-T1-Inter-80 field-by-field, rectangle→real-Shape post-fix incl. position/size).
Shortcut-resolution tests (no DOM): second-C selection-first-then-clip-under-playhead; T payload exact;
I/O toggle/clear; M vs Shift+M; Space mark-snap; Delete vs Shift-Delete regions; Ctrl+Shift+C/V round-trip;
arrows with mark clamping. Mismatch locks: help-dialog lists only wired shortcuts (FAILS ×12 today);
Ctrl+C must not flip tools (FAILS today); source-monitor single-fire; `shortcuts-modal.tsx` deletion
verification. ~50 cases. Example:

```ts
test("T payload is exact 5s Inter-80", () => {
  const c = buildTextClip({ trackId: "t", startMs: 0 });
  assert.deepEqual([c.display.to - c.display.from, c.details.fontSize, c.details.fontFamily], [5000, 80, "Inter"]);
});
```

### H.4 Timeline mechanics (§3)

Selection (link expansion, toggle semantics post-unification, missing-clip rule, track-forward
boundary/anchor/all-tracks/empty + shift). Drag (single-entry batch, coalesced flush, exact
validation strings, virtual-lane 5 sub-cases, preview-commit single pipeline, post-commit rollback,
linked fan-out). Snap (constants, pull-curve spots, lock/unlock sequence, collision push-nearest,
guideline payload, sorted determinism, `js_round` at 4 sites with exact-.5). Trim (frame snap,
soft/full + Shift, 100ms floor, linked clamp, ripple all-tracks, transition shrink/remove, keyframe
invariance). Pan/scroll/zoom (ppm=zoom/10, round-trips, clamp, steps). Selectors (overlap rule,
group-rank sort, membership, audible redirect). ~90 cases. Example:

```rust
#[test]
fn snap_magnetic_pull_spot_values() {
    let r = snap.magnetic_snap(1500.0, 500.0, 0.01, "x", "v1", &clips, 0.0);
    assert!(r.in_magnetic_zone && (r.position - 1500.0) > 0.0 && (r.position - 2000.0) < 0.0);
}
```

### H.5 Effects per-effect (§4 + App. A) — ~200 cases

Per video effect: controller table test (defaults/ranges/steps/units/animatable — generated from App. A);
kernel test (identity at defaults; extremes monotonic; small-buffer vectors: brightness doubling, invert
involution, posterize steps); NOT-FOUND arm test per unlisted key. Locks: camera-blur single scaling;
procamp/posterize ranges (FAIL today); ExtractEffect registry presence (FAIL today); `hs_hue` guards
(FAIL today); `showMask/colorOrGray` params (FAIL today); LUT state-only (10/12 no pixels); global-grading
gate per decision. Per audio stage (20): sine→peak/RMS/latency/tail + nan/inf health; saturation-mode
per-mode test (FAILS today); chorus/flanger/phaser hard-fail lock; fades ramp tests (TS now, Rust on
arrival); tail-padding parity; bandControls verbatim. Unknown-kind divergence lock (preview skip vs
export `Err`). Panels: preset merge/stamp/strip, BYPASS bulk+latch, reset, reorder-replace, clipboard
append semantics. Example:

```rust
#[test]
fn invert_is_involution() { assert_eq!(apply_invert(&apply_invert(&p, 1.0), 1.0), p); }
#[test]
fn saturation_mode_param_is_honored() {
    let a = build_rack(&[audio_fx("audio-saturation", params(mode="tube"))]);
    assert_ne!(render(a, sine()), render_default_saturation(sine()));
}
```

### H.6 Transitions per-kind (§5 + App. B) — ~150 cases

Per kind: registry + enabled/disabled + defaults + family + tier membership (drift fails either side);
topology (dissolve two-layer vs node; BETWEEN pair requirement never-black-hole); pixels at 0/0.5/1
(endpoints pure, interior differs); easing spots; interval math (IN/OUT/center/start/end); handle caps +
zero-handle fallback; inspector controls (App. A.4 tables); bridge geometry (8px floor, band, 4px
handles); apply strategies (junction<3000ms BETWEEN vs edge vs warn-nothing; disabled silent);
preview routing (registered→WebGL, Remotion handful, unknown throws). Example:

```rust
#[test]
fn fade_endpoints_pure_and_interior_differs() {
    assert_eq!(pixel_at("fade", 0.0), A); assert_eq!(pixel_at("fade", 1.0), B);
    assert_ne!(pixel_at("fade", 0.5), A); assert_ne!(pixel_at("fade", 0.5), B);
}
#[test]
fn verified_set_matches_ts_parity_list() {
    assert_eq!(VERIFIED_TRANSITION_KINDS.sorted(), ts_parity_verified_sorted());
}
```

### H.7 Keyframes/masks/text/captions/rotoscope/crop (§6 + App. D) — ~160 cases

Per-key ops on arrival (replace/sort/guard); sampling (binary, outgoing-wins, hold/discrete/color,
exact-hit-last-wins, remap trapezoid; circIn/elasticInOut on arrival; unknown→linear); curves (36
preset spots, Newton convergence, staging commit/revert single-entry, discovery grouping,
canonicalize rewrites); masks (per-shape canonicalize, union-max, feather-σ, blend-back formula,
handle wire-shape FAIL today, MASK_* trio); text (3-producer payloads incl. Roboto-vs-Inter lock,
animation phase/progress per-word+container, shaping-allowance gate); captions (template
field-by-field + word-count, validator-invoked FAIL today, sidecar boundary contract); rotoscope
(flags now; matte eval per home decision); crop (aspects, handles, apply). Example:

```rust
#[test]
fn unknown_easing_falls_to_linear() { assert_eq!(evaluate_preset("nope", 0.25), 0.25); }
#[test]
fn mask_wire_shape_accepts_objects() {
    assert!(canonicalize_mask(obj_handles_mask()).is_some()); // FAILS today ([x,y] vs {x,y})
}
```

### H.8 Pipelines (§7 + App. E) — ~180 cases

Transport (clamp, single-wrap, restart, zero, seek/step, end-pause, 50ms drift); scene/composite
(half-open visibility, windows, clip-time + remap floor + LUT threshold, z-order decision lock, 26-blend
dispatch + fallback, dissolve-hash determinism, rotation-sign FAIL until shader check, AABB/crop/bilinear
spots, opacity chains, grading per gate); cache (quantization 33ms→1/50ms→2, 60-FIFO order NOT LRU,
exclusive baked end, invalidate + revision, no-re-encode-on-hit); audio out (buffer shape, seek math,
fill loop incl. mono-L/pad/silence+ended, device prefer/fallback, sample conversions, Send+Sync,
NullSink); export (count rounding min-1, RGBA truncate/pad, cancel-point finishes-frame-then-bails,
audio fail-soft, mux-flags snapshot, ProRes, atomic rename, byte-determinism); snapshot (freezer
determinism, font shipping, validator-invoked FAIL today); sidecar contracts (hello, hashed-upload
self-heal, progress mapping); media (probe mapping incl. duration-unit FAIL today, resolver order with
quoted-PATH fixture, decode-exhaustion gray-only-after-3, 32-cache keying, thumbnail bytes, symphonia
divisors); filmstrip/waveform per home decision.

### H.9 Drag & drop — 32 cases (pins in analysis §"Timeline Drag & Drop Regression Contract")

01–05 virtual-lane (group/presence/strict-</hit-precedence/null-guard); 06–09 geometry/identity
(layout walk, next-identity no-renumber, group mapping incl. colormatte/adjustment, sentinel shape);
10–11 preview lifecycle (idempotent show, defaults, commit vs collapse, never-in-engine-state);
12–14 dragover (transition bypass, valid/invalid + exact error strings, preview-zone ghost suppression);
15–18 drop commit (preview→real track single pipeline, post-commit rollback, Pexels thin-payload defaults,
video→extraction else direct); 19–23 addFileToTimeline (sanitize + first-clip canvas/fps + finite
invariant, dead-blob recovery, validation strings, gap-fit/append/before-first/relocate-never-overwrite,
fallback + extend + reveal); 24–25 extraction (failure→video-only, happy mute+pair+link+select);
26–27 internal move (preview + validation + linked-time, MOVE_CLIP group/duration rules); 28–30 transition
(junction/edge/warn, disabled-silent); 31 effect targeting (gap error, stub rejection, type routing);
32 cross-layer guard (Rust `cargo test` asserting append-only until ported). Headless: 01–11, 19, 21–22,
24–25, 27–30; DOM/store harness: 12–18, 23, 26, 31.

### H.10 Panels/dialogs/dead code (App. C + F) — ~90 cases

Per wired surface: control→command→state (crop apply, guides every control, marker CRUD + pin drag +
keys, folder ops, AI settings memory-only, modals per App. C). Deletion-verification for every F.1/F.2
dead row + dead files (`shortcuts-modal.tsx`, `clip-item.tsx`, webgl-renderer, stale header) and F.5
barrel completions. Re-enable tests where decided (Save family on persistence).

### H.11 AI/background/connector/infra — ~80 cases

Per-tool contracts (args→command→verified write; approval gates block; resolver ladder; slash parse);
baker invalidation per edit class; single-writer violation flagged; blob-reload-vanish lock (pins fatal
flaw until fixed); LRU bounds; silence one-undo; graph preview≡export; classifier/bake-group/XMEML
fixtures/manifest/coverage-invariant; M2 ZIP/ProRes layouts; CI gates; specs files-vs-cases mapping lock.

### H.12 Premiere-gap absence locks (§8) — opt-in, product to confirm

If confirmed: one `assert-not-present` test per absent behavior (insert/overwrite, slide, nest, JKL, Q/W,
freeze, mattes, targeting, fit-to-fill, lift/extract labels) so nothing half-appears during conversion.
If unconfirmed: leave untested per §8 rule.

**Totals:** H.1 ~300 · H.2 ~45 · H.3 ~50 · H.4 ~90 · H.5 ~200 · H.6 ~150 · H.7 ~160 · H.8 ~180 ·
H.9 32 · H.10 ~90 · H.11 ~80 · H.12 ~11 → **≈1,390 micro-cases**, 5–15 lines each, each citing its pin.
Execution within groups: lock-current first (red-green on fixes), then new-command TDD
(tag→reducer→semantics→endpoint), then parity goldens. Group order:
H.1 → H.2 → H.4 → H.9 → H.3 → H.5 → H.6 → H.7 → H.8 → H.10 → H.11 → H.12.

## Appendix I — Architecture locks + final implementation plan (locked 2026-09-17)

> **This is an architectural constraint document, not an implementation backlog.** Nothing here
> authorizes building; items marked CONTRACT apply to future implementation as rules. Items marked
> SPEC-FIRST must have a written specification before becoming work. Items marked SEQUENCE govern order.

### I.1 Single-writer rule (INVARIANT)

For every functionality migrated to native execution, Rust becomes the authoritative owner of
committed project state. React remains the UI / transient-interaction representation layer.
Flow: `React → command/intent → Rust Store → state/event/patch → React`.
There must never be React-modifies-project AND Rust-modifies-project independently — that recreates
two editors. Highest-force areas: timeline dragging, keyframes, effects, undo/redo, playback.
Enforcement: single-writer violation tests (App. H), CI grep gate on unwired invokes (App. F.6),
review checklist per wiring surface.

### I.2 IPC granularity (INVARIANT)

Do not continuously shuttle the entire project through Tauri. Verified constraint: `octavius_get_project`
(`apps/desktop/src-tauri/src/lib.rs`) serializes the full `store.project` per call — init/query use only,
never the per-frame path. Pattern (mirrors TS `beginBatch/endBatch`): high-frequency interaction
(pointer/rAF, coalesced) computes transiently and locally; commit sends ONE native command
(e.g. drag → mouse-up `MOVE_CLIP{final}` → committed state back). Continuously-needed native
computation gets dedicated lightweight ops, never project dumps.

### I.3 No silent semantic fallback (INVARIANT)

Fallback may change implementation (CPU/GPU/codec/audio path) but must never silently change the user's
intended visual/audio result. Current inconsistency being retired: CPU degrades unknown transitions to
cross-dissolve + diagnostic, GPU export fails loudly (`UNSUPPORTED_TRANSITION`), Remotion throws.
Target: explicit unsupported/capability/fallback STATE surfaced to UI in all paths. Same rule for
effects (preview-skip vs export-`Err` stays ONLY as explicit states, never silent), codecs, audio, GPU/CPU.

### I.4 Preview transport separation (CONTRACT)

PNG/base64 is diagnostic/fallback transport. Production preview requires a low-copy,
native-GPU-friendly path. The per-frame base64 loop — including base64-on-cache-hits in the render loop
(`lib.rs` render loop; §7 cache row) — is recorded technical debt with a removal condition, not
architecture. Removal condition: low-copy path proven + diagnostic path retained behind flag.

### I.5 Transport-independent export (CONTRACT)

The export service must not know its invoker. `Export Service → {WebSocket adapter → web app;
direct call → desktop}` over one service. Current state: WS-shaped runtime (`native-export-runtime/crates/runtime`),
Tauri-direct assumed. Acceptance: identical job (same snapshot in) completes byte-identically through
both transports (modulo transport framing).

### I.6 Web/native scope separation (INVARIANT — scope protection)

The web editor is the frozen reference. DO NOT fix the web editor because an audit discovers something.
Only shared-contract issues genuinely affecting native correctness cross the boundary. CLOSED admitted
list (exactly three — additions require explicit decision, recorded here):
1. Duration-unit mapping (`media-info-mapper.ts` seconds-as-ms) — corrupts parity measurement itself.
   **FIXED 2026-09-18 (GATE 3A.1)** — conversion moved to the single mapping boundary; `probe-diff.json`
   now reads **PASS, 6/6** (was 5/6, `duration: web 2 vs native 2000`). See App. G.3 for why the bug
   survived its own test suite.
2. Paste history batching (N entries vs one) — history semantics are shared contract.
3. Snapshot-validator invocation (never called in pipeline) — the contract gate must actually gate.
   **CLOSED 2026-09-18 (GATE 3A.3)** — but the premise was **stale**: `export-controller.ts:68` *does*
   call `validateSnapshot` and **throws** on `!validation.valid` (`parity-validation.ts:93` calls it
   too). No wiring fix was needed or made. The genuine F.4 finding was a **carve-out inside the
   validator** (tracks accepted silently), closed warn-only. See App. G.3.
Everything else in §10.6 / App. F is RECORDED, not scheduled. Web fixes outside these three need a new
explicit admission entry before any agent touches them.

**Admitted-list outcome (all three now closed, 2026-09-18):** of the three admitted web fixes, **one was
a real defect** (3A.1 duration unit) and **two had stale premises** (3A.2 paste batching: both sides
already batched; 3A.3 validator: already called and enforced). In both stale cases the correct action was
to *pin the shared contract with a test* rather than change working code. Recorded because it is the
expected base rate: a recorded finding is a hypothesis, and verifying it before implementing is what
keeps the frozen reference frozen.

**Boundary clarification (added 2026-09-18, when the first surface was wired):** I.6 freezes the web
editor's *behaviour*, not its file tree. Wiring a native surface necessarily requires UI code — the
ledger schedules exactly that (W7.1 "Transport clock — WIRE preview (GATE 1.2)"). So the distinction
that matters is:

- **Allowed**: adding a *platform adapter* — new files plus the minimum call site — provided the change
  is **provably inert in the browser**, so the frozen reference's behaviour is bit-identical there.
- **Not allowed**: changing web behaviour because an audit found a defect (§10.6 / App. F items).

GATE 1.2 was landed under that reading: two new files, one added effect in `editor.tsx`, and no existing
module's logic altered. The inertness is not asserted in prose — it is proven by contract tests that run
with *no* `window` at all (stricter than a browser), and by a structural test that forbids an import edge
from the transport module to the store, the commands module or the playhead writer.

**GATE 1.3 / 1.4 (2026-09-18) extended the same reading to *rendered* UI.** The preview consumer is a new
file plus one JSX child in `player.tsx`; the preview toggle is a new file plus one gated element in the
monitor strip (`scene/preview-transport.tsx`), placed there by the explicit decision this appendix
deferred. Both render **nothing** outside the shell — proven by rendering them with no `window`, not
asserted. A rendered control adds one constraint the effect-only surfaces never had: availability must be
read **after mount**, never during the first render, or the prerendered `/edit` page hydration-mismatches
inside the shell. See App. G.3.

### I.7 Formal contracts (CONTRACT — versioned independently of Tauri)

- **Audio clock:** no blocking/project-evaluation work in the CPAL callback (fill = lock + copy only);
  explicit relation audio-clock ↔ video-clock ↔ timeline-clock (drift bound replaces today's single
  50ms re-seek with a specified bound + behavior). Current: 48kHz render-once + `fill_f32` pull loop.
- **Typography semantics:** rasterizer-independent; deterministic shaping rules over shipped font assets.
  Current: browser layout vs `ab_glyph` advances + exact-face shipping (partial mitigation, not the contract).
- **Color/render contract:** working space, transfer function, linear-vs-gamma op order, premultiplied
  alpha, texture formats, bit depth, LUT domain + interpolation, HDR handling, tone mapping, output
  transform. Current: RENDERING_SPEC + TRANSFORM_CONTRACT v4 (unversioned) — formalize + version.
- **Capability model:** GPU, GPU-compute, HW decode/encode, codec support, max texture size, memory, audio
  devices, CPU features, optional runtime caps. Discipline: subsystems ASK (`Can I do X?`), never
  try-and-discover-midway. Current: capabilities crate + preflight exist; `probe_hardware_* → vec![]`
  stubs unimplemented.
- **Native API contract:** surfaces Project/Media/Timeline/Playback/Render/Audio/Export/Jobs/Filesystem/
  Capabilities/System. Every operation specifies request/response/event/error/version/cancellation.
  Current: 47 `octavius_*` commands (implementation detail, unversioned). Mobile (Android/iOS) is
  explicitly OUT OF SCOPE — the contract is adopted for versioning/discipline, not as a mobile promise.

### I.8 Re-grading execution (READING exercise, no new investigation)

Re-read every `RUST-OK` row in §§1–7 through the five levels; downgrade rows whose evidence stops at
catalog/model to CATALOG-PARITY with missing levels named. Known pre-graded examples (verify while
re-reading, do not re-investigate): Lumetri registry → CATALOG (mask/showMask/color-modes, LUT assets
missing); chorus/flanger/phaser → MISSING (not even catalog-executable); transition VERIFIED set → RENDER
for listed kinds only; audio rack stages → SEMANTIC each (DSP math) pending RENDER goldens; rotoscope →
CATALOG flags only; global grading → CATALOG path, blocked.

### I.9 SPEC-FIRST items (NOT backlog — spec required before work)

**(a) Security/permission boundary.** Current: `apps/desktop/src-tauri/capabilities/default.json` grants
broad `dialog:default` + `fs:default` (+ window controls); no scoping, no confirmation model, no
process/URL policy. Spec must answer, in order: what React may request; what Rust may execute; allowed
filesystem operations (which roots, read vs write); launchable processes (any?); reachable external URLs;
what requires user confirmation; denial behavior (error shape + UI). Then implement ONLY the spec.
**(b) Native asset identity.** Current: `AssetId(String)` (`octavius-media/src/asset_id.rs`) + `media_hash.rs`
+ `registry.rs`; no moved/renamed/proxied/relinked/duplicate/off-drive/portable model. Spec must define:
asset ID vs source path vs file identity (hash + size + mtime?) vs import identity vs proxy identity vs
media metadata vs cache identity vs project reference; behaviors for moved, renamed, proxied, relinked,
duplicate, external-drive, portable-project cases. Then implement ONLY the spec.

### I.10 Execution sequence (gates)

1. **Lock** (this appendix + legend replacement + I.8 re-grade). No code.
2. **Wire under I.1–I.3**, transport + scene first (read-only surfaces, smallest blast radius); one surface
   per change, each with contract tests (App. H.11 wiring set) + CI grep gate active from day one.
   *Both halves are now mechanized (2026-09-18):* the grep half by the call-site rules, and the contract-test
   half by `checkEntryProvability` — an allow-list entry fails unless it carries a reason + ledger anchor and
   names a test file that exists and references the surface in code. See App. G.3.
3. **Manual parity gate** (existing `MANUAL_TEST_CHECKLIST.md` protocol): human + hardware layer automation
   cannot certify — WebView rendering, GPU drivers, CPAL output, drag/drop, scrubbing, installer,
   multi-monitor.
4. **Fix genuine native gaps only**: I.6-admitted three + fidelity-audit fix order (keyframe clip-local →
   ffmpeg availability → cold-open → panels → easing polynomials → degraded transitions → persistence
   envelope → remainder). Nothing from §10.6/App. F beyond the admitted three without a new entry.
5. **Native-only expansion, post-parity, contract-gated**: LUT, 3D, advanced GPU effects, professional
   color, hardware acceleration, agent capabilities, native filesystem — each requires its I.7 contract
   to exist first. Explicitly NOT authorized by this document until its gate is met.

### I.11 Test-system relationship (locks App. H scope)

App. H (~1,390 micro-cases) is the CERTIFICATION layer: automated semantic tests. It does not replace
native integration tests or real GUI/hardware tests (WebView, drivers, CPAL, DnD, scrubbing, installer,
multi-monitor). Shipping requires all three layers; micro-case count is not a finish line.

## Appendix — evidence pointers

- Command counts: `rust/engine/docs/native/COMMAND_INVENTORY.json`, `COMMAND_PARITY_MATRIX.md`, `tools/audit/diff_commands.py` (85 TS / 83 Rust; missing SET_PLAYER_REF, SET_SCENE_MOVEABLE_REF — correctly blocked, player superseded by PlaybackEngine).
- Registries: `EFFECT_INVENTORY.json` (46), `TRANSITION_INVENTORY.json` (67), `FONT_INVENTORY.json` (991), `CAPTION_TEMPLATE_INVENTORY.json` (30), `AUDIO_INVENTORY.json` (24), `LUMETRI_INVENTORY.json` (7/12/11/5/38), `TEXT_ANIMATION_INVENTORY.json`.
- Audits: `tools/audit/n3.json/n4.json/n5.json/n6_n7.json/n8_n9.json`, `N0_N13_FIDELITY_AUDIT.md/json` (267 findings; gate FAILED with fix order keyframe→ffmpeg→cold-open→panels→easing→degraded→persistence→remainder).
- Checkpoints: `docs/native/CHECKPOINTS/cycle-00..22` (N0–N13 closure trail).
- Parity: `verify/parity/` harness + `PARITY_REPORT.md`; `specs/canonical-text-schema` (71/71 + 30/30); `native-export-runtime/tests/tests/` (25 integration files).
- Fidelity blockers: keyframe clip-local storage, ffmpeg availability, cold-open defaults, easing polynomials vs CSS-bezier, degraded transitions, persistence envelope mismatch.
