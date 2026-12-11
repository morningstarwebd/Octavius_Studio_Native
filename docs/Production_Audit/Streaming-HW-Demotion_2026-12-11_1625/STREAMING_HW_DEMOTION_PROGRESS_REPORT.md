# Streaming HW-Decoder Failure & Demotion (H.264/HEVC) — Investigation Report

| Field | Value |
|---|---|
| Scope | Follow-up to F-12: does streaming retain a failing HW policy indefinitely for H.264/HEVC, and where should demotion live? |
| Date | 2026-12-11 |
| Report created | 2026-12-11 16:25:51 +05:30 (IST) |
| Status | **Investigation complete · Structural defect confirmed by construction · Not reproducible on target HW for H.264/HEVC (executed probes pass) · No implementation made (not authorized yet)** |
| Next step | Awaiting authorization for the demotion implementation sketched in §5. No other task started. |

## 1. Question and verdict

F-12 removed AV1 from HW selection because the streaming path never demotes
a failing HW policy. This investigation asked whether the same structural
weakness is a real, reproducible defect for H.264/HEVC, and where a safe
demotion boundary sits.

**Verdict:** the structural defect is real in code (immutable per-provider
policy, respawn-to-cap with no software demotion — §2), but it is **not
reproducible on this target machine for H.264/HEVC**: every
policy-selected HW combination decodes successfully here (executed
probes, §4). It is a latent mismatch-class defect (device/driver/profile
combinations the static table plus build advertisement cannot foresee),
of which AV1 was the first executed instance. No implementation was made:
per the tasking, implementation requires this investigation to first
establish failure + ownership — §5 records that boundary for a future
authorized change.

## 2. Current respawn/policy mechanics (traced)

```text
provider open: decode_policy = decode_policy_for(info)     streaming/provider.rs:60
  (explicit env override + ffmpeg -hwaccels + codec table + ≥720p + 8-bit; types.rs:499)
policy field: plain SourceDecodePolicy, "chosen ONCE… every respawn reuses it"
                                                       streaming/types.rs:272-276
spawn_stream(&self) reads policy.hwaccel                 streaming/process.rs:117
  Some(backend) → -hwaccel <backend>   None → -threads <policy.threads>
child death: reader EOF/error → shared.dead = true       streaming/process.rs:402
stall detect (ensure fast path, replace_dead=primer):
  pushed==0 && elapsed ≥ 2500ms × 2^min(stalls,2) → "startup-stall"   windows.rs:189-195
  pushed>0  && idle ≥ 2000ms                     → "runtime-stall"    windows.rs:197-206
  consecutive ≥ MAX_CONSECUTIVE_STALL_RESPAWNS (3) → detect returns None (:185)
on detected stall: consecutive++ (pushed==0 only), warn count, slow-path respawn (:534-553, :696)
on any successful pushed>0 serve: consecutive reset to 0                (:529-531)
```

Consequences, by construction:

- A backend that **refuses init** (child exits, `pushed==0`, `dead`)
  cycles: spawn → startup-stall (after 2.5–10 s budget) → respawn …
  After 3 counted respawns detection stops counting, but the slow path
  still spawns a fresh HW child on every uncovered ensure — churn
  forever, zero frames, **never software**.
- A backend that is merely **slow to start** (live child, `pushed==0`)
  is indistinguishable in the current counters from refusal until the
  budget expires; backoff (×4 max) is the only mitigation.
- No code path reassigns `decode_policy` after construction (grep:
  single assignment at `provider.rs:60`; `spawn_stream` only reads).
- Contrast single-frame `VideoProvider`: per-call `hw_failed` falls back
  to software on the next ladder rung (`video_provider.rs:517-585`) —
  correct pixels, but the memo is call-local, so a failing combo retries
  a doomed HW spawn on *every* request (except it never wedges).

## 3. Why H.264/HEVC cannot reproduce it here

Policy-selected combos are narrow: codec ∈ {h264, hevc} (post-F-12),
8-bit (pixel-format derived), long edge ≥720, backend advertised by the
FFmpeg build, explicit operator opt-in. Executed probes on the target
(GTX 1650 / Intel UHD, FFmpeg 8.1.2; generated 1280×720p10 8-bit clips):

| Source | cuda | d3d11va | qsv |
|---|---|---|---|
| H.264 720p8 | exit 0 | exit 0 | exit 0 |
| HEVC 720p8 | exit 0 | exit 0 | exit 0 |

(Software also exit 0 in F-12 for AV1; AV1 HW refusals recorded there.)
Remaining mismatch space is therefore off-target by definition: different
GPU/driver (VM without GPU passthrough, driver regression), or profiles
the table cannot see (e.g. HEVC 4:4:4 8-bit passes the bit-depth gate
while NVDEC rejects the chroma format; H.264 SVC). Those are real-world
plausible but **not present on this machine** — claiming a reproduced
H.264/HEVC failure here would be false.

## 4. Ownership analysis (for a future authorized implementation)

- **Owner: the provider, not the window.** Policy is per-source
  (codec/profile/geometry fixed at open); every consumer window of that
  provider would fail HW init identically. Per-window demotion would
  multiply doomed spawns (one flag per window) and let windows diverge
  on the same source. Provider-scoped demotion matches the existing
  ownership of `decode_policy` (`streaming/types.rs:276`).
- **Trigger must key on death, not slowness:** demote only after repeated
  *startup deaths* (`dead && pushed==0` within startup budget, i.e. the
  child exited) reaching the existing stall cap — never on a live-but-slow
  child's elapsed-time stall, which backoff already handles. A transient
  GPU reset could demote for the provider's lifetime; acceptable because
  (a) software decode is correct, (b) HW here is opt-in only, and
  (c) HW-over-RGBA-stdout was measured slower end-to-end (F-12 §2).
- **Shape (sketch, not implemented):** wrap the HW selection in interior
  mutability (`Mutex<SourceDecodePolicy>` or an `AtomicBool` demoted flag
  consulted in `spawn_stream`), flip under the existing `ensure_lock`
  serialization at stall-cap detection in `ensure_live_shared`, log +
  counter at demotion. `spawn_stream` is called with the state lock
  dropped (`windows.rs:696`), so a brief policy lock there introduces no
  lock-order inversion with `state`. Successful `pushed>0` resets the
  consecutive counter as today (`:529`) — demotion, once latched, should
  not un-latch within the provider lifetime.
- **Opt-in preservation:** working combos never demote (no startup
  deaths); explicit override semantics unchanged; env `none/cpu` still
  wins at open. Only repeatedly-refused HW selections change, from
  "never any frames" to "software frames".
- **Single-frame sibling:** a persistent `hw_failed` memo on
  `VideoProvider` would stop per-request retry waste under the same
  mismatch — same ownership logic, separate small change; out of this
  investigation's streaming scope, noted for the implementer.

## 5. Tests and execution status

| # | Attempt | Result |
|---|---|---|
| 1 | Trace streaming policy/respawn/stall/cap mechanics + single-frame contrast | Complete (§2) |
| 2 | Executed HW decode probes H.264/HEVC × cuda/d3d11va/qsv (generated 720p8 fixtures) | **6/6 exit 0** — defect not reproducible on target for these codecs |
| 3 | `cargo test -p ner-decoder --lib detect_stream_stall` | **Compiled only** — binary cached/current, execution blocked `STATUS_DLL_NOT_FOUND (0xc0000135)` (known GStreamer blocker; not retried). Existing stall-distinction test (`streaming/tests.rs:601`) covers startup/runtime/backoff-cap classification at compile level |
| 4 | Implementation | **None** — not authorized until this investigation's failure+ownership record (§§2–4) is accepted |

## 6. Residual risks

- Latent streaming wedge remains for any future HW mismatch (other
  codecs now gated out for AV1 only): source unavailable under opt-in
  despite working software decode, until demotion is implemented.
- Slow-start vs refused-start discrimination is budget-based today;
  a demotion keyed on elapsed stall alone (without the death check in
  §4) could demote legitimately slow 4K cold starts — design must keep
  the `dead && pushed==0` condition.
- GStreamer decodebin path still has no AV1/HW demotion beyond the
  H.264 crash-marker list; runtime absent here (F-12 residual, unchanged).
- No live Octavius preview run under explicit HW opt-in performed.

## 7. Qualification status

| Label | Status |
|---|---|
| Source-fixed | **No** — investigation only, per tasking; no code changed |
| Unit-tested | **Compiled-only** (existing stall tests; execution blocked). HW capability probes **executed** via FFmpeg |
| Runtime-qualified | **No** |
| Release-qualified | **No** |

**Stopping here. Demotion implementation awaits explicit authorization.**
