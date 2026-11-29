# P0 playback / audio correctness pass — implementation report

Scope: three confirmed P0 defects from the 2026-11-29 desktop logs. No scheduler,
renderer, resource subsystem or replacement technology was introduced. No Python,
Playwright or paid dependency. Transitions and keyframes were not touched.

## Evidence basis (raw logs)

`2026-11-29T12:38..12:43` desktop run, three concatenated copies of the same
session:

- First video `1920x1080 @ 59.94fps, 662.9s`: `pushed=217, consumed=0,
  dropped_stale=217, hits=0, buf=0/8, last_cons_pts=None, restarts=1`; 185
  `gpu.media-not-ready with no held frame` warnings; 89 `held-underrun` ticks;
  `present_interval_ms=222558` (a ~3.7 min presentation stall).
- `[AudioWaveform] ... refusing to ship 127273614 bytes over IPC (cap
  33554432)` at `audio-waveform.tsx:147`. No `EncodingError` /
  `Unable to decode audio data` appears in the log.
- `seek-while-playing did NOT resume the audio sink` ×20, followed by
  `seek ... playing=true was_playing=true audio_parked=true`; also
  `play ... audio_active=false audio_playing=false`.

## P0.1 — Decoded-frame starvation

**Root cause.** The streaming decoder stamps frames with a synthetic PTS clock
(`next_pts_ms = seek`, then `+= frame_duration_ms` per produced frame —
`streaming/process.rs:181,381-386`). The consumer requests the wall-clock
playhead (`local_ms` in the log). At 1080p59.94 software decode the producer
runs ~30 fps, so every produced frame is older than `target - 0.5*fd` and is
discarded by the drop-late loop (`streaming/windows.rs:328-338`). Crucially the
discard loop also advances `last_served_ms`, so `shared_covers()`
(`windows.rs:773-784`) keeps reporting the lagging window as covering and the
warmer returns before repositioning (`tail.rs:109-111`) — hence `restarts=1`.
No fps/time-base conversion bug: both domains are milliseconds and the ±½-frame
tolerance covers any healthy phase.

**Fix.** `streaming/lag.rs` holds the lag policy: `discard_is_lag()` classifies
a >4-frame synthetic-PTS deficit; `Shared::note_lag/take_reanchor` coalesce one
episode; a **provider-wide** cooldown (500 ms) survives child replacement so a
decode-bound source cannot respawn ffmpeg every tick. The non-blocking peek
flags the episode while keeping every stale discard intact (no widening of
tolerance, no larger queue, no serving of stale frames). `prime_for_stream`
checks cancellation first, then calls `reanchor_lagging_window`, which bypasses
the dishonest coverage check via `reposition_live_shared` and re-anchors only
the consumer's own window. The replacement child starts at the requested source
time, so the half-frame serving rule is unchanged.

**State:** Implemented · Unit-tested · Integration-tested (one ffmpeg fixture
test drives a synthetic-PTS deficit and asserts re-anchor + in-tolerance serve).
Not desktop-validated.

## P0.2 — Whole-PCM waveform transfer

**Root cause.** `audio-waveform.tsx` called
`nativeWaveformClient.readAudioBytes()` → `octavius_audio_waveform_bytes`, which
base64-encoded the **entire** 121 MiB WAV; the 32 MiB IPC cap
(`commands/audio.rs:639,698-702`) refused it, leaving the waveform empty.

**Fix.** Rust now decodes once and owns the envelope:
`ner_audio::analysis::waveform::slice_and_merge` re-buckets a cached fine level
(256 buckets/s) by exact energy-weighted merges, and a new typed command
`octavius_audio_waveform_peaks` returns only a window's `min/max/peak/rms`
buckets (a few KiB) with the actual `startSec/endSec`. The fine envelope is
cached by canonical path + byte length + modification time + analysis version,
so an overwritten sidecar invalidates automatically; decode runs in
`spawn_blocking`. The TS client adds `readWaveformPeaks` and the component
requests its range from `(trim.from, display duration, bucketCount)`; zoom and
scroll change the request and get range-accurate peaks without browser-side PCM
decode. The legacy bytes command remains for the spectrogram consumer.

**State:** Implemented · Unit-tested · Contract-tested. Not desktop-validated.

## P0.3 — Audio sink parked after seek

**Root cause (two coupled defects).**
1. The desktop build compiles `PreviewAudioSink::Null(NullSink)`
   (`legacy-audio-sink` is not enabled). `NullSink::play()` arms only when
   `active`, and `active` is set only by the test-only `install_test_buffer`.
   Production never installs it, so `self.audio` can **never** arm — yet the
   seek tripwire (`state/transport.rs:345`) read that legacy sink and emitted
   "did NOT resume" on every seek, while the authoritative `AudioSession` was
   ignored. Existing regressions all used `seeded_app_with_sound()`, which
   installs the fake buffer, so they passed on a branch production never takes.
2. `transport_play_prepared` set `playing=true` then *conditionally* armed
   audio; when the session was absent or parked (`play_at` parks on a silent
   tail / empty clip registry), it logged `audio_active=false
   audio_playing=false` and returned `playing=true` with no correction. Async
   session commands (`pause`, `seek`) had no transport fence, and TS `stop`
   issued pause and rewind in an unordered `Promise.all`.

**Fix.** The seek path now uses `session.play_at(landed_ms)` — one atomic
cursor + arm transition whose internal `seek_ms` bumps generation and flushes
the ring (stale audio invalidated). The tripwire reads the authoritative
session first (legacy sink only when no session exists), warns only for an
*active* parked session, and repairs it inside its audible range. Play applies
the same invariant. An `audio_transition_seq` token is stamped by every
transport transition; the async session-create checks it after
`spawn_blocking` and re-derives the cursor from live transport state. Session
pause/seek commands take `transport_gate`. TS `stop` is now ordered pause →
rewind with the `audioIntent` guard so a newer play cannot be rewound by a
stale stop.

**State:** Implemented · Unit-tested · Contract-tested · Integration-tested
(headless Rust transport with a real `AudioSession` and an inert legacy sink).
Not desktop-validated.

## Changed files

Rust: `rust/export/crates/decoder/src/streaming/{lag.rs (new),types.rs,
windows.rs,tail.rs,process.rs,tests.rs,../streaming.rs}`,
`rust/export/crates/decoder/tests/streaming_test.rs`,
`rust/export/crates/audio/src/analysis/waveform.rs`,
`apps/desktop/src-tauri/src/commands/audio.rs`,
`apps/desktop/src-tauri/src/state/{core.rs,transport.rs}`,
`apps/desktop/src-tauri/src/app.rs`,
`apps/desktop/src-tauri/src/tests/{mod.rs,transport_tests.rs,audio_waveform_tests.rs (new)}`.
TypeScript: `bridge/native-waveform-client.ts`,
`timeline/items/audio-waveform.tsx`,
`player/native-audio-driver.ts`,
`tests/native-audio-waveform-peaks-contract.test.ts (new)`,
`tests/native-audio-stale-play.test.ts`.
Config/docs: `verify/bridge-wiring-allowlist.json`, this report.

## Verification results (final)

| Check | Result |
|---|---|
| Full TypeScript suite | **3870 passed, 0 failed, 120 suites** |
| TypeScript typecheck | PASS |
| Bridge wiring gate | PASS (266 defined / 266 registered commands) |
| `ner-decoder --lib` | 62/62 |
| `ner-decoder --test streaming_test -- --test-threads=1` | 29/29 (incl. new lag re-anchor test) |
| `ner-audio --lib` | 95/95 (incl. new slice/merge tests) |
| Desktop `--lib` | 1216 passed, 1 failed, 1 ignored — the failure is the pre-existing `setPaddingTimingSink` source-contract assertion in an untouched TS file |
| Desktop `transport_tests` | 31/31 |
| Desktop `audio_waveform_tests` | 3/3 |
| TS `native-audio-stale-play` | 4/4 |
| TS `native-audio-waveform-peaks-contract` | 4/4 |
| `octavius-playback --lib` | 223 passed, 5 failed — all 5 pre-existing and unrelated (3 `scene::tests` GPU-size assertions, compressor-energy tolerance, FFT seek tolerance); no octavius-playback source was changed in this pass |

## Limitations

- No desktop playback validation was performed in this session. All three
  fixes are proven at unit/contract/headless-integration level only. The
  Stage 5 manual protocol remains the acceptance path for live A/V evidence.
- `ner-decoder`'s integration suite is flaky under default parallel execution
  (an unrelated `try_get_live_position_returns_miss_or_exact_frame` failed on
  one run); it passes with `--test-threads=1` and the new test passes alone.
- The full `octavius-playback --lib` run has 5 pre-existing failures (three
  `scene::tests` GPU-size assertions expecting 64×36 but seeing 1080×1920,
  a compressor-energy tolerance and an FFT seek-reconstruction tolerance).
  No octavius-playback source was modified in this P0 pass.
- The desktop full `--lib` run retains the pre-existing
  `stage_d_hooks_exist_at_the_real_sites` source-contract failure
  (`setPaddingTimingSink` absent from `preview-blit-renderers.ts`), a file not
  touched by this pass.
- `clip-spectrogram.tsx` still consumes the legacy whole-PCM bytes command and
  can still fail on a 121 MiB sidecar. That consumer was left unchanged to
  avoid widening scope; it needs its own native range-PCM/spectrum leg.
- Several touched legacy Rust files remain >400 lines (grandfathered); no
  unrelated refactor was attempted. The new lag policy was extracted into its
  own module specifically to avoid adding a new violation.
