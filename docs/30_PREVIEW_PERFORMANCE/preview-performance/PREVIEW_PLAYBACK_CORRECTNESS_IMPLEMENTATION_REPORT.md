# Preview Playback Correctness — Implementation Report

**Status:** Implemented and verified at unit/contract/integration level, plus an end-to-end run of the
real desktop app for T1, R12, U1 and R2 (§5). **Not committed.** U1 and R2 were observed E2E with a
raw-CDP sampler against the project retargeted at its own registered decodable h264 asset
(verification matrix §3.11): the playhead advanced at the animation-frame rate during a confirmed
playing window, and every frame labelled with a revision newer than the pre-edit snapshot was
uniform black — no stale video under a current label. The live project's only video asset remains a
decode-bound AV1 file, so **no performance improvement is claimed.** The slice is **formally closed**
for its 14 fixes (2026-12-01); the remaining items are performance/product gates (see the
phase-status document), not correctness. U1's play trigger was the same IPC the UI's play path
invokes, so keyboard transport interaction is not independently validated.

**Baseline:** branch `gstreamer`, HEAD `793cd42e4`. The plan's stated baseline `585c2b801` is not
present in this clone; every finding below was re-verified against the current HEAD instead.

**Governing rules honoured:** correctness before speed; failing test first; preview must never
overwrite live state; fail-closed data integrity; new files ≤ 320 lines and no source file over 400
lines without a recorded exception; report the eight evidence states.

**Companion documents:**
- `PREVIEW_PLAYBACK_CORRECTNESS_VERIFICATION_MATRIX.md` — per-item evidence states and raw test results.
- `PREVIEW_PLAYBACK_CORRECTNESS_CHECKLIST.md` — pre-merge checklist and remaining work.
- `PREVIEW_PLAYBACK_CORRECTNESS_INDEX.md` — one-page reading guide.
- `PREVIEW_PRODUCTION_PLAYBACK_FIX_PLAN_REVISED.md` — the conservative revised plan this work implements.

---

## 1. Scope

This slice implements the playback-*correctness* fixes from the revised plan, plus the Phase 5
vendor-raw **refusal diagnostic** that could be completed and tested without the unavailable vendor
SDK/sample media. It deliberately does **not** implement the speed work (proxies, GPU scaling,
streaming audio) or the measurement-gated tuning phases (Phases 2–4 and 6), which remain conditional
on data this environment cannot produce.

The earlier Phase 0 *instrumentation* workstream (shared `FrameTimings` in `ner_protocol::perf`, the
bounded shell accumulator, the snapshot exposure) is already present in the tree and is documented
under `docs/production/playback/`. This report does **not** claim credit for it; where a fix touches
an instrumentation site it is called out.

---

## 2. Fix inventory

| ID | Area | Primary site(s) | What changed | Defect it removes |
|---|---|---|---|---|
| **T1** | Still identity | `state/core.rs:25,787`; `state/render.rs:307`; `commands/preview.rs:556` | New `StillEpoch`; `begin_still_request` allocates generation/revision/cancel **before** scheduler submit; worker consumes the epoch and never bumps | Deterministic self-cancel: submit under N, worker bumped N→N+1, `cancel_obsolete(N+1)` cancelled the job that had just bumped (visible as "superseded" stills on pause/scrub) |
| **R2** | Frame labelling / cache | `preview_loop/render.rs:707,1158,1197,1562` | Label and cache the rendered frame with `snapshot_arc.revision`, not `tick_revision` | Stale-while-revalidate could label pre-edit pixels as current when `tick_revision` had already advanced |
| **R3** | Speculative prime | `preview_loop/render.rs:11,1471` | Prime path gated behind `const SPECULATIVE_PRIME_ENABLED: bool = false` | Speculative prime could consume frames live playback needs and cache incomplete results |
| **D1** | Decoder selection | `decoder/src/gstreamer_provider.rs:125,239,388` | Observed interval is milliseconds (was µs); selection window is `target + 0.5 ms` only; stale-age bound is a **full** frame interval | Wide/µs tolerance served not-yet-due future frames as "current"; and the half-interval retain bound starved the covering frame (see §3) |
| **D2** | Seek epoch | `decoder/src/gstreamer_provider.rs:692,775` | Stamp each frame with the window's current seek epoch; drop in-flight samples whose epoch changed across the pull | Reader inferred epoch from `segment.start`, so a seek to the **same** position kept tagging frames with the stale epoch and `take_for` rejected all of them |
| **D5** | EOS recovery | `decoder/src/gstreamer_provider.rs:926` | A window at EOS/dead is rebuilt instead of seeked in place | EOS ends the reader thread; seeking a dead pipeline never produced another frame |
| **D6** | Held-frame reuse | `decoder/src/gstreamer_provider.rs:136,255,292` | Reuse the last served frame only for non-blocking peeks (`allow_reuse`) and clear it on seek | False underruns; exact callers (still decode) must wait for the due frame, never receive a repeat |
| **D7** | Accurate seek | `decoder/src/gstreamer_provider.rs:388` | Reposition seek drops `KEY_UNIT`, keeps `FLUSH | ACCURATE`; fast scrub deferred | Keyframe-then-decode region delivered pre-target frames the old tolerance treated as current |
| **A1** | Audio track binding | `audio/src/lib.rs:57,64,784,821` | `select_audio_track` skips a default **video** track and picks the first audio track; `decode_audio_range` falls back to FFmpeg range-slice | MP4/MOV/WebM often list video first; `default_track()` returned it, the audio decoder failed, and the clip played silent |
| **R8** | Ring CPU stride | `preview_pipeline/ring.rs:381` | A `GpuTexture` frame that also carries CPU pixels reports the real row stride, not 0 | The tap slice read roughly one byte per row for texture frames that also had pixels |
| **R12** | Stream detach | `commands/preview_stream.rs:104`; `frame_stream.rs:134`; `webgpu-preview-canvas.tsx:191,268` | `detach_stream` accepts an optional `context_id`; frontend sends its own bound context id | One canvas unmounting detached another canvas's live stream |
| **T6** | Warmer wait | `preview_loop/warmer_and_rebuilder.rs:79` | Wait on `preview_waker.generation()` (the waker's own counter) | Waiting on `preview_generation` (a different counter) returned immediately or parked past an edge |
| **T7** | Quarantine recovery | `state/still_acquisition.rs:185`; `state/core.rs:769` | `submit` restart-recovery a quarantined worker once it has retired; requesting a still clears the live-underrun gate | Nothing in production called `recover()`, so a quarantined worker stayed `Busy` forever; a paused still could stay parked behind a gate only a publish clears |
| **U1** | Playhead smoothness | `timeline/playhead.tsx:60,125` | While playing, sample `livePlayheadRef` on every `requestAnimationFrame` | The playhead visibly stepped at the ~10 Hz store-mirror rate instead of the frame rate |

### 2.1 Phase 5 diagnostic added (not one of the 14 correctness fixes)

| ID | Area | Primary site(s) | What changed | Defect it removes |
|---|---|---|---|---|
| **P5** | Vendor-raw diagnostics | `media_providers/vendor_formats.rs` (new); `media_providers/resolution.rs`; `media_providers/cache.rs` | Detect `.braw`/`.r3d`/`.ari`/`.cdng` by extension and refuse with `AssetResolutionError::RequiresExternalSdk` **before** `open_provider_with_timeout` spawns a decoder | A vendor-raw file produced a generic GStreamer open failure that named neither the format nor the missing SDK; now the refusal names both and fails closed |

`.dng` is deliberately **not** refused — it is also Adobe's ordinary decodable still format. This is a
**detection + refusal** layer, **not** vendor-SDK integration: a genuine vendor-raw clip is still not
playable. Tested by `tests/vendor_format_tests.rs` (3 tests; whole `media_providers::` suite 41 passed)
with synthetic files, so no vendor SDK or sample media is required. E2E against real vendor media is
**Deferred**.

---

## 3. The D1 retain regression (found during verification)

The initial D1 implementation narrowed the selection window to `target + 0.5 ms` and used a
**half-interval** `tolerance()` for the `retain` filter in `WindowQueue::take_for`. That is
self-contradictory: selection may serve a frame whose `source_ms` is up to one full interval *before*
the target, but `retain` discarded anything older than half an interval first.

**Reproduction (opt-in probe, since removed):** with 30 fps frames at 966.667 ms and 1000.0 ms, a
request at 999.0 ms must serve the 966.667 ms frame. With the half-interval bound, that frame was
dropped by `retain`, selection found nothing, the provider fell through to a seek, and the read
timed out (`GStreamer stream ended before target frame`). Every target that fell between
`target - half_frame` and the next boundary starved.

**Fix:** rename `tolerance()` → `stale_age_bound()` and return
`max(frame_duration_ms, observed_interval_ms)` — a **full** frame interval. The retained frame is now
exactly the set selection can serve. Pinned by
`stale_age_bound_is_a_full_frame_interval` and
`take_for_serves_the_covering_frame_just_before_a_boundary` in the decoder unit tests.

**Consequence found and resolved:** the native two-clip cross-dissolve pixel test
(`media_providers::tests::slot_tests::a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache`)
had been failing as a direct result of this retain bug. After the fix it passes **5/5** in isolation.

---

## 4. Test extraction and line-limit compliance

The fix work pushed `tests/still_acquisition_tests.rs` to ~412 lines. Two cohesive quarantine tests
were moved into a new file:

- New: `tests/still_quarantine_tests.rs` (162 lines) — `delayed_termination_quarantines_and_requires_reaping`
  and `submit_recovers_a_quarantined_worker_without_an_explicit_recover`.
- Reduced: `tests/still_acquisition_tests.rs` (325 lines — down from a ~412-line peak; it was 372 at `HEAD`, so it stays in the 321–400 warning zone).
- Registered in `tests/mod.rs`.

Line-limit ledger. The **complete** per-file table (every edited file, its HEAD count, and its
exception status) is in the verification matrix §7; the key rows:

| File | Lines | State |
|---|---|---|
| `tests/still_acquisition_tests.rs` | 325 | **Warning** 321–400 (down from ~412 peak; 372 at `HEAD`) |
| `tests/still_quarantine_tests.rs` | 162 | New file, within limit |
| `tests/preview_correctness_tests.rs` | 75 | New file, within limit |
| `preview_loop/perf.rs` | 330 | **Warning** 321–400; no action needed |
| `media_providers/vendor_formats.rs` | 75 | New file, within limit |
| `media_providers/tests/vendor_format_tests.rs` | 76 | New file, within limit |
| `editor/timeline/playhead.tsx` | 434 | **Pre-existing >400** (HEAD 414); grew by U1 (+20). **Exception recorded** (`useLivePlayhead` extraction is follow-up). No `part_01/part_02` split. |
| `rust/export/crates/decoder/src/gstreamer_provider.rs` | 1390 | **Pre-existing >400** (HEAD 1193); grew by D1–D7 (+197). Exception: single GStreamer preview provider; splitting mid-change would obscure the diff. Test-module extraction is a follow-up. |
| `rust/export/crates/audio/src/lib.rs` | 1605 | **Pre-existing >400** (HEAD 1473); grew by A1 and its tests. |
| `apps/desktop/src-tauri/src/media_providers/resolution.rs` | 531 | **Pre-existing >400** (HEAD 513); grew by the additive `RequiresExternalSdk` variant (+18). Exception: module extraction is follow-up. |
| `apps/desktop/src-tauri/src/media_providers/cache.rs` | 483 | **Pre-existing >400** (HEAD 449); grew by the pre-open vendor-raw refusal (+34). Exception: module extraction is follow-up. |
| 12 further files >400 at HEAD | see §7.2 | **Grandfathered** (all pre-existing debt at `HEAD`). |

No new `part_01/part_02` splits were created, no **new** file exceeds 400 lines, and **no file
crossed 400 in this slice**.

---

## 5. Verification summary

Full detail and raw commands are in the verification matrix. Headline results:

- **Shell lib suite (single-threaded):** 1224 passed, 1 failed, 1 ignored. The single failure is the
  **pre-existing** `tests::presentation_instrumentation_tests::stage_d_hooks_exist_at_the_real_sites`
  (see §6). Cross-dissolve passes.
- **Export lib suites:** decoder 76, audio 98, protocol 39 — all pass.
- **New shell correctness tests:** 3/3 pass.
- **Still suites after extraction:** 11/11 pass.
- **Phase 5 vendor-raw refusal:** `media_providers::` suite **41 passed**, 0 failed (includes 3 new
  `vendor_format_tests`). Cache-level integration evidence; no vendor SDK/sample media used.
- **Opt-in GStreamer integration suite:** 6/7 pass; the 7th (`two_consumers_keep_independent_positions`)
  is a **pre-existing** native teardown crash (see §6).
- **Editor-ui type-check:** `tsc --noEmit --incremental false` passed with exit 0 and no diagnostics (U1).
- **End-to-end run of the desktop app (run2):** the built-in verifier (`OCTAVIUS_PREVIEW_VERIFY=1`)
  drove the real transport in the running shell. **T1 PASS** (`begin_still_request … self_cancel=false`,
  real still rendered in 36.6 ms) and **R12 PASS** (`detach_bogus=false`, stream stays attached;
  own-context detach `true`). The run also **corrected a false-positive verdict** in the verifier: it
  now takes a `baseline_before_play` snapshot and only passes on a live delta. Live playback itself is
  **frozen** (`live_delta render_requests=+218 ring_published=+2 delivery_takes=+2`) because the only
  video asset (429 MB AV1 1080p60) cannot be decoded fast enough for the 726×409 preview on this
  machine (`restarts=19 pushed=433 consumed=4 dropped_stale=400`). Full detail: verification matrix §3.7.
- **U1 / R2 E2E (raw CDP, decodable candidate):** with the real project retargeted at its own
  registered h264 asset, the native clock advanced **3040.1 ms** in a 3 s window while `#playhead`
  `style.left` changed **268 times (89.3/s; longest still run 2 frames)** — **U1 PASS**; and all
  17 frames labelled with a revision newer than the pre-edit snapshot were uniform black
  (`maxChannel=0`) with **0** newer-revision frames still carrying video — **R2 PASS**. Full detail:
  verification matrix §3.11.

---

## 6. Pre-existing issues (not caused by, and not fixed in, this slice)

### 6.1 Presentation instrumentation hook mismatch

`tests/presentation_instrumentation_tests.rs:15` asserts that
`apps/editor-ui/.../preview-blit-renderers.ts` contains `setPaddingTimingSink`. That renderer file is
**unmodified** in this tree and does not contain the symbol. The test was introduced in commit
`62a5ed75a`; the renderer never received the hook. This is a pre-existing frontend/backend mismatch,
independent of the playback-correctness fixes. It is left failing rather than silently editing an
unrelated renderer.

### 6.2 `two_consumers_keep_independent_positions` native crash

The opt-in test crashes intermittently (~37%) with `STATUS_ACCESS_VIOLATION` (0xc0000005) or
`STATUS_HEAP_CORRUPTION` (0xc0000374). Verified by `git stash` bisection: **HEAD crashes at the same
rate with the decoder changes removed** (3/8 at HEAD). It is a GStreamer pipeline teardown race, not a
consequence of D1–D7. Do not attribute it to this work.

---

## 7. Constitutional compliance

- **Fail-closed integrity:** no change weakens `live_transport_during_preview` or project-scoped
  resolution; the preview path still cannot publish over live state (T1 only changes *which* still
  identity is current, never the live transport).
- **Correctness before speed:** R3 disables speculative prime rather than risk frames; D7 trades a
  little reopen latency for correct seek positioning; no speculative optimization was enabled.
- **Bounded memory:** no new unbounded buffers; the decoder queue and protocol telemetry remain
  fixed-capacity.
- **Uncommitted:** every change is a working-tree modification. Nothing was committed.
- **No silent tolerance changes:** the D1/D7 changes are unit-pinned, including the regression that
  the half-interval bound caused.

---

## 8. Remaining work (named, not done in this slice)

- **R1** — *resolved*. The hold-on-underrun behaviour was already implemented; it is now pinned by
  a regression test (`renderer/src/tests/temporal_live_tests.rs::live_two_layer_dissolve_holds_when_the_incoming_head_is_missing`,
  passing). See verification matrix §3.9.
- **U6** — `localStorage` error swallowing / recovery and the Ctrl+S save path. Needs a scoped test.
- **M1** — whole-file WebView prewarm on video drag. Performance, not correctness; measurement-gated.
- **Plan Phases 2–4 and 6** — remain conditional on measured data this environment cannot produce
  (Phase 3 default-on needs a discrete-GPU repeat; Phase 4 tuning needs a decodable-but-starved source;
  Phase 6 needs a capture that isolates the latency constants). **None are implemented here.**
- **Plan Phase 5** — the `RequiresExternalSdk` **refusal diagnostic** *is* implemented and tested
  (detection by extension; cache-level refusal). **Vendor-SDK integration** and **E2E with real vendor
  media** remain Deferred (no SDK/sample media); a vendor-raw clip is still not playable.
- **Decoder test-module extraction** — optional follow-up to bring `gstreamer_provider.rs` back toward
  the line limit (see §4).

---

## 9. References

- Revised plan: `PREVIEW_PRODUCTION_PLAYBACK_FIX_PLAN_REVISED.md`
- Verification: `PREVIEW_PLAYBACK_CORRECTNESS_VERIFICATION_MATRIX.md`
- Checklist: `PREVIEW_PLAYBACK_CORRECTNESS_CHECKLIST.md`
- Prior instrumentation: `docs/production/playback/` (Phase 0 only)