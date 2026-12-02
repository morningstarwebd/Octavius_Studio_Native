# Octavius Studio Native — Production Playback Fix Plan (Revised)

**Status:** Plan only. No code has been changed. This document replaces the unrevised plan that claimed
the deadline age should switch from publish time to decode time, and that a raw "latest frame" bypass
could be published directly to the ring. Those changes are rejected below with source evidence.

**Scope:** main repository only — `apps/desktop/src-tauri`, `rust/export/crates/decoder`,
`rust/engine/crates/octavius-playback`. `Playback_EXP` is a read-only control experiment and is gitignored.

**Governing rules:** correctness before convenience · never trade correctness for speed · measure before
claiming improvement · bounded memory · no silent frame-timing or generation-fencing changes.

---

## 1. What the unrevised plan got wrong

| Claim in unrevised plan | Source evidence | Verdict |
|---|---|---|
| "`received_at` makes frames look too old; switch age to decode time" | `delivery.rs:236-240` says publication age = ring publish → presentation, *"independent of request-to-completion latency"*. Worked example: decode t=0, composite/readback to t=35 ms, publish t=36 ms, deliver t=37 ms → current age **1 ms** (Present). Decode-time age would be **37 ms** → beyond 16.6 ms deadline → Drop/Hold (`deadline.rs:79-97`). | **Rejected — inverted.** This change would create the stutter. |
| "Publish a latest decoded frame directly on underrun / fast path" | `take_for` (`gstreamer_provider.rs:225-279`) selects newest frame **at or before requested source time** with consumer/window/segment epoch validation. `clip_eval.rs:203-347` applies transform, crop, masks; `source_time.rs:52-155` applies trim/speed/reverse. A raw RGBA slot bypasses all of these. | **Rejected — breaks frame ordering and scene correctness.** |
| "File parity: remove project-scope refusal" | `slots.rs:186-217` already routes every non-Image class to GStreamer (`_ => open_gstreamer`). The real gate is `resolution.rs:190-314` project-scoped resolution, which prevents opening a clip from another project. | **Rejected — data-integrity violation.** Improve diagnostics instead. |
| `FrameTimings` in `preview_pipeline/timing.rs` used from `gstreamer_provider.rs` | `preview_pipeline` is in the shell crate `apps/desktop/src-tauri`; the decoder crate `rust/export/crates/decoder` cannot depend on it. Both already depend on `ner-protocol` (`gstreamer_provider.rs:36`, `streaming/process.rs:83`). | **Rejected — dependency direction reversed.** Shared type belongs in `ner_protocol::perf`. |
| `now_us()` via `SystemTime::now()` | Ring uses `std::time::Instant` (`ring.rs:90-92,106`); `SystemTime` is non-monotonic and can jump. | **Rejected — use `Instant`.** |
| `PresentationDecision` field inside `FrameDescriptor` | `PresentationDecision` lives in `monitor_presentation`; `preview_pipeline/ring.rs` has no such dependency. | **Rejected — keep the decision in delivery-side telemetry.** |
| `dashmap`, `arc-swap` dependencies | Neither is in `desktop/src-tauri/Cargo.toml`. | **Rejected — new deps must be justified and are unnecessary.** |
| `tokio::time::sleep` in `warmer_and_rebuilder.rs` / `playback_clock.rs` | Both use `std::thread::sleep` (`warmer_and_rebuilder.rs:115,128`; `playback_clock.rs:157,182`). | **Rejected — does not compile.** |
| "`decodebin3`" | Code builds `decodebin` (`gstreamer_provider.rs:87,411`). | **Corrected.** |
| Underrun = "missed compositor budget" | `render.rs:886-924,995-1037` handle decode underruns (no frame available), not compositor overruns. | **Corrected.** |

## 2. Confirmed failure modes (evidence chain)

```
GStreamer decode thread
  appsink sync=false  ← gstreamer_provider.rs:402 (AudioSession is master clock)
  → VideoFrame pts_ms via gst_segment_to_stream_time  ← gstreamer_provider.rs:645-662
  → WindowQueue bounded push / take_for              ← gstreamer_provider.rs:163-279
        ↓
render worker
  desired frame index from 8 ms clock                ← playback_clock.rs:157,319
  render_frame_fast (simple) / render_frame_cancellable ← render.rs:717-773,808-819
  GPU composite + CPU readback (one per frame)        ← render.rs:82-88
  RenderedFrame { received_at = now }                 ← ring.rs:495-511
        ↓
delivery worker
  age = received_at.elapsed()                         ← delivery.rs:240
  decision = Present / PresentLate / Drop / Hold      ← deadline.rs:25-98
  withheld frames retain previous image               ← delivery.rs:264-288
        ↓
frame_stream
  ORPV header + full RGBA copy + channel.send         ← frame_stream.rs:209-241
        ↓
WebGPU canvas (cheap blit; no reordering)             ← webgpu-preview-canvas.tsx:272-291
```

**F1 — The age origin is correct but unmeasured.** `received_at` is stamped at ring publish, which is
the point at which the frame becomes presentable; the deadline is a *presentation* deadline, not an
end-to-end latency budget. The real question is which branch of `decide` drops frames and why — that
requires measurement, not a timestamp substitution.

**F2 — Every frame pays for compositing.** `render.rs:808-819` runs scene evaluation; `render.rs:82-88`
does a GPU→CPU readback per frame for the WebView canvas. A `render_frame_fast` path already exists
(`render.rs:93,717-773`) but still goes through the composed raster.

**F3 — Three clock domains.** `sync=false` (`gstreamer_provider.rs:402`), AudioSession master clock,
8 ms playback clock (`playback_clock.rs:157`), WebView rAF. Drift is reconciled in software
(`playback_clock.rs:237-281`, `deadline.rs:81`). A/V sync cannot be fixed by changing one field.

**F4 — Underrun holds the picture.** `render.rs:886-924,995-1037` skip ring publication when no frame
is available from the provider; the monitor keeps its last image while audio advances.

**F5 — WebGPU blit is not the primary bottleneck.** `preview-blit-renderers.ts:294-309` does one
`writeTexture`, one small uniform write, one 3-vertex draw per frame. The cost is upstream: GPU→CPU
readback (`render.rs:82-88`), full-frame copy + IPC (`frame_stream.rs:209-241`), and the deadline gate.
The native surface path (`render.rs:88`) already skips readback and IPC when enabled.

---

## 3. Revised phases

### Phase 0 — Instrumentation only (no behavior change)

**Scope:** `rust/export/crates/protocol` (shared types), `rust/export/crates/decoder` (stamps),
`apps/desktop/src-tauri/src/preview_loop/perf.rs` (accumulator),
`apps/desktop/src-tauri/src/commands/system.rs` (snapshot exposure).

Add a shared timing type in `ner_protocol::perf` — both decoder and shell already depend on it:

```rust
// rust/export/crates/protocol/src/perf.rs — additive, no behavior change
#[derive(Debug, Clone, Copy, Default)]
pub struct FrameTimings {
    pub decode_complete_at: Option<std::time::Instant>,
    pub eval_start_at: Option<std::time::Instant>,
    pub readback_complete_at: Option<std::time::Instant>,
    pub ring_publish_at: Option<std::time::Instant>,
    pub delivery_take_at: Option<std::time::Instant>,
    pub ipc_send_at: Option<std::time::Instant>,
}
```

Thread it through without changing any decision:

- `ner_decoder::VideoFrame` (`decoder/src/types.rs:10`) gains `timings: FrameTimings` (defaulted).
- GStreamer reader stamps `decode_complete_at` after `queue.push` (`gstreamer_provider.rs:723-725`).
- `preview_loop/render.rs:808-819` stamps `eval_start_at`; after readback (`:82-88`) stamps
  `readback_complete_at`.
- `ring.rs:495-511` stamps `ring_publish_at` on `FrameDescriptor` (a new optional field; `Instant`
  is already used there at `:106`).
- `delivery.rs:136` stamps `delivery_take_at`; after `decide` records the **decision text** in the
  delivery-side perf accumulator (`monitor_presentation` enum is not imported into `ring.rs`).
- `frame_stream.rs:241` stamps `ipc_send_at`.

Extend `PerfCounters` (`preview_loop/perf.rs:21-42`) with a bounded 120-entry `VecDeque` of completed
`FrameTimings` and a `FrameLatencyStats` snapshot: `composite_p50/p95`, `ring_wait_p50/p95`,
`gate_p50/p95`, `ipc_p50/p95`, `presented`, `dropped`, `held`, and a decision histogram (`Present`,
`PresentLate`, `Drop`, `HoldPrevious`, `ReportFailure`). Expose it through
`octavius_preview_perf_snapshot` (`commands/system.rs:166-178`).

**Acceptance:** snapshot returns `frame_latency_stats`; no frame is dropped, held or reordered
differently. Verify with `cargo check` on the affected crates and a short comparison of decision
counters before/after instrumentation.

### Phase 1 — Baseline measurement (no code changes)

Same 400 MB 60 fps MP4, 30 s capture, `octavius_preview_perf_snapshot` polled at 1 Hz. Record:
composite p50/p95/p99, ring wait, gate time, IPC copy time, decision histogram, presented/dropped/held,
A/V drift max. **No optimization starts until these numbers exist.** Expected (to be confirmed):
composite+readback dominating; `!matches_expected` or age-beyond-grace as the drop branch.

### Phase 2 — Fix the branch the data implicates (not the timestamp origin)

Do **not** change `age_us` in `delivery.rs:240`. Based on Phase 1's decision histogram:

- If `!matches_expected` dominates (`deadline.rs:60-65`): fix the composition identity construction in
  `live_composition` (`delivery.rs:5-32`) or the expected-structure stamping in `state/render.rs:379-390`.
- If `expected.is_none()` dominates (`:68-70`): fix expected-structure publication on play/resume.
- If age-beyond-grace dominates (`:79-97`): reduce the upstream cost (Phase 3) or, with measured
  justification only, adjust `frame_deadline_us`/`grace_us` at `delivery.rs:257-258` — never the age origin.

**Acceptance:** re-run Phase 1; the implicated branch's counter falls and presented count rises.

### Phase 3 — Reduce per-frame cost without bypassing correctness

Extend the **existing** fast path (`render.rs:93,717-773`, `FastPathCache` in
`preview_pipeline/render.rs:228-266`): make its compiled plan cover more simple-video cases while
still calling `try_get_frame_for` with `media.local_time_ms` (`renderer/timeline/clips.rs:80-118`) so
trim, speed, epoch and PTS ordering remain authoritative.

For single-video scenes, the readback (`render.rs:82-88`) and IPC copy (`frame_stream.rs:209-241`)
can be eliminated by enabling the existing native surface path (`render.rs:88`,
`preview_surface/`), which is already implemented and off by default. Validate it as an A/B with
Phase 1 counters; do not default it on without that evidence.

**Acceptance:** composite p50/p95 falls in Phase 1 metrics; scene tests with transforms, crop, masks,
speed and reverse still produce identical pixels to the full path.

### Phase 4 — Underrun behavior (corrected)

The underrun blocks (`render.rs:886-924,995-1037`) fire when the provider has **no frame**, not when the
compositor is slow. Do not publish raw frames there. Instead use Phase 1's `decode_complete_at` and
`take_for` miss reasons (`gstreamer_provider.rs:261-268`) to determine whether the decoder window is
starved. If it is, tune the window/lead policy (`settings.rs:229-269`, `render.rs:410-428`) with
measured values; keep the "hold previous image" behavior as the correct no-frame fallback.

### Phase 5 — File acceptance diagnostics (corrected)

Keep `resolution.rs:190-314` project-scoped resolution intact. Add a typed diagnostic event for each
refusal (`AssetNotFoundInProject`, `GStreamerUnavailable`) that surfaces the real reason in
`octavius_preview_diagnostics` / the UI banner. Every non-Image class already reaches GStreamer
(`slots.rs:186-217`); no allowlist change is needed. Formats requiring vendor SDKs (BRAW, R3D,
ARRIRAW, CinemaDNG) report `RequiresExternalSdk` explicitly and never decode silently wrong.

### Phase 6 — Latency policy tuning (measured only)

Candidates, with current values, tuned only from Phase 1 data:

| Constant | File:line | Current | Tune only if data shows |
|---|---|---|---|
| `PREROLL_MAX_WAIT` | `state/core.rs:25` | 500 ms | preroll consistently < 80 ms |
| Rebuild settle | `warmer_and_rebuilder.rs:115` | 40 ms | seeks complete < 10 ms and rebuild collisions are rare |
| Clock tick | `playback_clock.rs:157` | 8 ms | desired-frame staleness measurable |
| EMA weights | `render.rs:1064-1069` | 0.875/0.125 | slow convergence after source switch is measured |

Use `std::thread::sleep` in those std threads — not `tokio::time::sleep`.

### Phase 7 — Verification

| Test | Pass criterion |
|---|---|
| 30 / 60 fps MP4, single clip, 10 s | dropped < 2%, p50 gate age < 16 ms |
| Paused scrub (20 seeks / 2 s) | each seek shows new frame < 100 ms |
| Source switch A→B→A | no stale frame, no crash |
| Single video + LUT; two-clip transition | full eval path engaged, no regression |
| 4K H.264 single clip | fast path or native surface engaged, dropped < 5% |
| 10-minute soak at 60 fps | memory ±5%, A/V drift < 50 ms |
| History/VCS preview | `live_transport_during_preview` fail-closed intact |
| Unknown format / SDK-required format | typed diagnostic, no silent skip |
| Save/reopen in fresh process | all clips resolve, playback starts |

Each test reports p50/p95/p99 from `octavius_preview_perf_snapshot`, decision histogram, peak memory
and max A/V drift. Report status per item as: `Implemented · Unit-tested · Contract-tested ·
Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented`.

---

## 4. Large and raw media (separate milestone, not this fix)

- 4K H.264/H.265: hardware decode via `decodebin`; fast path removes readback/IPC only when the native
  surface is validated. Otherwise IPC still carries 8.3 MB/frame at 1080p delivery — measure before
  redesigning.
- BRAW / R3D / ARRIRAW / CinemaDNG: require vendor SDKs. Phase 5 reports `RequiresExternalSdk`.
  Integrating those SDKs is a separate engineering track.

## 5. Acceptance for this document

No performance improvement is claimed. This plan is **not started** until Phase 0 and Phase 1 are
authorized. Phases 2–6 are conditional on Phase 1 data and must not be applied from this document
alone.
