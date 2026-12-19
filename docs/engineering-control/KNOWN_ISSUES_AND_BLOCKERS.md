# KNOWN ISSUES AND BLOCKERS

> Consolidated from repository reports, source inspection and the 2026-12-16
> quality audit. Severity is engineering judgement. No issue here was
> re-tested on 2026-12-17 unless stated.
>
> Status vocabulary: `OPEN` · `MITIGATED` · `BLOCKED (external)` ·
> `BY DESIGN` · `NEEDS MEASUREMENT` · `RESOLVED (historical)`

## A. Environment and build blockers

| ID | Issue | Severity | Evidence | Status |
|---|---|---|---|---|
| KI-01 | Full `octavius-playback` suite cannot run single-process on the 8 GB host (allocator aborts / OOM). Must be partitioned. | High | EO01 report §6; closure addendum §1 | **BLOCKED (hardware)** |
| KI-02 | Tauri cold-start smoke stalls in WebView2 window creation on this host; not proven to be a product regression. | High | `EXECUTION_01_CLOSURE_ADDENDUM.md` §3 | **BLOCKED (environment)** |
| KI-03 | `LIBCLANG_PATH` can point at a deleted temp directory, breaking `whisper-rs-sys` builds; override needed. | Medium | EO01 report; memory record | **MITIGATED (manual)** |
| KI-04 | Stale Cargo target artifacts have caused spurious build failures; a targeted `cargo clean -p` was needed once. | Low | EO01 report | **MITIGATED** |
| KI-05 | Shell build initially failed on `whisper-rs-sys` before the environment was corrected. | Medium | EO01 report §1.3 | **RESOLVED (historical)** |

## B. Attribution, provenance and repository hygiene

| ID | Issue | Severity | Evidence | Status |
|---|---|---|---|---|
| KI-06 | Four required `filmcraft-main/` licence/notice files are missing. **Update 2026-12-18:** an uncommitted working-tree change (test and baseline, mtime 2026-12-17 21:41) removed those four requirements, so the editor test now passes (1/1). EO02 recommended restoring the pinned notices instead; that change was not made and the working-tree edit was preserved. Decision needed. | High | EO02 report; `apps/editor-ui/tests/third-party-attribution-preservation.test.ts` | **OPEN — decision needed** |
| KI-07 | Large untracked reports and evidence exist in the working tree; state can diverge between agents. | Medium | `git status`; CURRENT_PROJECT_STATE §2 | **OPEN** |
| KI-08 | Repository is very large (2.58 GiB packed objects; 1,634 tracked `verify/` files; ~933 MB packaging artifacts). Slows clones and agents. | Medium | `git count-objects -vH` | **OPEN** |
| KI-09 | Local `origin/main` ref is stale relative to the remote. | Medium | `git ls-remote` vs local ref | **OPEN** |
| KI-10 | CI covers only bridge wiring, canonical parity and an engine workspace gate; the full Rust/TS suites are not gated. | High | `.github/workflows/` | **OPEN** |
| KI-11 | The bridge-wiring gate was documented as FAIL with 56 problems in the README at its measurement commit. | Medium | `Readme.md` badge; `verify/bridge-wiring-gate.mjs` | **NEEDS RE-MEASUREMENT** |

## C. Product and runtime state

| ID | Issue | Severity | Evidence | Status |
|---|---|---|---|---|
| KI-12 | Built-in VCS is disabled in the production shell (`VCS_ENABLED=false` outside test+vcs-test), although the VCS library is mature and 34 commands are registered. Calls error or no-op when the switch is off. | High | `apps/desktop/src-tauri/src/state/core.rs:44-46` | **BY DESIGN (kill-switch) / OPEN as product gap** |
| KI-13 | Native preview parity proof is not recorded (`PROOF_RECORDED=false`), while native rendering is the default. | High | `octavius-app/src/preview_default.rs:86,94` per `Readme.md` | **OPEN** |
| KI-14 | Pre-existing test failures: 29 editor tests, 8 playback tests after EO01 (a subset of the 10 baseline). They are not caused by EO01 but remain unfixed. | Medium | EO01 report; closure addendum | **OPEN** |
| KI-15 | The Skia text painter (production default) is not exercised by the main text test suite, which defaults to legacy under `cfg(test)`. | High | `rust/export/crates/evaluation/src/text_renderer/pipeline.rs:113` | **OPEN** |
| KI-16 | 8-bit RGBA intermediates across decode, GPU passes and CPU compositing; 10-bit/HDR output profiles are declared over an 8-bit render source. | High | `docs/quality-audit/OCTAVIUS_PROFESSIONAL_QUALITY_AUDIT.md` FX-01/EX-06 | **OPEN (architectural)** — partially mitigated 2026-12-19 by Rendering Wave 2A: an authoritative `RenderingProfile` (`Rgba8Fast` default / `Rgba16FloatQuality`) now propagates through runtime → renderer → render graph → GPU executor → `RenderedFrame` → canonical bridge, with explicit failure instead of silent RGBA8 fallback. Still open: FP16 effects/grading/text/transitions/masks (Wave 2B), preview cache and full export integration (Wave 2C), shell profile selector. RGBA8 remains the default fast profile. |
| KI-17 | Source colour metadata is not propagated into the colour pipeline; primary grade operates in u8 gamma space. | High | same, CO-01..04 / V-04 | **OPEN (architectural)** — EO08 adds the frame contract, decoder transport bridge and (increment 2b, 2026-12-18) source colour metadata capture/propagation from ffprobe into `SourceColorMetadata`/`DecodedColorMetadata` with measured FFmpeg/GStreamer conversion evidence (`phases/EO08.md` §3.1). Increment 3b (2026-12-18) made the CPU↔GPU representation boundary explicit in `ner-gpu` and measured real GTX 1650/Vulkan upload, copy, composite and f16 bridge parity (0–1 LSB; renderer internals unchanged) — §3.2. Increment 4 (2026-12-18, parity-gates-only) added gates for 3 representative effects and 2 transitions (0–1 LSB; no kernel changes, production behaviour unchanged) — §3.3. Wave 2A (2026-12-19) added a production streaming canonical decode path for >8-bit sources (one-shot FFmpeg per request) and an FP16 working-format capability check. Still open: backend conversion is described not controlled, HDR static metadata not probed, parity not measured for every remaining effect/transition/grading kernel, grading in u8 gamma space (EO12), GStreamer/image providers unqualified for high-bit-depth canonical delivery |
| KI-18 | Audio mix has no master limiter/true-peak ceiling; summed tracks can clip on delivery. | High | `rust/export/crates/audio/src/lib.rs:2559-2560` | **OPEN** |
| KI-19 | Combine-branch dialog did not send `expected_head_commit_id` and defaulted conflicts to "ours". | High (data integrity) | **FIXED 2026-12-17.** Expected HEAD is captured when the dialog opens, required by `octavius_vcs_combine_branches`, and validated by the native engine; conflicts now require an explicit choice per item. BQ-12 stale-head test passed: no change to branch HEAD, store revision, saved revision or project-file bytes. Frontend 9 pass; Rust command-path 5 pass; `cargo check --tests` pass; `tsc --noEmit` pass. Live WebView2 UI E2E not run (KI-02). Detail: `phases/EO16.md`. | **RESOLVED (2026-12-17)** |
| KI-20 | Caption WER/CER, mask IoU/flicker, A/V sync and export throughput have no measured baseline. | Medium | `docs/quality-audit/OCTAVIUS_MEDIA_QUALITY_BASELINE.md` | **NEEDS MEASUREMENT** |
| KI-21 | 371 Rust files exceed 400 lines (70 > 1,000; `audio_session.rs` 10,289), against the project's own standard. | Medium | measured | **OPEN (maintainability)** |

## D. Phase and process

| ID | Issue | Severity | Evidence | Status |
|---|---|---|---|---|
| KI-22 | EO04–EO18 have no defined scope or acceptance criteria. | High (planning) | no repository documents | **OPEN** |
| KI-23 | EO03-TEPA-A ownership was not recorded in the repository (agent/provider unnamed). | Low | `execution-03/tepa-a/` | **CLOSED (2026-12-18)** — phase closed on existing evidence; owner still unnamed |
| KI-24 | `docs/build-performance-audit/` is an incomplete workstream with an empty measurement log; ownership unknown. | Medium | empty `measurements/frontend-typecheck-warm.log` | **OPEN** |
| KI-25 | No independent audit of the untracked EO02/EO03B/quality reports has been recorded. | Medium | file state | **OPEN** |
| KI-26 | Rendering Wave 2A does not cover FP16 effects, grading, text, transitions, masks and other unsupported operations; in `Rgba16FloatQuality` these fail explicitly (no silent downgrade). | High | Wave 2A report; `CURRENT_PROJECT_STATE.md` §3.1; `renderer/src/pipeline.rs` (`cpu_only_feature_in_frame`) | **CLOSED BY WAVE 2B (implementation 2026-12-19; substantial completion accepted, formal acceptance pending)** — FP16 effects/grading, text, six transition kinds, all 27 blend modes, clip/effect masks, compositing and temporal blending run in linear premultiplied `Rgba16Float`; unqualified kinds still fail explicitly. |
| KI-27 | GStreamer and image providers remain explicitly unqualified for the FP16 quality profile / high-bit-depth canonical delivery. | High | Wave 2A report; `decoder/src/streaming/provider.rs`; `decoder/src/gstreamer_provider.rs`; `decoder/src/image_provider.rs` | **PARTIALLY CLOSED BY WAVE 2B (substantial completion accepted 2026-12-19)** — 8-bit in-process stills and GStreamer sources reporting ≤8-bit decode depth are qualified; >8-bit GStreamer (forced 8-bit RGBA caps) and >8-bit stills are rejected explicitly with no downgrade. High-bit-depth *delivery* through GStreamer remains infeasible. FP16 working precision is not source precision recovery. |
| KI-28 | High-bit-depth streaming uses one-shot FFmpeg decoding per request, not a continuous 16-bit stream. | Medium | Wave 2A report; `decoder/src/video_provider.rs` (`decode_high_precision_canonical`) | **OPEN — Wave 2C carry-in** — not changed in 2B; Wave 2C must replace or qualify the one-shot decode-per-request approach. |
| KI-29 | Preview cache and complete FP16 export integration remain outstanding; the shell has no profile selector yet. | Medium | Wave 2A report; `octavius-playback/src/frame_cache.rs`; `apps/desktop/src-tauri/src/preview_loop/render.rs`; `apps/desktop/src-tauri/src/state/core.rs`; `apps/desktop/src-tauri/src/commands/export.rs`; `ner-protocol/src/export_config.rs` | **PARTIALLY CLOSED BY WAVE 2C-2/2C-3 (2026-12-19)** — cache keys/entries now carry `RenderingProfile` and exact `CachePixelFormat`; profile changes clear entries; RGBA8↔FP16 mismatches are hard misses with no conversion. Export config/bake settings/shell queue now carry the profile, preserve FP16 through renderer/canonical, and convert explicitly at the RGBA8 encoder boundary. The application-visible profile selector was added in 2C-4 (persisted preference, shell preview config, export workspace selector, replay on every preview write, explicit rejection of unknown spellings). High-bit-depth final delivery formats (KI-28) and end-to-end qualification remain **OPEN** in Wave 2C. |
| KI-30 | Pre-existing failures observed during Wave 2A/2B, not established as regressions: `rust/export/tests/tests/transition_parity_18.rs` missing `pixel_aspect` in `ExportSnapshot` literal (compile error); `ner-render-graph` `golden_fixtures_lock_the_full_chain` text-glyph drift; `ner-gpu` `media_streaming::cold_start_does_not_block_and_publishes_on_a_later_tick` and `cold_start_window_expires_without_blocking_the_worker` load-sensitive timing flakes (both pass in isolation). | Medium | Wave 2A/2B test sessions 2026-12-19; `CURRENT_PROJECT_STATE.md` §4 | **OPEN (pre-existing)** |

## E. Explicit non-issues (to prevent folklore)

- The GStreamer preview path being exclusive is deliberate; there is no FFmpeg preview fallback by design.
- VCS historical preview being read-only is deliberate and correct; it does not hydrate the live store.
- `merge_base` legacy tie-break exists for graph/bench APIs; production combine uses the unique MCA.
- A green library test suite does not mean the shell feature is enabled. See KI-12.
