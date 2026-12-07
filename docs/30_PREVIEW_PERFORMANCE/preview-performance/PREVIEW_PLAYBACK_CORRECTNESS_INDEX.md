# Preview Playback Correctness — Index

Reading guide for the playback-correctness slice implemented on top of `gstreamer` @ `793cd42e4`.
All changes are uncommitted.

## Read in this order

1. **Why** — [`PREVIEW_PRODUCTION_PLAYBACK_FIX_PLAN_REVISED.md`](PREVIEW_PRODUCTION_PLAYBACK_FIX_PLAN_REVISED.md)
   The conservative plan. Phase 0/1 only were authorized; Phases 2–6 are conditional on measured data.
2. **What changed** — [`PREVIEW_PLAYBACK_CORRECTNESS_IMPLEMENTATION_REPORT.md`](PREVIEW_PLAYBACK_CORRECTNESS_IMPLEMENTATION_REPORT.md)
   The 14 fixes (T1, R2, R3, D1, D2, D5, D6, D7, A1, R8, R12, T6, T7, U1), the Phase 5 vendor-raw
   refusal added during this slice (§2.1), the D1 retain regression found during verification, and the
   line-limit ledger.
3. **Proof** — [`PREVIEW_PLAYBACK_CORRECTNESS_VERIFICATION_MATRIX.md`](PREVIEW_PLAYBACK_CORRECTNESS_VERIFICATION_MATRIX.md)
   Eight evidence states per fix, raw test counts, and the triage of the eight full-suite failures.
4. **Gate** — [`PREVIEW_PLAYBACK_CORRECTNESS_CHECKLIST.md`](PREVIEW_PLAYBACK_CORRECTNESS_CHECKLIST.md)
   Pre-merge checklist, remaining correctness work (R1 resolved; U6, M1 open), and the deferred plan
   phases.
5. **Performance phases** — [`PREVIEW_PLAYBACK_PERFORMANCE_PHASE_STATUS.md`](PREVIEW_PLAYBACK_PERFORMANCE_PHASE_STATUS.md)
   Phase 0–6 evidence states: Phase 1 baseline (two regimes), Phase 2 determination (no delivery
   branch implicated), Phase 5 vendor-raw refusal implemented (SDK integration still deferred), and why
   Phases 3/4/6 are deferred pending a decodable candidate-project baseline.

## One-paragraph summary

Fourteen playback-correctness defects were fixed at the boundaries the plan identified: still
identity is allocated before scheduling (T1), frames are labelled with the revision they were
rendered from (R2), speculative prime is off (R3), the GStreamer decoder selects the newest *due*
frame with a full-interval stale bound and correct seek epochs (D1/D2/D5/D6/D7), audio binds to a
real audio track with an FFmpeg fallback (A1), the ring reports the true CPU stride (R8), stream
detach is context-scoped (R12), the warmer waits on its own counter (T6), quarantined workers
recover on the next submit (T7), and the playhead samples the frame-accurate live position (U1).
All Rust fixes are unit- and contract-tested; the decoder fixes also pass an in-process cross-dissolve
pixel test and the opt-in GStreamer suite. **All four E2E targets pass** against the running desktop
app: T1 and R12 (built-in verifier), and U1 and R2 (raw CDP against the real project retargeted at its
own registered decodable h264 asset). **R1** turned out to be already implemented and is now pinned by
a regression test. The slice is **formally closed** for its 14 fixes; U1's play trigger was the same
IPC the UI's play path invokes, so keyboard transport interaction is not independently validated. No
performance improvement is claimed, and nothing is committed.

## Related / prior work (do not confuse)

- [`docs/production/playback/`](../../production/playback/) — the earlier **Phase 0 instrumentation**
  workstream. This slice does not re-do it and does not claim it.
- [`docs/SMOOTH_PREVIEW_IMPLEMENTATION_PLAN.md`](../../SMOOTH_PREVIEW_IMPLEMENTATION_PLAN.md) (docs folder) — the original, less conservative plan that the
  revised plan supersedes.

## Key facts at a glance

| Fact | Value |
|---|---|
| Baseline HEAD | `793cd42e4` |
| Plan baseline `585c2b801` in clone? | No — findings re-verified against HEAD |
| Export lib tests | decoder 76 · audio 98 · protocol 39 (all pass) |
| Full shell lib suite (single-threaded) | 1224 passed · 1 pre-existing failure · 1 ignored |
| New shell tests | 3 correctness + 11 still (incl. 2 quarantine) + 3 vendor-raw refusal |
| Opt-in GStreamer suite | 6/7 pass · 1 pre-existing crash |
| E2E targets | T1, R12 (§3.7) · U1, R2 (§3.11) — all PASS |
| Slice status | Closed for the 14 fixes; remaining work is performance/product-gated |
| Committed? | No — requires explicit approval |