# Cycle 13 — N5 Scene + Player (CLOSED)

Campaign node: N5 of the N5→N6→N7 sequence. Boundaries: N4 closed (untouched);
N6/N7 consume the evaluation context established here.

## Source inventory (frozen `video-editor`)

| TS authority | Behavior | Native landing |
| --- | --- | --- |
| `player/player.tsx` | `DEFAULT_DURATION=10000`, computedDuration (naturalEnd>0 ? naturalEnd : duration>0 ? duration : DEFAULT), fps/canvas fallbacks, bg from root sequence | `octavius-playback::scene` constants + `computed_duration_ms`/`scene_fps`/`scene_canvas` |
| `engine/engine-core.ts` | `clampPlayheadToContent` (single authority), `SET_PLAYING`/`SET_PLAYBACK_RATE` (rate clamp 0.1..4) | reused `octavius_core::reducer::clamp_playhead_to_content` (made `pub`, never duplicated); rate clamp mirrored in `engine::clamp_playback_rate` |
| `engine/selectors.ts` | `selectDuration ?? 10000`, `selectFps ?? 30`, `selectNaturalEndMs` (rounded max display.to, 0 empty) | `scene::select_duration_ms` / `scene_fps` / `natural_end_ms` |
| `scene/preview-transport.tsx` | play/pause toggle → `setPlaying`, step ±1 frame, progress track, seek `dispatch(setPlayhead)` + `seekPlayer(floor(t/1000*fps))` | transport callbacks → `PlaybackController::on_play/pause/stop/step` + `frame_index_at` mapping |
| `ai/capability-map.ts` | STOP = `setPlaying(false) + setPlayhead(0) + seekPlayer(0)` | `on_stop` |
| `hooks/use-timeline-events.ts` | SEEK pauses playback; PLAY/PAUSE set `ui.isPlaying`; frame updates mirror playhead back to the store | `PlaybackController::reconcile` (store-authoritative play/pause, engine-authoritative per-frame clock; scrub pauses via transient `SET_PLAYING` in the ruler/empty-click paths) |
| `player/live-playhead.ts` | live ref every frame + ~10Hz store throttle, force on boundaries | native split kept: engine clock per-tick (33ms timer), every tick mirrored to the Store (lossless native throttle) |
| `player/media-playhead.ts` | media-authoritative clock; scalar `playbackRate`/`timeRemap` inversion floored at 0.0625; keyframed speed → N11 | `effective_playback_rate` + `clip_time_context` source-time math (1:1); keyframe inversion intentionally N11 (documented seam) |
| `render/shared/evaluation-input.ts` (`LiveEvaluationInput`) | fps/canvas/bg/globalGrading getters, `getActiveClips` half-open `[from,to)` sorted by from, duration `?? 0`, track order sorted | `scene::active_clips_at` + `project_to_state` (live Project → `ner_snapshot::ProjectState` bridge; the evaluation context N6/N7 consume) |
| `engine/commands.ts` `seekPlayer` | rAF-coalesced seek | native direct control (no DOM player to coalesce; `SET_PLAYER_REF` superseded — see boundaries) |

## Wiring paths (native)

- Transport strip (Slint `ui/main.slint` preview panel): Play/Pause/Stop/±1f
  → `bind_player` → `PlaybackController` → `Store.dispatch_transient`
  (`SET_PLAYING`/`SET_PLAYHEAD`, TS `skipHistory` parity) → `refresh` +
  `push_monitor` → `octavius_playback::scene::render_monitor` →
  `ner_evaluation::EvaluationEngine` + `ner_renderer::TimelineRenderer` →
  RGBA → Slint `monitor-frame` Image.
- Engine playback loop (`apps/desktop/src/main.rs` 33ms timer):
  `reconcile` advances the clock while `ui.isPlaying`, mirrors via
  `SET_PLAYHEAD` (reducer-clamped), re-renders the monitor; paused → clock
  follows the store, monitor re-renders only on playhead change.
- Ruler/timeline scrub pauses (`on_ruler_seek`/`on_empty` dispatch
  `setPlaying(false)` transiently, player-bus SEEK parity).
- `apply_state` keeps projecting `playhead-ms` (N3.5/N4 path unchanged).

## Tests

- `octavius-playback` lib: 12 new (scene 6: duration/bridge mapping/active
  window/scale-rate inversion/evaluate/render pixels; engine 2 + transport
  1: play/pause/stop/seek clamp/frame step/end-pause boundary/play-after-end
  restart/rate clamp; loop 1 preexisting).
- `apps/desktop/tests/player_monitor.rs` (headless, real generated
  `MainWindow` + software renderer): transport play → store+window state,
  tick → store mirror + red matte raster at 500ms, cut crossing red→blue,
  pause freeze, frame step ±1000/30, stop → 0, end-pause at 2000,
  scrub-pauses + clock re-sync; **real-window snapshot: >5000 red pixels
  rasterized inside the monitor panel box** (frame reaches the UI tree, not
  just the property).
- N4 regression: `timeline_wiring` 1 passed (19 scenarios) unchanged.

## TTR

Not applicable for the traced modules: `player.tsx`/`scene.tsx`/
`preview-transport.tsx` are React/Remotion components; `live-playhead.ts`/
`media-playhead.ts`/`evaluation-input.ts` are store-coupled (imports of
`engineStore`/cross-module escape the dialect). `filter-active-clips.ts` was
attempted: `ttr.cmd` failed (`Unsupported module ... imports may not escape
the crate root`) — overlap math is owned by `ner-evaluation` anyway (single
canonical authority), so no duplicate port was made.

## Boundaries (explicit, not faked)

- `SET_PLAYER_REF`/`SET_SCENE_MOVEABLE_REF` (TS DOM-ref commands):
  superseded by native controller ownership. `PlaybackController` IS the
  playerRef replacement; `SET_PLAYER_REF` needs no native command (the TS
  `seekPlayer` rAF coalescer exists because the DOM player is external; the
  native clock is direct). Scene moveable = N11 (crop/transform UI).
  `docs/native/RUNTIME_REF_BOUNDARIES.md` updated.
- Media decode (video/image frames) is N12: `render_monitor` passes an
  EMPTY provider map; provider-less media renders transparent (ner
  `NO_PROVIDER` skip path), never fake pixels. Mat/text/shape/colormatte
  evaluation proves the full chain today.
- Keyframed speed inversion: N11 (scalar path live per media-playhead).
- Audio/video sync: `octavius-playback::audio_sink` contract stays; native
  sink (cpal) is N10 scheduling work.
- Source-monitor panel content (`SourceControlPanel`): the native engine has
  ONE transport authority (`ui.isPlaying` + clock); panel chrome polish is
  N14.

## Status

**N5: COMPLETE** — implemented, integrated, wired, tested, runtime-verified
(real generated window + software raster).
