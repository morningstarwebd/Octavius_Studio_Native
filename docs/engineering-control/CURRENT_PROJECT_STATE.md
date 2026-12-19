# CURRENT PROJECT STATE

> **Snapshot, not authority.** This file records the observable state at the
> time it was written. The coordinator must refresh it from the repository
> before any agent relies on it. Code and Git state outrank this document.
>
> Snapshot taken: **2026-12-19** (local), by a read-only repository inspection,
> refreshed for the Wave 2A acceptance reconciliation (rendering workstream).
> Superseded values from the 2026-12-18 snapshot are noted where they changed.

## 1. Repository

| Field | Value | Evidence |
|---|---|---|
| Repository | `D:\Octavius_Studio_Native` | working directory |
| Remote | `https://github.com/samm329-ui/Octavius_Studio_Native.git` | `git remote -v` |
| Current branch | `production-readiness` (was `rename/catalogue-rebrand` on 2026-12-17) | `git branch --show-current` |
| Current HEAD | `55862c6bb97c53a12a995bbd117d3742565d9480` (was `06ff08093` on 2026-12-18) | `git rev-parse HEAD` |
| HEAD commit | `55862c6bb` 2026-12-19 16:42:26 +0530 `Add docs/playback-lag-findings-2026-12-19/README.md` | `git log -1` |
| Remote default branch | `main` | `git ls-remote --symref origin HEAD` (network observation) |
| Remote main tip observed | `e3bfb217b` | `git ls-remote` during the 2026-12-17 session |
| Local `origin/main` ref | `c21ce502a` — **stale**, not fetched | `git log origin/main -1` |
| Branch vs remote branch | not re-observed on 2026-12-18 | — |

Do not assume the remote `main` content equals the local stale ref. Fetching
was not performed because it writes refs.

## 2. Working tree

At 2026-12-19 (after Wave 2A acceptance): **0 staged**, **56 modified**
tracked files, **0 deleted**, **23 untracked** entries observed before this
control-document update. This reconciliation then updated 7 control documents
in `docs/engineering-control/` (`ACTIVE_WORK_REGISTER.md`,
`CURRENT_PROJECT_STATE.md`, `ENGINEERING_DECISION_REGISTER.md`,
`KNOWN_ISSUES_AND_BLOCKERS.md`, `MASTER_EXECUTION_ROADMAP.md`,
`PHASE_DEPENDENCY_MAP.md`, `PROJECT_MASTER_CONTEXT.md`), giving **63 modified**
tracked files, **0 staged**, **0 deleted**, **23 untracked** at the end of the
reconciliation. The 2026-12-18 snapshot values (0 staged / 70 modified /
1 deleted / 35 untracked) are superseded. All changes are preserved; none was
cleaned, staged, reset or committed.

Notable uncommitted work: the rendering workstream — Wave 1 RGBA8
infrastructure and Wave 2A production FP16 integration (see §3, §4):
`protocol/src/rendering_profile.rs` (new), `protocol/src/messages.rs`
(`ExportSettings.rendering_profile`), `protocol/src/export_config.rs`,
`render-graph/src/types.rs` (`WorkingFormat::from_profile`),
`renderer/src/{types,frame,pipeline,lib}.rs`, `renderer/src/timeline/core.rs`,
`renderer/src/tests/rendering_profile_tests.rs` (new),
`gpu/src/executor/{core,fp16}.rs`, `gpu/tests/executor_test/solids_and_effects.rs`,
`decoder/src/{video_provider.rs,streaming/{types,provider,tests}.rs}`,
`decoder/tests/color_metadata_test.rs`,
`runtime/src/{error,service,pipeline,job,baseline_recovery_tests}.rs`,
`runtime/examples/export_profile.rs`, `apps/desktop/src-tauri/src/commands/export.rs`,
`octavius-playback/src/scene/{context,rendering,tests}.rs`,
`rust/export/tests/tests/rendering_profile_e2e_test.rs` (new); plus the Wave 1/2
GPU and render-graph files and the parity/coverage tests listed by `git status`.
Also uncommitted: EO08 canonical frame contract (`color/src/frame.rs`,
`frame_tests.rs`, `source.rs`, `source_tests.rs`; `decoder/src/frame.rs`,
ffprobe colour probe + provider metadata propagation;
`decoder/tests/color_metadata_test.rs`; `renderer/src/frame.rs`; `encoder`
bridge; `gpu/src/canonical.rs` + `canonical_tests.rs`; `gpu/src/parity_probe.rs`
+ `renderer/src/tests/eo08_4_parity_tests.rs`; `phases/EO08.md`), EO14-A master
limiter (`audio/src/master_limiter.rs` untracked, `audio/src/lib.rs`,
`loudness.rs`, `audio_session.rs`), EO13-Mask typed `ort` integration,
EO16/KI-19 combine fix, typography shaping/cache, timeline/source-monitor
reliability, and the EO03/TEPA-A evidence directories.

| Path | What it is | Ownership |
|---|---|---|
| `docs/architecture-replacement-audit/execution-03/` | EO03 baseline + TEPA-A evidence (now including the closeout addendum) | EO03 |
| `docs/architecture-replacement-audit/EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md` | EO02 read-only audit report | delivered |
| `docs/architecture-replacement-audit/EXECUTION_03B_TECHNOLOGY_EXPLORATION_PERFORMANCE_AUDIT.md` | EO03B read-only technology/performance audit | delivered |
| `docs/build-performance-audit/` | Engineering-productivity scope doc + measurement log | another workstream |
| `docs/quality-audit/` | Professional-quality audit reports | delivered |
| `packaging/output.msi` | Installer artifact | build artifact |
| `rust/export/crates/gpu/src/executor/fp16.rs` | FP16 render-graph executor path (Wave 2 / 2A) | rendering workstream |
| `rust/export/crates/protocol/src/rendering_profile.rs` | Authoritative `RenderingProfile` type (Wave 2A) | rendering workstream |
| `rust/export/crates/renderer/src/tests/rendering_profile_tests.rs` | Renderer profile tests (Wave 2A) | rendering workstream |
| `rust/export/tests/tests/rendering_profile_e2e_test.rs` | 10-bit → FP16 renderer E2E test (Wave 2A) | rendering workstream |

## 3. Active and paused work

| Work | Status | Notes |
|---|---|---|
| **EO03-TEPA-A** | **CLOSED 2026-12-18** | Closed on existing evidence; corrections and provenance in `execution-03/tepa-a/EO03_TEPA_A_CLOSEOUT_ADDENDUM.md`. No benchmark re-run. |
| **EO03-CRAFT** | **ACTIVE (resumed 2026-12-18)** | Gate satisfied by TEPA-A closure. Manifest-only feature narrowing in progress (`phases/EO03.md`). |
| **EO08** | **ACTIVE (started 2026-12-18)** | Canonical frame contract defined and increments 1, 2a, 2b, 3a, 3b, 4, 5a implemented (`phases/EO08.md`): `ner-color::frame` contract + `ner-color::source` metadata model, decoder/renderer/encoder bridges, ffprobe colour metadata capture with measured FFmpeg/GStreamer evidence, explicit canonical↔GPU boundary with real GTX 1650/Vulkan parity evidence, and increment 4 parity/precision gates for 3 representative effects + 2 transitions (0–1 LSB, canonical linear ≤0.007324; no kernel or renderer behaviour change); pipeline migration (5b/6) and full regression (7) outstanding. |
| Engineering productivity / build performance | **UNKNOWN / IN PROGRESS** | Owned by another workstream; do not duplicate. |
| EO04–EO07, EO09–EO18 (except EO16 KI-19) | **NOT DEFINED** | Phase files are placeholder stubs; no scope or acceptance criteria exist. |

### 3.1 Rendering workstream (human-directed; tracked outside the EO numbering)

Recorded 2026-12-19 on human acceptance of the Wave 2A report; refreshed 2026-12-19 with Wave 2B implementation evidence and the human acceptance of substantial completion (formal acceptance still pending integration/qualification gaps).

| Workstream | Status | Notes |
|---|---|---|
| **Rendering Wave 1** — RGBA8 infrastructure | **COMPLETE** | RGBA8 render-graph/executor infrastructure; remains the default fast profile. |
| **Rendering Wave 2A** — Production FP16 integration | **COMPLETE (accepted by human 2026-12-19)** | Authoritative typed profile `RenderingProfile` (`Rgba8Fast` default / `Rgba16FloatQuality`) propagated through `ExportSettings` → runtime → `RenderPipeline` → render graph → GPU executor → `RenderedFrame` → canonical bridge → encoder/preview boundary; streaming decoder canonical path for high-bit-depth sources; adapter capability check for `Rgba16Float`; explicit `preview_boundary_rgba8` conversion; explicit failure instead of silent RGBA8 downgrade. |
| **Rendering Wave 2B** — Full rendering subsystem support | **IMPLEMENTATION COMPLETE — substantial completion accepted by human 2026-12-19; formal acceptance pending** | FP16 effects/grading (byte-space helpers swapped for linear-premultiplied helpers), text rasterisation, six transition kinds and all 27 blend modes, clip/effect masks, temporal neighbour blending (Time Interpolation + Frame Blend %), 8-bit still/≤8-bit GStreamer provider qualification; RGBA8 remains default; unqualified operations and >8-bit providers fail explicitly in quality mode. Human accepted the reported scope and test results as evidence of substantial completion but kept formal acceptance pending the remaining integration/qualification gaps. |
| **Rendering Wave 2C** — End-to-end delivery and qualification | **ACTIVE (started 2026-12-19); 2C-1, 2C-2, 2C-3 and 2C-4 implemented** | Carry-in (1) FP16 preview delivery through real playback/presentation with explicit RGBA8 conversion only at boundaries — **implemented in 2C-1**: quality frames keep their FP16 texture through playback, native presenter blits FP16 explicitly, shell RGBA8 cache/IPC path converts explicitly. Carry-in (2) precision-aware preview cache — **implemented in 2C-2**: `FrameKey`/`RgbaFrame` carry `RenderingProfile` + exact `CachePixelFormat`; profile changes clear the cache; incompatible RGBA8↔FP16 keys and payloads are hard misses with no conversion. Carry-in (3) export integration — **implemented in 2C-3**: canonical export config and bake settings own the profile, shell queue propagates it, renderer/canonical path preserves FP16 working data, encoder is the explicit RGBA8 delivery boundary. Carry-in (4) application profile selection — **implemented in 2C-4**: typed canonical profile in shell `PreviewConfig` and the `octavius_preview_config` command, persisted in app preferences, selectable in Playback preferences and the export workspace, propagated to both preview contexts, the precision-aware cache, historical/baked preview contexts and the canonical export config; an invalid spelling is rejected, never defaulted silently to FP16. Remaining: (5) KI-28 high-bit-depth streaming; (6) end-to-end qualification on GTX 1650. Distinguish FP16 working precision from high-bit-depth source preservation: 8-bit GStreamer/stills participating in FP16 rendering does NOT recover original source precision. |

**Limitations still open after Wave 2B** (Wave 2A limitations resolved by
Wave 2B are noted here for continuity):

- RESOLVED in 2B: FP16 effects/grading, typography/text, transitions/blend
  modes, masks/compositing and temporal interpolation are now executed in the
  linear-premultiplied working format (`Rgba16Float`); unsupported kinds still
  fail explicitly.
- RESOLVED in 2B: 8-bit in-process stills and GStreamer streams reporting
  ≤8-bit decode depth are qualified; >8-bit GStreamer sources (8-bit RGBA caps)
  and >8-bit stills are explicitly rejected, not silently downgraded.
- High-bit-depth streaming still uses one-shot FFmpeg decoding per request,
  not a continuous 16-bit stream (KI-28) — Wave 2C carry-in.
- FP16 working precision is not high-bit-depth source preservation: 8-bit
  GStreamer streams and stills can participate in FP16 rendering, but their
  original source precision is not recovered.
- Preview cache is now precision-aware in 2C-2: RGBA8 artifacts cannot satisfy
  FP16 lookups and profile changes invalidate cached coverage. Export profile
  propagation is implemented in 2C-3, with FP16 preserved through the renderer
  and canonical bridge and converted explicitly at the RGBA8 encoder boundary;
  final 10-bit/high-bit-depth delivery formats remain outside the current
  encoder contract. The application profile selector now exists in 2C-4 and
  drives both preview and newly-created export configurations.
- Temporal neighbour decode failure in FP16 quality mode is a hard error
  (no silent fallback to the unblended primary); CPU/RGBA8 keeps its tolerant
  optional-neighbour semantics.
- The existing text-glyph golden failure and missing `pixel_aspect` fixture
  are unresolved; they were not established as Wave 2A/2B regressions.

## 4. Last recorded verification evidence

These are **historical results from the reports below**, not re-run in this
snapshot.

| Check | Result | Source |
|---|---|---|
| Tauri shell build before/after EO01 | exit 0 both sides | `EXECUTION_01_COMPLETION_REPORT.md` §6 |
| Editor tests | 4,144 tests / 54 suites / 4,115 pass / **29 pre-existing failures** | `baseline/editor_test_before.txt`, EO01 report §1.3 |
| Playback suite after EO01 (partitioned) | 253/253 unique tests covered: **244 pass / 8 pre-existing fail / 1 ignored / 0 new** | `baseline/playback_after_partitioned_summary.txt`, `EXECUTION_01_CLOSURE_ADDENDUM.md` |
| Playback suite single-process | **Could not complete on this 8 GB host** (allocator aborts) | EO01 report §6 |
| Cold-start shell smoke | **BLOCKED by environment** (stalls in Tauri/WebView2 window creation) | `EXECUTION_01_CLOSURE_ADDENDUM.md` §3 |
| Vendored-deps gate | self-test 9/9; real gate 13/13 | `EXECUTION_01_CLOSURE_ADDENDUM.md` §2 |
| CI workflows | `bridge-wiring-gate.yml`, `canonical-parity.yml`, `engine-workspace-gate.yml` present; GitHub runs not observed | `.github/workflows/` |
| EO02 craft attribution | **Attribution test fails**: four required `filmcraft-main/` licence/notice files are missing | `EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md` |
| EO03-TEPA smoke run | Log shows compilation output; no completed measurement is claimed here | `execution-03/tepa-a/smoke-640x360/run.log` |
| Wave 2A · `ner-protocol` profile tests + lib | 3 new profile tests + 61 lib pass | Work Buddy Wave 2A report, 2026-12-19 |
| Wave 2A · `ner-renderer --lib` | 462 pass (includes `rendering_profile_tests`) | same |
| Wave 2A · `ner-gpu --test executor_test` (GTX 1650) | 58 pass, 1 load-sensitive flake (`media_streaming::cold_start_does_not_block_and_publishes_on_a_later_tick`, passes alone in 1.09 s; pre-existing) | same |
| Wave 2A · `ner-decoder --test color_metadata_test` (bundled GStreamer DLLs on `PATH`) | 2 pass (incl. `streaming_canonical_decode_retains_ten_bit_gradient`) | same |
| Wave 2A · `integration-tests --test rendering_profile_e2e_test` (GTX 1650) | 1 pass: 10-bit FFV1 MKV through `StreamingVideoProvider` → `Rgba16FloatQuality` pipeline keeps the luma step (left 0.120666504, right 0.121398926); preview boundary yields `Rgba8Fast` / `Rgba8UnormSrgb` | same |
| Wave 2A · `ner-runtime --lib` | 58 pass | same |
| Pre-existing failures observed, not Wave 2A regressions | `tests/tests/transition_parity_18.rs` missing `pixel_aspect` in `ExportSnapshot` literal (compile error); `ner-render-graph` `golden_fixtures_lock_the_full_chain` text-glyph drift; shell `cargo check` blocked by `whisper-rs-sys` missing libclang; engine workspace `craft-audio` missing `tests/main.rs` | same |
| Wave 2B · `ner-renderer --lib` | 467 pass (includes `rendering_profile_tests`: FP16 effects/grading/text/masks/temporal, explicit rejection cases) | Work Buddy Wave 2B implementation session, 2026-12-19 |
| Wave 2B · `ner-gpu --test executor_test` (GTX 1650) | 68 tests; 66 pass in one run, 2 pre-existing load-sensitive `media_streaming::cold_start_*` timing flakes fail only under full parallel load and pass 2/2 in isolation; all FP16 tests pass | same |
| Wave 2B · `ner-decoder --test color_metadata_test` with `OCTAVIUS_GSTREAMER_TEST=1` and bundled DLLs on `PATH` | 9 pass: 8-bit still qualifies, 16-bit still rejected, 8-bit GStreamer qualifies, 10-bit GStreamer rejects canonical fetch with explicit message | same |
| Wave 2B · `ner-protocol --lib` / `ner-runtime --lib` | 61 pass / 58 pass | same |
| Wave 2B · `integration-tests --test rendering_profile_e2e_test` + `ner-render-graph` builder/validation suites | 1 pass (10-bit → FP16 renderer); 12/3/34 pass; `golden_fixtures_lock_the_full_chain` still fails with the known text-glyph drift (21 fixtures, pre-existing) | same |
| Wave 2C-1 · `cargo check -p ner-gpu -p ner-renderer --all-targets` | exit 0 | Work Buddy Wave 2C session, 2026-12-19 |
| Wave 2C-1 · `ner-gpu --lib` / `ner-renderer --lib` | 36/36 pass / 467/467 pass | same |
| Wave 2C-2 · `octavius-playback --lib frame_cache` (engine workspace) | 23/23 pass, including four new precision-cache contract tests (RGBA8→FP16 refusal, FP16→RGBA8 refusal, mismatch refusal, profile-change invalidation) | same |
| Wave 2C-2 · shell `cargo check -p octavius-tauri-shell --all-targets` | **BLOCKED by environment** at `whisper-rs-sys` bindgen: no `libclang.dll`/`clang.dll` found; no new shell compile error observed before that dependency | same |
| Wave 2C-3 · `ner-protocol --lib export_config` | 9/9 pass, including profile settings→config→JSON round-trip and omission defaults to RGBA8 | same |
| Wave 2C-3 · `ner-encoder --lib canonical_frame_tests` | 4/4 pass, including explicit assertion that working FP16 canonical frames are converted before RGBA8 storage | same |
| Wave 2C-3 · `cargo check -p ner-runtime --all-targets` | exit 0 (only pre-existing warnings) | same |
| Wave 2C-4 · editor UI targeted contract tests (`native-preview-driver-contract`, `export-workspace-contract`, `settings-system`) | 25/25 + 21/21 + 30/30 pass when run from `apps/editor-ui` | Work Buddy Wave 2C session, 2026-12-19 |
| Wave 2C-4 · broader related UI tests (`native-preview-contract`, `native-execution-ownership`, `webgpu-preview-contract`, plus the three targeted suites) | 133/133 pass | same |
| Wave 2C-4 · `npm run typecheck` (`apps/editor-ui`) | exit 2 with one pre-existing unrelated error in `tests/agent-harness.test.ts:360` (`Sequence` → `Record<string, unknown>` cast); no new profile-selection type errors | same |
| Wave 2C-4 · shell `cargo check -p octavius-tauri-shell --all-targets` | **BLOCKED by environment** at the same `whisper-rs-sys` bindgen `libclang` failure; no shell source error observed before the dependency | same |
| Wave 2C-4 · `git diff --check` / `git diff --cached --stat` | clean / empty | same |

## 5. Runtime configuration facts

- Built-in VCS kill-switch in the shell: `VCS_ENABLED = true` only under
  `#[cfg(all(test, feature = "vcs-test"))]`; otherwise **false**
  (`apps/desktop/src-tauri/src/state/core.rs:44-46`). The VCS library is mature,
  but the production shell path is disabled by default.
- Native preview default: `PreviewDefault::NativeOnly` with
  `PROOF_RECORDED: bool = false` (`octavius-app/src/preview_default.rs:86,94`,
  as reported by `Readme.md`). Parity proof is not recorded.
- FFmpeg and GStreamer runtimes are bundled by the Tauri configuration
  (`apps/desktop/src-tauri/tauri.conf.json`).

## 6. Environment quirks (carried from EO01/EO03 records)

- `LIBCLANG_PATH` may point at a deleted temp directory; override required for
  `whisper-rs-sys` builds.
- Stale Cargo target artifacts have caused spurious build failures;
  `cargo clean -p <crate>` was needed once.
- The full playback suite cannot run single-process on 8 GB RAM; run
  partitioned, and `export_chain` needs `--test-threads=1`.
- WebView2 cold-start smoke is unreliable on this host; not a proven
  product regression.

## 7. What this snapshot does NOT establish

- No build, test, benchmark or media run was executed for this document.
  The Wave 2A results in §4 were executed during the Wave 2A implementation
  session; the Wave 2B results were executed during the Wave 2B implementation
  session (both 2026-12-19) and are recorded from those reports, not re-run
  here. Wave 2B is implementation-complete but not yet human-accepted.
- No runtime performance, memory, quality or sync measurement is claimed.
- The remote repositories may have moved since the local refs were read.
- `docs/build-performance-audit/` and the EO03-TEPA-A run are owned by other
  workstreams; their status is as observed on disk only.
