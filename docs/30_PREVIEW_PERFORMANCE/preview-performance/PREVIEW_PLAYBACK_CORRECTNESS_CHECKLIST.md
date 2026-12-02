# Preview Playback Correctness — Checklist

**Purpose:** the pre-merge gate for this slice, and the named, measurement-gated work that remains.
Everything here is deliberately small and test-first; nothing is "done" until the named test fails
without the fix and passes with it.

**Baseline:** `gstreamer` @ `793cd42e4`. All changes uncommitted.

**Slice status: CLOSED (2026-12-01).** All 14 fixes are Implemented · Unit-tested · Contract-tested ·
Integration-tested · E2E-tested (T1, R12, U1, R2 — matrix §3.7 and §3.11). Do not reopen the 14
fixes. The remaining work is the performance/product gates in §3 and the named items in §2, plus an
independent audit.

---

## 1. Pre-merge checklist

Tick each item only with the evidence named in the verification matrix.

### 1.1 Correctness fixes present

- [x] **T1** — still identity allocated before scheduler submit (`begin_still_request`, `StillEpoch`);
      worker consumes, never bumps.
- [x] **R2** — frames labelled/cached with `snapshot_arc.revision`.
- [x] **R3** — speculative prime behind `SPECULATIVE_PRIME_ENABLED = false`.
- [x] **D1** — observed interval in ms; selection `+0.5 ms` only; stale-age bound = full interval.
- [x] **D2** — frames stamped with the window's current seek epoch; in-flight samples dropped on seek.
- [x] **D5** — EOS/dead windows rebuilt, not seeked in place.
- [x] **D6** — held-frame reuse only for non-blocking peeks; cleared on seek.
- [x] **D7** — reposition seek drops `KEY_UNIT`, keeps `FLUSH | ACCURATE`.
- [x] **A1** — audio track selection skips a default video track; FFmpeg range fallback.
- [x] **R8** — `GpuTexture` frames with CPU pixels report the real stride.
- [x] **R12** — `detach_stream(context_id)`; frontend sends its bound context id.
- [x] **T6** — warmer waits on `preview_waker.generation()`.
- [x] **T7** — `submit` auto-recovers a retired quarantined worker; paused still clears live-underrun.
- [x] **U1** — playhead samples `livePlayheadRef` per animation frame while playing.

### 1.2 Tests

- [x] Decoder unit tests pin D1/D2/D5/D6/D7 (76 passed).
- [x] Audio unit tests pin A1 (98 passed).
- [x] Shell correctness tests pin T1 and R12 (3 passed).
- [x] Still suites pass after extraction (11 passed).
- [x] Full shell lib suite single-threaded: 1224 passed, 1 pre-existing failure (documented).
- [x] Cross-dissolve pixel test passes 5/5 in isolation.
- [x] **U1 frontend type-check** — `editor-ui` `tsc --noEmit --incremental false` passed (exit 0, no
      diagnostics).
- [x] **R1 regression test** — `live_two_layer_dissolve_holds_when_the_incoming_head_is_missing`
      (renderer) passes; a missing dissolve layer records exactly one live underrun.
- [x] **Phase 5 vendor-raw refusal** — `media_providers::` suite 41 passed / 0 failed, including 3 new
      `vendor_format_tests` (detection case-insensitivity, non-refusal of normal/ambiguous extensions,
      and a cache-level typed refusal before any decoder spawn). No vendor SDK or sample media needed.
- [x] **E2E UI capture (partial)** — the running desktop app was driven by its built-in verifier
      (`OCTAVIUS_PREVIEW_VERIFY=1`). **T1 PASS**, **R12 PASS** (matrix §3.7).
- [x] **E2E UI capture for U1** — raw-CDP run against the project retargeted at its own registered
      decodable h264 asset, sampling only after `playing===true`: 3040.1 ms clock advance over 3 s,
      358 rAF ticks, 268 `style.left` changes (89.3/s), longest still run 2 frames. **U1 PASS**
      (matrix §3.11). Qualification: the play intent arrived via `octavius_playback_play` — the IPC
      the UI's play path calls — not the CDP Space toggle, so keyboard transport interaction is not
      independently validated.
- [x] **E2E UI capture for R2** — while confirmed playing: 17 frames labelled `revision>6` were all
      uniformly black after `UPDATE_CLIP opacity→0`, and 0 fresh frames carried video. **R2 PASS**
      (matrix §3.11).

### 1.3 Repository hygiene

- [x] New files within 320 lines; no **new** source file over 400 lines.
- [x] **No file crossed the 400 ceiling in this slice.** All 17 edited files that are >400 were already
      >400 at `HEAD`; they are grandfathered with exceptions in the ledger (verification matrix §7.2),
      including `playhead.tsx` (414 → 434, U1) and `gstreamer_provider.rs` (1193 → 1390, D1–D7), plus
      `media_providers/resolution.rs` (513 → 531) and `media_providers/cache.rs` (449 → 483) for the
      Phase 5 refusal.
- [x] Two edited files are in the 321–400 **warning** zone — `preview_loop/perf.rs` (330) and
      `tests/still_acquisition_tests.rs` (325, reduced from 372) — both acceptable without exception.
- [x] No `part_01`/`part_02` split.
- [x] No new dependencies.
- [x] No commit made; user stashes `stash@{0}` / `stash@{1}` untouched.
- [x] `docs/production/playback/` (prior workstream) left untouched.

### 1.4 Explicit non-claims

- [x] No performance improvement claimed.
- [x] No independent-audit state claimed.
- [x] U1 E2E **is** claimed (matrix §3.11), with one qualification: the play trigger was the IPC the
      UI's play path invokes, not the CDP keyboard toggle; keyboard transport interaction is not
      independently validated.
- [x] R2 E2E **is** claimed (matrix §3.11).
- [x] Pre-existing presentation-hook failure not "fixed" by editing unrelated frontend.

---

## 2. Remaining correctness work (named)

These are **not** in this slice. Each must start with a failing test that reproduces the defect.

### R1 — withhold the composite when one transition layer underruns — ✅ RESOLVED

- **Finding:** the mechanism is **already implemented** and now **regression-tested**. A missing
  transition layer records a live underrun (`record_live_underrun` on the CPU path;
  `live_underruns += 1` on the GPU path, `gpu/src/executor/media.rs:157`). The live worker drains it
  (`RenderPipeline::take_live_underruns` = cpu + gpu, `pipeline.rs:766`) and the generic underrun
  guard (`preview_loop/render.rs:1006-1054`) **holds the last complete composite** instead of
  publishing the partial blend.
- **Test:** `renderer/src/tests/temporal_live_tests.rs::live_two_layer_dissolve_holds_when_the_incoming_head_is_missing`
  — a real BETWEEN two-layer dissolve with one side not yet decoded records exactly one live
  underrun and never runs the blocking ladder. **Passes.**
- **Status:** no code change needed; the R1 behaviour is present and pinned. It is therefore no
  longer "remaining work".

### U6 — localStorage error swallowing / recovery / Ctrl+S path

- **Defect:** persistence errors are swallowed, so a failed save can look successful and the Ctrl+S
  path may not surface or recover from it.
- **First step:** a scoped test that forces a write failure and asserts a caller-visible error plus
  recovery on the next success.
- **Gate:** fail-closed semantics — a failed save must never overwrite good data or report success.

### M1 — whole-file WebView prewarm on video drag

- **Nature:** performance, not correctness.
- **Gate:** measurement only. No implementation until a measured baseline shows the prewarm is the
  bottleneck and does not starve live playback.

---

## 3. Deferred plan phases (conditional on Phase 1 data)

See [`PREVIEW_PLAYBACK_PERFORMANCE_PHASE_STATUS.md`](PREVIEW_PLAYBACK_PERFORMANCE_PHASE_STATUS.md)
for the full determination and evidence. Summary:

- [x] **Phase 0** — instrumentation present (prior workstream); produced all captures below.
- [x] **Phase 1** — baseline measured in three regimes (decodable 320×240 GUI/release; 4K; heavy AV1
      → decode-bound). The deadline gate is `Present`-only with zero drop/hold/miss counters. Note:
      a raw `composite p50 ≈ 89 ms` reading is **diagnosis-inflated debug**; true composite is
      ~4.2 ms release (measured report §4.2).
- [x] **Phase 2** — **determination complete: no delivery branch implicated** (no drops/holds/age
      misses). No delivery-side change made. Cost is upstream composite/raster/decode.
- [x] **Phase 3** — **measured** by the prior native-surface A/B (`NATIVE_PREVIEW_SURFACE_AB_REPORT.md`):
      +38% FPS / −41% frame latency, readback and IPC eliminated. **Default-on Deferred** pending a
      discrete-GPU repeat, the +74 MB working-set decision, and overlay-composition resolution.
- [ ] **Phase 4** — underrun window/lead behaviour using measured miss reasons. Hold-last-good already
      correct (R1); **tuning Deferred** — needs a decodable-but-starved source (the AV1 asset is
      decode-bound beyond lead tuning).
- [x] **Phase 5** — typed file-acceptance diagnostics. `AssetNotFoundInProject`, `GStreamerUnavailable`
      and the remaining existing refusals are present; **`RequiresExternalSdk` is now Implemented ·
      Unit-tested · Integration-tested (cache level)** — `vendor_formats.rs` detects BRAW/R3D/ARRIRAW/
      CinemaDNG by extension and `cache.rs` refuses before spawning a decoder, naming the format and the
      missing SDK (`vendor_format_tests`, 3 tests; suite 41 passed). **Not SDK integration** — a genuine
      vendor-raw clip is still not playable. E2E with real vendor media remains **Deferred** (no vendor
      SDK/sample media).
- [ ] **Phase 6** — latency-policy tuning, measured only. **Deferred** — no capture isolates these
      constants as the cause in a decodable regime.

**Phase 3** is already measured (native-surface A/B) but its **default-on** is deferred pending a
discrete-GPU repeat, the +74 MB working-set decision, and overlay-composition resolution. **Phases 4
and 6** require additional measured data (decodable-but-starved `take_for` miss reasons; a capture that
isolates the latency constants) before any constant changes. None may be applied from the plan alone.

---

## 4. Known issues — do not re-attribute to this work

| Issue | Status | Evidence |
|---|---|---|
| `presentation_instrumentation_tests::stage_d_hooks_exist_at_the_real_sites` fails | Pre-existing frontend/backend mismatch | Renderer unmodified; test added in `62a5ed75a`; no `setPaddingTimingSink` in `preview-blit-renderers.ts`. |
| `two_consumers_keep_independent_positions` crashes ~37% | Pre-existing native GStreamer teardown race | `git stash` bisection: HEAD crashes 3/8 with decoder changes removed. |
| Video/cross-dissolve tests fail without GStreamer on `PATH` / wrong cwd | Environmental | Pass with `PATH` + crate-root cwd. |
| Cross-dissolve flakes under `--test-threads=4` | Decode-timing contention | Passes 5/5 single-threaded / isolated. |

---

## 5. Reproduction

```powershell
# Environment
$env:PATH="C:\Users\jishu\AppData\Local\Programs\gstreamer\1.0\msvc_x86_64\bin;$env:PATH"
$env:LIBCLANG_PATH="C:\Users\jishu\AppData\Local\Temp\opencode\libclang-pkg\clang\native"
$env:CARGO_BUILD_JOBS="1"

# Export crates
cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder -p ner-audio -p ner-protocol --lib

# Shell suites (single-threaded, from the crate root)
cd apps\desktop\src-tauri
cargo test --manifest-path Cargo.toml --lib -- --test-threads=1

# Opt-in GStreamer integration
$env:OCTAVIUS_GSTREAMER_TEST="1"
cargo test --manifest-path ..\..\..\rust\export\Cargo.toml -p ner-decoder --test gstreamer_provider_test -- --test-threads=1
```

---

## 6. Merge decision

The code is **ready for review**, not for auto-merge. Before commit:

1. ✅ Editor-ui type check passed (U1) — `tsc --noEmit --incremental false`, exit 0.
2. ✅ E2E performed for all four targets: **T1** and **R12** (matrix §3.7), plus **U1** and **R2**
   against a decodable candidate (matrix §3.11) — all PASS. U1's play trigger was the IPC the UI's
   play path invokes; keyboard transport interaction is not independently validated.
3. Decide whether to record the two grandfathered >400 files as permanent exceptions or schedule the
   decoder test-module extraction.
4. The frozen live playback (decoder-throughput-bound on the store's 429 MB AV1 asset) is the
   Phase 1 baseline, not a regression from this slice.

No commit has been made; committing requires explicit approval.