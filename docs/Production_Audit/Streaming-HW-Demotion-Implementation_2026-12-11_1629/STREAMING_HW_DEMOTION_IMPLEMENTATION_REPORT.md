# Streaming HW→SW Demotion — Implementation Report

| Field | Value |
|---|---|
| Scope | Authorized follow-up to the streaming HW-demotion investigation: provider-scoped, death-keyed, cap-gated, lifetime-latched demotion only |
| Date | 2026-12-11 |
| Report created | 2026-12-11 16:29:16 +05:30 (IST) |
| Status | **Source-fixed · Unit-tested compiled-only · Not runtime-qualified** |
| Next step | Awaiting review. No further task started. |

## Authorization conditions → implementation mapping

| Condition | Implementation |
|---|---|
| 1. Latched for provider lifetime | `hw_demoted: AtomicBool` set via `swap(true)` once; never cleared; `hw_demotions` counts the single firing |
| 2. Only after existing startup-stall classification reaches its cap | Trigger evaluated at the existing stall-count site (`ensure_live_shared` fast path) with `consecutive_stalls >= MAX_CONSECUTIVE_STALL_RESPAWNS` (3) — the same counter/backoff the stall respawn already uses |
| 3. Live-but-slow child never demoted on elapsed time | Predicate additionally requires `child_dead == true` (reader EOF/exit) **and** `pushed == 0`. A live child that is merely slow satisfies neither death nor (after producing) `pushed==0`; elapsed budgets alone can never latch |
| 4. Opt-in semantics unchanged until actual startup failure | `effective_hwaccel(policy, demoted)`: undemoted spawns pass the policy's explicit HW selection through verbatim; only the latch overrides |

Ownership: **provider-scoped** (the policy owner), not per-window — all
consumer windows of one source share codec/backend and would refuse
identically. Single-frame `VideoProvider` untouched (out of scope).
No codec-table, GStreamer, governor, clock, or F-03/F-10/F-11 changes.

## Mechanism

```text
spawn_stream: backend = effective_hwaccel(&policy, hw_demoted)   process.rs (spawn)
ensure_live_shared fast path, on detected stall (existing counting):
    pushed==0 → consecutive++  else reset 0                        windows.rs
    maybe_demote_hw(pushed, child_dead, next_consecutive):
        should_demote_hw(policy.hwaccel, pushed, child_dead, stalls≥3)
          && hw_demoted.swap(true)==false
        → hw_demotions++, warn log "video.hw-demoted"
    (same ensure call then respawns — already software)
```

The demotion takes effect in the very respawn that follows the
cap-reaching detection: no extra failed spawn is spent after latching.
Transient success (`pushed>0` serve) still resets the consecutive counter
as before; once latched, the provider spawns software for its lifetime.

## Files changed (+160/−4, all in `rust/export/crates/decoder/src/streaming/`)

| File | Change |
|---|---|
| `types.rs` (+38) | `hw_demoted`/`hw_demotions` fields; pure `should_demote_hw` predicate + `effective_hwaccel` selector beside the stall-cap constant |
| `windows.rs` (+39/−4) | `maybe_demote_hw` latch method; `detected_stall` now also captures child `dead`; latch evaluated at the existing count site |
| `process.rs` (+8/−4) | Spawn consults `effective_hwaccel(&policy, hw_demoted)`; policy comment updated for the sole demotion exception |
| `provider.rs` (+13) | Field init at the single construction site; `hw_demoted()`/`hw_demotions()` diagnostic accessors |
| `tests.rs` (+66) | Both struct-literal constructors updated; 3 new tests (below) |

## Tests

New deterministic tests (`streaming/tests.rs`):

| Test | Pins |
|---|---|
| `hw_demotion_requires_repeated_startup_death_at_cap` | Predicate matrix: at/above cap + dead + pushed0 → demote; below cap → no; live slow child (`dead=false`, stalls=99) → **never**; pushed>0 → no; software policy → no |
| `hw_demotion_latches_once_for_provider_lifetime` | Latch fires exactly once on a real provider instance (below-cap/dead, slow-alive, pushed-frames all refuse; qualifying call latches; repeat calls don't recount) |
| `effective_hwaccel_prefers_latch_over_policy` | Undemoted HW opt-in passes through (`Some("d3d11va")`); demoted → `None`; software policy stays `None` |

Execution status: `cargo check -p ner-decoder --tests` **clean** (22
pre-existing warnings, unchanged count). `cargo test -p ner-decoder --lib hw_demotion`
**compiled only** — test binary built, execution blocked
`STATUS_DLL_NOT_FOUND (0xc0000135)` (known GStreamer DLL blocker; not
retried, environment not repaired). Successful-HW-startup preservation is
pinned by the predicate/effective-selection tests (compile-level) and by
construction: demotion requires child death, so a child that produces
frames can never latch. No live demotion run was performed (no failing
HW combo exists on this machine for H.264/HEVC — see investigation §3;
AV1 route closed by F-12).

## Residual risks

- Demotion latency is inherited from the existing classification: after
  cap-reaching detection (startup budgets 2.5 s ×2⁰/×2¹/×2² backoff), i.e.
  seconds of failed spawns before software — bounded, never infinite.
- A transient GPU/driver failure (TDR, device reset) repeated 3× within
  a provider's life latches software until provider reopen. Accepted:
  software is correct; HW is opt-in performance only, measured slower
  over the RGBA transport.
- Single-frame `VideoProvider` still retries a failing HW attempt per
  request (call-local `hw_failed`) — correctness-safe, latency waste
  only; explicitly out of this task's scope.
- GStreamer decodebin path unchanged and unverifiable here (DLLs absent).
- `hw_demotions` has no UI/perf-counter surface yet (log + accessor only).

## Qualification status

| Label | Status |
|---|---|
| Source-fixed | **Yes** — provider-scoped latched demotion, death-keyed at existing cap |
| Unit-tested | **Compiled-only** (DLL blocker); logic pinned by 3 deterministic tests at compile level |
| Runtime-qualified | **No** — no live demotion observed (no failing HW combo on target) |
| Release-qualified | **No** |

**Stopping here. No further task started, pending review.**
