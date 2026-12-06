# PRA-08-FU1 Phase A — Incremental Cold-Start Audio (Implementation Note)

Status: implemented + unit/integration-tested + runtime-verified in the
desktop shell (2026-12-06, binary `8A59B2A4…`, evidence
`D:\octavius-tauri-target\pra08-phasea-verify2.json`) with the qualifications
in §Runtime verification below. Not committed.

## What changed

The audio session no longer prepares every audible clip synchronously before
installing. `AudioSession::create_at(project, assets_dir, priority_ms)`:

1. Orders clips by distance to the priority position (playhead overlap first,
   then nearest gap, then deterministic `display.from`/`id`).
2. Synchronously prepares clips in that order up to a 48 MiB estimated-PCM
   budget (dry + rendered). The single nearest clip always syncs, so first
   audio is never gated on an unrelated clip. Cache hits are instant-ready.
3. Registers every remaining clip as a pending slot (empty PCM, seeded from
   the snapshot clip) in the same deterministic assembly order — bit-exact
   mixing order for fully-ready sessions is unchanged.
4. Spawns a background prep thread that prepares pending clips nearest the
   playhead first (re-sorted before every pop; `seek_ms`/`play_at` update the
   priority frame). Each completion fills the prep slot, swaps the registry
   PCM, and is adopted by the render worker through the existing
   `pending_fallback` block-boundary seam — no ring flush, no generation
   bump, no transport disruption. The worker extends the clip's
   `len_frames` and the timeline total on adoption.
5. Session total duration is floored at the snapshot timeline end while
   clips are pending, so transport length never shrinks during preparation.

Observability (no silent unprepared audio):

- `AudioSession::prep_readiness()` / `clip_readiness(clip_id)` →
  `pending | preparing | ready | failed` per clip.
- `StreamStats.prep_*` counters; perf gauges `audio.prep_ready/pending/failed/total`.
- IPC: `octavius_audio_session_prep_stats`; `AudioSessionInfo` gains
  `readyClips/pendingClips/failedClips` at install.
- Parameter edits on pending clips are recorded in the slot (the prep thread
  overlays recorded effect params on its first render; volume/pan/range edits
  land in the slot clip def it reads). Lane B enqueue is skipped while
  not ready, so empty PCM can never be adopted over a filling slot.

## Files

- `rust/engine/crates/octavius-playback/src/audio_session.rs` — readiness
  model, priority-ordered create, background prep thread, worker adoption,
  stats. (`prep` became `Arc<Mutex<Vec<SessionClipPrep>>>`; locks are
  control-thread only, never the callback.)
- `apps/desktop/src-tauri/src/commands/audio.rs` — `create_at` with live
  transport/parked priority, install-time readiness in `AudioSessionInfo`,
  `octavius_audio_session_prep_stats`.
- `apps/desktop/src-tauri/src/app.rs` — command registration.
- `apps/desktop/src-tauri/src/commands/system.rs` — `audio.prep_*` gauges.
- `apps/editor-ui/src/features/editor/bridge/native-audio-transport.ts` —
  typed `sessionPrepStats()` + readiness fields.

## Evidence

- `cargo check -p octavius-playback` — clean. Shell `cargo check` — clean
  (5 pre-existing warnings). `tsc --noEmit` (editor-ui) — clean.
- New tests: `phase_a_installs_pending_and_prepares_in_background`,
  `phase_a_failed_background_clip_is_observable` — pass.
- Existing `audio_session` lib suite: 62 passed, 2 failed. Both failures
  (`deterministic_batch_7_preview_and_export_acceptance`,
  `stage_e_seek_to_destination_matches_continuous_playback_across_chains`)
  reproduce identically with this change stashed — pre-existing in this
  working tree, not Phase A regressions.
- Integration: `audio_session_no_project_rerender` — pass.
- Binary: `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe`,
  141,796,352 bytes, SHA-256
  `8A59B2A475EAA4C302D9381202D96BE73F1FA95FB5E6021805D119436B6B9F9A`.

## Runtime verification (2026-12-06, real desktop shell, CDP-driven)

Workload: fresh profile, project accumulated 8 slots of clip663 (663 s)
across harness placement attempts; direct `octavius_audio_session_create`
captured install-time readiness. Dev environment note: the wedged server
from the FU1 session was a hand-started direct `next dev` (turbopack)
instance burning CPU without serving chunks for ~2.5 h; it was replaced
(our own prior-session process tree only; user processes untouched) with
the project's stable `node scripts/dev-stable.js webpack`, ready in 4.9 s.
The 127.0.0.1:3000 listener is an unrelated user VPN service, not Next.

Measured:

- **Install with pending clips:** create returned in 10.6 s (synchronous
  preparation of the single nearest 663 s clip — the always-sync-first
  rule) with `clipCount=8, readyClips=1, pendingClips=6, failedClips=0`,
  one clip in `preparing`, `durationMs=3,335,000` (pending clips included
  in duration from install).
- **First audio after Play press:** `audio.playing=1` at 672 ms;
  first consumed audio position at 2,850 ms (audio playhead jumps straight
  to the transport position ≈2.5 s — the interval is transport preroll /
  promotion latency, the known PRA-06 D3 cold-preroll class, not ring
  priming). The ≤1 s criterion is met for the playing flag, **not** for
  first consumed samples on this cold 8×663 s workload.
- **Adoption during sustained playback:** ready count increased while
  playing (1 → 2 in the first session); audio playhead advanced
  continuously; sampled A/V drift stayed within −8…+3 ms after seeks.
- **Starvation watch:** three playhead-reprioritizing seeks during
  preparation (0 → 1370 s → 0 → 1370 s) plus one mid-playback session
  replacement by the driver (readiness reset observable: ready 2→1,
  pending 5→8, then completed). Pending reached 0 at 48.6 s from play —
  distant clips are not starved indefinitely.
- **Underruns:** 928 frames (≈19 ms total) recorded during playback under
  heavy background preparation; no auto-pause; playback continued.
- **Paused-seek coherence:** after pause + seek to 120 s, audio and video
  playheads read exactly 120000 == 120000 ms.
- **Failure reporting:** not exercised at runtime in this run (no bad
  clip); covered by unit test.
- **Stale-result fencing:** the mid-playback session replacement was
  adopted cleanly (epoch fencing, pre-existing); no wrong-slot audio
  observed (bounded drift, coherent playhead). Within-session slot
  identity is index-fixed at create.

## Known limitations / deferred

- **Windowed preparation + eviction (Phase A2) not implemented**: whole-clip
  PCM is still retained per clip (dry + rendered). Memory bound for long
  clips remains the A2 gate.
- First-audio ≤1 s: partially met at runtime (playing flag 672 ms);
  first consumed samples at 2,850 ms due to transport preroll on the cold
  8×663 s workload. The synchronous first-clip preparation (10.6 s cold
  for one 663 s clip) happens at create time (load/placement), before the
  user presses Play in the normal driver flow.
- Post-fix scrub matrix still outstanding (seek primitives unchanged; the
  prep-priority update on seek is covered by construction, not a matrix run).
- Prep failures are observable but not surfaced in UI yet.
- `dispose()` joins the prep thread (waits for a mid-decode clip); `Drop`
  detaches instead so project switches cannot hang on decode.

## Gates preserved

Phase B (worker-side rate conversion) and Phase C (WSOLA benchmark) untouched.
The 34-clip preview scalability workstream remains separate.
