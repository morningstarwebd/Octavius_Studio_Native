# EA-02 / F-02 Progress Report — Fractional FPS Precision in Export Pipeline

| Field | Value |
|---|---|
| Implementation | EA-02 / F-02 (from `docs/Production_Audit/Audit_01.md`) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 05:55:29 +05:30 (IST) |
| Predecessor | EA-01 accepted by reviewer as structurally fixed (test execution still pending GStreamer runtime; see EA-01 report) |
| Status | **Implemented · Compiled · Leaf/runtime/TS tests EXECUTED and passing · Shell tests compiled, execution blocked (known GStreamer DLL absence) · Not runtime-qualified** |
| Next step | Awaiting human review before EA-03. EA-03 **not** started. |

## 1. Confirmed root cause

Rational frame rates (24000/1001, 30000/1001, 60000/1001) were rounded to
integers at the frontend adapters, then carried as `u32`/`f64` through the
Tauri request, native queue, runtime frame clock, audio slicing, encoder
request, and muxer — so 23.976fps exported as 24fps (≈86 frame positions/hour
of drift).

## 2. Conversion points found and fixed

| # | Location | Was | Now |
|---|---|---|---|
| 1 | `tauri-export-adapter.ts` | `fps: Math.round(snapshot.fps)` | Sends exact `fpsNum/fpsDen` from snapshot; integer `fps` retained as legacy mirror only; range ms computed rationally |
| 2 | `export-workspace/export-client.ts` `startArgsFromConfig` | `Math.round(config.video.frameRate …)` | `rationalFromFrameRate()` preset-exact pair sent as `fpsNum/fpsDen` |
| 3 | `export-workspace/source-metadata.ts` | float `fps` only | `fpsNum/fpsDen` from persisted sequence timebase (milli fallback) |
| 4 | `render/export/snapshot.ts` | frames from float `fps` | `sequenceFrameRate()` from `rootSeq.timebase`; frames via exact rational division; snapshot carries `fpsNum/fpsDen` |
| 5 | `octavius_export_start` / `queue_native_export` | `fps: u32`; config branch `frame_rate.round() as u32` | `fps_num/fps_den: Option<u32>` params; precedence explicit pair > config (`rational_from_f64`) > frozen sequence timebase (historical override) > legacy int `(fps,1)` |
| 6 | `ExportRequest` (shell queue) | `fps: u32` | `fps_num/fps_den: u32` canonicalized at submission |
| 7 | `resolve_export_window` (shell) | float `fps` frame math | i128 microsecond integer math `(us·num)/(1000·den)`, floor/ceil exact |
| 8 | `ExportSettings` (ner-protocol) | `fps: u32` authoritative | Added `fps_num/fps_den` (serde default 0 = unset); `frame_rate_rational()` authoritative; `rational_from_f64()` preset snap; `to_settings()`/`from_settings()` rational-exact |
| 9 | `pipeline.rs frame_time_ms` | `(start+idx)/fps_u32 · 1000` float | i128 rational per-frame: `frames·den·1000/num` (frame 24000 @24000/1001 = exactly 1,001,000 ms) |
| 10 | `pipeline.rs slice_audio_to_window` + audio mixer `export_range` tuple | float seconds from int fps | Integer sample math `frames·den·rate/num` at both sites |
| 11 | `VideoEncoder` (ner-encoder) | stored `fps: u32` | Stored canonical pair; `new_with_frame_rate` |
| 12 | `Mp4Muxer` (ner-muxer) | ffmpeg `-framerate/-r {int}` (8 sites) | `fps_num/fps_den` fields; `fps_arg()` emits `24000/1001` (plain int when whole — byte-identical legacy args); `new_with_frame_rate` |
| 13 | Native `EncoderRequest` | `fps_num = fps·1000, fps_den = 1000` from rounded int | Exact settings pair |
| 14 | `ExportExpectation` (validate.rs) | `fps: u32` tolerance | `fps_num/fps_den`; exact frame-ms tolerance |
| 15 | `job.rs` (legacy runner) + `bake_job.rs` + `BakeSettings` | int fps throughout | Same rational migration (settings pair / bake pair); bake lavfi `-r` rational |

Compatibility: integer rates are `(n, 1)` everywhere; pre-EA-02 clients that
send only integer `fps` (or a float-rate config) resolve through the legacy
fallbacks with unchanged behaviour. Legacy integer fields remain as derived
mirrors only, never authoritative when a pair is present.

## 3. Exact changes

19 files modified (diffstat includes the previously accepted EA-01 changes
in `export.rs`/`worker_clock_tests.rs`/`tauri-export-adapter.ts`):

- Shell: `apps/desktop/src-tauri/src/commands/export.rs`, `…/commands/vcs.rs` (+4, historical call passes `None,None`), `…/tests/worker_clock_tests.rs`
- TS: `render/tauri-export-adapter.ts`, `render/export/snapshot.ts`, `render/export/types.ts`, `export-workspace/export-client.ts`, `export-workspace/source-metadata.ts`
- Rust export crates: `protocol/src/messages.rs` (+130), `protocol/src/export_config.rs`, `muxer/src/lib.rs`, `encoder/src/lib.rs`, `audio/src/lib.rs`, `runtime/src/pipeline.rs`, `runtime/src/job.rs`, `runtime/src/bake_job.rs`, `runtime/src/validate.rs`, `runtime/src/baseline_recovery_tests.rs`, `runtime/examples/export_profile.rs`

## 4. Regression tests added

- `ner-protocol` (`messages::tests`): preset snap for 24000/1001, 30000/1001,
  60000/1001, 23.976/29.97/59.94 floats, 24/1, 25.5→51/2; pair-wins-over-legacy.
- `ner-muxer` (`frame_rate_tests`): ffmpeg arg is exact rational for
  fractional rates, plain integer for whole rates, canonicalization.
- `ner-runtime` (`pipeline::tests::frame_time_preserves_fractional_rates_ea02`):
  frame 24000/30000/60000 at */1001 = exactly 1,001,000 ms; 24/1 unchanged;
  offset windows exact.
- Shell (`export.rs::path_tests::export_window_preserves_fractional_rates_ea02`):
  windows `(24,48,24)` @24000/1001 for 1001–2002 ms (integer 24 would give
  start 23), `(30,60,30)`, `(60,120,60)`, `(24,48,24)` @24/1.

## 5. Attempt log

| # | Attempt | Result |
|---|---|---|
| 1 | Investigation trace (grep/read across TS, shell, protocol, runtime, muxer, encoder, audio, validate, bake, job) | 15 conversion points identified (table §2) |
| 2 | Implement protocol → muxer/encoder → audio → validate → pipeline/job/bake → shell → TS | Complete |
| 3 | `cargo check -p ner-runtime --all-targets` | Pass (exit 0); one unused-var warning in bake_job, cleaned |
| 4 | `cargo check` shell `--all-targets` | **Failed-compile:** `///` doc comments inside fn parameter list (invalid attribute) — error in edited code |
| 5 | Fix doc→plain comments, rerun shell check | **Pass — exit 0** (invocation-local `LIBCLANG_PATH` workaround as EA-01) |
| 6 | `cargo test -p ner-protocol ea02/rational` | **2 passed** |
| 7 | `cargo test -p ner-muxer ea02` | **2 passed** |
| 8 | `cargo test -p ner-runtime ea02` (single attempt, per instruction) | **1 passed** (`frame_time_preserves_fractional_rates_ea02`) |
| 9 | Regression sweep: pipeline `frame_time` (2), `audio_window_slice` (3), `failed_validation` (1); audio `streaming_export_range` (1); protocol lib full (54) | **All passed** |
| 10 | TS contract tests (`export-workspace-contract`, `native-export-driver-contract`) | **21/21 passed** |
| 11 | Shell EA-01/EA-02 tests execution | Not attempted repeatedly per instruction — same shell test binary known blocked by missing GStreamer DLLs (EA-01 attempt 5/6). Tests compiled via `--all-targets` check. |

**Total attempts: 11** (1 investigation, 1 implementation, 2 checks failed/fixed,
1 check pass, 4 test executions, 1 regression sweep, 1 TS run).

## 6. Verification results — exact

- Shell `cargo check --all-targets`: **exit 0**.
- ner-protocol: EA-02 tests 2/2 pass; full lib suite **54/54 pass**.
- ner-muxer: EA-02 tests 2/2 pass.
- ner-runtime: EA-02 frame-time test pass; touched existing tests
  (frame_time_offsets, audio_window_slice ×3, failed_validation) pass.
- ner-audio: `streaming_export_range_matches_reference_slice` pass.
- TS: export-workspace + native-export-driver contracts **21/21 pass**.
  (tsx runtime tests; no full `tsc` typecheck run.)
- Shell unit tests (EA-01 ×3 + EA-02 ×1): **compiled, not executed** —
  GStreamer runtime DLL absence (known, per reviewer instruction not to
  spend more time on it). No runtime export qualification claimed.

## 7. Remaining integer/float FPS conversions in the export path (reported)

1. `octavius-playback/src/export_chain.rs` — separate chain with `fps: u32`
   config; frames/frame-ms from integer fps; uses legacy encoder/muxer
   constructors. Playback-adjacent; not migrated (constraint).
2. Evaluator internals consume float `FrameContext.fps` (now the derived
   exact ratio): `evaluation/src/effect_eval/context.rs:90` rounds it
   internally (`fps_u = fps.round()`), plus word/typography frame math.
   Not authoritative for container timestamps.
3. Decoder providers use per-source float fps (source media rate domain,
   separate from timeline rate).
4. `curves/src/time.rs` — float fps → milli frame conversion (keyframe domain).
5. `BakeSettings.fps` integer wire field retained; external connector senders
   must send the pair for fractional bakes (bake_job resolves pair-or-int).
6. `ExportConfiguration.video.frame_rate: f64` remains on the wire; converted
   exactly for standard rates at the command boundary (`rational_from_f64`),
   milli-rational otherwise.
7. `ExportSnapshot.fps: f64` / scene `fps: f64` — derived exact-ratio mirrors.
8. TS timeline domain (clip display/trim in float ms) unchanged by design.

## 8. State summary (eight-state rule)

Implemented · Unit-tested: **executed and passing for protocol/muxer/runtime/
audio/TS contracts; shell tests compiled-not-executed** · Contract-tested:
TS wire contracts pass · Integration-tested: partial (crate-level) ·
E2E-tested: no · Independently audited: no · Deferred: shell test execution
(GStreamer), export_chain migration · Not implemented: items in §7 (reported,
out of scope).

**Stopping here. EA-03 not started, pending review.**
