# Track B — Delivery Timestamp Correlation: Instrumentation Proposal

Status: IMPLEMENTED (Build 9.10) per owner authorization 2026-12-11. Run41 verification: fetched-age p50 ~1.3 s, ack RTT p50 700 ms, inflight pinned at soft cap.
Reference binary: Build 9.9 (unchanged). IPC contract and acknowledgement
behaviour stay identical under this proposal.

## Problem

Run36 established: JS parse ~0.05 ms mean, upload enqueue p50 2.0 ms,
receive interval p50 83.3 ms. Dispatch-to-JS latency is unmeasured because
the ORPV v2 header carries media timestamps only, and Rust in-flight
state (frame_stream.rs inflight deque) exposes no gauge.

## Clock domains

- Rust: monotonic Instant since process start (microseconds).
- JS: performance.now() microseconds since page origin.
- These domains differ by an unknown offset and origin.

Calibration design (diagnostic command, no wire change):
1. JS records t0 = performance.now().
2. JS invokes `octavius_clock_probe` (new diagnostic command).
3. Rust replies with its monotonic microseconds r1 at handler entry.
4. JS records t1 = performance.now() on reply receipt.
5. Offset estimate = r1 - (t0 + t1) / 2. Uncertainty bound = (t1 - t0) / 2.
6. Repeat 20 times at idle; publish median offset + max uncertainty.
7. Any cross-process latency is reported as value ± uncertainty bound.
8. If median uncertainty exceeds 5 ms, cross-process numbers are reported
   as bounds only, never as point latency claims.

## Instrumentation (all diagnostic-only, no behaviour change)

Rust side (frame_stream.rs):
- Inflight entry gains sent_at (Instant at channel.send return).
- note_ack computes age per ack kind: fetched-ack age (dispatch proxy:
  send → JS receipt callback start) and upload-ack age (send → upload
  completion signal). Both ack paths already converge on note_ack;
  fetched-ack handler (preview_stream.rs) marks the kind.
- Gauges into octavius_perf_snapshot via existing percentile infra:
  frame.inflight_bytes, frame.inflight_count (instantaneous),
  frame.ack_fetched_age.{p50,p95,max}_us,
  frame.ack_upload_age.{p50,p95,max}_us.
- Ring caps reuse the existing 120-slot percentile pattern.

JS side (presentation-trace.ts, diagnostics module only):
- Sample gains ack_rtt_us: performance.now() delta around the existing
  upload-ack invoke promise (already fire-and-forget; timing adds no call).
- Sample already carries sequence + receive_us (unchanged).

Wire format: UNCHANGED. ORPV v2 header untouched. No new JS→Rust calls
except the one-way diagnostic clock probe command.

## Focused test plan

Rust unit tests (frame_stream::tests):
1. ack age recorded on fetched ack, separated from upload ack.
2. Duplicate/late ack does not double-count or underflow ages.
3. Inflight gauges track admit/ack/retract exactly (bytes + count).
4. Percentile ring matches hand-computed p50/p95 on scripted samples.
5. Forgiveness path (500 ms / cumulative budget) unchanged: aged entries
   forgiven without age samples entering upload-age stats.
6. Detach/reattach resets age stats with the inflight reset.

JS tests (presentation-trace):
7. ack_rtt_us captured on ack settle; zero when trace disabled.
8. Existing parse/enqueue fields unchanged by the addition.

Clock probe:
9. Probe handler returns monotonic microseconds; offset estimator unit
   test with scripted t0/t1/r1 triples (pure function).

## Verification (runtime, after approval)

1. cargo test focused: frame_stream + presentation trace suites.
2. Repeat run36 harness unchanged (Build rebuilt with instrumentation,
   same media/config): report fetched-age + upload-age distributions,
   inflight bytes series, receive intervals from JS trace.
3. Acceptance: first limiting stage named with numbers — dispatch proxy
   (fetched age) vs JS-local work (parse/upload/ack RTT) vs in-flight
   admission waits (backpressured counter deltas per poll).
4. Regression gate: frame_stream 9/9 existing tests stay green;
   soft/hard caps and forgive budget byte-identical behaviour.

## Risks

- Ack-age stats on the delivery thread: lock hold stays O(1) (ring push).
- Clock probe adds one invoke per calibration burst (diagnostic only).
- Percentile rings are fixed-capacity; memory cost bounded (~120 slots).

## Explicit non-goals

- No IPC redesign. No ack removal. No wire-format change.
- No queue-limit or memory-budget change. No governor change.
