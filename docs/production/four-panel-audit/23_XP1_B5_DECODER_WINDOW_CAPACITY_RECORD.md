# 23 — XP-1 / B5 Decoder-window capacity record

Status: **root cause established from live measurement; evidence-supported correction
implemented and tested.** Full multi-source shell playback stress remains open (§7).
No commit was made.

## 1. Original finding (document 09)

Decoder-window capacity defers requests during multi-clip playback (2 live windows,
515 ms warm-up timeout observed). This session's job: instrument first, then correct
only what the evidence supports.

## 2. Measurement (before any change)

Decoder integration harness (real GStreamer pipeline, software decode forced), three
clip-consumers on ONE source provider at far-apart positions (200 / 800 / 1500 ms),
mirroring the shell pattern (warmer primes per-clip consumers, live tick peeks):

```text
after-b   live=1 ... (clip-b at 1500ms primed first)
after-a   live=2 ... (clip-a at 200ms needs its own window: target BEHIND the buffer)
prime(c)  -> "GStreamer prime failed for clip-c @ 800.0 ms:
               decoder-cursor-capacity-exhausted: 2 live source windows are open;
               request for 800.0 ms was DEFERRED"   deferrals=1
peek(c)   -> served=true, pts 233ms (an alias frame from a window positioned elsewhere)
final     live=2 deferrals=1 recycled=0
```

Also measured: a target AHEAD of a window's buffer is treated as covered
(`covers`, up to `WINDOW_ADVANCE_MAX_FRAMES = 480` frames) and served by the
documented late-fallback peek. That is existing, intentional behavior.

## 3. Root cause

Each source provider holds at most `MAX_WINDOWS = 2` windows, each owned by one
clip-consumer. When full, a victim is chosen by `recycle_rank(ended, dead, served)`:
ended/dead first, never-served second, and a window that has served is **never**
recyclable. Nothing ages a served window out, so once two windows have served, every
later consumer on that source is deferred **indefinitely** until a window reaches EOS
(or the provider is dropped). The consumer that is deferred still gets alias-served
frames from other windows' positions through the peek path (measured pts 233 ms for an
800 ms request) instead of a window at its own position.

## 4. Correction (smallest evidence-supported fix)

Idle eviction of served windows:

- `GstWindow.last_served_at_ms` (atomic) is touched on every active use: covered
  request, served frame (both take paths), reassignment seek, and memo hits.
- At capacity, a served window idle for `WINDOW_IDLE_EVICT_AFTER_MS = 2_000` gets
  recycle rank 2: recyclable only after ended/dead (0) and never-served (1), and only
  when no active window exists. An actively serving window is still never stolen.
- Eviction goes through the existing rebuild/handover path, so lease invalidation,
  consumer reassignment and the parked-reader CAS are unchanged.

Trade-off: a consumer paused longer than 2 s may lose its window and pay one rebuild
on its next request. It can never receive corrupted frames; the alternative
(indefinite deferral) was measured and is worse.

## 5. Tests (executed)

| Check | Result |
|---|---|
| `cargo test -p ner-decoder --lib` | **112 passed, 0 failed, 2 ignored** (chooser tests updated for the 4-tuple; new `capacity_recycles_an_idle_served_window_before_deferring`) |
| GStreamer provider integration file (software-forced, serial) | **12 passed, 0 failed, 1 ignored** |
| New `xp1_idle_window_is_recycled_for_the_third_consumer` | passes: 2 windows → third defers → after idle horizon the IDLE window is recycled (deferrals stay 1, recycled 1) and the third consumer is served without disturbing the active incumbent |

Honest correction during the work: an early assertion expected the recycled
consumer's served PTS to be near its target. On a single-keyframe fixture the bounded
queue fills from 0 ms upward, and the provider intentionally serves the newest due
frame (late fallback) from any window of the source. That is pre-existing
memo/alias-serving semantics, not caused by eviction; the assertion now pins what the
fix owns (recycling happens, no repeated deferral, incumbents keep serving). Victim
identity is pinned by the unit tests.

## 6. Runtime verification

Shell rebuilt with the new decoder code (`cargo build`, exit 0) and smoke-tested:
startup OK, `hardware decoder safety resolved ... armed=true`, WM_CLOSE clean exit,
crash marker cleared. A multi-source playback stress on the shell was NOT run this
session (no media-driven preview harness in this session); the real-pipeline
integration suite is the executed evidence.

## 7. Remaining limitations

- `WINDOW_ADVANCE_MAX_FRAMES = 480` means a far-future target alias-shares an existing
  window and may be served a stale frame (documented late-fallback). Whether that is
  acceptable for preview is a product decision; not changed here.
- The 2 s idle horizon is a policy constant; a longer pause costs one window rebuild.
- Sustained multi-source shell playback, CPU/frame-drop measurement and stress under
  complex timelines remain for the Preview/decoder qualification workstream
  (roadmap Priority 5).
- `gstreamer_provider.rs` remains far beyond the 400-line limit (pre-existing,
  grandfathered); no unrelated extraction was performed.
