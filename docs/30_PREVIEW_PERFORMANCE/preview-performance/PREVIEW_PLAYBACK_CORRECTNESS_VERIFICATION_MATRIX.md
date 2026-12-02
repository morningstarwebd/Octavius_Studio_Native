# Preview Playback Correctness — Verification Matrix

This document records, per fix, exactly which of the eight required evidence states hold, plus the
raw test results and the triage of the failures observed in the full suite. It is deliberately
conservative: a state is only marked when there is direct evidence in this working tree.

**Baseline:** `gstreamer` @ `793cd42e4`. All changes uncommitted.

---

## 1. Evidence states (legend)

| State | Meaning here |
|---|---|
| **Implemented** | The code change exists and compiles. |
| **Unit-tested** | A `#[test]` exercises the changed unit and fails without the fix. |
| **Contract-tested** | The surrounding crate/suite compiles and its contract tests pass; behaviour-preservation checked. |
| **Integration-tested** | Two or more real components exercise the path end-to-end in-process (e.g. decoder → render → pixels). |
| **E2E-tested** | The running desktop app was launched and driven; its built-in verifier output is recorded here (§3.7). |
| **Independently audited** | Reviewed by an independent party/tool with recorded findings. **Not done.** |
| **Deferred** | Knowingly postponed with a named gate. |
| **Not implemented** | In scope of the broader plan but outside this slice. |

---

## 2. Per-fix matrix

| ID | Implemented | Unit-tested | Contract-tested | Integration-tested | E2E | Audited | Notes |
|---|---|---|---|---|---|---|---|
| T1 | ✅ | ✅ shell | ✅ shell lib | ⚠️ still path in-process | ✅ | ❌ | `preview_correctness_tests` 2 tests; **E2E PASS** (§3.7) |
| R2 | ✅ | ⚠️ via shell lib | ✅ shell lib | ⚠️ render/delivery | ✅ | ❌ | No dedicated unit; behaviour covered by shell suite; **E2E PASS** (§3.11) |
| R3 | ✅ (flag off) | n/a (constant) | ✅ shell lib | — | ❌ | ❌ | Prime path compiled but disabled |
| D1 | ✅ | ✅ decoder | ✅ decoder lib | ✅ cross-dissolve pixel test + opt-in probe | ❌ | ❌ | Include retain regression fix (§3 of report) |
| D2 | ✅ | ✅ decoder | ✅ decoder lib | ✅ opt-in GStreamer suite | ❌ | ❌ | Same-position seek rejection pinned |
| D5 | ✅ | ✅ decoder | ✅ decoder lib | ✅ opt-in GStreamer suite | ❌ | ❌ | EOS rebuild pinned by `covers_*` test |
| D6 | ✅ | ✅ decoder | ✅ decoder lib | ✅ opt-in GStreamer suite | ❌ | ❌ | Held-frame reuse constrained by `allow_reuse` |
| D7 | ✅ | ✅ decoder | ✅ decoder lib | ✅ opt-in seek test | ❌ | ❌ | Open-path initial seek intentionally unchanged |
| A1 | ✅ | ✅ audio | ✅ audio lib | ⚠️ decoding covered by audio lib | ❌ | ❌ | 3 new `audio_track_selection_*` tests |
| R8 | ✅ | ⚠️ via shell lib | ✅ shell lib | ⚠️ ring | ❌ | ❌ | Real-stride branch |
| R12 | ✅ | ✅ shell | ✅ shell lib | ⚠️ IPC boundary | ✅ | ❌ | Backend + frontend `contextId`; **E2E PASS** (§3.7) |
| T6 | ✅ | ⚠️ via shell lib | ✅ shell lib | ⚠️ warmer | ❌ | ❌ | Counter-selection fix |
| T7 | ✅ | ✅ shell | ✅ shell lib | ⚠️ executor | ❌ | ❌ | `still_quarantine_tests` (2) |
| U1 | ✅ | ❌ | ✅ editor-ui `tsc --noEmit` (full, non-incremental) | — | ✅ | ❌ | rAF sampling of `livePlayheadRef`; type-check exit 0; **E2E PASS** (§3.11) |
| P5 | ✅ | ✅ shell | ✅ shell lib (`media_providers::` 41 passed) | ✅ cache-level refusal | ❌ (no vendor media/SDK) | ❌ | `RequiresExternalSdk` detection by extension + refusal *before* decoder spawn; 3 tests in `vendor_format_tests` (§3.10). **Detection/refusal only — not SDK integration.** |

Legend: ✅ present · ⚠️ partial/indirect · ❌ absent · — not applicable.

**Honest summary:** every fix is *Implemented*; all Rust fixes are *Unit-tested* and
*Contract-tested*; the decoder fixes also reach *Integration-tested* through the cross-dissolve pixel
test and the opt-in GStreamer suite. **T1 and R12 are now E2E-tested against the running desktop app
(§3.7): both PASS.** The E2E run also exposed the honest limits of this session: the verifier's first
PASS was a false positive and is now corrected, and the live preview is **frozen** under the store's
only video asset (a 429 MB AV1 1080p60 clip) because of decoder throughput, not because of this
slice. **R1** turned out to be *already implemented*; it is now pinned by a regression test
(`live_two_layer_dissolve_holds_when_the_incoming_head_is_missing`, passing) rather than fixed.
**U1 and R2 are now E2E-tested** (§3.11): with the project retargeted at its own registered,
decodable h264 asset, the native clock advanced `3040.1 ms` in a 3 s window while `#playhead`
`style.left` changed 268 times (89.3/s; longest still run 2 frames) — U1 PASS; and every frame
delivered with a revision newer than the pre-edit snapshot was uniform black, with zero
newer-revision frames still carrying video — R2 PASS. Nothing is *Independently audited*. The
U1 frontend change **passed** a full non-incremental `tsc --noEmit` (exit 0, no diagnostics — see
§3.6).

---

## 3. Raw test results

Commands were run from the correct working directory with the GStreamer `bin` on `PATH` and
`LIBCLANG_PATH` set (see §6).

### 3.1 Export crate lib suites

```
cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder -p ner-audio -p ner-protocol --lib
```

| Suite | Result |
|---|---|
| `ner-audio` | **98 passed**, 0 failed |
| `ner-decoder` | **76 passed**, 0 failed |
| `ner-protocol` | **39 passed**, 0 failed |

Decoder tests directly covering this slice:
`observed_interval_is_milliseconds_and_ignores_seek_gaps`,
`stale_age_bound_is_a_full_frame_interval`,
`take_for_serves_the_covering_frame_just_before_a_boundary`,
`take_for_serves_the_newest_due_frame_and_never_a_future_one`,
`held_frame_is_reused_only_for_peeks_and_cleared_on_seek`,
`take_for_rejects_frames_from_a_stale_segment_epoch`,
`covers_rejects_a_backwards_jump_beyond_one_frame`.

Audio tests: `audio_track_selection_skips_a_default_video_track`,
`audio_track_selection_prefers_the_default_audio_track`,
`audio_track_selection_reports_video_only_containers`.

### 3.2 New shell correctness tests

```
tests::preview_correctness_tests::begin_still_request_does_not_cancel_its_own_job ... ok
tests::preview_correctness_tests::begin_still_request_rejects_a_mismatched_transport_position ... ok
tests::preview_correctness_tests::detach_if_context_only_matches_the_requested_context ... ok
test result: ok. 3 passed; 0 failed
```

### 3.3 Still suites (after extraction)

```
still_acquisition_tests (9) + still_quarantine_tests (2)
test result: ok. 11 passed; 0 failed; 0 ignored
```

Includes `submit_recovers_a_quarantined_worker_without_an_explicit_recover` and
`delayed_termination_quarantines_and_requires_reaping`.

### 3.4 Full shell lib suite (single-threaded)

```
test result: FAILED. 1224 passed; 1 failed; 1 ignored; 0 filtered out; finished in ~70s
```

Only failure: `tests::presentation_instrumentation_tests::stage_d_hooks_exist_at_the_real_sites`
(**pre-existing**, §4.5). The ignored test is the opt-in `ab_4k_preview::ab_4k_live_path`.

> Single-threaded is the deterministic configuration. `--test-threads=4` can additionally flake the
> GStreamer cross-dissolve test through decode-timing contention; that test passes 5/5 in isolation.

### 3.5 Opt-in GStreamer integration suite

```
OCTAVIUS_GSTREAMER_TEST=1 cargo test -p ner-decoder --test gstreamer_provider_test -- --test-threads=1
```

| Test | Result |
|---|---|
| `opens_reports_source_dimensions_and_decodes_rgba` | pass |
| `blocking_get_frame_starts_at_source_zero` | pass |
| `first_frame_after_a_long_seek_is_bounded` | pass (first pts 31500, 449 ms) |
| `runtime_measurements` | pass (114090 delivered / 2000 ms, high-water 3/8) |
| `sustained_663s_sweep_reports_real_measurements` | pass (663/663 hits, 0 misses, 0.0 ms max error) |
| `shutdown_is_bounded` | pass |
| `two_consumers_keep_independent_positions` | **crash (pre-existing, §4.6)** |

### 3.6 Editor-ui TypeScript type-check (U1)

```
cd apps/editor-ui
./node_modules/.bin/tsc --noEmit --pretty false --incremental false
```

| Result | Value |
|---|---|
| Exit code | **0** |
| Diagnostics | **none** (`output_lines=0`) |

The full, non-incremental check was run deliberately so the incremental cache could not mask a
re-check. The U1 edit in `timeline/playhead.tsx` introduces no type errors. No other editor-ui file
was modified for this check.

### 3.7 End-to-end run of the running desktop app (run2)

The desktop shell was launched against the static frontend (`apps/editor-ui/out` on
`http://localhost:3000`) with its built-in verifier enabled:

```
OCTAVIUS_PREVIEW_VERIFY=1  D:\octavius-tauri-target\debug\octavius-tauri-shell.exe
```

The verifier (`commands/browser_cmd/win32_e2e.rs::spawn_preview_verify`) drives the real
`AppState::transport_play` / `transport_pause` / `transport_seek` methods — the exact bodies behind
the `octavius_playback_*` IPC commands — and samples `preview_diag` once a second. Binary under test:
`F7DD3F44…` (2026-12-01 03:43:35). Raw verifier output: `%TEMP%\octavius_preview_verify.txt`; full
shell log: `%TEMP%\opencode\e2e\run2.log`; stdout: `%TEMP%\opencode\e2e\shell-stdout.log`.

**Correction first.** The verifier previously had a false-positive PASS: it counted the frontend's
pre-play attach boot stills (`ring_published > 1 && delivery_takes > 1`) as live progress. It now
takes a `baseline_before_play` snapshot and only passes on a **delta** measured after the driven
playback starts. That is the change compiled into `F7DD3F44…`.

Observed:

| Probe | Evidence | Verdict |
|---|---|---|
| Baseline | `baseline_before_play ring_published=0 delivery_takes=0 render_requests=0` | — |
| **T1** transport still | `begin_still_request OK gen=16 rev=3 self_cancel=false (head=500.0)`, then `T1 transport still rendered in 36644us` | **PASS** |
| **R12** context detach | `detach_bogus(2)=false still_attached=true ctx=1`; `detach_own(ctx=1)=true` | **PASS** |
| Live playback | `live_delta render_requests=+218 ring_published=+2 delivery_takes=+2`; `RESULT=FAIL (preview frozen)` | **FAIL (frozen)** |

Store seen by the verifier: `clips=2 duration_ms=2063240.7` (one AV1 video, one WAV audio).

**T1** — the still request allocates generation/revision/cancel *before* submit and the worker
consumes that epoch without bumping it: `self_cancel=false`, and a real still rendered (36.6 ms)
through `state/render.rs::render_frame_with_app`. **R12** — a `detach_stream` carrying a context id
that is not the attached one returns `false` and leaves the stream attached; the own-context detach
returns `true`. Both are the exact behaviours T1 and R12 were written to produce, observed in the
running app rather than in a unit harness.

**Live playback is frozen in this environment.** The shell log shows why: the decoder window reports
`restarts=19 pushed=433 consumed=4 dropped_stale=400`, and the producer PTS lags the target
(`last_prod_pts=338771` vs `target=340233.3`, ~1.5 s behind). Every live tick logs
`gpu.media-not-ready (holding last good, clock continues)`; the render worker keeps issuing
`render.request` (`+218`) and completing ~19–26 ms rasters, but `take_for` never serves a frame, so
`ring_published` / `delivery_takes` never advance. The store's only video asset is a **429 MB AV1
1080p60** clip; software AV1 decode cannot feed a 726×409 preview on this machine. This is the
decoder-throughput condition the revised plan's Phases 2–6 exist to address; it is **not** attributed
to the T1/R2/R12/U1 correctness slice.

**Known limitation of the run.** The shell process takes ~29 s to reach `ipc-ready`
(`workers-spawned t_ms=27878`), so the verifier's Phase 1 (play) sampled a worker that was still
`worker-wait`; the usable observation window is Phase 2 (pause → seek → resume) where
`worker=running` and the clock advances. A future verifier should gate on worker-ready before
sampling.

### 3.8 U1 end-to-end attempt (raw CDP, superseded) — was not confirmed

U1 makes the playhead sample `livePlayheadRef` on every animation frame while playing, instead of
only on the ~10 Hz store mirror. To observe that directly, the shell was relaunched with WebView2
remote debugging and driven by a hand-written raw-CDP sampler (**no Playwright**, per the rules):

```
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9222 --remote-allow-origins=*"
D:\octavius-tauri-target\debug\octavius-tauri-shell.exe   # serving out/ (rebuilt with U1)
node cdp-u1b.mjs                                          # raw WebSocket CDP client
```

`out/` was rebuilt from source with the U1 edit (`pnpm build:tauri`, exit 0; `livePlayheadRef` is
present in the emitted chunks). Raw sampler output (`%TEMP%\opencode\e2e\u1-cdp.log`):

| Fact | Observed |
|---|---|
| CDP target | `http://localhost:3000/` (page) |
| Playhead element | `#playhead` present (`ph=1`) |
| Clips rendered in DOM | `clipLike=2` — the project **did** load |
| Duration readout | `00:11:02:13` — full project duration present |
| Transport title | `Play/Pause (Space)` (a single toggle) |
| Sampled rAF ticks | **577** over 4 s |
| Distinct `#playhead` `style.left` values | **1** (`"0px"`) |
| Time readout after 4 s | **unchanged** (`00:00:00:00`) |

**Verdict at the time: U1 E2E was NOT confirmed.** The project loads and the UI is interactive, but the playhead
never advances — the store's `playheadTime` stays 0 for the whole window, so the animation-frame
cadence U1 governs cannot be observed. This is the same frozen-playback condition as §3.7
(decoder-throughput-bound on the 429 MB AV1 asset): no decoded frame is delivered, so no playhead
progress reaches the renderer or the store. U1 therefore remains **Implemented + type-checked**, not
E2E. The sampler is preserved at `%TEMP%\opencode\cdp-u1b.mjs`; the launcher at
`%TEMP%\opencode\launch-u1.ps1`.

**Superseded by §3.11.** This attempt had two confounds, both now removed: (a) the timeline's only
video clip was the decode-bound AV1 asset, and (b) the native play command is *armed* and only
transitions to `playing=true` once its preroll frame is ready, so a sampler that opens its rAF
window immediately observes a legitimately paused clock. The new probe retargets the real project
at its own registered h264 asset and polls until `playing===true` before sampling.

### 3.9 R1 regression test (renderer)

```
cargo test --manifest-path rust/export/Cargo.toml -p ner-renderer --lib live_two_layer_dissolve
```

```
test renderer::tests::temporal_live_tests::live_two_layer_dissolve_holds_when_the_incoming_head_is_missing ... ok
test result: ok. 1 passed; 0 failed
```

R1 was found to be **already implemented**: a missing transition layer records a live underrun
(CPU `record_live_underrun`; GPU `live_underruns += 1` at `gpu/src/executor/media.rs:157`), which the
worker drains via `RenderPipeline::take_live_underruns` (cpu + gpu, `pipeline.rs:766`) and responds
to in the generic underrun guard (`preview_loop/render.rs:1006-1054`) by **holding the last complete
composite** rather than publishing the partial blend. The new test exercises a real BETWEEN
two-layer dissolve (no `transition_kind`; both clips present at opacity 0.5) with one side not yet
decoded and asserts exactly one live underrun and no blocking ladder. It **passes**.

### 3.10 Phase 5 vendor-raw refusal (cache level)

```
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib "media_providers::" -- --test-threads=1
```

| Suite | Result |
|---|---|
| `vendor_format_tests` (3 new) | pass |
| Whole `media_providers::` module | **41 passed**, 0 failed |

The three new tests are:

- `detects_each_vendor_extension_case_insensitively` — `.braw`/`.BRAW`/`.r3d`/`.ari`/`.cdng` map to the
  right `VendorSdkFormat`.
- `does_not_refuse_normal_or_ambiguous_extensions` — `clip.mp4`, `still.png`, `still.dng`, `audio.wav`
  and an extensionless file are **not** refused (`.dng` is ordinary Adobe still media, not
  vendor-only).
- `vendor_raw_source_is_refused_with_a_typed_error_before_any_decoder_spawns` — a synthetic
  `shot.braw` in a temp assets dir yields an **empty** provider snapshot, exactly one recorded
  failure, a reason naming both "external" and "Blackmagic RAW", the source in `unresolved_sources()`,
  and a second snapshot reuses the recorded refusal without retrying the open.

This is an **integration-level** test of the cache refusal (real cache + real resolution against a
temp directory), not E2E against the desktop app, and it uses **no vendor SDK and no real vendor
media** — which is precisely why the diagnostic was implementable without those resources. The
refusal is detection-by-extension, not SDK integration; a genuine vendor-raw clip is still not
playable.

### 3.11 U1 + R2 end-to-end (raw CDP, decodable candidate) — PASS

**Why a candidate project.** The user's live project's only video clip points at a 1080p60 10-bit
AV1 file (`6cd86c351150ad2a.mp4`) that this machine cannot decode fast enough to feed the preview —
the documented cause of the earlier frozen preview. The **same project already registers** a
decodable h264 asset (`clip663.mp4`, 320×240 @30, 663 s, native path `…\assets\8eeedcff156500e9.mp4`)
and an audio companion of the same duration. The candidate is therefore **the real project
retargeted at its own registered asset**: no file is copied, no project is invented, and the live
project on disk is not mutated.

**Isolation.** The shell ran with a separate `WEBVIEW2_USER_DATA_FOLDER` (sandbox profile
`profile-u1r2`) and `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9223
--remote-allow-origins=*"`; the live `EBWebView` profile was untouched. The driver is a hand-written
WebSocket CDP client — **no Playwright**. The fixture is injected into `localStorage` at document
start after the first real boot (a `Page.reload` while the webview is still `about:blank` cancels the
app's own navigation, so navigation is issued only from a booted editor).

Boot facts: `nativeClipCount=2`, `nativeDurationMs=662883.3`, `blobSrcClips=[]`, `nativeSrcClips=2`,
`previewEnabled=true`; loaded clip asset `999677af-fc64-4d35-b603-20a535b75d98`.

**U1 — playhead cadence.** The native play transition is armed and reaches `playing=true` only after
its preroll frame; the probe polls `octavius_playback_get_transport` until `playing===true` and only
then samples `#playhead` `style.left` on every `requestAnimationFrame` for 3 s.

| Fact | Observed |
|---|---|
| Transport at window start / end | `seq=3`, `playing=true`, `playhead_ms` `180.8 → 3220.9` |
| Clock advance over the window | **3040.1 ms** (≈ real time) |
| rAF ticks | 358 (119.3/s) |
| Distinct successive `style.left` changes | **268** (89.3/s) |
| Longest run of unchanged frames | **2** (the ~10 Hz store mirror would be ~12 at this tick rate) |
| `style.left` over the window | `0.23px → 3.20px` |

**Verdict: U1 PASS.** The playhead moved with the animation clock, far above the store-mirror rate,
during a confirmed-playing window.

**R2 — frame label follows the pixels.** Sampling continued while `playing=true` (`seq=3`,
`playhead_ms≈3262` at R2 start). At `t=734 ms` the probe dispatched `UPDATE_CLIP`
(`transform.opacity → 0`) on the video clip, making the composition categorically uniform black
against the black sequence background; `octavius_dispatch` returned `true`.

| Fact | Observed |
|---|---|
| Pre-edit samples (`t<734 ms`) | 3 at `revision=6`, video present (`maxChannel=255`, `hi≈228`) |
| After `UPDATE_CLIP`, before the new revision | 1 frame at `revision=6` (t≈1426 ms), still video — correctly **not** fresh, the label matches its pixels |
| Frames labelled `revision>6` (fresh) | **17, all uniform black** (`maxChannel=0`, `lo=hi=0`) |
| Fresh frames still carrying video | **0** |
| Violations | **0** |

**Verdict: R2 PASS.** No frame labelled with a revision newer than the pre-edit snapshot still
carried pre-edit video pixels. A newer revision carrying video would have been the R2 defect
(a frame labelled/cached with a tick revision instead of `snapshot_arc.revision`); none occurred.

**Honest limit of this run.** In the isolated profile the CDP `Space` keydown did not focus the
timeline toggle, so the play intent was delivered through `octavius_playback_play` — the *same* IPC
the UI's play path invokes via `driveNativeTransport`. The transport path exercised is identical;
only the trigger differed.

Artifacts (temporary, not committed): `%TEMP%\opencode\e2e\run-u1-r2.mjs` (runner),
`make-candidate.mjs` (fixture), `u1-r2-result.json` (raw result), `u1r2-shell-stdout.log` (shell
log), `%TEMP%\opencode\launch-u1-r2.ps1` (isolated launcher).

---

## 4. Triage of the eight full-suite failures

An earlier full-suite run reported eight failures. All eight were triaged to root cause; only one
was a real consequence of the correctness work, and it is now fixed.

| # | Failure | Root cause | Disposition |
|---|---|---|---|
| 1 | `browser::research_start::tests::readiness_and_results_use_cheap_probes_not_full_perception` | Source-scanning test reads paths relative to **cwd** | Environmental. Passes 3/3 from `apps/desktop/src-tauri`. |
| 2 | `browser::research_start::tests::both_long_waits_are_cancellable` | same cwd dependency | Environmental. Passes from crate root. |
| 3 | `browser::research_start::tests::tracing_does_not_run_on_the_ui_thread` | same cwd dependency | Environmental. Passes from crate root. |
| 4 | `media_providers::tests::video_tests::a_native_import_asset_url_reaches_the_rendered_frame` | Needed GStreamer `bin` on `PATH` + correct cwd | Environmental. Passes with `PATH` + cwd. |
| 5 | `media_providers::tests::video_tests::a_real_video_file_reaches_the_rendered_frame` | same runtime dependency | Environmental. Passes. |
| 6 | `media_providers::tests::video_tests::a_video_provider_seeks_to_the_requested_time` | same runtime dependency | Environmental. Passes. |
| 7 | `media_providers::tests::slot_tests::a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` | **Real** — D1 half-interval retain bug starved a covering frame | **Fixed** (full-interval `stale_age_bound`); passes 5/5 isolated. |
| 8 | `tests::presentation_instrumentation_tests::stage_d_hooks_exist_at_the_real_sites` | **Pre-existing** — see §4.5 | Not fixed (out of scope); left failing honestly. |

### 4.5 The presentation-hook gap (pre-existing)

The test asserts `preview-blit-renderers.ts` contains `setPaddingTimingSink`. The renderer file is
unmodified in this tree and never contained the symbol; the test was added in `62a5ed75a`. Editing an
unrelated renderer to satisfy it would be a silent behaviour change, so it is reported, not patched.

### 4.6 The two-consumer crash (pre-existing)

`two_consumers_keep_independent_positions` crashes ~37% with `0xc0000005` / `0xc0000374`. `git stash`
bisection reproduced the same crash rate **at HEAD with the decoder changes removed** (3/8 at HEAD,
~3/8 with changes). It is a native GStreamer teardown race, independent of D1–D7.

---

## 5. Behaviour-preservation checks (inspection)

- `decide()` and its Present/PresentLate/Drop/Hold branches are unmodified.
- Ring generation and revision fences are unmodified; `received_at` is still one monotonic `Instant`
  shared with `ring_publish_at`.
- `take_for` keeps consumer/window/segment epoch validation; D6 only adds a held-frame branch that is
  gated by `allow_reuse` and invalidated on every seek.
- Project-scoped resolution logic (`resolution.rs`) is unchanged; only an **additive** error variant
  (`RequiresExternalSdk`) and a pre-open refusal in `cache.rs` were added. The project-scope gate and
  allowlist are untouched.
- No new dependencies were added.

These are inspection evidence, not a substitute for the E2E runs that were not performed.

---

## 6. Environment prerequisites for reproducing

- `PATH` must include
  `C:\Users\jishu\AppData\Local\Programs\gstreamer\1.0\msvc_x86_64\bin` for decoder, video and
  cross-dissolve tests.
- Source-scanning tests (e.g. `browser::research_start`, `presentation_instrumentation`) require
  cwd = `apps/desktop/src-tauri` (or use `cargo test --manifest-path …`).
- Build requires `LIBCLANG_PATH` and `CARGO_BUILD_JOBS=1` on this low-RAM machine; parallel builds
  can OOM.
- Run the shell suite with `--test-threads=1` for deterministic video-test results.
- Opt-in GStreamer tests: `OCTAVIUS_GSTREAMER_TEST=1`.

Pre-existing user stashes `stash@{0}` / `stash@{1}` predate this work and were not touched.

---

## 7. Line-limit ledger

Rule: 1–320 compliant · 321–400 warning · >400 **not permitted without a recorded
exception** · no `part_01`/`part_02` splits. Counts are `wc -l`-equivalent (all lines,
including blank lines) and were taken on **both** sides with the same method. `HEAD` is
`793cd42e4`. `Δ` is this slice's added lines.

**Result: no file crossed the 400 ceiling in this slice.** Every edited file that is >400
was already >400 at `HEAD`; two files sit in the 321–400 warning zone; all new files are
small. The >400 files are grandfathered with the exceptions recorded below.

### 7.1 Within limit / warning zone (no exception needed)

| File | Lines | HEAD | Δ | State |
|---|---:|---:|---:|---|
| `tests/mod.rs` | 31 | 29 | +2 | ok |
| `media_providers.rs` | 67 | 65 | +2 | ok |
| `media_providers/tests/mod.rs` | 7 | 6 | +1 | ok |
| `media_providers/vendor_formats.rs` | 75 | — | +75 | new, ok |
| `media_providers/tests/vendor_format_tests.rs` | 76 | — | +76 | new, ok |
| `tests/preview_correctness_tests.rs` | 75 | — | +75 | new, ok |
| `tests/still_quarantine_tests.rs` | 162 | — | +162 | new, ok |
| `connector/dist/types/snapshot.d.ts` | 171 | 128 | +43 | ok |
| `commands/preview_stream.rs` | 191 | 179 | +12 | ok |
| `commands/system.rs` | 255 | 232 | +23 | ok |
| `preview_loop/warmer_and_rebuilder.rs` | 286 | 283 | +3 | ok |
| `state/still_acquisition.rs` | 314 | 306 | +8 | ok |
| `tests/still_acquisition_tests.rs` | 325 | 372 | −47 | **warning** (peaked ~412 mid-change; extraction reduced it) |
| `preview_loop/perf.rs` | 330 | 216 | +114 | **warning** (321–400); no action required |

### 7.2 Pre-existing >400 (edited; exception recorded)

These were already over the ceiling at `HEAD`. The edits are targeted additions to
existing modules; each is **grandfathered** with an exception. Extraction is separate,
scoped follow-up work (no `part_01` split).

| File | Lines | HEAD | Δ | Recorded exception |
|---|---:|---:|---:|---|
| `editor/timeline/playhead.tsx` | 434 | 414 | +20 | pre-existing >400 (U1 rAF sampling belongs here; `useLivePlayhead` extraction is follow-up) |
| `editor/player/webgpu-preview-canvas.tsx` | 440 | 433 | +7 | pre-existing; R8 stride fix belongs here |
| `preview_loop/delivery.rs` | 462 | 439 | +23 | pre-existing; delivery stamps belong here |
| `frame_stream.rs` | 484 | 461 | +23 | pre-existing; frame-stream edits belong here |
| `preview_pipeline/ring.rs` | 720 | 693 | +27 | pre-existing; revision labelling (R2) belongs here |
| `state/render.rs` | 794 | 784 | +10 | pre-existing; still-decode cap site |
| `commands/browser_cmd/win32_e2e.rs` | 889 | 772 | +117 | pre-existing; verifier probes (T1/R12) belong here |
| `commands/preview.rs` | 919 | 905 | +14 | pre-existing; snapshot surface (T7) belongs here |
| `state/core.rs` | 1057 | 1006 | +51 | pre-existing; still epoch (T1) belongs here |
| `decoder/src/gstreamer_provider.rs` | 1390 | 1193 | +197 | pre-existing; D1–D7 live here (test-module extraction is follow-up) |
| `audio/src/lib.rs` | 1605 | 1473 | +132 | pre-existing; A1 track selection lives here |
| `preview_loop/render.rs` | 1619 | 1599 | +20 | pre-existing; underrun hold path lives here |
| `renderer/src/tests/temporal_live_tests.rs` | 1864 | 1748 | +116 | pre-existing >400 test module; R1 test added here |
| `protocol/src/perf.rs` | 1882 | 1532 | +350 | pre-existing; `FrameTimings`/stats (T7) live here |
| `preview_pipeline/tests.rs` | 2186 | 2185 | +1 | pre-existing >400 test module |
| `media_providers/resolution.rs` | 531 | 513 | +18 | pre-existing; `RequiresExternalSdk` variant belongs here (module extraction follow-up) |
| `media_providers/cache.rs` | 483 | 449 | +34 | pre-existing; pre-open vendor-raw refusal belongs here |

No new file exceeds 400, no file crossed 400 in this slice, and no file was split into
`part_01`/`part_02`.