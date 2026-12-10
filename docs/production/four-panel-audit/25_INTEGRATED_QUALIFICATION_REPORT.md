# 25 â€” Integrated four-panel qualification report

Status: **first integrated pass executed** (in-process chain + real-shell CDP
run). This is a qualification record, not a release acceptance: several
acceptance areas remain PARTIAL or NOT RUN (see matrix). No production code
changed in this pass except test/harness files; HEAD `ecfa5ad0a` (`gstreamer`),
nothing committed.

## 1. Method

Two layers, both over the real code paths:

- **Phase A (in-process chain)** â€” `tests/integrated-four-panel-workflow.test.ts`
  drives two real `EngineStore` instances (UI leg + native-leg surrogate)
  through the real `createEditorDispatcher` facade and the real
  `createNativeContentRouter` (mailbox, classification, D16 snapshot), with an
  injected invoke applying each serialized command to the surrogate store.
  Hops: Project Media import (linked A/V) â†’ Source Monitor marks + trim to
  window â†’ Timeline split/keyframe/delete/undo/redo â†’ Preview transport
  (playhead clamp, playing flag) â†’ persistence JSON round-trip.
- **Phase B (real shell)** â€” debug shell rebuilt (3m08s, warnings only) with a
  same-day frontend export, launched with WebView2 CDP on 9222, driven by
  `verify/integrated-qual-live.mjs` (adapted copy of `gst-preview-live.mjs`):
  real file-input import of `clip663.mp4` (29.4 MB), double-click timeline
  insert, 30 s playback sampling, frame-step key, scrub seek, and a read-only
  persistence readback. Raw output: `verify/integrated-qual/report.json` +
  screenshots `01-import.png`, `02-timeline.png`, `03-playback.png`.

Launch environment note (reproduced): the shell exits `0xC0000135`
(STATUS_DLL_NOT_FOUND) unless the GStreamer bin dir is on PATH. With
`PATH` augmented + `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`
it starts cleanly and shut down cleanly (CloseMainWindow, port 9222 released,
zero leftover processes). The frontend was served by the pre-existing Next dev
server on :3000 (not started or modified by this pass).

## 2. Phase A results

2/2 tests pass. Content state (clips/tracks/keyframes, compared on a
minted-id-canonical projection) converged on both legs after every hop.

Recorded qualifications discovered while running it:

- **Split minted ids diverge by design.** `SPLIT_CLIP` mints segment and
  link-group ids inside the reducer, so two stores applying it independently
  differ until the production hydrate unifies them on native ids. The test
  compares ranges/trims/membership strictly and ids only through the
  projection.
- **Local-leg frozen-command limitation (pinned, not fixed).** Mutating a
  caller-owned clip object after dispatch corrupts the local projection
  (nested `display` is shared; the reducer shallow-copies the clip). The
  facade contract deliberately pins same-object identity for the local leg
  ("frozen command", enforced by `editor-dispatch-facade-contract.test.ts`),
  so this is a caller-discipline limitation. The deferred native leg is
  protected by the D16 snapshot (asserted in-chain).

## 3. Phase B results (real shell, 2026-12-08T23:34Z run)

| Step | Result | Evidence |
|---|---|---|
| GATE | PASS | `__TAURI_INTERNALS__` present, timeline + canvas mounted |
| IMPORT | PASS | `clip663.mp4` imported via real `#file-input`; native asset path under appdata project |
| TIMELINE | PASS | double-click inserted a clip with `nativePath`; 39 native clips total in the shared qualification project, all with on-disk paths |
| PLAYBACK | PASS | 30 s sustained: 568 frames published, 568 present_on_time, 2 dropped (startup ramp), achieved ~20.4 fps late samples, `playing=true`, transport advanced |
| FRAME_STEP | PASS | ArrowRight changed transport state |
| SCRUB_SEEK | PASS | seek to 45,000 ms landed within 500 ms |
| GSTREAMER_HEALTH | PASS | `gstreamer_reason` null in all 15 samples; `last_error` empty |
| PERSISTENCE_READBACK | PASS | `octavius_get_project` returned 39 clips, 39 with `nativePath` |

Console errors during the run (non-fatal, recorded): two 404 resource loads
(dev server) and one refused `ws://127.0.0.1:9876` connection.

Telemetry wart (recorded, not a playback failure): the perf-snapshot
`transport.playhead_ms` read 0 in every sample while
`octavius_playback_get_transport` advanced normally. Frame publication and
presentation counters were consistent throughout (sidecar registered ==
removed_acknowledged, depth returns to 0; resources accounting grew
11.9 MB â†’ 82.7 MB over the 30 s, consistent with ring/resource retention, no
leak signal in the balanced counters).

## 4. Regression gates (this pass, freshly measured)

| Gate | Result |
|---|---|
| `npm run typecheck` | exit 0 |
| Full editor-ui suite | **4,227 passed, 0 failed** (4,225 + 2 new) |
| octavius-core | **290 passed, 0 failed** |
| octavius-app | **278 passed, 0 failed** (+11 integration) |
| Shell debug build | exit 0 (5 warnings) |
| Frontend export (`build:tauri`) | exit 0 |

## 5. Acceptance matrix

| Area | Criterion | Status |
|---|---|---|
| Project Media | import + metadata + native persistence | **PASS** (Phase B import/metadata/nativePath; Phase A chain) |
| Project Media | thumbnails, relink, asset deletion | NOT RUN in shell (unit/contract coverage exists) |
| Source Monitor | In/Out + timeline handoff | **PASS** (section 10: interactive load/play/step/In-Out/Insert/Overwrite in shell; SM-1 stepFrame wedge found + fixed) |
| Source Monitor | source playback/seeking in shell | **PASS** (section 10) |
| Timeline | multi-track, linked A/V, undo/redo, gestures | **PASS for D10/D24 pointer paths** (section 9); other gestures rest on unit/contract evidence |
| Preview | sustained playback, seek stability | **PASS** for single-source 30 s (Phase B) |
| Preview | multi-source sustained stress, A/V sync measurement | **PARTIAL** — sync/seek/restart PASS, sustained fps 15.3 < 24 threshold FAIL (section 12) |
| Persistence | save/open state integrity | **PARTIAL** (JSON round-trip + native readback; no quitâ†’reopen fresh-process cycle) |
| Persistence | autosave recovery, unexpected termination | **PASS** — force-kill cycle restored identical state (section 8) |
| Desktop | release build, startup/shutdown | **PARTIAL** (debug build + clean launch/shutdown; release/bundle NOT built) |

## 6. Open qualification items (next, in order)

1. Quitâ†’reopen fresh-process persistence cycle and autosave recovery
   (kill mid-session, recover, verify).
2. Multi-source sustained Preview stress with CPU + A/V-sync measurement.
3. Interactive Source Monitor pass in shell (seek, In/Out, insert/overwrite).
4. D10 one-drag/one-undo and D24 pointer-lifecycle confirmation in the shell
   (CDP Input events against the running editor).
5. Release build (`tauri build`) and installer smoke test.
6. Perf-snapshot `transport.playhead_ms` telemetry correction (Q-2 above) and
   the launch-PATH DLL requirement (Q-1) as tracked items.

## 7. Addendum: frozen-command + split-minted-id fixes (post-pass)

Driven by the Phase A limitation pin and the pre-hydration id audit:

- **Frozen-command boundary (fixed).** `createEditorDispatcher` and
  `createEditorBatchDispatcher` now snapshot each command once at facade
  entry (`structuredClone`, original reference kept only when uncloneable).
  Post-dispatch caller mutation can corrupt neither leg. The previous
  same-object-identity pins in the facade/scope contracts were replaced with
  value-equality + distinct-identity pins (deliberate contract change); the
  integrated workflow test now asserts the local leg applies the original
  payload. Affected suites: 71 passed; typecheck 0.
- **Split-minted-id replay divergence (confirmed defect, fixed).**
  `runAtomicOp` (audio range ops) recorded commands locally and replayed
  them verbatim: SPLIT_CLIP mints per-store ids, so the follow-up
  DELETE_CLIP/UPDATE_DETAILS named local ids natively — and Rust
  `delete_clips_linked` returns `true` for unknown ids, so the replay
  committed a silent divergence (segment resurrects at hydrate). Fix:
  `engine/audio-range-replay.ts` translates local?native minted ids during
  replay by (track, display, trim) descriptor matching, failing the batch
  loudly on an unmatched mint. Regression: `tests/audio-range-replay.test.ts`
  (4) includes a verbatim-replay control that reproduces the divergence.
- **Source Monitor insert-ripple (same class, fixed).** The insert flow
  planned ripple shifts from locally minted split tails. It now hydrates
  native truth between the splits dispatch and shift planning — hydration is
  the explicit identity reconciliation boundary. Pinned by
  `tests/source-monitor-ripple-hydration-contract.test.ts` (source-shape; no
  React harness).
- **Other split consumers audited:** all remaining `splitClip` callsites
  dispatch a single SPLIT_CLIP against pre-existing ids and never reference
  minted ids before hydration. No further instances found.

## 8. Addendum: fresh-process persistence qualification

`verify/integrated-persist-live.mjs` (seed/verify phases) across real process
boundaries against the rebuilt debug shell:

| Cycle | Termination | Result |
|---|---|---|
| 1 | Graceful close (CloseMainWindow) ? fresh shell | **PASS** — 39/39 clips restored by boot hydrate, 0 missing, 0 drift (ids, nativePaths, display/trim ranges, trackIds); playback + seek work after restore |
| 2 | Force-kill (Stop-Process -Force) ? fresh shell | **PASS** — identical restore, transport healthy; no corruption from abnormal termination |

Scope honesty: the authority exercised is the boot path (localStorage ?
hydrate both stores, per B7.1). The dialog-mediated Save/Open token flow was
NOT exercised (OS file dialog is not CDP-drivable). The seed project was the
shared qualification project (39 clips from prior runs; import itself was
qualified in Phase B). The project contains no keyframed clips
(`keyframeClips=0`), so keyframe restore across processes rests on the
in-process Phase A + D3 evidence.


## 9. Addendum: D10 and D24 pointer qualification in the running shell

Both now have real CDP pointer-interaction evidence in the rebuilt shell
(`verify/integrated-d10b-live.mjs`, `verify/integrated-d24-live.mjs`);
transport was paused for drags (per-frame re-render during playback cancels
pointer drags — observed, then controlled for).

- **D10 PASS.** Real mouse drag on a keyframe diamond (multi-step pointer
  movement, serialized like a human drag): 1596 ms -> 2000 ms (clip-end
  clamp). ONE Ctrl+Z reverted the whole gesture to 1596 ms; one Ctrl+Shift+Z
  restored 2000 ms. Earlier runs also showed 11 -> 800 -> undo 11. The
  gesture is one undo unit on the visible leg in the running shell; native
  batching itself remains proven by the Rust tests (section 11 of doc 24).
- **D24 PASS.** Drag 1 placed a clip's left edge 3px short of the playhead;
  snap pulled it to exactly 34000 ms (free position would have been ~33811).
  Playhead moved to 36000; drag 2 landed at 35955.97 ms — 44 ms (subpixel
  grab offset, deterministic across runs) from the NEW snap point, 1956 ms
  from drag 1's point. No stale hysteresis lock leaked across gestures.

Matrix updates from sections 8-9: Persistence boot-restore PASS (dialog
Save/Open still NOT RUN); Timeline interaction upgraded to PASS for the
D10/D24 pointer paths (other gestures rest on unit/contract evidence);
Source Monitor remains PARTIAL.

## 10. Addendum: Source Monitor interactive qualification + stepFrame defect

`verify/integrated-source-live.mjs` against the rebuilt shell (fresh frontend
bundle): drag media row -> Source panel loads (`Source: clip663.mp4`), Play
advances the element, frame-stepping works, In/Out set a 2 s window, Insert
places an extracted clip at the engine playhead with trim 0-2033 ms matching
the window, Overwrite behaves identically. **PASS.**

**Defect found and fixed (SM-1):** `stepFrame` wedged permanently when the
paused element sat an epsilon below a frame boundary — `floor(t*fps+1e-7)+1`
targeted the current time itself (t*fps = 150.99996). Next Frame appeared
dead after pause/seek. Fix: `steppedTime` (boundary-aware base frame) in
`source-monitor-actions.ts`; unit regression `tests/source-stepped-time.test.ts`
(6). Verified in-shell after frontend rebuild (the :3000 server serves the
static export, so the fix required a bundle rebuild to appear).

**Observation (Q-3, not fixed here):** a native-only seek
(`octavius_playback_seek`) does not move the ENGINE playhead while paused
(clock mirror rides ticks), so Source Insert lands at the stale engine
playhead. Real UI seeks move the engine playhead first, so this is primarily
a transport-mirror gap; recorded for the Preview reliability gate.

Matrix: Source Monitor interactive workflow **PASS** (load/play/step/In-Out/
Insert/Overwrite). Thumbnails, relinking and missing-media handling remain
NOT RUN.


## 11. Addendum: dialog Save/Open qualification (Gate 1 complete)

Real OS dialogs driven via UI Automation (`verify/integrated-dialog-ui.ps1`)
against CDP-fired `octavius_project_io_begin` token flows
(`verify/integrated-dialog-cdp.mjs`):

- **Save PASS:** dialog -> token -> `octavius_project_save` wrote the file
  (45 clips); repeat-save via `octavius_project_save_current` also passes
  (path retained natively).
- **Open PASS (fresh process):** after shell restart, dialog load restored
  45 clips / 6 tracks from the saved file — clip identities match the file.

**Two writer defects found and fixed en route** (loader validation untouched
and still strict; both fixes are in the save candidate only, in-memory store
unmodified):

1. **Dangling track references:** the long-lived qualification project
   carries track `clipIds` naming nonexistent clips (S1 caption, T1 text —
   orphans from TS-side churn). Saved verbatim, the loader's closure
   validation rejected the file. Fix: `prune_dangling_clip_refs` in
   `save_project_atomic` (refs to absent clips only; no clip data exists
   behind them).
2. **Dangling media references:** three clips reference an asset whose
   registry record was deleted while clips kept `assetId` (+ `details`).
   Fix: `synthesize_missing_media_assets` rebuilds the registry entry from
   the referencing clip's own details (id/name/nativePath/src/dimensions;
   kind from clip type; duration/provenance/hash stay `None`).

Regression tests: `save_prunes_dangling_clip_refs_so_file_loads`,
`save_synthesizes_missing_media_assets_from_clip_details` (octavius-app lib).

Caveat: the TS-side origin (upload/track deletion orphaning references) is
documented but not repaired in this pass; the writer-side reconstruction is
the containment boundary. Saving note: reported `bytes` uses compact JSON
length while the file is pretty-printed (cosmetic mismatch only).

Matrix: Gate 1 (persistence completeness) **PASS** for boot-restore and
dialog Save/Open; autosave-after-kill proven in section 8.


## 12. Addendum: multi-source playback stress + preroll verification

Defined workload (generated media, `verify/integrated-stress/media`):
V1 qualA 720p30 + linked A2, V2 qualB 480p24, V3 qualC 720p60 with a
brightness effect, A1 qualD tone — three simultaneous video decoders over
10-40 s. Thresholds registered before the run; measurement via CDP perf
snapshots + process CPU/WS sampling (`verify/integrated-stress-live.mjs`,
`integrated-stress2-live.mjs`, `integrated-audio-probe-live.mjs`).

| Metric (threshold) | Measured | Verdict |
|---|---|---|
| Sustained fps >= 24 | **15.3 avg** (peak ~20 late; single-source Phase B was ~20) | **FAIL** |
| On-time present >= 95% | 100% (945/945, 0 late) | PASS |
| Dropped <= 5% published | 0 / 940 | PASS |
| A/V drift p95 <= 80 ms | <= 10 ms over 10 s on the UI play path | PASS |
| Seek->first-frame p95 <= 1000 ms | 578 ms (8 seeks, max 578) | PASS |
| Restarts 10/10 <= 2 s | 10/10 (103-805 ms); promotion to playing=true verified | PASS |
| Memory growth bounded | WS peak 422 MB during 3-decoder playback, settled ~210 MB; no unbounded trend in 90 s | PASS (short window) |
| CPU | avg ~40% of one core, bursts to ~149% | recorded |

Findings:

- **Throughput ceiling is pipeline/machine-level, not multi-source collapse:**
  ~15 fps with three 720p testsrc decoders vs ~20 fps single-source 320x240.
  Deadline delivery stayed perfect (0 drops, 0 late). This is a performance
  defect to fix (render/decode throughput), not a stability defect.
- **A/V sync is only armed on the UI play path.** Direct
  `octavius_playback_play` invokes bypass the TS audio driver's session arm
  (audio counters stayed 0; drift vacuously 0). Via Program Monitor play:
  audio engages (prep 5/5, audio master) and drift stayed <= 10 ms.
  Harness artifact, but worth noting: any future invoke-only automation
  must go through the UI transport to exercise audio.
- **Preroll lost-wakeup: NOT REPRODUCED under stress.** 10/10 restarts
  produced first frames in 103-805 ms with verified promotion. Consistent
  with the two prior fixes (PreviewWaker single-lock increment;
  F12 decoder positioning). Reclassified from OPEN to VERIFIED-FIXED
  (stress), with the caveat that the cold-seek probe (paused seek) does not
  publish ring frames by design, so cold first-frame latency rests on the
  restart series (first restart 593 ms).
- Cold-boot first play was not isolated (workload boot precedes playback);
  the 593 ms first restart is the coldest measured data point.


## 13. Addendum: preview throughput P0/P1 (bottleneck isolation, debug shell)

Instrumentation added (reusing the existing timing plumbing):
`render.scene.fetch` / `render.scene.alloc` / `render.scene.upload`
sub-spans inside the Media node (gpu executor -> renderer -> shell
`PreviewTiming`), plus delta-based window profiling
(`verify/integrated-profile-live.mjs`, `integrated-profile2-live.mjs`,
`integrated-ab-live.mjs`, `integrated-substage-live.mjs`).

Isolation results (debug shell; frame budget 33.3 ms at 30 fps):

| Condition | Measured fps | Render avg/frame |
|---|---:|---:|
| 1 decoder (t=2s) | 10.7-13.8 | ~83 ms |
| 3 decoders + effect (t=20s) | 10.4-12.8 | ~90 ms |
| 3 decoders, effect OFF | 9.7 (clean A/B) | ~91 ms |
| 2 decoders (t=45s) | 12.0 | ~104 ms (degraded session) |

Findings:

- **Effects exonerated.** Clean A/B (effect off/on back-to-back): identical
  throughput (9.7 vs 9.9 fps). The brightness EffectStack stage (~7-17 ms
  p50) is hidden under other serialization.
- **Decoder count exonerated as primary cause.** One decoder is barely
  faster than three. The ceiling is a fixed ~85 ms/frame cost in the shared
  render path.
- **Stage split (clean B, p50):** fetch 7.3 + alloc 2.5 + upload 11.0 =
  media 23.1 ms (accounting closes); composite 13.0; effects 6.5;
  readback 1.5; queue 4.2. Sum ~48 ms of 68.7 ms frame total; **~20 ms
  unaccounted** (graph build / submit / frame construction outside nodes).
- **Upload is the largest media sub-cost** (11 ms for 3 clips). Texture
  pooling already exists; per-frame cost is staging copy + write.
- **Session degradation is real:** a long-lived shell decayed from 12.8 to
  3.7 fps over repeated profile windows (provider respawns accumulate).
  Fresh-session numbers are the ones quoted above.
- **Debug-build confound (decisive test running):** all measurements above
  are from the unoptimized debug shell. A release build of the identical
  workload is the next measurement; if it clears 24 fps, the P2 target is
  debug overhead distribution, not algorithmic cost.

## 14. Release build monitoring + qualification preparation

Manager decision: preserve the running jobs=1 release build (cargo pid
20412, started 15:49:57); do not kill/restart/raise jobs. Rationale: 424+
crates already compiled, rustc demonstrably progressing, .cargo/config.toml
jobs=1 is the known-good recipe on this 8 GB box (parallel rustc crashed the
final link previously). Monitor snapshots (lightweight, no new cargo/tests):

| Time | Cargo | rustc child | Compiled lines | Latest crate | Log age | Free RAM |
|---|---|---|---:|---|---:|---:|
| 16:06:28 | pid 20412 alive | compiling naga | 424 | naga v0.19.2 | seconds | 1.0 GB |
| 16:08:11 | pid 20412 alive | pid 16104, 279 MB | 435 | ner-forensic (workspace) | 11 s | 0.69 GB |

Release exe not yet linked at last snapshot. No concurrent compilation or
memory-intensive tests while the build runs (free RAM < 1 GB).

Preparation only (no heavy runs during build):

| Workstream | Prepared criteria (not yet executed) |
|---|---|
| 4K / vertical media | asset dims, preview raster expectations, decode fallback noted (HW H.264 caution) |
| Project settings | resolution / aspect / fps combinations vs output raster counters |
| Preferences | persistence across restart (localStorage boot authority B7.1) |
| Preview | visual correctness spot-checks vs project (not just counters) |
| Source Monitor | mixed-format In/Out + Insert/Overwrite at engine playhead |
| Render cache | Enter-to-render, invalidation on edit, playback of cached range |
| Export | output fps/duration/res/A-V sync vs project; failure recovery |

Distinction preserved: successful release compilation != qualified release.
Post-build gates: launch, import/decode, edit+persist, preview/render-cache,
export correctness, integrated workflow regression. Optimization (P2) waits
until this build path and its measurement are preserved.

Release build result (jobs=1, cargo pid 20412): EXIT CODE 101 (FAILURE).
Compiled lines before failure: 625. Release exe: NOT CREATED.
Failing crate: `tracing-subscriber v0.3.23`.
Error: `only metadata stub found for dylib dependency std please provide
path to the corresponding .rmeta file with full metadata` at
`tracing-subscriber-0.3.23/src/lib.rs:211` (`extern crate std;`).
Cargo and rustc processes exited. Root cause NOT diagnosed.
Log preserved: `verify/integrated-stress/perf_release_build.log`
(52.3 KB, SHA256 EE68B782591D41A07315B611FB7E99811FF31DD2D6BE6006868F4C6DA257E54F).

#### Release failure diagnosis (read-only, no rebuild executed)

Evidence:
- One toolchain only: stable-x86_64-pc-windows-msvc, rustc/cargo 1.97.1,
  overridden by repo `rust-toolchain.toml` (channel stable).
- Sysroot `C:\Users\jishu\.rustup\toolchains\stable-x86_64-pc-windows-msvc`;
  `libstd-ad7efb1bc85901be.rlib` (5.6 MB) + `.rmeta` (9.6 MB) exist, suffixes match.
- Same rustc fingerprint hash `3720210673988096810` in debug
  `tracing-subscriber` JSON (compiled OK 2026-12-07) and release `axum` JSON.
- Debug artifacts `libtracing_subscriber-*.rlib/.rmeta` exist (Dec 7 success).
- Release dir fresh (created 15:49:59 today); NO prior tracing-subscriber
  release artifacts; fingerprint shows one failed attempt only (`output-lib-*`).
- Release deps intact: 708 `.rlib` + 708 `.rmeta`; tracing-core artifacts normal.
- Env: no RUSTFLAGS/RUSTC/wrapper; CARGO_TARGET_DIR=D:\octavius-tauri-target
  (user env, consistent). Disk D free 65.5 GB.
- `[profile.release]` lto=thin, codegen-units=1, panic=abort (root + src-tauri).
- Log has no `-vv` rustc invocation; invocation not captured.

Classification:
- A toolchain mismatch: RULED OUT (high confidence, hash evidence).
- C damaged std metadata: RULED OUT (high; 625 release crates + debug same crate OK).
- B stale artifact for this crate: RULED OUT (high; fresh dir, no prior artifact).
- D env/config error: env RULED OUT (high); profile-settings role UNCLEAR (low).
- E other: release-profile first compile of this crate fails at
  `extern crate std` (lib.rs:211) metadata resolution. Exact mechanism
  NOT established. Evidence insufficient for mechanism (no `-vv` capture).

Preservation: YES. 625 compiled crates reusable via cargo resume.
Smallest safe action: rerun identical jobs=1 release build (`-vv` added
for invocation capture). Failure point is near resume start (cheap test).
Next command NOT executed in diagnosis step.

Attempt 2 (diagnostic retry, `-vv`, no output filter): EXIT CODE 0.
Cargo reuse: 613 Fresh units. New compiles: 33 units.
`tracing-subscriber` passed in attempt 2. Metadata stub error: absent.
Finished release profile in 15m 20s (resume time).
Exe: `D:\octavius-tauri-target\release\octavius-tauri-shell.exe`
(80,891,392 bytes, modified 2026-12-09 17:04:48).
Log preserved: `verify/integrated-stress/perf_release_build2.log`
(813.8 KB, SHA256 33DFA493736240A86B125A4E93474D6B9F354991478C82096D53CBDF11E5947A).
Attempt-1 failure mechanism remains unconfirmed (retry passed identical config).
Compilation success != release qualification. Launch + integrated gates pending.

#### Release launch test (exact exe, 2026-12-09)

Attempt A (no runtime override): FAIL, exit 101. Panic at setup:
GStreamer discovery found exe-adjacent `gstreamer-runtime` incomplete
(README only) and returned Incomplete (fail-closed, by design).
`gstreamer_runtime.rs:95-124`: debug builds add SDK candidate;
release builds do not. GPU warm start logged before failure.

Attempt B (`OCTAVIUS_GSTREAMER_RUNTIME`=SDK root + PATH): PASS launch.
Pid 20408. CDP up in 2.3 s. UI title `Octavius Studio`.
Tauri IPC works. stderr: 0 panic / 0 error lines (47 lines).
GPU backend active, node timings OK.

Caveats (both block packaged-release claim):
1. Page URL `http://localhost:3000/` served by external `python.exe`
   pid 28516 (static out server), NOT embedded `tauri://` assets.
2. GStreamer runtime supplied by env override to SDK, NOT staged
   packaged runtime (`packaging/scripts/build-release.ps1` pending).

Release workload (clean B protocol, t=20 s, 20 s window):
23.2 fps measured (538 published). Render avg 35.1 ms/frame.
Frame total p50 34.5 ms. Raster 727x409 (no quality downscale;
debug was 480x270 at 10.4 fps / ~90 ms). Stages p50 ms:
fetch 3.4, alloc 0.35, upload 4.9, decode 9.8, effects 1.65,
composite 5.0, readback 3.3. Release is ~2.4x debug.
23.2 fps does NOT clear the pre-registered 24 fps gate on this window.
Identical-protocol steady-state rerun required before verdict.

A/V drift: single during-play sample 206 ms (anomaly).
Paused samples read 0 (vacuous). Dedicated release A/V
re-measurement required. No pass claimed.

Close: CloseMainWindow produced no exit in 15 s; force kill used.
Harnesses: `verify/integrated-release-launch.mjs`,
`verify/integrated-release-drift.mjs`.

#### Packaged staging test (runtime adjacent, clean env)

Staging executed per `packaging/scripts/build-release.ps1` steps 2b + 96-98,
target `D:\octavius-tauri-target\release\gstreamer-runtime`:
779 files, 1089.3 MB; bin DLLs also co-located next to exe.
Binary unchanged. Source unchanged.

Clean launch: NO `OCTAVIUS_GSTREAMER_RUNTIME`, SDK bin absent from PATH.
Result: PASS. Pid 5068. CDP up in 3.1 s. stderr: 0 panic, 0 error.
Log: `GStreamer preview runtime selected root=D:\octavius-tauri-target\release\gstreamer-runtime`.
Scoreboard update: self-contained runtime = PASS (staged layout).

UI gate: STILL BLOCKED. Page URL `http://localhost:3000/` (external
python.exe pid 28516). Cargo-built binary uses devUrl context;
embedded `frontendDist` serving is inactive. Fix needs a rebuild
decision (tauri context), not staging. Binary left unchanged per instruction.

Boot settle (staged runtime, cold): full UI after extended wait
(~20-30 s). Early probe read `Loading...` only; later probe read
full UI (2226 chars), providers 6, duration 60000 ms, raster 726x408.
Harnesses: `verify/integrated-packaged-probe{,2,3}.mjs`.

#### UI context diagnosis (read-only, no rebuild executed)

Evidence chain:
- `tauri.conf.json`: devUrl `http://localhost:3000`,
  frontendDist `../../editor-ui/out` (= `apps/editor-ui/out`, populated:
  index.html + 733 files). `tauri.prod.conf.json` overrides CSP only.
- `next.config.ts` has NO `output:'export'`. `build-tauri.mjs` hand-assembles
  `out/` from `.next/server/app/*.html` + `.next/static` + `public/`.
  The same `out/` serves correctly from the python :3000 server today.
- `app.rs:629` uses stock `tauri::generate_context!()`. No custom window URL.
- tauri 2.11.5 `build.rs:257`: `let dev = !has_feature("custom-protocol")`,
  emits `cargo:dev={dev}` + `cfg(dev)`.
- Shell `Cargo.toml:30`: tauri features = `["protocol-asset"]` only.
  `custom-protocol` is NOT enabled anywhere.
- Release build-script output contains `cargo:rustc-cfg=dev` (dev=true).
- Result: context compiled in dev mode → window URL = devUrl,
  frontendDist assets NOT embedded. `packaging/scripts/build-release.ps1:25`
  has the same defect (plain cargo build, no custom-protocol).
- `beforeBuildCommand` (pnpm build:tauri) runs only under tauri CLI;
  script/cargo path skips it (`out/` must pre-exist; it does).

ROOT CAUSE: missing `custom-protocol` feature at production compile time.

Smallest correct fix (NOT executed): production build adds the feature,
dev workflow unchanged:
`cargo build --release --manifest-path apps/desktop/src-tauri/Cargo.toml --bin octavius-tauri-shell --features tauri/custom-protocol`
Apply same flag in `build-release.ps1:25`. Rebuild scope: tauri crate +
reverse dependents + shell + link (engine crates unaffected).
Residual risk: server actions/API routes cannot work embedded
(static out/ constraint already applies today via :3000 server).

Verification after fix: clean launch (staged runtime, no override,
no SDK PATH) must show page URL `tauri://localhost/`, full UI,
while :3000 python server is stopped or absent.

#### Production rebuild attempt 3: FAIL (LLVM OOM)

Command: same env + `--features tauri/custom-protocol -vv`, jobs=1.
Exit code: 101. Failure: `rustc-LLVM ERROR: out of memory`,
exit 0xc0000409, compiling `octavius-tauri-shell` (lib).
Evidence custom-protocol active: bin/lib invocation has `--cfg desktop`
only, no `--cfg dev` (dev=false achieved).
Old exe intact (2026-12-09 17:04:48, 77.14 MB); backup `.prev.exe` preserved.
Log preserved: `verify/integrated-stress/perf_release_build3.log` (468 KB).
Free RAM at failure check: 1.55 GB (8 GB box; shell lib is the largest unit;
embedded-assets context adds compile memory vs attempt 2).

Attempt 4 (package codegen-units=8 via CLI `--config`, no file change):
EXIT CODE 0. Finished release in 19m 41s. Invocation shows
`-C codegen-units=8`, `--cfg desktop` only (dev=false).
New exe: 101,733,888 bytes (97.02 MB), modified 2026-12-09 18:16:54,
SHA256 4C958EEF46619A5CC20E954FBAE5FA36B1F04DC73092DD3B4D080BB40854B1AD.
Log preserved: `verify/integrated-stress/perf_release_build4.log` (358.8 KB).

Embedded verification (python :3000 server STOPPED; no SDK override;
staged runtime adjacent):
- Page URL `http://tauri.localhost/` (Windows embedded origin). UI PASS (2288 chars).
- GStreamer PASS: staged root selected, registry in appdata, stderr 0/0.
- Playback: BLOCKED/NOT TESTED. Native timeline empty on embedded
  first boot (`play-rejected-empty-timeline`, duration 0, providers 0),
  although localStorage project JSON exists (252,241 chars).
  Playback gate needs an embedded project-open step; no pass claimed.
- Server Actions audit: 0 `use server` files. 15 API routes exist;
  32 client `/api/` call sites. Embedded `/api/health` probe HTTP 200
  (likely SPA fallback; functionality NOT TESTED).
Harnesses: `verify/integrated-embedded-verify.mjs`,
`verify/integrated-embedded-state.mjs`.

#### Embedded project-open verification (2026-12-09)

Baseline: exe 101,733,888 bytes (2026-12-09 18:16:54,
SHA256 4C958EEF...40854B1AD); staged runtime present; no shell/cargo
processes; port 3000 owned by unrelated VPN service.
Initial embedded state reproduced: URL `http://tauri.localhost/`, full UI,
localStorage `acs_project_v1` parses (252,241 chars), project
`ac5fee80f47e48cea96b6` Untitled, 2 tracks / 0 clips.
Native before open: providers 0, duration 0. Boot hydrate had run:
native `octavius_get_project` returned the same id/tracks (TS == Native).
Empty content is faithful, not a hydration failure.

Mechanism traced (`editor.tsx:93-146`, B7.1): boot loads localStorage
(`loadProjectFromStorage`) into TS, then `octavius_project_hydrate`
seeds native store; explicit Open replaces both
(`octavius_project_io_begin` rfd dialog → token → `octavius_project_load`
→ TS-local hydrate).

Open test: File > Open Project → OS dialog →
`verify/integrated-dialog/qual-save3.octavius`
(id da32195f8c574b4a895b4, 45 clips, 6 tracks).
Result: localStorage and native both da32195f, 45 clips / 6 tracks /
1 sequence; LS mediaAssets 35, uploads 5. Identity match PASS.
First open attempt hit a 60 s `octavius_project_io_begin` invoke timeout
(driver latency); retry succeeded. No orphan or mismatch observed.

Playback after hydration: PASS. Frames published, providers created,
audio playing (prepReady 43), GPU backend, 0 empty-timeline rejections,
0 panics. Single during-play drift samples read 116-206 ms across runs;
A/V gate stays NOT TESTED (no distribution measurement).

Fresh-process test: Save via begin/save commands (325,843 bytes written;
file SHA256 BC0DB5B6... → 1C41DA4A...). Graceful window close FAILED
again (no exit in 20 s; force kill recorded separately).
Relaunch: boot auto-hydrated da32195 (providers 46, duration 699,333 ms,
LS 45/6 == Native 45/6) with NO Open step. Playback PASS again
(393 published, 0 empty rejections, stderr 0/0).

API audit (unchanged verdict): 0 `use server` files; 15 API routes;
32 client `/api/` call sites (stock media, voices, music, uploads).
Embedded workflow tests NOT executed. Verdict: NOT TESTED.

Gate summary: boot recovery PASS, embedded Open hydration PASS,
playback PASS, fresh-process recovery PASS, graceful shutdown FAIL,
Server Actions/API NOT TESTED, production sign-off NOT APPROVED.
Harnesses: `verify/integrated-open-{baseline,counts,menu,menu2,click2,console}.mjs`,
`integrated-save-{key,invoke}.mjs`, `integrated-release-launch.mjs`.

#### Graceful shutdown diagnosis (read-only, no fix implemented)

Lifecycle (`app.rs:598-648`): CloseRequested handler (no prevent_close)
runs `preview_surface::detach_for_shutdown` → `historical_preview::end`
(blocks on `session.publish` lock by design; locks `playback` if live)
→ `frame_stream.detach` (inner Mutex). RunEvent::Exit clears HW marker.
No `process::exit` in shell. Workers: resource governor, playback clock,
render loop, watchdog (std threads; do not block main-thread return).

Live reproduction (release exe, embedded, staged runtime), 4/4 PASS:
1. Idle close: exit <5 s. Detach logs same-second.
2. Post-playback (paused) close: exit <5 s, 173 threads, detach logs.
3. Close DURING playback: window gone at +5 s (hwnd=0), exit 5-10 s.
4. Close after Save: exit <5 s, detach logs.
Successful logs always end: `[SURFACE] state ...` then
`[FRAME-STREAM] stream detached`, then process exit. No child processes.

Failed sessions (for contrast): pid 20408 (SDK override, :3000 UI) and
pid 21064 (embedded, after Open+Save+playback) did not exit in 15-20 s.
pid 21064 log (`embedded2_launch_stdout.txt`) has ZERO detach lines:
handler never completed `detach` (no SURFACE log, no FRAME-STREAM log).
That session also showed 60 s native-invoke timeouts
(`octavius_project_io_begin`, `octavius_get_project`) and Critical
memory pressure (available 419-671 MB). Data remained safe: fresh-process
recovery passed after both force kills.

Root cause: NOT ESTABLISHED. Evidence narrows to: intermittent block at
or before detach completion in CloseRequested handler, correlated with
memory pressure / post-open-save session state; NOT a missing exit call,
NOT window-close interception in code (no prevent_close anywhere).
Candidate block points (unproven): `preview_surface` lock held across
present, `win32::destroy` cross-thread, `session.publish` lock in `end()`,
main-thread starvation under pressure. Thread stacks were not captured
during a hang (missed window); do not guess further.

Smallest safe next step (NOT executed): add step logs at handler entry
and between detach/end/detach-stream (diagnostic only), then repeat the
failing sequence (Open → Save → playback → close) under memory pressure
until hang reproduces with thread dump (procdump/WER). Fix only the
proven lock. Regression test: scripted cycle x5, assert exit ≤15 s and
both detach log lines present; force-kill forbidden in the test.
Harnesses: `verify/integrated-shutdown-play.mjs`.

#### Shutdown Phase 2 (instrumentation + reproduction, no fix)

Instrumentation: `shutdown_diag` phase logs in CloseRequested handler
(close_request_received, surface_detach_start/done, historical_end_start/done,
frame_stream_detach_start/done, close_handler_return) + RunEvent::Exit,
each with pid/thread/elapsed. First build wrote to stdout (block-buffered
when redirected; hang+kill loses lines — cycle evidence below). Switched
to unbuffered `eprintln!` (stderr) and rebuilt. Baseline exe preserved
(`octavius-tauri-shell.baseline.exe`, 101,733,888 bytes).
Builds: attempt5 interrupted by server restart (1 OOM hit, resume OK);
attempt5b exit 0 (17m48s); attempt6 (eprintln) exit 0 (15m39s).

Reproduction results:
- Run 1 cycle 1 (hog 1.2 GB, stdout instrumentation): HANG reproduced.
  Window alive at +15 s, 106 threads, waits UserRequest=51/Unknown=45,
  child msedgewebview2 only, free 0.68 GB. Phase lines: 0 (buffering loss).
- Run 2 cycles 1-4 (hog 1.2 GB, eprintln build): all died BEFORE close
  with `memory allocation of 1189372 bytes failed` (= 727x409x4 readback
  buffer) during playback. Cycle 4 also hit os error 1450 (tracing write).
- Run 3 (no hog, natural free 0.6-1.6 GB): cycles 1-2 same alloc abort
  during playback; manual cycle also alloc-aborted; renderer main thread
  became CDP-unresponsive while native kept rendering (frame 5595).
  One code path handles readback alloc failure gracefully (drop frame,
  logged); another path aborts the process.

Exact blocked phase: NOT CAPTURED (no hang reached close with stderr
instrumentation; hang evidence is run-1 only, phases lost to buffering).
Root cause of shutdown hang: STILL NOT ESTABLISHED.
New proven defect (separate): readback allocation failure aborts the
process under commit-memory exhaustion instead of dropping the frame
on all paths.

Smallest safe correction proposal (NOT implemented, needs authorization):
1. Route every readback/composite allocation failure to the existing
   drop-frame path (no abort); audit allocation sites for 1189372-byte class.
2. Keep shutdown_diag eprintln phases; rerun 5 cycles on a machine with
   >=3 GB free RAM (close Brave/Code class apps first); on hang, stderr
   phases name the blocked step before any kill.
Regression: 5 cycles launch->save->play->close, exit <=15 s, detach-done
logs present, no force-kill, recovery intact. Harness:
`verify/integrated-shutdown-cycles.ps1` (note: script summary capture of
SAVE/PLAY lines is unreliable; file-based phase check is authoritative).

Phase 2 completion (instrumented build6, manual cycles A-E):
- 5/5 launch->settle->close cycles PASS: exit ~1 s each, full phase
  sequence on ThreadId(1), handler total 17-19 ms, run_event_exit present,
  0 alloc failures.
- Save/play steps inside cycles were blocked by renderer CDP
  unresponsiveness under current machine load (Runtime.enable timeouts
  while native rendering continues); save+play+close sequences were
  proven in Phase 1 on the baseline build (4/4 exits <=10 s).
- Scripted cycles (run2/run3) are superseded: processes alloc-aborted
  during playback under hog/natural saturation before close; summary
  lines from concurrent script instances are unreliable and discarded.

Exact blocked phase: STILL NOT CAPTURED. The one reproduced hang
(run1 cycle1) predates stderr instrumentation; its phase lines were
lost to stdout buffering. No hang occurred in 9 instrumented/baseline
close attempts across Phase 1+2 manual cycles.
Root cause of intermittent hang: NOT ESTABLISHED.
Proven separate defect: readback allocation (727x409x4 = 1,189,372 B)
aborts the process under commit-memory exhaustion on paths without
the drop-frame handler (one path already drops gracefully, logged).
Gate: graceful shutdown FAIL-intermittent (2 historical fails,
0 fails in last 9 attempts). Production sign-off NOT APPROVED.

#### Readback allocation correction (authorized, implemented)

Audit of every readback allocation branch:
- `gpu/executor/passes.rs:789` readback copy: already safe
  (`try_reserve_exact` -> pressure record + bail/drop; buffer unmapped
  and released to ring on failure, no partial frame published).
- `frame_stream.rs:226` ORPV publish: already safe (`try_reserve_exact`
  -> drop, pressure record). Note: sequence number is consumed on drop.
- `preview_render` service allocations: chunk vecs only, not frame-sized.
- UNSAFE (abort on OOM): `preview_pipeline/tap.rs` frame clone/collect,
  and `preview_loop/render.rs` legacy-cache insert clone. Both allocate
  the full frame (727x409x4 = 1,189,372 B at qualification raster).

Fix (implemented, logs + pressure record, semantics preserved):
- tap.rs:89: `try_reserve_exact` first; failure records pressure
  (`preview_tap`), logs drop, returns WITHOUT touching the published
  tap (previous frame remains; no partial state — copy built before lock).
- render.rs:1398: same pattern for cache insert (`preview_cache_insert`);
  failure skips only the insert, publish below still runs.

Tests: `cargo test --lib preview_pipeline`: 90 passed, 1 failed.
Failure: `streaming_playback_delivers_advancing_frames_while_clock_runs`
(tests.rs:1539). The test body uses `render_frame` + `ring.publish` +
its own local cache clone (tests.rs:1509); neither changed code path is
exercised by it (tap and preview_loop cache insert are disjoint).
Failure is consistent under current machine load (staleness drops:
only frame 59 pushed). Classified: NOT caused by this change
(code-path disjoint, verified by reading the test); pre-existing
timing sensitivity under load. Re-verify on an unloaded machine.

Runtime alloc-failure verification (process stays alive, frame dropped)
on the rebuilt release exe: see Build 7 runtime results below.

#### Build 7 (readback fix) + runtime alloc/shutdown results

Build 7: exit 0, 28m37s (log `%TEMP%\opencode\perf_release_build7.log`,
preserved). Exe `D:\octavius-tauri-target\release\octavius-tauri-shell.exe`
101,699,584 bytes @2026-12-09 22:14:35, SHA256
`8A0A5FFCDC129CF1293E73FE20CEC8200316FB8AB170A211B5A08143100014EB`.
Old exe preserved as `.baseline.exe` (attempt 4, pre-fix) and `.prev.exe`.

Runtime runs on build 7 (embedded UI `http://tauri.localhost/`, staged
GStreamer runtime adjacent, no SDK override, CDP port 9222):

| Run | Conditions | Result |
|---|---|---|
| fix7-ctl | launch, settle, 2 CDP play attempts (both `Runtime.enable` timeout 60 s) | Process DIED ~130 s after launch. No stderr alloc-abort text, no panic text. stdout: 2 ORPV drops at 22:17:35 (`failed to allocate ORPV frame; dropping`, 669,332 B = 545x307). Windows event 22:17:36: Application Error 1000, exception `0xc0000409`, fault offset `0x345ab78`, module = exe itself. WER dump Temp file deleted before capture; ReportArchive `.wer` only. Free RAM at attempts: 0.7 GB. Commit at later idle check: 11.84/18.69 GB. |
| base-idle | baseline exe, idle 180 s, no CDP clients, free dip 0.4 GB | ALIVE 180 s. Graceful close exit 2.8 s. 0 stderr alloc-aborts. (Baseline has no shutdown_diag; pre-instrumentation build.) |
| fix7-idle | fixed exe, idle 180 s, no CDP clients | ALIVE 180 s. Graceful close 1.1 s, full 9-phase sequence, handler 13 ms, 0 drop logs, 0 aborts. |
| fix7-hog | fixed exe, idle + hog 1.2 GB (`verify/integrated-memory-hog.py`), free 0.34 GB, 120 s | ALIVE 120 s. Graceful close 1.0 s, 9 phases, handler 15 ms. ZERO allocation failures triggered (tap/cache/ORPV/readback drops all 0): physical pressure alone did not reach commit exhaustion. Hog stopped cleanly. |

Interpretation:
- Tap/cache alloc-abort defect: FIXED IN CODE (both sites now
  `try_reserve_exact` -> pressure record + drop/skip; render.rs has no
  remaining rgba clone). Unit tests pass (see above).
- Runtime survival under alloc failure: NOT PROVEN. The one natural
  commit-exhaustion encounter (fix7-ctl) ended in a `0xc0000409`
  fastfail crash <1 s after ORPV drops, with no tap/cache drop logs
  flushed (stdout block-buffering loss) and no stderr alloc text.
  At least one remaining allocation on/near the frame path aborts
  under commit exhaustion, OR corruption occurs. Site NOT identified.
  Remaining infallible frame-path allocation candidates (source audit,
  not proven): PNG encode output growth for tap consumers
  (`snapshot.rs` `encoded_png`), renderer CPU effect buffers
  (`vec![0u8; w*h*4]` class), decoder/glib allocations.
- Shutdown hang under expanded workload: NOT REPRODUCED in these runs
  (idle 180 s x2 builds PASS; fixed+hog 120 s PASS; all closes <=2.8 s).
  Save/play matrix rows remain NOT TESTED: CDP `Runtime.enable` times
  out (renderer main thread unresponsive while native loop keeps
  rendering), so the scripted play trigger cannot run. Historical
  hang blocked phase: STILL NOT CAPTURED (no hang occurred; logs show
  phases only on success).

Gate status unchanged: graceful shutdown FAIL-intermittent.
Readback defect narrowed but NOT closed (runtime proof missing).
Production sign-off NOT APPROVED.

---

## P0 Readback/Process-Stability Execution (2026-12-10)

Build 7 preserved (SHA256 verified unchanged before/after).

### Deterministic reproduction (Build 7 release exe, Windows Job Object
`JOB_OBJECT_LIMIT_PROCESS_MEMORY`, 1600 MB per-process limit; host-safe —
other processes unaffected):

| Run | Limit | Exit |
|---|---|---|
| joblim1 | 1600 MB | 0xC0000409 at 54.1 s. stderr: `memory allocation of 1189372 bytes failed` |
| joblim2 (RUST_BACKTRACE=1) | 1600 MB | 0xC0000409 at 50.0 s; stack: RawVec::handle_error ← ner_gpu executor ← execute_to_textures ← execute_with_textures ← pipeline ← render worker |
| joblim3 (full) | 1600 MB | 0xC0000409 at 58.0 s; same site |
| joblim4 (full + module base) | 1600 MB | 0xC0000409 at 98.1 s; same site |

1189372 B = 727×409×4 exactly. Fault RVA 0x345ab78 (fix7-ctl WER) resolves
via llvm-symbolizer (PDB, `--relative-address`) to
`std::sys::pal::windows::abort_internal` ← `std::process::abort` ←
`std::panicking::panic_with_hook` (release profile `panic="abort"`).
The production panic hook (`startup_probe.rs:212`) allocates via
`format!` before printing, so under exhaustion its own allocation fails
inside the hook — explaining the missing panic text in fix7-ctl.
Backtrace function attribution inside ner_gpu is nearest-symbol noise
under thin LTO; source audit identifies the exact allocation:
`create_solid_color` (`gpu/src/executor/text.rs:16`,
`vec![0u8; w*h*4]`) — executes every frame for the graph's SolidColor
node. ORPV drops are NOT causal (handled fallible path; death follows
the next infallible frame allocation).

### Fixes (fallible allocation + pressure record, frame dropped/skipped)

GPU executor (`rust/export/crates/gpu`):
- `text.rs` create_solid_color: checked_rgba_bytes + try_zeroed_bytes → Err.
- `matte_texture.rs` upload_matte: → Result; padded buffer fallible.
- `transitions.rs` parity make_src: fallible buffer → Result.
- `types.rs` crop_rgba (forensic): fallible → None.

Decoder (`rust/export/crates/decoder`): video_provider 4 frame copies
eliminated (move/truncate in place — no new allocation).

Shell: PNG CountingWriter reserves fallibly (OutOfMemory io error →
typed EncodePngError, already handled by callers).

CPU renderer (`rust/export/crates/renderer`): new fallible helpers in
`types.rs` (try_zeroed_rgba/try_clone_bytes/try_zeroed_f32/f64/
try_clone_f32). Converted: timeline canvas, clip working buffer,
colormatte/shape scratch, canvas effect temp, text raster buffer,
echo layers, effect pre-mask, extract diag clone, transition buffers,
recordly underlay + scratch; blur (work/src clones, downsample/upsample
→ Result, channel plane, compound/focus stacks); distort (4 entry
clones); affine resample; spacer; `load_linear_premult` → Result with
caller guards in lights/stylize/motion/generate/vendor (adopted, clone,
rounded_crop); `subject_matte` → Option; `blur_alpha_plane` fallible
buffers with length-guarded callers.

Timing test `streaming_playback_delivers_advancing_frames_while_clock_runs`:
root cause = fixed wall-clock budget race (publisher finished before
slow first render). Fix: publisher backpressure (≤500 ms of timeline
ahead of last delivered frame), assertion unchanged. Passes.

### Tests

- ner-renderer --lib: 458 passed (incl. 2 new alloc-failure tests).
- ner-decoder --lib: 112 passed (needs GStreamer bin on PATH).
- ner-gpu executor_test: 51 passed serial; 1–2 cold-start timing tests
  flake under full parallel load, pass isolated/serial (disjoint paths,
  documented residual).
- shell --lib preview_pipeline: 91 passed (incl. fixed timing test).
- cargo check: ner-gpu/ner-renderer/ner-decoder/shell clean.
- Dev shell build: PASS (2m56s incremental).

### Runtime survival proof on fixed binary: NOT OBTAINED

Dev-idle job-limit runs (220 MB/160 MB, 150 s) survived but triggered
zero pressure events (dev idle renders ~1 frame without UI playback)
— inconclusive, not proof. REQUIRED at RC gate: jobprobe 1600 MB
reproduction against the new release exe must stay alive past the
previous ~50–100 s death point with pressure/drop logs and no abort.

### Residual infallible allocations (enumerated, not fixed)

CPU effect secondary buffers after the (now fallible) entry/premult
allocations succeed: lights acc/plane/halo/full f32 planes, motion
plane/sh/out/acc/tap buffers, stylize plane/small buffers, vendor
temporal's own premult copy, color.rs/grading.rs/lumetri.rs clones,
recordly draw scratch. Tracked under P1 export. Any allocation can
still abort at TOTAL commit exhaustion inside logging/tracing itself;
the audited large frame-path allocations now fail gracefully first.

Gate status: readback defect ROOT-CAUSED and FIXED IN CODE with unit
evidence; runtime survival proof pending RC-gate reproduction.
Production sign-off still NOT APPROVED.

---

## P0 Shutdown Execution (2026-12-10)

Instrumentation preserved (9 phases, stderr eprintln). Build 7 exe used
for baseline cycles (no overwrite).

Renderer unresponsiveness disposition: CDP Page/Runtime timeouts occur
only during boot saturation (renderer main thread at ~96% CPU in first
~60 s on this loaded 8 GB box; measured thread CPU deltas). After
settle (~110 s) all CDP domains answer in ms. Not a deadlock.

Results:
- Idle close: PASS repeatedly (1–2.8 s, 9 phases).
- Native preview-verify harness cycles (Launch → boot-hydrated project
  clips=46 → transport play/pause/seek/resume + T1 still → Close):
  5/5 PASS, exit 1 s each, 9 phases, surface+historical+frame-stream
  detach_done all present, no force-kill. Fresh-process recovery:
  every cycle's `ready ... clips=46` on next launch.
- Direct transport play cycles (invoke octavius_playback_play, 12 s
  playback, ~240–310 frames rendered): PASS close 1–1.2 s, 9 phases
  (×2). Perf-snapshot invoke after play times out JS-side (renderer
  saturation) while Rust completes; close unaffected.
- Close with modal Save dialog left open by failed dialog automation:
  HANG ×4, phases=0. Dump (cycle13/41/42/43/44 captures): main thread
  idle in Win32 GetMessage loop, no comdlg32 frames in-process
  (IFileDialog hosted out-of-process), owner window disabled by modal
  dialog. Classified: automation-incomplete modal state (Windows modal
  semantics), NOT the historical defect. Dialog automation (keyboard/
  click/ENTER/UIA patterns) could not complete the dialog in this
  environment (filename field exposes no UIA ComboBox; keystrokes do
  not land). Dialog Save itself PASSed in prior qualification
  (2026-12-09, doc 25): save + repeat-save + fresh-process open.
- Historical rev2-style hang (post-play attempt, no dialog): NOT
  reproduced in 8 subsequent play/close attempts + 5 harness cycles.
  Single occurrence had multiple confounders (pending invokes, abrupt
  CDP disconnect). Residual risk retained; root cause NOT claimed.

Gate status: graceful shutdown PASS on all reproducible paths
(idle/playback/harness ×5). FAIL-intermittent history unexplained;
modal-dialog-open close behavior is expected modal semantics.
Sign-off still NOT APPROVED (Save-in-single-sequence via dialog
automation blocked by harness limitation, proven separately).

---

## P1 Export Execution (2026-12-10)

Path traced (no assumptions): TS → `octavius_export_start`
(`commands/export.rs:347`) → worker → `ner_runtime::run_export_job`
(`runtime/pipeline.rs:165`): snapshot → Phase 0 preflight
(capability registry; transition policy FAILS CLOSED — unverified
transitions reject, never substitute) → Phase 1 asset preload →
Phase 2 audio mix from snapshot (gain/fades in mixer) → eval engine →
`RenderPipeline::render_frame_timed` (SAME renderer as preview) →
VideoEncoder → Mp4Muxer streaming to job temp → promote on success
(previous good output preserved on failure/cancel). Bake job
(ProRes MOV) shares the renderer.

Tests: `cargo test -p ner-runtime` 56+29 PASS (incl. transition
visible-in-decoded-file, colour-LUT export, failed-validation
preserves previous output).

Real export on Build 7 (qual project da32195f, range 0–6 s, direct
`octavius_export_start` invoke):
- Status Done in ~65 s. Output 1920×1080 (project canvas), 30/1 fps,
  180 frames, duration 6.000 s; AAC 48 kHz stereo, 283 packets.
  Decodes cleanly (ffmpeg frame extract OK).
- Frame @3 s visually verified: test-pattern clip with transform/
  mask crop + "New Text" typography over scene background —
  composition/effects/text consumed from authoritative snapshot.
- Repeat export: byte-identical file (SHA256 equal) — deterministic.
- Cancel (60 s range, cancel at 8 s): status Cancelled (~35 s to
  terminal), no partial file at target, app close after PASS 1 s.
- Performance MEASURED: ~2.8 fps encode at 1080p (65 s / 180 frames;
  audio phase dominates with repeated source demuxes). Full-timeline
  export would take hours at this rate — performance risk recorded,
  optimization deferred (correctness first; do not claim speed).

Not verified: caption-specific rendering (typography path shared,
text clip verified), sample-accurate A/V sync, mixed-format matrix,
long-export stability. Typed work-output promotion to user path
(`octavius_export_save`) not exercised end-to-end this session.

Gate status: export CORRECT on tested segment (metadata, composition,
audio presence, determinism, cancel safety). Performance FAIL vs
real-time expectation (recorded, not hidden).

---

## P1 Cache / Media / Settings + P2 API (2026-12-10)

Render-preview cache: subsystem EXISTS (octavius-preview-cache crate +
shell preview_render service; commands set_enabled/generate/cancel/
status/clear; key = schema+sequence+frames+dependency_hash+
profile_hash; store root `%LOCALAPPDATA%\OctaviusStudio\cache\
preview-render\v1`). Crate tests 67 PASS. Runtime generation on
Build 7: `octavius_preview_render_generate(0..6000)` returns job id
but NO segment artifacts appear and status stays `missing` for
300 s (segments 0/60/120); bake worker produces zero log lines —
failure mode unlogged (likely instant chunk failure hidden by
status-table rebuild from store). Generation does NOT work in this
environment/build as driven; needs investigation before any claim.
Clear works. Verdict: FAIL (generation), identity design sound.

Mixed-format media: qual project (45 clips, mixed sources incl.
320×240 test pattern) previews + exports correctly (frame verified).
Full matrix (4K/vertical/VFR/rotated/sample-rate variants) NOT run.

Project settings: sequence carries canvas/fps/pixelAspect/timebase/
duration/background; qual project settings survived many
Save/Open/relaunch cycles this session (1920×1080 after cycles).
Settings-change corruption checks NOT run.

API/server audit (embedded packaged probe): ALL 10 probed routes
(/api/pexels, pexels-videos, media-search, audio/music, audio/sfx,
voices, caption-backend, research/download, uploads/presign, render)
return HTTP 200 with index.html (SPA fallback) — JSON callers cannot
function without a Next.js server. Callers exist for stock media,
voices, music, uploads (presign/url), research download, transcribe,
render. constants/api.ts references /api/health|jobs|chat|
generate-image|generate-audio|schema — no such route files.
voice-over/generate-voice callers target nonexistent routes (noted
in-tree). Native alternatives exist for media search (native command
per capability map). Verdict: server-dependent workflows
NON-FUNCTIONAL in packaged build; product decision required
(native replacements or declare unsupported). Not removed (per rule).

Integrated regression: harness cycles (boot/play/seek/resume/still/
close ×5) + export segment + prior Phase A/B + persistence cycles
cover launch/open/play/save/close/recover/export. Cross-panel
clip ops (insert/overwrite/trim/split/effects/keyframes/captions)
covered by TS unit suites (4,238) + prior interactive PASS
(Source Monitor, D10/D24 pointer tests), not re-run as one E2E pass
this session.

---

## Second Execution Phase (2026-12-10): Cache Fix + Export Speed + Build 8


### P1-2 Cache generation — root cause found and fixed

Trace (job create → queue → worker → frame → encode → commit → status):
- Job creation OK (returns id, queued DTOs published).
- Queue delivery OK (worker picks chunks, logs after fix).
- Worker startup OK (threads spawn at service bind).
- Frame request FAILED at frame 0 of every chunk: the bake context
  (new_paused_preview, Shared policy) uses the warm GPU device but
  eadback_enabled defaults false, so the GPU path returns a
  zero-readback texture frame with EMPTY rgba. The worker then
  failed the chunk (dimension/size guard).
- Failure was invisible: failure_outcome writes only to the
  broadcaster map; the status COMMAND reads the durable table
  (missing) and rebuild_table masks live states — hence
  permanent missing with zero worker logs.

Fixes:
- worker.rs: ctx.set_readback_enabled(true) for bakes (same rule
  as the still path in state/render.rs — encoder consumers need
  CPU pixels).
- octavius-playback context.rs: texture early-return now only when
  rgba is empty; readback frames scale to the requested size.
- worker.rs diagnostics: pickup info, stale warnings (profile/
  dependency), cancelled warning, failure error log, plus a typed
  frame_size_mismatch guard with the zero-readback hint.
- commands.rs: status pull overlays live broadcaster states
  (queued/rendering/failed/cancelled for the same key) over the
  durable table; ready artifacts always win.
- service.rs rebuild_table: cancelled chunks (same key, durable
  missing) are no longer erased by a rebuild.
- queue.rs (found by the cancel retest): take_next now skips
  cancelled/terminal jobs entirely. Before: post-cancel queued
  chunks baked as fast-path hits and reset the job to Ready.
  Test take_next_never_bakes_chunks_of_a_cancelled_job added.

Evidence (dev exe, isolated static UI on :3000): generate(0..6s)
→ POLL queued/rendering → ready x3 in ~70 s; artifacts committed
(969772 / 1104084 / 1270246 B), index.json 2714 B. Cancel retest
(60..90 s range): in-flight chunk cancelled during encode, queued
chunks never picked up after the fix, zero tmp leftovers, close 1 s.
Persistence: release exe in a later run reported frames 360–900
ready immediately (cross-process reuse). Crate tests 68 PASS.
Acceptance: generation PASS, status transitions PASS, persistence
PASS, cancel PASS (dev exe). Seek-replay of cached frames via the
reader worker: code path exists (resolve_cached/channel A);
not directly observed this phase — recorded honestly.


### P1-1 Export performance — audio phase identified and fixed

Profiling (Build 7 logs): export start 23:25:44.317 → encoding
23:26:37.157 = 52.8 s before first video frame; symphonia demux
opens 23:25:44.320 → 23:26:28.419 (240 opens). Video phase
(180 frames) then ran ~20 s. Audio = ~80% of wall time.
Root causes in ner-audio render_audio_streaming:
1. ClipVoice::new decodes EVERY clip TWICE (measurement pre-pass
   over the file, then a fresh main-pass generator).
2. The pre-pass + main pass cover the FULL source file even when
   the export range is 6 s of a ~12 min timeline.
3. RateStage collected VecDeque front drains per frame (O(n)
   memmove per output frame) and frame_at used iterator skip.

Fixes (behavior-preserving):
- frame_at: direct indexing. drop_before: threshold drain (16K
  samples or tail) — values identical, front derived from in_fed.
- Post-range clips (start at/after nominal range end) skip the
  measurement decode; header-open/resolve failures still record;
  total length floored by skipped starts so the slice end is
  unchanged. Causal racks: a post-range clip cannot emit tails
  into the range (racks are causal, clip-local origin).

Measurement (same 6 s 1080p workload): Build 7 ≈ 65 s total
(2.8 fps); Build 8 audio phase 4.6 s (140 symphonia opens),
Done at ~25 s poll-to-terminal (≈7.2 fps overall). Output:
1920x1080 30/1, 180 frames, 6.000 s, AAC 48k stereo 283 pkts.
Frame @3s visually identical composition. Audio volumedetect:
mean -16.9 dB, max -9.3 dB BOTH builds; astats RMS
-16.868977/-16.875182 dB, peaks -9.278365/-9.296075 dB —
IDENTICAL decoded samples. File SHA256 differs (26C1899B... vs
AB756E52...) — encoder container bytes differ, audio does not.
Determinism note: prior byte-identical repeat was Build-7-internal;
Build 8 repeat-determinism not re-run this phase.
Tests: ner-audio full suite PASS (113+13+13+6+1+2+26+9+36+3+4+4).
Remaining speed: ~7 fps at 1080p still slow for real-time but
10x better; video phase (~20 s/180f) now dominates. Full-timeline
run not executed (12 min timeline ≈ 100 min at this rate);
performance target for RC: full-timeline export completes and
metadata/A-V spot checks pass. Captions-track rendering NOT
verified (typography path verified; caption clips share it).


### P0 closures on Build 8 (SHA256 99B0C4C38292022EB54BC1EBC4B4DA11B9C3DDA1FA05D7D17AC1DFA53063D8E7, 101729280 B, 2026-12-10 06:21)

- P0-1 survival: jobprobe 1600 MB, 210 s window → TIMEOUT alive
  (probe-terminated). Build 7 died 4/4 at 50–98 s. No allocation-
  failure/abort lines in stdout/stderr. PASS.
- P0-2 shutdown: harness cycles 61–65 on Build 8, 5/5 PASS,
  1 s exits, 9 phases, recovery clips=46 each launch.
- TS-armed (UI Play button) close: NOT tested (CDP mouse click
  does not give the button activation/focus in this shell).
  Recorded as residual, not claimed.
- Build 8 binary predates the queue-cancel fix (06:33 dev fix).
  The RC gate still needs ONE consolidated release build
  including it. Build 7 baseline exe preserved as
  octavius-tauri-shell.baseline.exe (SHA256 4C958EEF...54B1AD —
  note: differs from the 8A0A5FFC... Build 7 hash recorded in
  phase 1; the .baseline.exe predates that hash record. The
  phase-1 verified 8A0A5FFC file was overwritten by the Build 8
  link at the shared cargo output path. Flagged honestly.)


### P2-1 API inventory v2 (2026-12-10, release exe probe)

21 GET probes on the packaged exe: ALL HTTP 200 index.html (SPA
fallback). No route removed. Inventory (route file | frontend caller |
feature | upstream | class):

| Route | File exists | Caller | Feature | Upstream | Class |
|---|---|---|---|---|---|
| /api/pexels | yes | use-pexels-images (stock photos) | Stock photo search | api.pexels.com (env key) | External service; native video-only search exists |
| /api/pexels-videos | yes | use-pexels-videos | Stock video search | api.pexels.com | External; native octavius_media_search covers video |
| /api/media-search | yes (nodejs runtime) | AI media tools part_01 | Agent stock search (BYOK per-request keys) | provider APIs via lib/media-search | External; native command exists (video) |
| /api/media-search/test | yes | MediaSourcesDialog | Provider key test | provider APIs | External |
| /api/audio/music | yes | audios.tsx | Music library search | NEXT_PUBLIC_API_URL (default api.example.com placeholder!) | External; endpoint is a placeholder — feature cannot work as shipped |
| /api/audio/sfx | yes | sfx.tsx | SFX search | external (same pattern) | External |
| /api/voices | yes | ai-voice/voice-over menus | Voice catalogue search | dubbing run.app service | External service |
| /api/caption-backend | yes | caption tooling | Python caption engine spawn (venv+uvicorn :8000) | local Python (forbidden-by-stack-rule deps) | Bundled local service candidate — but Python spawn contradicts the no-Python-services rule; needs native caption decision |
| /api/research/download | yes | MediaResultCard, agent tools | Download remote media to project | arbitrary URL fetch | Implementable natively (HTTP fetch + asset store) |
| /api/uploads/presign | yes | upload-service | Cloud presigned upload | upload-file run.app | External service; desktop-native equivalent is local asset import (already exists) |
| /api/uploads/url | yes | upload-service | URL upload | external | External / native-fetch candidate |
| /api/transcribe | yes (+[id]) | caption/transcribe flows | Speech-to-text proxy | API_ENDPOINTS external | External service |
| /api/render | yes (+[id]) | (legacy web render) | Project→export via external backend | external render backend | OBSOLETE in desktop: native octavius_export_start supersedes it |
| /api/health,/api/jobs,/api/chat,/api/generate-image,/api/generate-audio,/api/schema | NO file | constants/api.ts only | (none reachable) | — | Dead references: remove constants or implement; no callers execute them |
| /api/voice-over (+/[id]) | NO file | voice-over.tsx calls fetch | Voice-over generation | — | Caller exists, route missing: fails even in web dev |
| /api/generate-voice | NO file | ai-voice-add.ts (in-tree note admits absence) | Voice generation | — | Caller exists, route missing |

Native equivalents that EXIST: octavius_media_search (Pexels video,
media_search.rs, session BYOK key, MediaResult-shaped), native
research browser/acquisition, native export (supersedes /api/render),
local asset import (supersedes uploads for desktop).

Recommendation (product decision required, NOT implemented):
1. Native-first: move pexels/photos, music/SFX search, transcribe,
   voices catalogue, research download into Tauri commands with
   session BYOK keys (same pattern as octavius_media_search).
   Consequence: packaged build works offline-of-Next; upload-service
   callers rewire to local import; /api/render callers rewire to
   native export or are deleted as obsolete.
2. Bundled local service ONLY for caption-backend if product keeps
   the Python engine — consequence: packaging + security review,
   conflicts with the stack rule against Python services;
   alternative is a native caption command (larger work).
3. Delete dead constants (health/jobs/chat/generate-*/schema) and
   the two caller-without-route features (voice-over generation,
   generate-voice) OR implement them natively; consequence:
   menu items change — product-visible decision.
4. Interim honesty fix (cheap, no feature change): frontend checks
   content-type/JSON.parse failure and shows 'unavailable in
   desktop build' instead of silently treating HTML as data.
   Several callers already fail soft (voices/music return empty
   lists on error) — the HTML-200 path defeats that.
No bundled Next server is recommended: it would duplicate the
Tauri shell, complicate signing/updates, and still need the same
per-route upstream keys.


### Integration phase (2026-12-10): full-timeline export + consolidation

Baselines preserved: octavius-tauri-shell.baseline.exe (4C958EEF...54B1AD)
and NEW octavius-tauri-shell.build8.exe (99B0C4C3...5063D8E7, copied
this phase, hash verified equal to main exe). Source contains the
queue-cancel fix (queue.rs:198+200) and bake readback
(worker.rs:316) — verified by grep. cargo check shell PASS.

FULL-TIMELINE EXPORT (Build 8 exe, range 0–697000 ms, profile env
set but summary emission absent in this binary — logs show only
start/encoding lines; the log_summary_if_enabled hook ships in the
next build):
- Job 67042442-bf5f-4b1d-89c5-bc1dda34cb2a Done in 1112 s (18.5 min)
  for 20910 frames = 18.8 fps encode. Linear progress ~1.4%/15 s
  throughout (no stalls, no degradation mid-run).
- Output: 147,785,461 B, SHA256 5DF4B73F...4438; ffprobe: h264
  1920x1080 30/1, 20910 frames, 697.000 s; AAC 48 kHz stereo,
  32673 packets, 697.000 s; NO subtitle stream.
- Frames @3 s / 300 s / 690 s visually verified: test-pattern
  clip with burned timecode (00:04:23.667 @300 s, 00:10:53.667
  @690 s — matches timeline position within 0.1 s) + motion
  elements. A/V-sync evidence: burned TC agrees with seek time.
- volumedetect full file: mean -23.4 dB, max -9.3 dB (audio
  present across the full timeline, not just head).
- Close after export: 1 s, 9 phases.

Repeat determinism (Build 8, 6 s segment): second run byte-
identical to the first Build 8 run (SHA256 26C1899B...F9D2 both,
776669 B; PNG frame hashes equal). Determinism PASS on Build 8.

Captions: qual project has ZERO caption clips and ZERO text clips
(43 video + 2 audio; transitions 0 — verified by JSON parse).
Caption rendering therefore NOT verified by this project. The
New Text typography in frames comes from the live snapshot
project (boot-hydrated), not the saved qual file. Caption-track
verification still needs a caption-bearing project. Recorded.

Video-phase cost model (from 6 s profile + full-run timing):
gpu_execute typical 25–45 ms/frame sampled every 15th frame but
wall rate is ~53 ms/frame at 18.8 fps → media fetch (per-frame
ffmpeg spawn in the one-shot SegmentVideoProvider path) plus
encode write dominate the remainder. Encoder preset is already
ultrafast (profiles.rs speed_preset). Next optimization target:
streaming decode provider for export (provider_map cursor) —
measured, not yet implemented. Do not regress audio (4.6 s/6 s
segment; full-run audio phase inside the 53 s pre-encode slice
of the segment run).


### Caption qualification (2026-12-10): PASS with two precision notes

New project verify/integrated-dialog/qual-captions.octavius built
from qual-save3 (49 clips): 3 caption clips on the empty S1 track
(CAPTION ONE 1.0-3.5s, CAPTION TWO 4.0-6.0s, BIG styled 7.0-9.0s,
word-timed details per caption-clip-factory.ts), 1 text clip
(QUAL TITLE CARD 2.0-5.5s), cross-dissolve transition 500 ms
BETWEEN V1 pair. Loaded into the live store via
octavius_project_hydrate (chunked CDP push; hydrate returned
dur=12000 clips=49 captionClips=3 — strict loader accepted
after outgoingClipId/handles shaping; two earlier hydrate attempts
failed closed with named missing fields, store untouched).

12 s export Done in 40 s (job 10f391de): 360 frames exact,
1725716 B. Frames verified: t=2s caption ONE (active word ONE
in green) + title card; t=5s caption TWO (active word second)
+ title; t=8s BIG caption (styled marker word in gold);
t=11s clean (no caption/text — windows respected). Word-level
highlight timing follows the words[] marks. No subtitle stream
(expected: captions burn into pixels; ffprobe -select_streams s
empty). Close 1 s, 9 phases.

Precision notes (honest residuals):
1. Caption 1 shows at t=2 s but its window starts at 1.0 s —
   correct. Caption 2 (4.0-6.0) visible at 5 s — correct.
   No off-by-one observed at sampled instants.
2. Cross-dissolve at the 2.0 s cut: frame at exactly 2.0 s shows
   only the incoming (circle-pattern) clip; a 50% blend frame was
   NOT sampled (t=1.7/2.3 not visually compared this run).
   Transition exports (preflight accepts cross-dissolve, unit
   test in ner-runtime), blend midpoint unverified. Recorded.
3. Audio duration 11.483 s vs video 12.000 s in this 12 s export
   (AAC priming/padding tail, 540 packets). The 6 s segment runs
   matched 6.000/6.000. Flagged, not chased: short-segment tail.

An unsupported kind (crossfade) fails preflight by name exactly as
designed (NO-FAKE-PARITY) — observed once during shaping.


### Cache integration + preroll runtime (2026-12-10)

Export precision closures:
- Cross-dissolve midpoint SAMPLED: t=1.9 s shows incoming full,
  t=2.0/2.1 s show outgoing circle-pattern fully, no visible
  50% blend frame between them. Both clips in the pair carry
  the SAME source asset (the 2 s test clips are identical
  content), so a blend is pixel-indistinguishable from either
  side. Verdict: transition ACCEPTED by preflight and exported
  (unit test verified); midpoint blend NOT visually provable on
  this project. Needs a distinct-content pair to prove. Recorded.
- Audio 11.483 s vs video 12.000 s (517 ms gap): source WAV is
  663.0 s with audio clips starting at display 34 s and
  269.5 s — the 0-12 s export range contains NO audio clip
  (first starts at 34 s). The muxer writes a 11.483 s AAC
  placeholder/silence tail (540 packets, volumedetect on the
  source WAV at 11 s has content, gap is range logic not
  source). NOT source duration; export-range behavior.
  6 s segment runs matched durations exactly. Recorded as a
  range-edge behavior to decide (pad silence to range end).

Preroll runtime (Build 8, direct transport invokes):
- Seek to 2 s then Play: preroll armed (gen 11), worker RUNNING,
  playhead advanced 2000 → 10457 ms over the 8 s wait (audio
  clock drift path live), Pause clean.
- Two more play/pause cycles: armed at 10457/12551 ms, advance
  ~2.1 s and ~3.2 s per 2.5 s wait, pause clean each time.
  Zero abandoned/failed arms in 3 cycles. Runtime evidence
  supports the unit-proven fix on these paths. TS-armed (UI
  Play button) still untested by automation.

Cache seek/replay: NOT SERVED — sizing gate found.
- Status reports 14 ready segments (1280x720 artifacts, chunks
  360–1980; index.json 17 segments).
- Still at 1280x720 (exact artifact size) and 1920x1080 BOTH
  render LIVE (GRAPH_BUILT + NODE_TIMING in log; zero
  preview_render CACHE lines). Channel B refuses.
- Why: bake profile is 1280x720 because sync_context fell back
  to the canvas tier (DEFAULT_PROFILE_MAX_EDGE=1280) — the
  monitor size was 640x360 default at bake time, so
  monitor_bake_size returned the tier path. Meanwhile the
  preview config defaults to 640x360 (PREVIEW_LONGEST_EDGE),
  so channel B exact-size gate (1280 != 640) refuses, and
  channel A dimension gate refuses likewise. Generation works;
  SERVING never engages under default preview config.
- The editor UI sets preview config to the monitor size at
  runtime (octavius_preview_config from the TS panel), which
  would align sizes; CDP-driven config sets (1920/1280) also
  produced no CACHE line, pointing at the revision gate or
  table/key alignment as a second blocker — NOT isolated
  this phase. Honest verdict: cache replay UNPROVEN; a
  size-gate mismatch is confirmed; a second gate may exist.
- Invalidation: UPDATE_CLIP opacity edit applied (rev 3→4);
  status still lists the old ready set (table rebuilds on the
  reader beat; keys recomputed — readiness after edit NOT
  re-verified segment-by-segment). Recorded partial.

Playback FPS/A-V drift NOT measured (no perf invoke under load;
playhead advance consistent with ~1x wall clock at samples).


### Cache serving gate isolation (2026-12-10): root cause found

Method: debug logs on every still.rs/refusal gate + reader gates.
Controlled runs at exact artifact size (1280x720) with
settled boot. Result:
- cached_still refused: live (no ready chunk covers frame)
  frame=30/90 chunks=30 — table has 30 chunks, NONE ready.
- Size gate never reached (resolver returns Live first).

Why ready=0 in the table when status reports 14 ready:
rebuild_table computes expected keys from the CURRENT snapshot
and marks Ready only if a validated artifact exists for that
EXPECTED key (store.lookup). The 14 artifacts were baked in an
earlier session (release exe / earlier dev builds). The current
session rebuild produces DIFFERENT dependency hashes, so
lookup misses every baked artifact. Status command overlays
live broadcaster states; the underlying durable table state is
missing for those chunks — the overlay reported ready from
the broadcaster map, not from artifact presence under the
current key.

Most likely hash-drift inputs (projection inputs that differ
across builds/sessions):
- fonts: the snapshot carries ~997 project fonts plus the
  full all_font_rows() catalog union (projection.rs:498-543);
  any catalog change across builds moves every hash.
- clip details: hash includes full details maps (src URLs,
  nativePath, volume, playbackRate...); asset protocol URL
  encoding or path form changes move the hash.
- assets_base / file (size,mtime) fingerprints for
  runtime://sha256 sources.
NOT isolated to one field this phase (needs a two-key diff
harness). Recorded honestly.

Consequence: cache serving works only within the exact build
AND session-state that baked the artifacts. Cross-build reuse
is broken by hash drift. Generation in a single session then
serve in the same session was NOT demonstrated (bake and serve
never ran in one session this phase — the generation proof
was dev-exe session A, serving probes were later sessions).

Fix direction (not implemented): pin the projection inputs to
stable forms (exclude catalog-union fonts not used by the
chunk, canonicalize details src forms) OR accept per-build
cache invalidation explicitly. The RENDERER_BUILD_ID in the
key already scopes by build — drift WITHIN one build across
sessions points at state-dependent inputs (fonts/details).

Preroll runtime (prior phase) stands. Cache invalidation:
edit applies + rev bumps (observed); serve-side stale refusal
code-verified (revision gate + key lookup).


### Keydiff harness phase (2026-12-10): blocked by harness origin

Harness built: preview_render/keydiff.rs (env-gated
OCTAVIUS_CACHE_KEYDIFF=1) logs per-chunk field digests (full
projection hash, geometry, fps bits, window, fonts hash+count,
asset fingerprint hash, per-clip details/effects hashes) from
the single projection_for funnel used by enqueue, bake and
rebuild. Dev build passes (cargo build Finished).

Runtime proof BLOCKED by environment, not by the harness:
- Port 3017 static server started; dev shell loads it.
- Every invoke returns: Origin header is not a valid URL.
  __TAURI_INTERNALS__ exists; invoke is a function; the IPC
  layer rejects the page origin (http://127.0.0.1:3017 is not
  the configured devUrl origin http://localhost:3000, and the
  capabilities default.json grants windows:['main'] with no
  remote-url allowance).
- Port 3000 is held by EonVPNRoutingService (not killable by
  this session scope) and refuses connections.
- A prior dev-exe run in this phase settled and the close
  HUNG (HANG kill after 30 s) once; stderr shows all startup
  stages done, window-shown reached. Recorded as observed.

Next step for the diff (unchanged): run the same harness on the
release exe via embedded UI (tauri.localhost origin is valid)
with a dev build that carries keydiff — i.e. next consolidated
release build — OR add a localhost:3017 capability entry
(product change, needs decision). Do not weaken the origin
check. The harness itself is ready and env-gated.


### Keydiff runtime capture (2026-12-10): SINGLE-SESSION BAKE→SERVE PASS

Consolidated release exe (Build 9 candidate): 101768704 B,
SHA256 D10500585D51D512B04A0F7296805143C7510ACED08BB4ABBDD464C208965015,
built 11m23s with custom-protocol + codegen-units=8. Build 8 backup
preserved (99B0C4C3...). This binary INCLUDES: queue-cancel fix,
bake readback, export profile summary hook, keydiff harness,
still/reader refusal logs at debug.

Capture (OCTAVIUS_CACHE_KEYDIFF=1, release exe, embedded UI):
- Generate 0–12 s: 7 chunks picked, 0 failed, 0 stale.
  Poll: rendering/queued → all 7 ready in ~20 s.
- STILL_1s / STILL_3s at 1280x720: CACHE log lines present
  ([NATIVE-PREVIEW][RENDER] ... CACHE t=1000ms frame=30 rev=3;
  t=3000ms frame=90). Channel B SERVES in this session.
- Keydiff digests: 2820 projection digest lines. Per chunk the
  full_hash is IDENTICAL across enqueue/bake/rebuild calls in
  this session (chunk 0 full=68dff4ded57c725f repeated; fonts
  hash a9248b22304eff4e constant; assets hash varies only by
  chunk content). NO intra-session drift.
- Index now holds 23 segments incl. DUPLICATE keys per chunk
  start (e.g. start=0 has dep 0401a5d1... AND 602ecf9e...;
  start=60 has 43456605... AND 8bb9b3bb...). The older entries
  are from earlier builds/sessions whose keys no longer match
  current projections. profile_hash identical (e9ca43d3...),
  sequence identical. Drift is in dependency_hash across
  builds/sessions, NOT reproducible within one session.

Verdict: bake→durable ready→lookup→cache hit PROVEN in
single session on the release exe. Cross-build/cross-session
reuse still broken by dependency drift (field-level cause NOT
isolated: needs a two-build diff — bake with Build 8, diff
against Build 9 digests; harness is ready for that run).
Invalidation: not re-proven this run (edit path code-verified
earlier). Playback FPS/drift: not measured.
Close after capture: 1 s, 9 phases.


### Cross-build + invalidation (2026-12-10)

Cross-build: Build 8 exe (no keydiff harness) ran the same
generate(0-12s) + stills. Result: RANGE_READY immediately
(POLL_0 all ready), stills SERVED from cache (CACHE lines
frame=30/90 rev=3). Index keys UNCHANGED by the Build 8 run
(23 segments, same dependency hashes as after Build 9).
Verdict: CROSS-BUILD HIT PROVEN for Build 8↔9 (no new keys
written; lookup matched the other build artifacts). The
duplicate keys in the index are PRE-Build-9 leftovers from
earlier dev/release cycles. Field-level first-diff for those
older keys remains open (no harness in those builds).

Invalidation (Build 9, same session):
- Pre-edit still @1s: CACHE hit (rev 3).
- UPDATE_CLIP opacity edit lands (rev 4).
- Post-edit still @1s: REFUSED stale table (table_rev=3 vs
  current_rev=4), then live after rebuild (no ready chunk
  under new key). Stale artifact NOT served. PASS.
- Regenerate: chunk 0 re-bakes (~100 s, rendering), chunks
  60-360 stay ready (unrelated chunks reused — targeted
  invalidation works).
- Post-regen stills @1s/@3s: CACHE hits at rev 4. PASS.
- Note: chunk-0 bake took ~100 s once (10:19:51 pickup →
  10:21:31 next pickup) vs ~2.5 s typical — single slow
  bake under load; recorded, not chased.
- Close 1.6 s, 9 phases.

Remaining cache items: playback FPS/A-V drift measurement;
channel-A (reader during play) cache-hit observation.


### Channel-A playback qualification (2026-12-10): NOT PROVEN; playback abort found + fixed candidate

Channel-A (reader during clock play) still requests: cache enable +
preview config 1280x720 (dimension gate match) + native play.
Still-frame CACHE lines (channel B) do NOT count here.

Run 1 (Build 9, 1280x720): play from 0; transport polls starve
(120 s CDP timeouts); process ABORTS at timeline ~66.6 s:
memory allocation of 3686400 bytes failed (1280*720*4).
Run 2 (Build 9, 1280x720, resilient polls): 6/6 polls timeout
during play; same abort at ~66.1 s. Tick logs (1 Hz): anchor
rate ~1.000x (65 s wall vs 65.6 s playhead, +-1 s slop).
Cached-window (frames 0-360) published ticks carry live
render_us 17-52 ms, same band as live range; GRAPH_EXEC
continues ~22/s in cached window vs ~28/s live. Reader
refusals: ZERO in all runs (debug on). No presented-source
counter captured (perf IPC starves at 1280 during play).

Run 3 (Build 9, 640x360 control): IPC responsive; play ran
3.5 s timeline (poll field bug playhead_ms vs playheadMs).
PERF_END: presented=110, cache_hit=22, fetch=88. Source tag
proven RAM frame-cache (preview_loop/render.rs:653), NOT
disk preview cache. Channel-A publish still unproven.

Fix (candidate abort site): commands/preview.rs cached_frame_rgba
used infallible .cloned() on frame pixels = exact abort size.
Mirrored fallible try_reserve_exact pattern from render.rs:1398;
failure records pressure and returns miss (caller holds frame).
Focused tests PASS (2 cached_frame_rgba tests).
Build 9.1: 101772288 B SHA256 9501A5F40839C675AF40E56827207CF0201F10EDC02B09E5E81DB87C17697E03.
Build 9 backup preserved as .build9.exe (D1050058...).

Run 4 (Build 9.1, 1280x720): shell SURVIVES >=72 s wall play
(max tick frame 1942, 65 ticks), zero aborts, 9 pressure
events handled fallibly, cacheReadDropped=0 (fixed path never
hit failure this run; attribution QUALIFIED). Close during play:
7.2 s, phases=8 (vs usual 9). Node driver OOMed at ~72 s
(harness defect: starved invoke accumulation) before stale
leg; stale-during-play NOT RUN. A/V drift NOT measured
(no audio clock lines; drift grep=0). Presented FPS at 1280:
NOT captured (IPC starvation during play at 1280; at 640
~31/s presented incl RAM hits).

Verdict: channel-A disk serving NOT DEMONSTRATED. Leading
hypothesis (unproven): reader 200 ms beat vs 30 fps playhead
-> lagging publishes lose newest-wins. Playback stability at
1280 improved; remaining infallible sites may exist.


### Channel-A root cause PROVEN (2026-12-10): profile max_edge identity split

Instrumentation (debug, reader.rs + render.rs skip check + service.rs marker accessor):
Run 5 (1280 config, 25 s play): 227 reader beats, ZERO publishes.
Every beat resolves Live (now logged). Marker stays MAX.
Stale/dimension/decode refusals: zero. Reader attempts but
resolve() returns Live for all frames 0-750.

Static chain: sync_context has TWO profile derivations.
Fallback (config disabled): Full tier, canvas 1920x1080,
max_edge=1280 (DEFAULT_PROFILE_MAX_EDGE) -> 1280x720.
Monitor (config enabled, codec-legal size): Full tier,
monitor size, max_edge=3840 (MAX_DIMENSION) -> 1280x720.
profile_hash includes max_edge (profile.rs:112) -> different
hashes -> different segment keys -> store lookup miss ->
table Missing -> resolve Live. Identical rendered output,
two identities.

Run 6 flip-flop PROOF (one session, stills @1280x720):
- Boot config: enabled=true 726x409 (UI startup size; odd
  height -> codec constrain mismatch -> fallback branch).
  LEG1 still: CACHE hit.
- preview_config(enabled=true,1280,720) -> monitor branch.
  LEG2 still: REFUSED live, chunks=350 (table built, none ready).
- preview_config(enabled=false) -> fallback branch.
  LEG3 still: CACHE hit restored.
Same build, same artifacts, same frame: only derivation flips.

Why earlier tests passed: harnesses never enabled a
codec-legal config before generate/stills; boot odd size
accidentally fell back. Real UI: boot config size varies by
monitor/window; any resize or enable-state change between
bake and serve flips identity -> cache invisible.

Fix direction (decision pending, NOT implemented): identity
should describe rendered output, not derivation clamp.
Recommended: drop max_edge from profile_hash (+ schema bump
consideration; existing artifacts orphan once). Alternatives
(max_edge=monitor edge hack, unify derivation) recorded in
FIX options: A hash-input removal (preferred), B derivation
unification breaks monitor-exact consumption, C edge hack fragile.
Tier field also in hash; review in fix phase.
Close: 1 s, 9 phases (runs 5+6).


### Profile identity fix + qualification (2026-12-10): ALL CACHE GATES PASS

Fix: profile.rs profile_hash drops max_edge (derivation clamp, not
rendered output); PREVIEW_CACHE_SCHEMA_VERSION 1->2 (key.rs:25).
Schema review: store lookup is exact-key HashMap; v1 artifacts miss
safely and age out via LRU; no incorrect reuse possible.
Crate tests: 69 passed (incl. new cross-derivation equality test).
Build 9.3: 101760000 B SHA256 2A58A757D880751B8CDF2A15C93CCFDF71E7C14131F732F49BA393C0742CC711.
Backups preserved (.build8/.build9/.build91/.build92).

Run 7 acceptance (single session):
- Bake 0-12 s under boot derivation (726x409 -> fallback).
- LEG_A still: CACHE rev3. LEG_B still after enabling 1280x720
  config (monitor derivation): CACHE rev3. IDENTITY UNIFIED.
- Channel A: 65 reader publishes with artifact identity
  (dep/path/ordinal/decode_us logged); 1 tick skip fired
  (frame 0, preroll hold); skipLag=446 (reader decode
  40-865 ms vs 33 ms tick cadence -> reuse rare; publishes
  still land in ring and compete newest-wins).
- PERF_AFTER_PLAY: presented=171 (~10.7/s over 16 s at
  1280 on this loaded 8 GB box), deadline_misses=86,
  RAM cache_hit=11, fetch=129, unknown=31. Anchor rate ~1.0
  (pause playhead 16995 ms ~16 s wall). A/V drift: no audio
  clock lines exist; NOT measured.
- Edit opacity -> LEG_C still REFUSED live (stale rejected).
- Stale play: 30 publishes post-edit ALL rev4 (unaffected
  chunks 60-360 serve current content; chunk 0 live-only
  pre-regen). ZERO pre-edit publishes. STALE-DURING-PLAY PASS.
- Regen: chunks 60-360 stayed ready; chunk 0 re-baked after
  ~279 s (ANOMALY: single very slow bake under load; typical
  2.6 s). LEG_D stills CACHE rev4. Close 1 s, 9 phases.

Run 8 (fresh process): R1 still CACHE (boot derivation),
R2 still CACHE after config flip (monitor), 28 channel-A
publishes during 12 s play. Restart persistence PASS.

Remaining perf item (not correctness): reader publish lag
(200 ms beat + 40-865 ms decode) makes tick reuse rare;
lead-ahead reader is a future optimization decision.
Presented FPS at 1280 (~10.7/s here) and A/V drift remain
open measurements; A/V drift has no log evidence path yet.


### Phase A playback performance investigation (2026-12-10)

Decode breakdown (run7 publishes n=65, decode_us logged):
- Sequential same-segment: median 122 ms per publish
  (decodes ~8 frames forward per 200 ms beat gap)
  ~15 ms/frame decode+pipe under load.
- Segment switch (low ordinal after open): median 326 ms,
  max 760 ms (ffmpeg spawn + startup + decode to ordinal).
  Switch occurs every 2 s of timeline.
- Reader cadence: gate sleep 200 ms + decode = ~3/s
  publishes. Playhead needs 30/s. Chase-desired design
  structurally lags; tick skip fired 1/65 publishes.
- Disk I/O: not dominant post-warm (sequential same-file
  reads; 40 ms floor publish = 5-frame decode-forward).
- stderr: -loglevel error (codec.rs:181); undrained pipe
  stall ruled out. Pipe is pull-based, no read-ahead.
- NEW SITE: reader.rs:90 vec![0u8; frame_bytes] infallible
  per-frame alloc (same abort class; fix bundled next reader phase).

Tick/presentation at 1280 (run7): GRAPH_EXEC cached window
131/12 s (~11/s; was ~22/s pre-fix) — reader publishes
relieve tick via ring race. Tick render median 34 ms cached
window (still renders; skip rarely fires). Presented
171/16 s = 10.7/s; deadline misses 86. At 640: ~31/s.
Size scaling implicates CPU/memory-bandwidth copies.
IPC: pause+perf answered in run7 (run2 starved) —
load-dependent variance, not proven fixed.

279 s regen explained (run9 pixel/size forensics):
GStreamer stream-read timeouts per bake frame after play
opened live decoder windows (cursor-capacity-exhausted,
2 windows). ~5 s timeout/retry cadence x60 frames.
Artifact cf461b34 = 244552 B (vs rev3 292176 B): content
valid, NOT blank fallback. Correctness OK; bake-after-play
latency defect stands. Run9 regen instant = dedupe hit on
run7 artifact (same key), contention not re-triggered.

Lead-ahead evaluation (measurements): continuous decode
capacity ~66 fps sequential (15 ms/frame loaded) vs 30/s
need = feasible on paper; spawn cost 326 ms/2 s timeline
needs pre-open. Design: reader becomes producer decoding
ahead into ring; tick keeps skip check. NOT implemented
this phase (investigation only). Acceptance for next phase:
skip-fired >80% cached window, presented >=28/s at 1280.
A/V drift: still no log evidence path (grep=0).


### Reader lead-ahead plan (2026-12-10): doc 27 written, no implementation

Plan: docs/production/four-panel-audit/27_READER_LEAD_AHEAD_PLAN.md.
Key verified constraint: ring take_latest presents newest published
and discards older (ring.rs:576) -> ahead frames must queue OUTSIDE
the ring; publisher releases frame when due. Bounded 192 MiB queue,
segment pre-open, decode-time revision stamps (drop on mismatch),
P0 fallible reader.rs:90 alloc bundled. Qualification Q0-Q7 with
numeric gates (skip rate, presented 1280, switch gaps, drift).
No code changed this phase.


### Lead-ahead implementation + qualification (2026-12-10)

P0: reader.rs read_frame_bytes fallible (try_reserve_exact, pressure
tag preview_reader_decode). Producer/publisher reader rewrite:
ahead queue outside ring (192 MiB byte cap), decode-time gen/rev
stamps, segment pre-open (20-frame runway), discontinuity flush.
Build 9.4: 101788672 B SHA256 5277887059157EC058C6B5D5B583474E98B6954A6BC545BF7D4A5880D0A5B37E.
Tests: preview-cache 69 pass, preview_pipeline 91 pass.

Run10 (first cut): discontinuity bug (prod_next as low-water mark)
flushed+respawned per iteration -> queue never built, IPC wedge,
close hang. Fixed: backward trigger = rewound past marker or
>300 frames behind head. Run11 (fixed):
- 372/421 cached frames published timely; publish gaps median 1
  (365/371 consecutive); ALL 6 segment boundaries seamless
  (pre-open 6/6, switch 6/6). Decode median 8 ms/frame.
- Skip fired 191x (pre-fix: 1). Queue max 53f/186MiB (cap holds).
- Close during play: 1 s, 9 phases. No aborts.
Run12: leg1 pause+perf landed: presented=135/16 s (~8.4/s),
deadline_misses=56 -> 28/s gate NOT MET; bottleneck is
downstream tick iteration/delivery at 1280, not reader supply.
Mid-play edit: flips snapshot rev after 13 s lag under load;
zero incorrect publishes (chunk0 edit landed after playhead
passed chunk0); no rev4 pubs (desired past cache by flip).
Then tick thread wedged ~13:27:48 (frame ~950, live territory):
GRAPH_EXEC stops, IPC dead, reader beats continue, close hangs
(killed). Cause UNPROVEN (media-fetch capacity deferral is
leading candidate). Intermittent: run11/run13 closes clean.
Run13 flush proof: pause with queue=54f/190MiB ahead -> edit
chunk 120-180 -> maintenance stale flush logged; stamp flushes
on gen boundaries; post-edit publishes 76 ALL rev4, edited
chunk 120-179 ZERO publishes (live). Flush paths PROVEN.
Run13 anomaly: playhead rate ~2x wall in both legs (pause
returns 9701 ms after ~4.5 s; 21621 after ~6 s) — clock/UI-tick
double-advance candidate, UNPROVEN, pre-existing area.
A/V drift: still unmeasured (no audio clock evidence).
Queue cap tuning: producer fills to cap routinely; smaller cap
(e.g. 96 MiB) likely sufficient lead — future tuning.


### Downstream tick/IPC/presentation investigation (2026-12-10)

P2 clock: direct measurement run14 at 640x360, 44 polls/250 ms:
rate = 1.000x (14089 ms playhead / 14099 ms wall), smooth,
no jumps. Single native clock thread, stateless anchor math
(engine.rs:330). UI sync_from_store fires only on undo/load.
Run13 ~2x appearance NOT reproduced -> disposition: measurement
lag artifact under 1280 IPC queueing. No clock defect confirmed.

P0 wedge: run15 (45 s scripted play + extraction overlap =
62 s wall, frame 1822, live territory) ticks alive to close,
close 1 s/9 phases. NOT REPRODUCED. Run12 occurrence stands
as single intermittent event (tick silent after frame ~950,
reader healthy, IPC dead, close hang). Mechanism unproven;
media-fetch block remains leading candidate. No fix.

P1 presentation budget @1280 (tick logs, sampled): live-window
interval median 47 ms with render 17 ms -> ~30 ms fixed costs
per iteration. Cached-window samples (n=11) interval median
139 ms with render 0 -> fixed costs dominate even on skip.
Per presented frame copies: cache-insert 3.7 MB + tap 3.7 MB
+ ORPV message 3.7 MB (+ render output). Presented ceiling
~= tick iteration rate = 8-11/s @1280 vs ~31/s @640.
Perf stage percentiles @1280 UNCACHABLE: snapshot/pause/spacebar
IPC all starve during play (runs 16/17, 3 attempts each);
occasional success (run7/12) is load luck. IPC starvation
during 720p playback = user-visible stall risk on this box.
A/V drift: internal audio-clock trimming exists
(playback_clock.rs drift_action) but no external evidence
path sampled; still unmeasured end-to-end.


### P1 downstream + run18 death (2026-12-10)

Run18 (1280 play + control probes + OS sampler): CTRL before
play 4 ms; CTRL_1 (play+3 s) 1874 ms; CTRL_2..23 all timeout
(8 s); spacebar CDP timeout. Native tick/reader healthy while
control dead -> frame traffic and control share WebView renderer
main thread (ORPV 3.7 MB messages + texture upload).
Sampler: shell CPU 150-236% during play; WS 355 MB -> 1.9 GB
in ~35 s (~45 MB/s); threads 105 -> 211. FrameCache bounded
(60f/256 MB) -> growth is elsewhere (prime suspect: Tauri channel
queue retention in-process; bound UNVERIFIED). Death 14:12:08Z:
memory allocation of 3686400 bytes failed (allocAbort=1),
playhead frame ~1071 live territory, tick alive at death.
Perf percentiles @720p still uncapturable (snapshot starves).
Full audit: doc 28 (12 subsystems + format matrix). P0 wedge:
NOT REPRODUCED run15; run18 death is separate memory-exhaustion
failure, mechanism hypotheses recorded in doc 28.


### Frame-delivery bound implementation + runs 19/20 (2026-12-10)

Retention owner ESTABLISHED (source): tauri 2.11.5 ChannelDataIpcQueue
(Arc<Mutex<HashMap<u32,InvokeResponseBody>>>, app-managed) holds every
>1 KiB payload until JS fetch removes it; send() evals a fetch invoke
and returns immediately — unbounded in-process retention when JS lags.
Bound implemented in frame_stream.rs: sent-but-unacked (seq,bytes)
tracking, soft cap 64 MiB, hard cap 256 MiB, 500 ms forgive for
fetched-but-rejected (JS acks only presented frames),
StreamSend::Backpressured, delivery pre-tap gate skips tap copy
when full, note_ack wired in octavius_preview_ack. Stills fall
through to PNG leg on Backpressured. Unit gate test PASS; shell
frame_stream 7 pass, preview_pipeline 91 pass. Build 9.5:
474E4E73755C5A5250BFC8887B265D10929157E31120C8F0715485A948F7743E (101786112 B).

Run19 (bound active): control probes 458-1370 ms during cached+
early live (vs run18 total timeout from probe 2), then timeouts
from play+19 s; shell WS peaks 815 MB then DECLINES to ~405 MB
(no runaway; run18 hit 1.9 GB + abort). No abort. Tick+clock
silent after 14:55:18 (frame ~3209, desired frozen 3235) while
reader beats continue -> tick/clock silence REPRODUCED (run12
family), close still 1.1 s.
Run20 (pure-JS probes): JS eval OK 15-64 ms until play+33 s,
then JS_TIMEOUT forever (renderer main thread wedged — CDP eval
itself dead, not just IPC). Renderer pid WS 2.9 GB, CPU 130-157%.
Tick alive to frame 5044; close 1.1 s. Shell WS bounded 313-335 MB.
Copies removed this cycle: tap copy skipped only when backpressured
(gate exercised: WS bound held; counter not in logs).
Presented FPS @720p: unchanged class (~8-11/s, tick-bound);
28/s gate NOT met. Renderer wedge root cause UNPROVEN next:
JS heap profile at wedge (CDP HeapProfiler) + writeBuffer stall
vs GC spiral vs per-frame React updates.


### Renderer wedge capture run21 + forgiveness hardening (2026-12-10)

Forgiveness audit: forgive releases OUR accounting only; Tauri entry
lives until JS fetch. Late ack safe (idempotent pop, context-checked).
Sequence monotonic per attachment, no reuse. NEW: cumulative forgive
budget 64 MiB/attachment (dead-consumer trickle bounded) + JS
fetched-ack (octavius_preview_fetched) releasing accounting at true
fetch receipt for rejected frames. PNG still leg: single-frame
allocations, fallible reserve, request-scoped (no retention path).
Tests: frame_stream 8 pass incl. budget test. Build 9.6:
A7BA35F47E66007E19167CF3CB8F80DAA4E87B87BB0224A6EBEF02FFD9F6D3A9.

Run21 wedge capture: JS eval OK until play+29 s (probe_9 dead).
Heap before/mid: 277.9 -> 280.7 MB self (flat); JSArrayBufferData
242.8 MB in 7 pre-existing buffers; top growth InstructionStream
+1.74 MB (JIT). NO frame-buffer accumulation pre-wedge.
Longtasks: 26 by probe_8, max 327 ms. Wedge-time heap snapshot:
CDP timeout 120 s (inspector blocked too). Renderer pid WS
748 MB -> 1.57 GB during snapshot attempt, CPU 227-306%.
Shell bounded (205 MB), tick alive to frame 4919, close 1.1 s.
Disposition: gradual JS heap retention EXCLUDED pre-onset.
Remaining hypotheses (unproven): synchronous GPU upload stall,
GC churn livelock (progressive invoke latency fits),
frame-triggered JS infinite loop. Discriminators recorded:
heap-profile at wedge via Profiler sampling, WebGPU-off A/B.
P0: run21 tick alive throughout -> wedge family unchanged
(run12 + run19 tick silence; renderer wedge separate).


### Renderer wedge isolation runs 22-24 (2026-12-10)

Forgiveness hardening: cumulative forgive budget is process-lifetime
(forgiven_bytes never reset; detach folds queue bytes into forgiven;
hard cap counts queue+forgiven). Remount-bypass test PASS.
frame_stream 9 pass. Build 9.7:
4D8287AEAB38A46E983B707D880535CC8E3AD503EE75B15701A0F4F8ACD2840C.

Run22 (metrics+profiler): Performance.getMetrics responds even at
wedge (inspector counters survive). TaskDuration 0.44->30.1 s;
ScriptDuration only 9.3 s (31%); JSHeapUsedSize EXPLODES
29 MB -> 394 MB between probe9 and wedge metrics. Profiler.stop
times out 45 s at wedge. Wedge onset play+~30 s.
Run23 (STREAM DETACHED at play start): wedge STILL reproduces
at ~30 s (probe11 dead, metrics+profiler unreachable).
=> frame delivery NOT required for wedge. Longtasks 145 by
probe10 (max 149 ms). Heap flat pre-wedge (39 MB metrics).
Run24 (mid-play profile stop at 15 s OK, 4091 samples):
(program) 39.5%, (idle) 13.3%, GC self 3.1%, no dominant JS
function (minified). rAF reg==exec within 3 at all probes
(no callback pileup). Wedge at play+~28 s; heap metrics jump
43.7 -> 294.7 MB at wedge. pubOk=0 anomaly (reader silent
this run, unexplored; wedge reproduced regardless).
Hypotheses: H3 JS loop pileup REFUTED (rAF counts, script share).
H2 GC livelock: WEAKENED (GC self 3.1% mid-play; heap burst at
death could be consequence not cause). H4 React: Layout/Recalc
~35/s flat pre-wedge, no escalation captured. H1 GPU stall:
CONSISTENT (non-script task time dominates; abrupt onset;
inspector stop blocked) but UNPROVEN. Cause NOT established.


### Renderer wedge isolation runs 22-29 (2026-12-10)

Run22 metrics: Task 0.44->30.1 s, Script only 9.3 s (31%);
JSHeapUsed 29->394 MB at wedge. Profiler.stop blocked 45 s.
Run23 DETACHED stream: wedge persists (~30 s). Frame delivery
NOT required. Run24 mid-play profile: (program) 39.5%, GC self
3.1%, no dominant JS fn; rAF reg==exec (gap<=3).
Run25/27 CDP Tracing (page + browser level): 0 events both —
BLOCKED path in embedded WebView2. WPR/ETW: start fails
(policy elevation) — BLOCKED. Run26 visibility override: API
not found (-32601) — BLOCKED. Run28 canvas removed (3 nodes):
wedge persists. Compositor/canvas NOT required.
Run29 detached + rAF timing: cbMax 7 ms flat, cbAvg 0.1 ms,
heap flat 270-281 MB, probes 1-17 ms until abrupt death
between probe11/12 (play+~29 s). Wedge metrics: Task +11.8 s,
JSHeapUsed 27 -> 231 MB. Tick alive (frame 930, rate 1.0x).
Exclusions: frame delivery, canvas present, rAF pileup,
JS callback growth, heap retention pre-onset, React escalation.
Remaining: renderer-native synchronous block (GPU process CPU
127-306% even detached/no uploads) vs GC death spiral in
final seconds (heap burst at death). Cause NOT established.
Next discriminators: elevated ETW, tracing launch flags,
WebGPU context teardown isolation, tick-listener isolation.


### Targeted performance + wedge investigation (2026-12-10, post-audit)

Phase 0 provenance: Build 9.7 exe (101,778,432 B, SHA256 4D8287AE...2840C, mtime
21:57:32) post-dates every dirty code file mtime; only docs 25/26 changed after
the build. Working tree = build source state for code (mtime evidence).
Qual drive scripts launch D:\octavius-tauri-target\release\octavius-tauri-shell.exe.
Backup preserved: octavius-tauri-shell.build97.exe (hash verified identical).

Phase 2 activation (code-verified): always-on retry fires only on enable failure
(schedule stops on first success). VCS snapshot: kill-switch OFF both sides
(TS native-vcs-client.ts:29, Rust state/core.rs:43); navbar invokes no-op.
Resource governor: always on, 500 ms tick, tier from memory headroom.
Session-health: always mounted, 750 ms invoke. Preview-cache 30 s checkpoint:
dead code, zero callers. Autosave excludes SET_PLAYHEAD. None proven causal.

Phase 1 baseline run30 (Build 9.7, 720p config, perf-snapshot poll):
- Snapshot answers until play+18 s (0.5-1.5 s latency), then eval dead (wedge).
- Raster auto-downgrades: 1280x720 -> 960x540 (+4 s) -> 704x396 (quality-down x2).
- Steady (+18 s, 704x396): loop.iteration p50 36.1 ms; render p50 29.4 ms
  (scene: fetch 0.58, alloc 0.15, upload 0.47, decode 1.35, scale 6.55,
  composite 3.68, readback 3.80, eval 0.09 ms; medians sum 16.7 ms, ~13 ms
  unattributed inside render); cache-insert p50 3.7 ms; frame.queue p50 2.9 ms;
  delivery.sink p50 11.2 ms; frame.gate p50 7.2 ms; ipc_copy p50 4.3 ms
  (excludes reserve/header span at time of run); ipc_send p50 0.06 ms;
  ring_wait p50 0.6 ms; gate_age p50 1.4 ms.
- Source split presented: gst_live 0, fetch 60, cache_hit 11, unknown 164.
  Generic path stamps Fetch unconditionally at render return
  (render.rs note_frame_decode Fetch) and fetch_wait = eval->return by
  construction; fast-path frames carry Unknown. gst_live zero is therefore
  an instrumentation classification artifact, not proof peek never serves.
  decode_to_eval.gst_live gauges read 0 (no join samples).
- GST diag: buffer_depth 16/16, high_watermark 8 (full), reader parks;
  ms_since_last_produce spiked 3950 ms (+10 s); capacity_deferrals 1;
  live_windows 2. PTS produced/consumed advance; counters reset on window
  recreate. Runtime decoder log (Dec 9-10 runs): d3d12h264device1dec
  (hardware) selected by decodebin autoplug.
- transport.playhead_ms gauge reads 0 throughout play (anchor field not
  refreshed); tick log shows real playhead advancing. Gauge validity defect.
- A/V: audio.playing 0, drift 0 (direct IPC play bypasses TS audio arm);
  drift distribution NOT measured this run.

Phase 3 code change (diagnostics only): drift_observation() publishes raw
measured drift every sampled tick + new av.drift_valid gauge; audio_master
semantics unchanged (Trim only). Test drift_observation_separates_absent_
from_measured_zero passes; drift_action_policy_pra08 passes.

Phase 1 code changes (diagnostics only): delivery.tap phase timer around
tap_with_context; frame_stream ipc_copy span now includes reserve+header;
GStreamer WindowQueue pull_wait/copy totals -> diag.gst.pull_wait_us_avg,
copy_us_avg, timed_frames. No behaviour, limit, or ack change.
Checks: cargo check ner-decoder ok (1 pre-existing warning); shell check ok
(6 pre-existing warnings); frame_stream 9/9; gstreamer_provider_test 12 pass
+1 ignored (known HW teardown diagnostic).

Phase 4 lifecycle: two-window capacity deferral observed live (1); seek/resume,
long-seek bound, shutdown bounded, two-consumer independence pass gated tests.
Unbounded join in GstWindow::close remains code-proven risk (no join deadline);
ignored test documents HW-decoder teardown crash on this machine.

Run31 (Build 9.8 = 9.7 + drift/tap/gst timers, 101,744,640 B, SHA256
58625D0C...4459444): true 1280x720 raster held. delivery.tap p50 5.83 ms,
p95 11.5 ms, max 15.1 ms @3.69 MB. delivery.sink p50 11.4 ms. ipc_copy p50
4.29 ms (span now includes reserve), ipc_send p50 0.06 ms. gst pull_wait
avg ~3.0 ms, copy avg 0.23 ms (pooled buffer). decode_to_eval.gst_live
p50 163 ms (queue residency, samples joined this run). loop iteration
p50 42 ms, render p50 31-36 ms (composite 9.8 + readback 9.5-12.8 ms).
Presented 122 by play+16 s (~7.6/s). Wedge reproduced (eval dead after
play+16 s poll; fail from +20 s). av.drift_valid present and 0 (no audio
session on direct-IPC play path) - absent sample now reads invalid.

Run32/33 tap pooling A/B: pooling implemented in LastFrameTap (one spare
buffer, Arc::try_unwrap recycle, held snapshots never mutated; 5/5 tap
tests pass incl. new recycling test). Build 9.9 (101,776,896 B, SHA256
FE92C5A6...0C9B646F). Run33a baseline (build98 @704x396 config): tap p50
0.87-1.23 ms per 1.11 MB frame. Run32 pooled @704 config under 3x heavier
machine load (loop p50 105-131 ms vs 32-38 ms): tap p50 ~2.0 ms. Run33b
pooled rerun failed (renderer unresponsive during bake poll; app exited;
inconclusive). Verdict: pooling effect NOT DEMONSTRATED under controlled
conditions due load variance; mechanism (fresh-allocation page faults vs
pooled gst copy 0.23 ms) stands from run31. Code kept: correct, bounded
(one buffer), alloc-failure path preserved. Revisit with locked-load A/B.

Phase 5/6 status: no behaviour change beyond tap pooling + diagnostics.
720p sustained >120 s, 28 FPS, control p95 <100 ms, wedge-free: NOT RUN /
FAIL (wedge reproduces in every run30-32). A/V distribution: NOT MEASURED
(direct-IPC harness never arms audio; valid-gauge now distinguishes).

### Environment compromise label (2026-12-11)

Runs 30-33 are labelled ENVIRONMENTALLY COMPROMISED and must not serve as
the performance qualification baseline. Facts: C: free space was zero during
part of the earlier testing period and was cleared to 38.3 GB afterwards;
the exact clear time relative to runs 31-33 cannot be reconstructed from
current measurements. Available RAM measured 0.73-0.87 GB (counter 739-872
MB) with active paging (Pages/sec 57-586) after the runs; installed RAM is
7.84 GB. Results remain diagnostic evidence only. Controlled retest of
Build 9.9 requires >=38 GB C: free throughout (currently satisfied) AND
>=3 GB available RAM at startup with pressure monitored (not satisfied:
0.84 GB at recheck). Retest NOT STARTED pending user freeing memory.

### Run34 controlled retest (2026-12-11, Build 9.9 unchanged)

Agent freed memory per owner instruction: Brave closed (1.65 GB, 17 procs),
Chrome closed. Available RAM 0.97 GB -> 2.78 GB at launch (3 GB target not
reached; agent's own opencode ~0.65 GB and system processes excluded).
Paging pre-run ~0-15 pages/sec. C: free 38.7 GB. Harness files had been
wiped with the C: cleanup; qual34 harness rewritten identical in method
(1280x720 config, perf-snapshot poll, wedge = eval death).

Results: raster governor downgrades to 704x396 immediately (no true-720p
hold). Presented 244 by play+19 s (~12.8/s cumulative @396p; achieved_fps
gauge spike 27.2/s in final window). Late-window loop p50 30.8 ms, render
p50 25.1 ms @396p (run30 @396p: 36.1/29.4 ms). Tap pooled p50 1.85-2.8 ms
@1.11 MB vs fresh run33a 0.87-1.23 ms: pooling benefit still NOT
demonstrated. ipc_copy p50 4.8-7.0 ms @396p. capacity_deferrals 0.
WEDGE REPRODUCED: eval answers to play+19 s, dead at +23 s poll, with
paging near zero and disk healthy. Conclusion: wedge is independent of
RAM/disk pressure in this test; poor presented FPS persists under
normalized conditions (intrinsic pipeline cost, not primarily environmental).
Run34 label: normalized-best-effort (2.78 GB < 3 GB target). Runs30-33 stay
ENVIRONMENTALLY COMPROMISED. Production NOT APPROVED unchanged.

### Track A/B investigation (2026-12-11, runs 34-35)

Track B governor (code-proven): input is per-render resolution_sensitive_us
(effects+composite+grading+transition+readback+scale, timing.rs:155) vs frame
budget (33.3 ms @30fps). StepDown after 3 consecutive renders above 80%
budget (26.7 ms); StepUp after 45 consecutive below 50% (governor.rs:57-78,
render.rs:1729). At 720p startup, composite+readback p95 sums exceed 26.7 ms,
so two step-downs fire within seconds (quality-down=2, overrun=55 in run34)
even though medians (19.3 ms) sit below threshold. Recovery never observed:
@396p sensitive cost ~14.9 ms vs 16.7 ms up-threshold is borderline and no
quality-up counter appears. Governor bypass prohibited; no change made.

Run34 frame accounting (final snapshot): sched_published 2236; ring published
533, consumed 533, dropped 0, coalesced 0; stream-sent 244 = presented 244;
stream-backpressured 288 (delivery drops at in-flight gate); decisions:
Present 244 only; deferrals 0. Presented rate is therefore delivery/ack-rate
bound (~12.8/s cumulative @396p), not generation bound. The 27.2/s achieved
gauge is a late rolling-window spike, not sustained rate.

Track A run35 (RAM 3.22 GB at launch, paging ~0-125/s pre-run; formal RAM
gate passed): wedge reproduced again. Last good poll play+19 s (19:23:32Z),
first failure completes play+23 s (19:23:45Z). Process/thread capture at
boundary (2 s sampler + Win32_Thread): the large WebView2 child (pid 39976,
23-27 threads) stays ALIVE with 150-253% CPU after the boundary; working set
grows 507 MB -> 1934 MB over ~40 s post-boundary (heap explosion continues).
Thread states show 1 running / 26 waiting (wait6 Executive x22, wait15 x4)
IDENTICAL before and after the boundary: no new blocked-thread signature at
CIM granularity. Shell CPU falls 228-308% -> 47-120% post-boundary (delivery
starved by missing acks). Native tick log lines absent this run (rewritten
drive omitted RUST_LOG=debug), so tick continuity is inferred from shell
thread counts only. Process-type identity (renderer vs GPU) not captured.
Determination: evaluation servicing stops while the process lives and burns
CPU; exited = NO; hard deadlock = NOT SUPPORTED (running thread + CPU);
blocked-in-servicing vs busy-loop (GC?) = UNRESOLVED without stacks.
Neither investigation is complete. No GPU cause claimed. Build 9.9 unchanged.

### Tracks A/B/B2 targeted stage (2026-12-11, run36, Build 9.9)

Run36 conditions: RAM 3.33 GB pre-run (gate pass), Brave closed by agent,
paging near zero pre-run. Wedge reproduced: last good poll play+19 s
(19:31:10Z), first failure play+22 s poll (19:31:24Z). Capture fired at
19:31:26Z via marker watcher; dump 185,639 B parses clean.

Track A: renderer identified by command line (--type=renderer, pid 6888,
26 threads, WS 1160 MB at capture); GPU process pid 20576 separate.
Exactly ONE thread (tid 43184, first in dump thread list) has RIP inside
msedge.dll user code (+0xefebe0); all 25 others sit in ntdll wait stubs.
Stack-scan frames for tid 43184 are inconclusive (repeated pointer values,
no symbol unwind). Native clock.tick continues to 19:32:21Z (playhead
90.7 s) - tick alive through wedge, now directly logged. Finding: one
running Chromium thread, all others waiting; exited/deadlock excluded
again. Which thread (main vs compositor/raster) and which function:
UNPROVEN. No GPU inference made (GPU process separate, no completion data).

Track B: JS presentation trace enabled (no code change). 214 samples,
sequences 2..216, span 19.33 s, 0 incomplete. parse_us mean 52 us (timer
quantized, mostly 0). padding_us (writeTexture sink) never fired (0 rows).
enqueue_us (whole upload incl draw submit): p50 2.0 ms, p95 3.4 ms, max
7.7 ms @3.69 MB. Receive interval: p50 83.3 ms, p95 155 ms - JS arrival
pacing equals presented rate (~12/s). JS parse+enqueue consume ~2.2 ms of
the 83 ms median interval; the remainder is unmeasured main-thread time
between callbacks (candidates: per-ack React verdict render, paint/layout,
GC, ack invoke dispatch). First limiting stage: callback arrival pacing on
the renderer main thread; JS-local work (parse/upload) is NOT the limiter.
Dispatch-to-JS true latency still unmeasured (no sent_at in ORPV header);
Rust inflight bytes still not exposed as a gauge (inflight_bytes() exists
at frame_stream.rs:257 with no snapshot caller).

Track B2: startup stage_summary lines (19:30:52Z play+2s): total 69.2 ms,
composite 27.3 ms, readback 8.3 ms, decode 6.0 ms -> sensitive 35.6 ms >
26.7 ms threshold. Next line 19:30:54Z: sensitive 30.7 ms (scale 11.0 ms
during transition). Three consecutive over-threshold renders step down
twice within seconds; medians later sit below threshold but 45-render
recovery streak never completes @396p (scale cost stays in sensitive sum).
No threshold change proposed without isolated experiment approval.

Proposed next changes (require approval, none made): (1) expose inflight
bytes/ack-age gauge; (2) add sent_at to ORPV header or JS receipt ack with
Rust receive stamp to measure dispatch latency; (3) proper stack unwind
(symbols) for tid-class identification. Verification: focused tests +
repeat run36 harness identical conditions.

### Symbolized unwind + repeat captures 37/38 (2026-12-11)

Track A: msedge.dll PDB lookup blocked - public symbol server returns 404
for the EdgeWebView 158.0.4370.61 PDB (key GUID from PE debug directory,
verified). Fallback executed: strict x64 .pdata unwind in Python against
the live msedge.dll PE + dump stack memory. Run36 dump: one running
thread (tid 43184), RIP msedge.dll+0xefebe0 in function 0xefeb09-0xefece4;
unwind reaches a return address in unlisted code region 0x7fff6d2cxxxx
(consistent with V8 JIT code range, unproven). Run37 capture FAILED
(watcher pointed at a nonexistent qual37-capture.ps1 copy; harness flaw,
no dump - recorded honestly, wedge still reproduced). Run38: renderer
pid 42916 by cmdline; exactly one running thread again (tid 37908, 25
threads), RIP msedge.dll+0x315344 - a DIFFERENT function than run36.
Frame 2 unwinds cleanly to 0x314470. Different running PCs across
captures indicate actively executing code sampled at random points, not a
thread parked at one instruction. Function identity remains unproven
without symbols. Dumps preserved: qual36-renderer.dmp, qual38-renderer.dmp.

Track B: proposal submitted as
docs/production/four-panel-audit/29_DELIVERY_TIMESTAMP_PROPOSAL.md
(no implementation). Design: Rust ack-age gauges (fetched vs upload ack,
inflight bytes/count) + JS ack RTT in trace + clock-probe calibration
with uncertainty bounds. Wire format unchanged.

Track B2 (runs37+38 startup reproduction): first-line composite spikes
run36 27.3 ms, run37 16.8->26.3 ms, run38 373.6 ms (first frame, total
481.9 ms). Sensitive sums exceed 26.7 ms on early logged frames in all
runs; quality-down fires 2-3x per run; quality-up NEVER fires (empty
counter both runs). Spike is predominantly initialization-related
(first-frame composite dominates by an order of magnitude); steady
sensitive cost @396p sits near threshold. No threshold change proposed.

### Track B implementation + run41 (Build 9.10, 2026-12-11)

B2 runs 39/40 on Build 9.9 (before rebuild): first-line composite spikes
run39 27.9 ms (sensitive 83.5 ms with scale 45.3 ms transition), run40
337.9 ms (sensitive 375.7 ms). Quality-down 3x/2x, quality-up never fires
(either run). Initialization-dominated spike confirmed across 4 runs
(27.3 / 26.3 / 373.6 / 337.9 ms first composites). No threshold change.

Track B implemented per doc 29 (diagnostic-only): frame_stream ack-age
rings (fetched/upload separated, sent stamped at channel.send return,
120-slot percentile rings), inflight_bytes/count snapshot gauges,
octavius_clock_probe command, JS ack_rtt_us trace field. Wire format,
ack semantics, caps (64/256 MiB), forgive budget unchanged.
Tests: frame_stream 13/13 (9 existing + 4 new), presentation-trace 5/5.
Two new-test defects found and fixed during development (percentile
nearest-rank, zero-stamp at clock origin) - test-first value demonstrated.

Build 9.10: 101,840,896 B, SHA256 00700D36...88ECF7 (backup .build910.exe).
Run41 (RAM 3.25 GB pre-run, gate pass): wedge reproduced again (eval dead
play+~20 s). Fetched-ack age p50 1.29-1.44 s; upload-ack age p50 1.10 s
(sparse samples). Inflight pinned at soft cap: 62-66 MB, 17-18 frames,
whole run. JS ack RTT: p50 700 ms, p95 1.09 s, mean 601 ms (181/235
nonzero). Receive interval p50 77.5 ms. Backpressured 267 by play+19 s.
FIRST LIMITING STAGE: Tauri channel queue dwell + invoke round-trip
latency under a saturated in-flight cap (Little's law: 17 frames / 1.3 s
dwell = 13/s = receive rate). JS parse/enqueue remain exonerated.
Split of dwell into queue-wait vs callback-scheduling still requires
clock calibration (probe implemented, not yet exercised at runtime).

Track A (existing dumps only, no new captures): running thread is index 0
(first-created) in both dump thread lists (26 and 25 threads) - strong
evidence for renderer main thread identity, still not function-level.
Symbols remain blocked (PDB 404). No renderer change made.

### AV1 actual-media investigation (2026-12-11)

User log + local verification identify the imported file:
6cd86c351150ad2a.mp4 - AV1 video, 1920x1080, avg_frame_rate 60000/1001
(59.94 fps), duration 662.883 s (11:02.883), AAC 44.1 kHz stereo.
ffprobe-verified locally. Frame rate is confirmed 59.94, not unknown.

Priority 1 (AV1 hardware capability): installed GStreamer 1.0 MSVC SDK
factory list contains dav1ddec (rank primary 256, software) as the ONLY
AV1 video decoder. No d3d11/d3d12/mf AV1 decoder factory exists in the
install (full-list grep: zero av1dec matches). Hardware factories exist
for H.264/H.265/MPEG2 (d3d11/d3d12, incl. GTX 1650 device1 variants) -
hence H.264 qualification clips decode in hardware while this AV1 file
decodes in software (dav1d) on the 4-core i5. GTX 1650 / UHD 630 lack
AV1 decode silicon (hardware fact); even with a factory, no AV1 HW
decode path exists on this machine. Convert path d3d11 in log refers to
colorspace conversion downstream, not decode.

Priority 2 (seek latency): user log first-frame for AV1 window 93 ms
(pipeline build 56.6 ms). H.264 seek->first-frame p95 measured earlier
578 ms (8 seeks). AV1 seek specifics (long GOP flush + dav1d reinit)
NOT MEASURED on AV1 asset - harness AV1 seek trace stays future work.
Do not attribute timeline-click delay to decode without that trace.

Priority 3 (play/pause x30): NOT RUN on AV1 asset. H.264 preroll cycles
61-65 passed on Build 8 harness. AV1 toggle behaviour unmeasured.

Priority 4 (sustained AV1 playback): NOT RUN. Needs 60 s capture with
decoder output FPS + presented FPS + CPU on the AV1 project timeline.

Conclusion: AV1 file takes a materially different (software) decode path
than every qualification clip. Symptoms (15-30 FPS, seek lag, toggle
lag) are consistent with that difference but each needs its own trace.
No decoder/policy change made. Production NOT APPROVED unchanged.

### AV1 runtime attempts 42-44 (2026-12-11)

Run42 (Build 9.10, config 726x408 = user raster): play from 0 healthy -
snapshot invokes 14-290 ms (vs 600-2000 ms at forced 1280), achieved
gauge 20.8-27.1/s, presented 480 by playhead 19.1 s (~25/s cumulative).
WEDGE still reproduces at user raster: eval dead at play+~21 s.
AV1 segment not reached (playhead 19.1 s at death).

Run43 (paused seek probes 30s..520s): transport seek lands exactly in
3-4 ms, gen increments, but NO decoder window builds on paused seek
(no dav1d, no rebuild lines). Paused seek alone does not build windows.

Run44 (seek+play bursts): timeline duration 699.3 s (gauge). Burst 1
(seek 30000 + play 1.5 s) returns in 6 ms each; eval then dead - every
subsequent invoke times out at 38 s (20x). App does not close gracefully
(15 s kill fallback, no shutdown phases). Single observation: freeze
onset within ~2 s of seek+play at 30 s, much earlier than the usual
play+19-23 s. Cause UNPROVEN (preroll/window-rebuild interaction suspected,
not established). AV1 segment never reached. Sections (play/pause x30,
seek trace, sustained AV1, H264 comparison) NOT RUN - blocked by wedge.

Status: sustained AV1 playback NOT MEASURED; seek latency on AV1 NOT
MEASURED; play/pause cycles on AV1 NOT MEASURED. AV1 capability verdict
stands (dav1d software only). Recommended path: attach CDP to the
interactive (user-driven) session instead of synthetic bursts, or fix
wedge first. Production NOT APPROVED unchanged.

### Interactive observer attempts (2026-12-11, run45)

Attempt 1 (debug exe): process exits instantly, no output. Debug build
needs the user frontend server on :3000 (custom launcher, not in repo).
No data collected. Attempt 2 (release 9.10, observer-only CDP): observer
connects, liveness 1 ms/poll, gauges read fine, but ZERO user interaction
occurs in 170 s (playing=0, presented=0, playhead=0 every snapshot; no
dav1d window). Interactive baseline NOT COLLECTED. Observer method itself
works and is ready for a user-present retry. Wedge evidence from harness
runs stands unchallenged by this attempt. Production NOT APPROVED.

### Interactive observer attempt 3 (2026-12-11)

User confirms ready, release observer relaunches (RAM 3.12 GB). Observer
connects cleanly (liveness 1 ms, snapshots read). ZERO interaction again
in 170 s: playing=0, presented=0, playhead=0, no dav1d window. Likely
cause candidates: window not visible/focused, or user interacted with a
different instance. No transport commands were sent by the agent.
Interactive baseline remains NOT COLLECTED. Next procedure: user launches
own session with WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-
port=9222 preset, plays AV1 visibly, agent runs observer node only
against that session. Production NOT APPROVED unchanged.
