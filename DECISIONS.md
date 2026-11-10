# DECISIONS — autonomous calls (append-only)

2026-11-10 · Depth check on found audit items before fixes: 3 passes.
Cross-lane race (Lane A mailbox × Lane B adoption overwriting a fresh rack) → latest-value shadow in ParamMailbox, re-seeded at Stage E adoption via `latest_for_clip` (non-draining).
Vacuous crossfade test (max delta 0 on empty drain) → rewritten to three-way bit-exact check (old/blend/new); seam located via new `last_fallback_swap_frame` producer-cursor stat; ring-cap+128 drain derivation.
Fallback swap crossfade inert (blend computed at consumer pos inside already-committed ring frames) → cursor-based rel in `pending_fallback` adoption; comment points at fallback test as reference class.

2026-11-10 · Kill discipline. Killed sh_1c2317839001UT9GklIBQPsMrZ on stale-binary belief without mtime check → wrong; recorded; void both directions. Standing rule (now in AGENTS.md §4.4): verify before destroy; default is let finish.

2026-11-10 · Capability table verification vs 5 expectations → 5 deltas found (thresholdDb GainLike→Instant; holdMs/hysteresisDb Default→Instant; rangeDb Default→GainLike; drive/bias/widthPct/pan/mixer matrix/amplify-gain L/R Default→GainLike; delay timeMs Continuous+Default→Structural + named TODO). Editing queued, not landed — suite untouchable.

2026-11-10 · Mid-slew seek → consistent. Seek → publish_plan rebuilds from prep (latest delivered targets), never from mid-slew slew state; deviation ≤ τ vs export; bit-exact at rest and at slew boundaries; doc line queued.

2026-11-10 · Tap staleness = eventual consistency by design: tap reads RenderedClip PCM; Lane A audible live, graphs lag live-safe edits until next refresh; Phase 5 closes by feeding tap from live mix ring. Documented in AUDIO_CONCURRENCY_CONTRACT.md.

2026-11-10 · Param-update "linear" trend dissected → no algorithmic term (O(1) trace); sub-linear n=1/duration noise; no action; release benchmark requires n≥5 p50/p95.

2026-11-10 · Benchmark numbers all carry "Defender active" + debug build labels; release profile numbers: UNKNOWN/NOT MEASURED.

2026-11-10 · Underrun auto-pause threshold: >= 3 underruns in a rolling 1-second window (48,000 frames) triggers auto-pause transport + sets `underrun_autopause` flag. Mutation check: count >= 100 failed test; count >= 3 passed.
2026-11-10 · Export failure behavior: export audio mix failures now immediately fail the job with `ExportError::AudioMix` (AUDIO_MIX_ERROR) rather than silently returning empty audio.
2026-11-10 · Effect enablement unification: `Effect::is_enabled()` unified `enabled && !params["__muted"]` across export snapshot, rack builder, and audio session.
2026-11-10 · Release acceptance verified: full debug suite (212 passed), release acceptance suite (5 passed), release streaming benchmark (0 underruns, p99 = 50.8 µs vs 1,000 µs gate, param update p50 = 4.2-7.3 µs n=5). Commit 2 pre-authorized.
2026-11-10 · Phase 2 Cutover: Legacy CpalSink (whole-project pre-render, blocking mutex in callback) gated behind optional `legacy-audio-sink` feature; all shell commands (`octavius_audio_*`) and desktop transport routed to `AudioSession`.
2026-11-10 · Phase 2 Clock Unification: Audio device is master (`media_time = position_frames / 48000`); video skips/seeks if |video - audio| > 20 ms; deleted 50 ms audio re-seek (closing W12.1).
2026-11-10 · Phase 2 Buffering: Output stream requests `BufferSize::Fixed(512)` with default fallback; `DEFAULT_RING_BLOCKS` increased 16 -> 32 (85.3 ms at 48 kHz).
2026-11-10 · Matte validation integrity: Preserved test invariant in `commands/mattes.rs` requiring explicit matte version for matte bag records.
