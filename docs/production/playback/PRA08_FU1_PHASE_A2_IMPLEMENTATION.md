# PRA-08-FU1 Phase A2 — Windowed Preparation and Bounded PCM Eviction

Status: implemented + unit/integration-tested + runtime-verified in the
desktop shell with qualifications (below). Not committed. Binary:
`D:\octavius-tauri-target\debug\octavius-tauri-shell.exe`, 141,867,520 bytes,
SHA-256 `EA9F286442878FC26CF6BE6B6148B0A9D3145E94F299F6ED1847B34B81958CAE`.
Evidence: `pra08-phasea2-verify.json`, `pra08-phasea2-farseek.json`,
`pra08-phasea2-dwell.json` (D:\octavius-tauri-target\).

## Design

Long clips (estimated PCM > 16 MiB) that are static (effective rate 1.0, no
keyframe automation, no range effects) prepare in 5 s windows instead of
whole-clip PCM:

- Each window range-decodes ±250 ms padding, renders through the clip's
  static rack (fades only at true clip edges), slices the padding off.
  Automated / rate≠1 / range-effect clips keep the exact whole-clip path.
- Session installs after synchronously preparing only the priority window
  (create for one 663 s clip: 2.5 s vs 8.4–10.6 s whole-clip in A1 runs).
- Background prep thread enqueues only lookahead windows
  ([playhead, playhead+10 s], playhead = live cursor while playing);
  seeks reprioritize; distant windows prepare on demand (no churn).
- Adoption via `pending_segments` at worker block boundaries (no flush).
- Retained dry+rendered window bytes are capped by an explicit budget
  (default 96 MiB, `OCTAVIUS_AUDIO_WINDOW_BUDGET_BYTES`): eviction drops
  the farthest ready window (never current/next); worker plans keep
  their own Arc references so in-flight playback stays valid. Evicted
  windows reconstruct on demand.
- Revision fencing: window jobs carry the slot revision; param edits bump
  it and evict retained windows; stale results are dropped and counted
  as cancellations. Windowed clips skip the whole-clip reuse cache.
- Observability: `audio.win_*` perf gauges, `PrepReadiness`/`StreamStats`
  window aggregates (ready/pending/evicted/failed, retained bytes,
  budget, evictions, cancellations, last window prep ms).

## Tests

- New unit tests (pass): `phase_a2_long_clip_windows_bounded_and_reconstruct`
  (60 s clip, 8 MiB budget: eviction under budget, retained ≤ budget +
  one window, seek reconstruction sample-accurate vs whole-clip offline
  render <1e-3, seek-back audible) and
  `phase_a2_rapid_seeks_do_not_starve_windows`.
- Regression: `phase_a` 4/4; full `audio_session` lib suite 66 passed,
  2 failed — the same two pre-existing baseline failures
  (`deterministic_batch_7_preview_and_export_acceptance`,
  `stage_e_seek_to_destination_matches_continuous_playback_across_chains`),
  verified pre-existing in A1 by stash-baseline rerun.
- Integration: `audio_session_no_project_rerender` passes. Shell
  `cargo check` and editor-ui `tsc --noEmit` clean.

## Runtime verification (real shell, fresh profile, one 663 s clip)

- Create: 2,510 ms; `windowTotal=133`, initial `windowReady=3`,
  retained 5,953,552 B at install (budget 100,663,296 B). Peak retained
  observed during verification: 30,916,672 B (≈29.5 MiB), later 71–73 MB
  as lookahead followed the playhead — always under budget.
- Play: `audio.playing` 785 ms; first consumed 3,060 ms (preroll-dominated,
  same PRA-06 class as A1's 2,850 ms qualification — not claimed solved).
- Far seek to 600 s: playhead arrives ≤2 s and advances; far window
  prepared and adopted ~12 s after seek (ready 37→38, retained +1.9 MB)
  while playback continued. Seek back to 0: playhead returns and advances.
- Rapid seek-direction changes during playback: no stall; windows kept
  preparing (18 ready by end of main run).
- Underruns: 896 frames in the main verification window; 11,968 frames
  cumulative in the extended session (left playing between probes).
  **Zero-underrun criterion not met at runtime** — same qualification
  class as A1's 928 frames; background window preparation competes with
  the render worker on this 8 GB machine.
- Eviction at runtime: not triggered in main run (retention stayed under
  the 96 MiB budget); eviction proven in unit test at 8 MiB budget.

## Limitations / deferred

- Windowed path excludes automated, range-effect, and rate≠1 clips (they
  retain whole-clip PCM) — bounded memory for those clips remains A1-level.
- Segment rendering is per-window static-rack: long reverb/delay tails
  are truncated at window edges except for the 250 ms decoded padding.
- `tap()`/meters sum the whole-clip registry, so windowed clips under-report
  in tap evidence until segments are folded into the tap path.
- Param edits on windowed clips apply on next window (re)preparation
  (evict-all + revision bump), not instantly.
- Session replacement mid-playback (driver re-create) resets readiness —
  pre-existing driver behavior, observed in both A1/A2 runs.
- A1 qualifications remain open and unchanged in kind: first-consumed
  latency (preroll), underruns under background preparation, PRA-06
  cold-preroll, runtime failure-reporting exercise, scrub matrix.
