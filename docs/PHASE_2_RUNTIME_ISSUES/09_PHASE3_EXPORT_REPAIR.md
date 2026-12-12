# Phase 3 — Export Repair (Issue #11)

Date: 2026-12-13. Implementer: OpenCode.
Baseline: `d92ecf241` (codex/phase2b-color-matte, after Phase 2 acceptance).
Fix commit: `3cd1d99b5cfb62d6d10de10de15912d0ab4769d5`
(`fix(export): defer Queue until Start and drop unsupported native buffer size`).
This report is committed separately on top of the fix.

## Scope

Issue #11 only: export queue/settings contract and output integrity. No export
architecture redesign, no playback/sequence-timebase/UI work beyond the two
confirmed defects below. Two further findings (Acceleration/GPU selection,
mark-range handling) are documented with evidence and explicitly **not**
fixed here — see Limitations.

## Confirmed defects and fixes

### 1. Queue started rendering immediately (frontend)

- `use-export-workspace.ts` `start("queue")` called the same `startExport`
  path as Export, then merely opened the queue panel. The Queue button title
  even read "Start export and open the queue" (`bottom-bar.tsx`).
- Professional reference (DaVinci Resolve Deliver page): Queue/Add-to-Render
  defers rendering until an explicit Start/Render action.
- Fix (frontend only, native exporter unchanged): `start("queue")` now
  enqueues a local `QueuedJob` snapshot (`job-tracking.ts`
  `enqueueJob`/`dequeueJob`) and opens the panel; nothing reaches
  `octavius_export_start`. The queue panel shows the entry as Queued with
  Start/Remove actions; Start dequeues and launches via the shared
  `launchExport` path. Bottom-bar count/title updated accordingly.

### 2. Buffer Size silently ignored for the native H.264 backend

- Pipeline copies `buffer_size_kb` into the native `EncoderRequest`
  (`pipeline.rs:763`), but `NativeH264Backend::build_config`
  (`h264-backend/src/adapter.rs:134-172`) never uses `buffer_kb`, and
  `ner_h264enc::EncoderConfig` (`h264enc/src/lib.rs:137-172`) has **no**
  VBV/buffer field at all. Wiring it would change the encoder's rate-control
  core — out of narrow scope.
- Fix (honest gating, matching the existing UnsupportedRow pattern):
  `coerceConfig` drops `bufferSizeKb` when `backend === "native-h264"` (the
  FFmpeg path keeps it — the muxer emits `-bufsize`, `rate_control.rs:173-181`),
  and the Video panel replaces the Buffer Size field with an UnsupportedRow
  ("Not supported by the native H.264 encoder.") for that backend.

## Settings-to-encoder propagation evidence

Traced UI config → `startArgsFromConfig` (`export-client.ts:123-145`, whole
config object on the wire) → `octavius_export_start`/`queue_native_export`
(`export.rs:621,662`) → frozen snapshot + `ExportSettings` → `run_export_job`
(`pipeline.rs`).

| Setting | FFmpeg backend | Native H.264 backend |
| --- | --- | --- |
| container/codec/audio codec | validated at command boundary (`export.rs:690-850`), mux profile | restricted to MP4/H.264 by config validation (`export_config.rs:231-239`) |
| profile / level / pixel format | `-profile:v`/`-level`/`-pix_fmt` token-gated (`rate_control.rs:200-219`) | mapped in adapter (`adapter.rs:60-88,134-172`) |
| rate control, target/max bitrate | `-b:v`, `-minrate`, `-maxrate`, `-bufsize` (`rate_control.rs:160-184`); nvenc `-rc` when a HW encoder is resolved | CBR/VBR/CQ mapped to `NativeRateControl` (adapter) |
| buffer size | honored (`-bufsize`, above) | **received but ignored — no encoder field** → now dropped/gated in UI (fix 2) |
| quality (CQ) | `-crf` mapped from 0-100 scale (`rate_control.rs:113-126`) | CRF scale mapping (`adapter.rs:53-58`) |
| preset | `-preset` from config, else encoder default (`profiles.rs:1322-1329`; H.264 default `ultrafast` when unset, `profiles.rs:1238-1244`) | speed/balanced/quality mapping (`adapter.rs:69-76`) |
| GOP size | `-g` (`rate_control.rs:187-196`) | `gop` in request |
| **acceleration / GPU** | **stored in `EncodeOptions` (`muxer/lib.rs:230`) but never read anywhere** — encoder is always first available from `preferred_encoders` (`libx264` first, `profiles.rs:518-608`). See Limitations. | n/a (CPU encoder) |
| output directory/filename | job `output_path` (display/suggested name); worker always renders to Rust-owned `%TEMP%/native-export/{job_id}.mp4` (`export.rs:940-947`) | same |

## Tests (this phase, red→green at contract level)

`apps/editor-ui/tests/export-workspace-contract.test.ts` — **16/16 pass**
(12 pre-existing + 4 new):
- `local queue helpers append and remove without mutating the source list`
- `coerceConfig drops bufferSizeKb for native-h264 but keeps it for ffmpeg`
- `Queue defers rendering; Start is the only path from a queued entry to launch`
  (source-pattern: queue branch enqueues and never calls launch/startExport;
  startQueued dequeues before launching)
- `queue panel, bottom bar and video panel expose the deferred/unsupported states`

`pnpm typecheck` — pass. Production webpack build
(`tsc -p ../../connector/tsconfig.json` + `next build --webpack`,
`NODE_OPTIONS=--max-old-space-size=2560`, telemetry off) — pass; assembled
`out/` verified to contain the new UI strings.

## Runtime verification (autonomous, pipeline level)

Desktop click-through was **not** performed (see Limitations). The native
pipeline was exercised directly, sequentially, on this machine:

Targeted `ner-runtime` tests (debug, `CARGO_TARGET_DIR=D:\octavius-tauri-target`):
- `phase6_native_h264_config_reaches_the_encoded_file` — **pass**: native
  backend encodes a real file (104,052 bytes, 30 frames), ffprobe inside the
  test asserts h264 + aac; WebM/VP9+native refused by validation.
- `exported_audio_is_audible_and_not_silent` — **pass**: mean_volume −21.1 dB.
- `media_export_contains_the_source_picture_and_sound` — **pass**.
- `verified_cross_dissolve_transition_exports` — **pass** (transition survives).
- `geometry_masks_still_render_without_a_matte_provider` — **pass** (masks survive).
- `matte_backed_export_requests_and_applies_staged_frames` — **pass** (matte survives).
- `phase0_real_timeline_exports_a_valid_file_and_the_caption_reaches_pixels`
  — **pass** (caption differentially reaches pixels).

Harness export (`export_profile` example, 1 run, 1920×1080@30, 150 frames,
testsrc2 + 440 Hz sine, output in diag TEMP): wall **38,080.5 ms** (debug
build; includes per-frame scene rendering — not comparable to ffmpeg-direct
timings), 14,171,872 bytes. One harness artifact warning: the video fixture
clip has no audio track, so the mixer logged a decode warning for it; the
sine audio clip still exported audibly.

### Output verification matrix (ffprobe 8.1.2)

| Output | Video | Audio | Duration / sync |
| --- | --- | --- | --- |
| Harness FFmpeg export (`out-0.mp4`) | h264 Constrained Baseline L4.0, 1920×1080, yuvj420p, 30/1 fps, 150 frames read, 22.47 Mbit/s | aac LC, 48 kHz stereo, 192 kbit/s, audible (−21.1 dB mean) | video 5.000 s, audio 5.000 s, both `start_time=0.000` → A/V offset 0.000 s |
| Native backend (phase6 test) | h264 (test-probed) | aac (test-probed) | file > 1000 bytes asserted; per-stream durations not separately printed |
| Phase 2 diag export (`exported-video.mp4`, pre-Phase-3 binary) | h264 Constrained Baseline, 1920×1080, 30 fps, 150 frames, 5.000 s, video-only | none — correct: diag project has no audio clips | matte pixel (58,130,244) vs target #3b82f6 (59,130,246) reproduced this session; Phase 2 result intact |

Note on profile: with no config preset the muxer defaults H.264 to
`ultrafast` (`profiles.rs:1240`), and libx264 ultrafast emits Constrained
Baseline. This is observed behaviour of the current defaults, recorded here,
not changed in this phase.

### Hardware vs software encode benchmarks (measured, separated)

- **Product path**: only software encoding is reachable today. The
  Acceleration/GPU settings are stored but never consulted (see propagation
  table), so there is no product hardware-encode timing to report — claiming
  one from the flag would be inference, which the phase gates forbid.
- **External reference only** (pinned ffmpeg 8.1.2, same 5 s testsrc2 source,
  decode+encode, `ffprobe`-verified encoders present): libx264 ultrafast
  CRF 18 = **1,088 ms** (11.8 MB); h264_nvenc p4 = **1,373 ms** (1.6 MB,
  different default quality/bitrate). Five-second clip: process startup
  dominates; treat as order-of-magnitude only.

## Isolation / hash evidence

- Diag desktop shell launched once (production frontend, port 3212, diag
  identifier/profile, `tauri-phase3.log`): startup verified (PID 37764,
  `shell v0.1.0`), window idled, then stopped by the implementer at the
  user's "do it on your own" instruction. No UI clicks were performed.
- UAT project SHA-256 before/after: `8814C4F0…FDD0CA5` — **unchanged**.
- Real shared preview-cache index: `2329071A…E86CCDCA` — **unchanged**
  throughout this phase (baseline preserved).
- All exports written under diag TEMP (`phase3-profile/`) or test-owned temp
  dirs cleaned up by the tests themselves. Rust export crates untouched by
  this phase's diff (frontend-only fix), so Phase 2's executor correction is
  not regressed by construction; matte pixel re-verified above.

### Addendum (2026-12-13, at Phase 3 acceptance): real-cache baseline chain

The preserved baseline moved several times before this phase. Full chain for
the real shared preview-cache index (`%LOCALAPPDATA%\OctaviusStudio\cache\
preview-render\v1\index.json`, 577,996 bytes throughout the recorded hops):

- `5551C9F6…` → `76E6B29F…` — changed 17:18 by an unidentified pre-handoff
  run (`01_ISSUES_TRACKER.md:584-585`).
- `76E6B29F…` → `86B53FCD…` — 22:35:54, non-diagnostic instance
  (`07_PHASE1_PLAYBACK_REPAIR.md:174`).
- `86B53FCD…` → `AFCA0255…F54A` — 23:04:54, the user's own bat launch on the
  real profile, before the Phase 2 diag session
  (`08_PHASE2_ADJUSTMENT_REPAIR.md:79-83`). This was the baseline recorded
  at Phase 2 acceptance.
- `AFCA0255…F54A` → `2329071A…E86CCDCA` — file mtime **2026-12-12 23:33:51**,
  size unchanged. First recorded at the Phase 3 start checks (23:39, same
  evening, Phase 2→3 handoff). **Attribution for this hop is inconclusive
  from available evidence**: the diag index was last written 23:26:33 that
  evening (Phase 2 diag session) and diag PID 28168 was no longer running
  when checked, which is consistent with a brief real-profile launch around
  the handoff but does not prove one. Diag runs otherwise write only the
  diag index — re-verified during this phase (diag index rewritten
  23:51:38 during the Phase 3 diag launch while the real index kept its
  23:33:51 mtime and hash).

From 2026-12-12 23:33:51 onward the baseline is `2329071A…E86CCDCA`,
preserved unchanged through all Phase 3 work and re-verified at acceptance
(2026-12-13). The UAT project hash `8814C4F0…` never changed in any hop.

## Limitations / documented, not fixed

1. **Acceleration and GPU-encoder settings do not reach the encoder.**
   `config.video.accel` is copied into `EncodeOptions` (`muxer/src/lib.rs:230`)
   and the field is declared (`rate_control.rs:86`), but no code reads it;
   encoder resolution always walks `preferred_encoders` (`profiles.rs:598-608`,
   libx264 first). `config.video.gpu` is likewise unused in the export
   crates. Correct wiring is an encoder-resolution design decision — the
   muxer comment (`profiles.rs:590-597`) records that silent HW substitution
   previously broke exports (nvenc preset semantics) — so per the phase
   scope rule this is documented here, not changed. Recommended follow-up:
   approval-gated change to honour accel/gpu in `resolve_encoder` with
   per-encoder preset translation, or honest UI gating until then.
2. **Desktop UI click-through not verified.** Queue deferral and the buffer
   gate are proven by contract/source tests and bundle inspection, and the
   diag shell startup is verified, but no human click of Queue→Start was
   recorded this phase. A two-minute manual check in the diag window
   (Queue shows Queued with no Running job; Start renders) is recommended
   before merging the codex baseline to main.
3. **Mark in/out vs exported range (observed, not changed).** The frontend
   always sends explicit `rangeInMs: 0`, `rangeOutMs: source.durationMs`
   (`export-client.ts:141-142`), and the worker window resolves the explicit
   range when present (`export.rs:972-988`), so marks do not shorten
   workspace exports. Diag project marks are null; exported duration matched
   the full 5 s sequence. Recorded for the sequence-timebase workstream.
4. Generic effect-stack survival beyond transitions/masks/mattes/captions/
   audio/picture was not separately exported this phase (diag project
   contains a single colour-matte clip; pipeline tests above cover the
   listed features). Adjustment Layer behaviour rests on the Phase 2
   executor fix and tests, untouched here.

## State separation

- **Implemented**: Queue deferral; native-backend buffer gating.
- **Unit/contract-tested**: yes (16/16 frontend contract tests, typecheck,
  production build).
- **Integration/runtime-verified**: pipeline level (7 targeted ner-runtime
  tests + harness export + ffprobe matrix + external encode reference).
- **Desktop-UI verified**: shell startup only; click-through pending (item 2).
- **Release-qualified**: no. This remains a codex-baseline repair commit
  (`3cd1d99b5`), not merged to main.
