# Preview Playback Performance — Phase Status & Determination

**Status:** Determination and evidence synthesis. **No new performance optimization is applied in this
session and no performance improvement is claimed by it.** This document maps the governing plan's
Phases 0–6 to the evidence that already exists in this tree (much of it from prior workstreams) and
states, for each phase, whether it is done, measured, or correctly blocked.

**Phase 3 determination (2026-12-01): `KEEP OPT-IN`.** A fresh discrete-GPU repeat did not reproduce
the 2026-11-21 throughput win, and the sustained re-run shows native at baseline parity (the apparent
1.33 FPS collapse was an instrumentation artifact). The lost-wakeup defect and the two residual playback
defects it exposed are fixed, and the three MEDIUM advisories from the follow-up audits are closed
(§12.3); default-on still waits on the re-validated E2E matrix and a controlled re-measurement. See §5A
and [`PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md`](PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md).
The 14 correctness fixes remain frozen and are not reopened.

**Baseline:** branch `gstreamer`, HEAD `793cd42e4`. All changes uncommitted.

**Evidence states:** Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested ·
Independently audited · Deferred · Not implemented.

---

## 1. Evidence that already exists (do not re-derive it)

This folder already holds measured reports from earlier preview workstreams. They must be read before
asserting any bottleneck; two of them directly contradict a naive reading of the raw counters.

| Report | What it measured |
|---|---|
| [`PERFORMANCE_BASELINE_MEASURED_REPORT.md`](PERFORMANCE_BASELINE_MEASURED_REPORT.md) | Headless **release** stage costs; the diagnosis-instrumentation false lead; 4K dev-shell runtime (paused fetch 1.6–4.2 s, restart churn 2→9, held underruns). |
| [`NATIVE_PREVIEW_SURFACE_AB_REPORT.md`](NATIVE_PREVIEW_SURFACE_AB_REPORT.md) | Controlled **live A/B** of the native Win32/WGPU surface vs the WebView canvas: +38% FPS, −41% frame latency; the flag stayed **off by default**. |
| [`PREVIEW_4K_HEADLESS_AB_REPORT.md`](PREVIEW_4K_HEADLESS_AB_REPORT.md) | Headless A/B of the live-hit memo-clone removal and Arc tap snapshot (peek 986→535 µs; tap snapshot 140→0 µs). |
| [`PREVIEW_PHASE3_GPU_RESIDENT_REPORT.md`](PREVIEW_PHASE3_GPU_RESIDENT_REPORT.md) | Why zero-copy GPU→WebView sharing is **not** available under the single-canvas contract (no claim made). |

**Correction that matters.** A raw `frame.composite.p50_us ≈ 89,000` reading is **not** the real
composite cost. `PERFORMANCE_BASELINE_MEASURED_REPORT.md` §4.2 measured the pre-existing
section-diagnosis instrumentation at ~18,000 µs/frame and the **un-instrumented composite truth at
~4.2 ms p50** (release headless). The 89 ms figure is diagnosis-on, debug-profile inflation. Any
statement that "composite is 89 ms" is a false lead and is not repeated here.

---

## 2. Phase 0 — Instrumentation — Implemented · Unit-tested · Contract-tested

`FrameTimings` in `rust/export/crates/protocol/src/perf.rs`; the bounded shell accumulator in
`preview_loop/perf.rs`; exposure through `commands/preview.rs` (`frame_latency_stats`) and
`commands/system.rs` (flat `frame.*`). Instrumentation overhead was accepted at +0.12% render p50 /
+1.32% frame total (`PERFORMANCE_BASELINE_MEASURED_REPORT.md` §4.5). This is the machinery the live
counters below come from. Source is the prior workstream's; this session does not re-claim it.

---

## 3. Phase 1 — Baseline — measured, in three regimes

There is **no single bottleneck**; the limiter depends on the source and profile.

| Regime | Evidence | Limiter |
|---|---|---|
| **Decodable 320×240, live GUI (debug)** | `NATIVE_PREVIEW_SURFACE_AB_REPORT.md` §5 | Frame total 52.9 ms p50 / 102.2 ms p95; **composite** ~17.6 ms p50 before native surface, ~15.2 ms after; decode ~3.4 ms |
| **Decodable 320×240, headless release** | `PERFORMANCE_BASELINE_MEASURED_REPORT.md` §4.2 | render scene ~22.1 ms p50 (raster dominates); **composite truth ~4.2 ms**; fetch ~66 µs p50 but cold spawn spikes ~500 ms |
| **4K / heavy AV1, running app** | measured report §8b + this session's run2 verifier | paused/still fetch **1.6–4.2 s**; restart churn 2→9 in ~10 s; repeated held-underrun; the 429 MB **AV1 1080p60** timeline asset is **decode-bound** (`restarts=19 pushed=433 consumed=4 dropped_stale=400`, `last_prod_pts` ≈ 1.5 s behind target) |

In every live capture the deadline gate itself is **not** the limiter: the decision histogram is
`Present` only, with `dropped = 0`, `held = 0`, `deadline_misses = 0`, and ring-wait / gate / gate-age
medians in the tens-to-hundreds of microseconds. Frames are produced too slowly; they are not
rejected once produced.

---

## 4. Phase 2 — Fix the branch the data implicates — Determination complete

The plan says: fix the decision branch the Phase 1 histogram implicates, never the age origin.

**Result: no delivery branch is implicated.** With `Present`-only decisions and zero
drop/hold/deadline-miss counters, there is **no `!matches_expected`, no `expected.is_none()`, and no
age-beyond-grace** branch to fix. The cost is upstream (composite/raster in the decodable regime,
decode in the heavy/4K regime). Therefore Phase 2's correct outcome is **no delivery-side change** —
in particular no change to `age_us`, the deadline, or the grace window, which would target a component
that is not the bottleneck.

---

## 5. Phase 3 — Reduce per-frame cost — measured; **KEEP OPT-IN** (2026-12-01 re-run)

> The figures in this section are the **2026-11-21** report's. A **2026-12-01 re-run** on the same
> machine did **not** reproduce the throughput win and reversed the disposition to **KEEP OPT-IN**;
> see §5A. The 11-21 text below is retained as history, not as the current determination.

The plan's Phase 3 target — extend the fast path and A/B the already-implemented native surface — has
**already been executed and measured** by `NATIVE_PREVIEW_SURFACE_AB_REPORT.md` (5 baseline + 5 native
runs, identical binary/machine/media, only `OCTAVIUS_NATIVE_PREVIEW_SURFACE` differing):

| Metric | Baseline p50 | Native p50 | Change |
|---|---:|---:|---:|
| Readback per frame | 6,440 µs | **0** | −100% |
| Frame total | 52.9 ms | 31.3 ms | **−41%** |
| Achieved FPS | 5.61 | 7.77 | **+38%** |
| ORPV bytes over IPC | ~7.1 MB/run | **0** | eliminated |

Costs/regressions: working set **+74 MB** (~+42%), live underruns **5→17** (decoder pressure, not a
presentation regression; dropped frames stayed 0), CPU +1.7%. The remaining limiter after native
surface is **composite (~15 ms p50 debug)** on the integrated Intel UHD GPU.

**Disposition: measured, but not defaulted on.** The report's recommendation (§9) is to keep the flag
off until: (1) the A/B is repeated on a discrete GPU (composite cost is hardware-dependent and now the
limiter), (2) the +74 MB working-set cost is accepted for target hardware, and (3) the overlay
composition limitation (masks/guides/selection withheld while the native HWND is active) is resolved.
Defaulting it on without those would violate *measure before claiming*.

**Superseded disposition (2026-12-01): KEEP OPT-IN — see §5A.** The 11-21 "measured, not defaulted on"
determination was correct in direction but rested on a throughput win that the re-run does not reproduce.

---

## 5A. Phase 3 decision — **KEEP OPT-IN** (2026-12-01 re-run)

> **2026-12-01 correction from the sustained matrix — the "1.33 FPS" collapse is retired.** A
> controlled 30 s sustained matrix (baseline/native × background/foreground/minimized) shows native at
> **parity** with baseline, ~24–27 frames/s, presenting ~99.9–100% of the frames it publishes. The
> "−86% FPS / 1.33 FPS" figure below came from measuring a **stopped transport** with the
> read-and-reset `preview.achieved_fps_milli` gauge; it is an instrumentation artifact, not a native
> regression. See [`PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md`](PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md) §7.4.
> The `KEEP OPT-IN` decision is **unchanged**, but the basis is now correctness plus the unaccepted
> +49 MB working-set cost and the unresolved overlay limitation — **not** a native throughput collapse.
> The frame-count / FPS paragraphs and the "inherits the lost-wakeup defect" rationale in the body below
> are the **superseded framing, retained as history**; the defects they cite are fixed
> ([`PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md`](PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md),
> [`PREVIEW_LOOP_NOOP_DEFECT.md`](PREVIEW_LOOP_NOOP_DEFECT.md)).

A fresh 5 baseline + 5 native A/B was run to satisfy the 11-21 report's §9 condition 1 (discrete-GPU
repeat) and to correct the adapter attribution. Same harness definitions, same workload (clean
320×240 / 2 s / one clip), same 6 s wall window, `OCTAVIUS_PREVIEW_PERF=1` in both conditions; only
`OCTAVIUS_NATIVE_PREVIEW_SURFACE` differed. Runs that hit the intermittent preroll lost wakeup
(`PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md`) were discarded and retried; all 10 runs below reached
`playing=true` and stayed active for the measurement.

**Adapter provenance corrected.** wgpu logged `NVIDIA GeForce GTX 1650 (DiscreteGpu) backend=Vulkan` in
every run. `gpu_usage().adapter_name` reports `Intel(R) UHD Graphics` because it reads the DXGI
**display** adapter (`EnumAdapters1(0)`), not the render adapter. The 11-21 report's "integrated Intel
UHD" attribution is a measurement-attribution error: that A/B already ran on the discrete GTX 1650.
Machine: i5-10300H, 8 logical processors, 7.84 GiB.

| Metric (p50 of 5 runs) | Baseline | Native | Change |
|---|---:|---:|---:|
| Readback per frame | 1,259 µs | **0** | −100% |
| ORPV bytes per run | 22,738,128 | 307,272 | −98.6% |
| Composite | 3,506 µs | 2,790 µs | −20% |
| Frame total | 10,393 µs | 9,066 µs | −13% |
| **Frames published** | **73** | **14** | **−81%** |
| **Frames in report** | **57** | **15** | **−74%** |
| **Achieved FPS** | **9.45** | **1.33** | **−86%** |
| native-presented / stream-sent | 0 / 73 | 14 / 0 | hand-off |
| Live underruns | 0 | 3 | +3 |
| Working set | 284.8 MB | 333.6 MB | +17% (+48.8 MB) |

Per-frame latency and readback improve, but the **native path delivers ~1/4 of the frames** the canvas
path does over the same window. The render worker stayed open for the whole playback span and only
parked after the clip out point, so this is not a "worker never ran" artifact: native produced ~15
frames across the 2 s playback vs ~57 for baseline. The frame-count/FPS direction is the reverse of the
11-21 report.

**Drift vs the 2026-11-21 report (same machine, same counters).**

| Metric | Baseline 11-21 → now | Native 11-21 → now |
|---|---:|---:|
| Achieved FPS p50 | 5.61 → 9.45 | 7.77 → **1.33** |
| Frames published p50 | 32 → 73 | 45 → **14** |
| Frame total p50 | 52.9 ms → 10.4 ms | 31.3 ms → 9.1 ms |
| Composite p50 | 17.6 ms → 3.5 ms | 15.2 ms → 2.8 ms |
| Working set | 175.7 → 284.8 MB | 249.7 → 333.6 MB |

Baseline throughput and per-frame cost improved substantially since 11-21, but native throughput fell
by ~83%. The old "+38% FPS / −41% latency" headline is **not reproducible** on the current build; only
the readback/ORPV elimination and a modest per-frame-latency reduction reproduce.

**Decision: KEEP OPT-IN.** Native presentation is not defaulted on. Against the report's §9 conditions:

1. **Discrete-GPU repeat — done, but the win does not reproduce.** Throughput is at **parity** with
   baseline (the earlier "−86% FPS" reversal is retracted per the correction note above; the 11-21
   "+38%" win still does not reproduce). The condition is not met in the sense required (a repeatable
   improvement).
2. **+74 MB working-set cost accepted — not accepted.** The re-run still costs ~+49 MB and adds live
   underruns (0→3).
3. **Overlay composition limitation resolved — not addressed.**

In addition, defaulting the native path on would inherit the intermittent preroll lost-wakeup defect
(≈35% of attempts in this session, present in **both** conditions). That alone disqualifies default-on
until it is fixed, tested and independently audited. The native surface therefore remains opt-in
(`OCTAVIUS_NATIVE_PREVIEW_SURFACE=1`); no flag, constant, overlay policy, or Phase 6 value changes.

**Measurement limitations (not waived).** The native throughput figure was taken from an
automated (focused-normal) shell window; present-path throttling from an occluded/background window was
not separately ruled out. A foreground-window repeat should accompany any future attempt to overturn
this decision. The fixture is hydrated into the native store (the same IPC the UI invokes at boot)
rather than created through the UI; **both** conditions render that same native store and differ only in
presentation destination, so the hand-off counters and per-frame stages stay comparable. The comparison
is still valid as a like-for-like same-harness A/B, and it is sufficient to refuse default-on — it is
not sufficient to claim a native regression cause.

---

## 6. Phase 4 — Underrun behaviour — hold-last-good is correct; window tuning measurement-gated

The underrun blocks fire when the provider has **no frame**, exactly the 4K/AV1 condition above. The
correct fallback — **hold the last good frame, clock continues** — is already in place, and the
dissolve case is now pinned by an R1 regression test
(`renderer/src/tests/temporal_live_tests.rs::live_two_layer_dissolve_holds_when_the_incoming_head_is_missing`).

Window/lead-policy tuning (`settings.rs`, the live lead window) needs `decode_complete_at` and
`take_for` miss reasons (`miss_buffer_empty`, `miss_dead_tail`, `miss_not_covering`) from a source that
is **decodable but starved** — not from the AV1 asset, whose decode deficit is beyond what lead tuning
can repair. **Disposition: correct-by-construction fallback retained; tuning Deferred pending that
data.**

### 6.1 Three-way loop underrun experiment (2026-12-01) — cost is per wrap, not per span

Run to find where `liveUnderrun` actually accrues under a loop: short loop / long loop / no loop, all
under one window condition. For the loop path it shows the remaining cost is a re-seek rather than
starvation, so lead-window tuning would not address it; the general §6 disposition is unchanged.

**Method.** Native preview, fixture clip (2000 ms), 30 s measured window, transport polled every
50 ms (`octavius_playback_get_transport` + `octavius_perf_snapshot`). Loop-in is 0 in these runs, so
the reported wrapped playhead **is** time-since-wrap. Each cumulative `liveUnderrun` delta is
attributed to the *later* sample's playhead, bucketed at 200 ms absolute and in deciles of the span;
rates are normalised per 10 s of dwell so span length cannot inflate the count. Source: three
isolated runs (`p3-sus-native-foreground-run{23,21,22}.json`), analysed by `p3-underrun-analyze.mjs`
and `p3-underrun-bursts.mjs`.

Sampling cadence is a known perturbation: 50 ms polling means ~40 extra IPC calls/s. It applies
equally to all three scenarios, so the comparison is internally valid; as a sanity check the earlier
**1 s**-sampled 0–1600 ms run recorded 37 underruns, against **34** here at 50 ms, so the faster
cadence did not inflate the count (that run used the pre-advisory binary, but `out = 1600 <= upper =
2000` is exactly the regime the advisory fixes did not change).

**Result.**

| Scenario | Loop range (ms) | Wraps / re-plays in 30 s | `liveUnderrun` counter | Per wrap / re-play | Share in 0–200 ms after wrap | Rate per 10 s dwell, 0–200 ms | Rate per 10 s dwell, rest |
|---|---|---:|---|---:|---:|---:|---:|
| none | — | 11 re-plays | **flat at 8** for the whole window (8 accrued at start-up) | **0.00** | — | — | — |
| short | 0–400 | 75 | 144 | 1.92 | 100 % | 98.6 | 0.0 |
| long | 0–1600 | 18 | 34 | 1.89 | 100 % | 96.0 | 0.0 |

Burst shape: 75 wraps produced 107 underrun deltas (70×1 + 37×2 = 144); 18 wraps produced 25 deltas
(16×1 + 9×2 = 34). Each burst is observed **46–182 ms after** the wrap (46–90 ms when the wrap itself
fell inside the 50 ms sampling interval). The first burst of 2 in each loop run coincides with the
first wrap; pair-differencing attributes 142 / 32 rather than 144 / 34 only because the counter is
absent (`null`) in the earliest samples before native preview attaches, so that first burst has no
paired baseline.

**Interpretation.** The per-wrap cost is constant (~1.9) and independent of span, and the
post-wrap 200 ms window carries **all** of it while the remaining span carries **none**. That is a
loop **wrap re-seek** cost, not decoder starvation spread across the span, and not a defect in the
loop predicate. The short loop only totals more because it wraps 2.5×/s versus 0.6×/s.

The no-loop column is the control and it is the sharpest result: the counter sat flat at 8 — the
start-up value — for the entire 30 s, across **all 11** stop-and-re-play cycles. Re-seek through a
preroll costs **zero** underruns; the engine fold path, which does not arm a preroll at the wrap, costs
~2. A future fix would arm the same preroll at the wrap; it is **not** done in this slice and is out of
scope for the advisory work.

**Coherence check (not an FPS claim).** Presented frames: 862 (none), 856 (long), 746 (short). The
short-loop deficit (~116 frames) is of the same order as its 144 underruns, i.e. consistent with a
held frame per underrun minus coalescing. Wall-normalised presentation for none vs long is within 1 %;
the loop-enabled comparison does **not** revive the retired 1.33 FPS A/B, and no throughput
improvement is claimed.

**Window caveat.** All three runs, like every prior run in this harness, report OS
`foreground=False`. The `-windowstate.csv` sidecar fixes the honest label: every polled row shows the
shell window `iconic=False, visible=True` for the whole measured window. The condition is therefore
**visible and non-iconic under an automated desktop**, not proven OS foreground.

**Native preview remains opt-in.** This experiment characterises the existing loop path; it neither
changes the default nor supplies the controlled A/B that default-on requires.

---

## 7. Phase 5 — Typed file-acceptance diagnostics — refusal implemented; SDK integration Deferred

| Diagnostic | State | Evidence |
|---|---|---|
| `AssetNotFoundInProject` | Implemented · Unit-tested | `media_providers/resolution.rs:35`; `path_isolation_tests`, `asset_record_tests` |
| `GStreamerUnavailable` | Implemented · Unit-tested | `resolution.rs:78`, `slots.rs:211`; `failure_tests` |
| `AssetPathMismatch` / `SourceNotReadable` / `MediaOpenFailed` | Implemented | `resolution.rs:44/59/66` |
| `RequiresExternalSdk` (BRAW/R3D/ARRIRAW/CinemaDNG) | Implemented · Unit-tested · Integration-tested (cache level) · E2E Deferred | `media_providers/vendor_formats.rs`; `resolution.rs` variant; refusal in `cache.rs`; `tests/vendor_format_tests.rs` (3 tests); `media_providers::` suite 41 passed |

**What is implemented.** A new `media_providers/vendor_formats.rs` recognises the unambiguous
vendor-only raw extensions (`.braw`, `.r3d`, `.ari`, `.cdng`) — deliberately **not** `.dng`, which is
also Adobe's ordinary decodable still format. The provider cache refuses such a source **before**
`open_provider_with_timeout` spawns a decoder, recording a typed
`AssetResolutionError::RequiresExternalSdk { clip_id, path, format }`. The user-facing reason therefore
names both the detected format ("Blackmagic RAW", "RED RAW", "ARRIRAW", "CinemaDNG") and the external
SDK it needs, instead of a generic open failure. Detection is by extension, so this is testable with
synthetic files and needs neither the SDK nor sample media.

**What is explicitly NOT implemented.** This is a **detection + refusal** layer, **not** vendor-SDK
integration. A genuine vendor-raw clip is still **not playable** in preview; the change only makes the
refusal attributable and fail-closed. A vendor-raw file carrying a non-vendor extension still falls
through to `MediaOpenFailed` (no invented pixels). E2E confirmation against real vendor media remains
**Deferred** (no vendor SDK and no sample media in this environment). The project-scope gate is intact
and no allowlist change is made.

`resolution.rs` (513 → 531) and `cache.rs` (449 → 483) were already over the 400-line ceiling at
`HEAD`; this slice's additions are recorded as grandfathered exceptions in the verification matrix
§7.2, with module extraction noted as follow-up (no `part_01`/`part_02` split).

---

## 8. Phase 6 — Latency-policy tuning — Deferred (measurement-gated)

Candidates: `PREROLL_MAX_WAIT` 500 ms, rebuild settle 40 ms, clock tick 8 ms, EMA weights
0.875/0.125. None of the measured captures isolate these constants as the cause in a decodable regime;
the heavy/4K regime is decode-bound and unfixable by them. **No constant is changed.**

The one Phase 6 invariant that is testable **without** a measurement — the preroll forced-start
bound — is already pinned behaviourally by
`playback_preroll_forces_start_after_the_bounded_wait` (`tests/worker_clock_tests.rs`): with no frame
ever published, play must start at/after `PREROLL_MAX_WAIT` and within 250 ms of it (bounded latency,
never a deadlock). The settle/poll/EMA values have no isolating capture, so they remain untuned rather
than value-pinned by a test that would only freeze an unmeasured guess. Any change to those values
still requires the measurement named in §10.

---

## 9. The AV1 timeline asset is a decode ceiling, not a preview-pipeline defect

The persisted project's only timeline video is the **429 MB AV1 1080p60** asset. Software AV1 decode
cannot feed a 726×409 preview on this machine (the run2 verifier showed `pushed=433 consumed=4
dropped_stale=400`). This is why live playback is frozen on the live project. It is a **decode-throughput ceiling**,
separate from the correctness slice and from the Phase 3 renderer work. A decodable candidate
project is required to measure the renderer in isolation. **Note:** the correctness slice's U1/R2
E2E did use such a candidate (the real project retargeted at its own registered h264 asset) and is
recorded as PASS in the verification matrix §3.11; that does not lift the decode ceiling for
performance measurement, which still needs the candidate run described in §10.

---

## 10. What would truly unblock Phase 3 default-on / Phase 4 / Phase 6

1. A **candidate project** (never the user's live project) with a decodable source — **used** for the
   2026-12-01 re-run via the clean 320×240 / 2 s fixture. A ~30 s sustained-playback capture is still
   outstanding, because the measured window ends at the 2 s out point.
2. Repeat the native-surface A/B (`OCTAVIUS_NATIVE_PREVIEW_SURFACE=1` vs unset) on a **discrete GPU** —
   **done 2026-12-01** on the GTX 1650; it did **not** reproduce the throughput win (§5A), so default-on
   remains refused.
3. Resolve the overlay-composition limitation (the intermittent preroll lost wakeup and the two residual
   playback defects it exposed are fixed and re-validating —
   [`PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md`](PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md),
   [`PREVIEW_LOOP_NOOP_DEFECT.md`](PREVIEW_LOOP_NOOP_DEFECT.md)), then decide the
   working-set trade-off (now ~+49 MB, still not accepted).
4. For Phase 4: capture `take_for` miss reasons under a decodable-but-starved source.
5. Re-run the native A/B with a foreground/focused window to rule out present-path throttling before
   any attempt to overturn §5A.

Only then should any Phase 3 default, Phase 4 window constant, or Phase 6 latency constant change.

---

## 11. Evidence-state summary

| Phase | State |
|---|---|
| 0 — instrumentation | Implemented · Unit-tested · Contract-tested |
| 1 — baseline | Measured (three regimes) |
| 2 — branch determination | **Complete — no delivery branch implicated** |
| 3 — per-frame cost | **Measured; KEEP OPT-IN** (2026-12-01 re-run: readback/ORPV eliminated, per-frame −13%; sustained re-run shows native at baseline parity — the earlier FPS −86% / published −81% collapse is retired as an instrumentation artifact, §5A) · default-on Deferred |
| 4 — underrun | Hold-last-good Implemented + R1-tested · **loop underrun localised per wrap (2026-12-01, §6.1)**: ~1.9 underruns/wrap independent of span, 100 % in the first 200 ms after the wrap, 0 elsewhere; preroll-covered re-play (no loop) costs **zero** over 11 cycles · tuning Deferred (measurement-gated) |
| 5 — diagnostics | Typed refusals implemented; `RequiresExternalSdk` detection/refusal Implemented · Unit-tested · Integration-tested · SDK integration + E2E Deferred |
| 6 — latency tuning | Deferred (measurement-gated) |
| **Correctness slice (14 fixes)** | **Closed** — Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested (T1, R12, U1, R2) · **not independently audited** |

**Correctness slice: formally closed (2026-12-01).** The 14 fixes are not reopened. The remaining work
is the performance/product gates in §10 and the named items in the checklist (U6, M1, independent
audit). U1's play trigger was the same IPC the UI's play path invokes, so keyboard transport
interaction is not independently validated.

**No performance improvement is claimed by this session. Phase 3 is `KEEP OPT-IN`, not enabled.** The
2026-12-01 re-run (§5A) reproduced only the readback/ORPV elimination and a modest per-frame-latency
reduction; it did **not** reproduce the 11-21 "+38% FPS" throughput win, and the sustained re-run shows
native at baseline parity — the apparent 1.33 FPS collapse is retired as an instrumentation artifact. The
preroll lost wakeup and the two residual playback defects it exposed are fixed and unit/integration-tested
(default-on still waits on the re-validated E2E matrix and a controlled re-measurement). Nothing is
committed.

## 12. Source line-limit exceptions (recorded)

Repo rule: 1–320 lines compliant · 321–400 warning · **>400 requires a recorded exception**. No new
`part_01`/`part_02` splits were created. Every file this slice touched was **already >400 lines at HEAD
`793cd42e4`** and is grandfathered; the edits add tests and fix logic inside existing modules rather than
introducing new oversized files.

| File | HEAD | Now | Exception |
|---|---:|---:|---|
| `rust/engine/crates/octavius-playback/src/engine.rs` | 542 | 719 | grandfathered; loop predicate/fold + tests |
| `apps/desktop/src-tauri/src/playback_clock.rs` | 434 | 550 | grandfathered; preroll loop + end-detection |
| `apps/desktop/src-tauri/src/state/core.rs` | 962 | 1096 | grandfathered; generation split + retarget |
| `apps/desktop/src-tauri/src/tests/worker_clock_tests.rs` | 683 | 998 | grandfathered; preroll-lifecycle tests |
| `apps/desktop/src-tauri/src/tests/transport_tests.rs` | 851 | 1077 | grandfathered; loop tests |

No new or modified file crossed from ≤320 into >400.

### 12.1 Frontend loop-anchor slice (same HEAD `793cd42e4`)

Counts below are **physical** lines (`Get-Content | .Count`); §12's HEAD column used a
blank-excluding count, so it is not directly comparable. This follow-up added the loop fields to the
anchor contract and the browser fold; **no file crossed from ≤320 into >400**.

| File | HEAD | Now | Exception |
|---|---:|---:|---|
| `apps/desktop/src-tauri/src/models.rs` | 410 | 419 | grandfathered; `PlaybackAnchor` loop fields |
| `apps/desktop/src-tauri/src/playback_clock.rs` | 452 | 557 | grandfathered; anchor loop-field emission (+7) |
| `apps/desktop/src-tauri/src/tests/preview_pipeline_tests.rs` | 980 | 991 | grandfathered; 8-field payload pin |
| `apps/editor-ui/src/features/editor/player/native-transport-driver.ts` | 625 | 628 | grandfathered (`EXCLUSIONS.md`: forbidden-domain playback); anchor loop fields |
| `apps/editor-ui/src/features/editor/player/native-playhead-anchor.ts` | 210 | 226 | compliant |
| `apps/editor-ui/src/features/editor/player/native-transport.ts` | 242 | 251 | compliant |
| `apps/editor-ui/tests/native-playhead-anchor-contract.test.ts` | 406 | 412 | grandfathered (test); field pins |
| `apps/editor-ui/tests/native-transport-driver-contract.test.ts` | 817 | 820 | grandfathered (test); anchor literal |
| `apps/editor-ui/tests/native-seek-session-contract.test.ts` | 376 | 379 | warning (321–400); no action |
| `apps/editor-ui/tests/native-loop-anchor-contract.test.ts` | — | 140 | new; compliant |

### 12.2 Independent audit of the two new playback fixes (2026-12-01)

Two fresh-context, read-only audits each returned **ACCEPT WITH ADVISORIES**. Findings are folded into
the defect records: preroll retarget/self-heal → `PREVIEW_PREROLL_LOST_WAKEUP_DEFECT.md` §7.6; engine
loop model → `PREVIEW_LOOP_NOOP_DEFECT.md` §7. Three MEDIUM advisories were recorded: (1) undo/redo/batch
edits abandoned an armed preroll; (2) `loop_out > content_upper` froze the sampler; (3) `advance` did
not clamp to `upper`, so the store and sampler could disagree in that regime. **All three are now
fixed** (see §12.3); the evidenced E2E paths (`out = 1600 <= upper = 2000`) were never affected. Native
preview remains **opt-in**; the audit confirms default-on may not be reconsidered on the strength of
these fixes.

### 12.3 MEDIUM-advisory resolution slice (2026-12-01, HEAD `793cd42e4`)

Closed the three MEDIUM advisories before any underrun measurement, so the experiment runs under one
consistent transport/loop model:

1. **History restore keeps the play intent.** `undo` / `redo` / `batch_end` / `batch_cancel` now call
   `supersede_preview_for_history_restore()` (non-clearing; retargets an armed preroll, deadline kept)
   instead of `invalidate_render_caches()`. Project replacement / import keep the clearing path.
2. **`loop_out > content_upper` wraps at the content end.** Effective out = `min(out, upper)` while
   `upper > in`; derived, not written back. With `upper <= in` the loop is unusable and playback parks
   at the content end. Engine, sampler, clock, pause, and emitted anchor/tick snapshots all use it.
3. **`advance()` uses the effective bound.** It folds the effective loop, otherwise clamps to `upper`;
   the legacy playhead can no longer exceed content end and disagree with the sampler.

Regression coverage (green): engine `engine::tests` **22/22** (4 new); shell `transport_tests`
**38/38** (2 new); `worker_clock_tests` **39/39** (1 new); `state_cache_tests` **25/25**. Frontend anchor
implementation untouched (no regression found).

Line counts (physical, `Get-Content | .Count`); every touched file already exceeded 400 at HEAD:

| File | HEAD | Now | Exception |
|---|---:|---:|---|
| `rust/engine/crates/octavius-playback/src/engine.rs` | 579 | 843 | grandfathered; effective-bound model + 4 tests |
| `apps/desktop/src-tauri/src/playback_clock.rs` | 452 | 561 | grandfathered; `is_looping_within` + effective snapshot |
| `apps/desktop/src-tauri/src/state/core.rs` | 1006 | 1109 | grandfathered; history-restore boundary |
| `apps/desktop/src-tauri/src/state/transport.rs` | 701 | 712 | grandfathered; pause/set_loop effective bound |
| `apps/desktop/src-tauri/src/commands/dispatch.rs` | 735 | 743 | grandfathered; route through restore boundary |
| `apps/desktop/src-tauri/src/tests/transport_tests.rs` | 958 | 1120 | grandfathered (test); 2 new loop tests |
| `apps/desktop/src-tauri/src/tests/worker_clock_tests.rs` | 777 | 1045 | grandfathered (test); 1 new restore test |

No new or modified file crossed from ≤320 into >400. The underrun experiment (short/long/no-loop,
bucketing `liveUnderrun` by time-since-wrap) was run **after** this slice under one consistent
transport/loop model; results are in §6.1. It was not run concurrently with the slice.