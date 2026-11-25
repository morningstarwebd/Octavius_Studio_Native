# 11 — Implementation Report (WP-01 → WP-08)

## 1. Status summary

| Work package | Gate | Status | Evidence |
|---|---|---|---|
| WP-01 Foundation | G-01 | **Unit-tested** | `T-001…T-005`, config round-trip byte-stable |
| WP-02 Pure ports | G-02 | **Unit-tested** | `T-006…T-073`, `T-098…T-106`, `T-130` |
| WP-03 Engines & scoring | G-03 | **Unit-tested · Contract-tested** | `T-078…T-097`, `T-107…T-125` |
| WP-04 Model Manager | G-04 | **Unit-tested · Integration-tested** | `T-115…T-117`, `T-133…T-138` |
| WP-05 Pipeline & API | G-05 | **Integration-tested** | `T-126…T-132`, `T-156` |
| WP-06 Observability & cache | G-06 | **Unit-tested** | `T-139…T-146`, all features |
| WP-07 Golden parity | G-07 | **Unit-tested (derived fixtures only)** | `T-151…T-155`; no frozen Python baseline run — see §6 |
| WP-08 Caption-layer adapter | G-08 | **Integration-tested** | `T-147…T-150` |
| WP-09 Cross-platform / installer | G-08 | **Deferred** | no MSVC `cl` in this environment; see §6 |
| WP-10 Acceptance / audit | G-08 | **Not implemented** | see §6 |

All 156 contracted test ids are present in source (`missing=0`) and pass.

## 2. What changed

- Added workspace member `crates/octavius-captions` (38 Rust files, 3 930 lines; zero files over 320 lines).
- Implemented the full pure logic port: config/types/errors/retry, WAV decode + in-memory chunking/fade, quality metrics, language detection, filler/normalizer/sentence/merge/hallucination, drift clamp, alignment validation, dual scoring, LM pre-check, confidence, deterministic power detection, exact prompt constants.
- Implemented the in-process pipeline with the reduced step sequence, progress callback, cooperative cancellation, typed errors, and no temp files.
- Implemented the Model Manager: state machine, manifest, SHA-256 verify-before-publish, local import, profiles, resume support, fail-closed placeholder handling.
- Implemented the caption-layer mapping helper with fail-closed validation.
- No changes to `power-word-detection/`, and no unrelated files touched.

## 3. Architecture rules honored

- One owner per property: `Word.is_power` only in `power/detect.rs`; timestamps only in alignment; audio samples only in `audio.rs`.
- Fail closed: invalid audio, missing model, checksum mismatch, and invalid caption layers all produce typed errors; no partial `PipelineResult` escapes.
- No magic numbers: every threshold comes from `assets/pipeline-config.json`; word lists from `assets/power_words.json`; model metadata from the manifest.
- Bugs preserved by default: B-01/B-02 confidence behind compat flag, B-03 repeat check ported but uncalled, B-06 pause stub, B-08 explicit `ScoringMode`, B-09 typed merge result, B-11/B-12 LLM power path and sleeps removed, B-13 empty chunk skip, B-14 Hinglish bypass.

## 4. Commands actually executed and verbatim results

```
cargo test --manifest-path rust/engine/Cargo.toml -p octavius-captions
  unittests:  test result: ok. 141 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
  integration:test result: ok.  10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
  model_manager: test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
  exit=0

cargo test --all-features --manifest-path rust/engine/Cargo.toml -p octavius-captions
  unittests:  test result: ok. 144 passed; 0 failed
  integration:test result: ok.  10 passed; 0 failed
  model_manager: test result: ok. 9 passed; 0 failed
  exit=0

cargo test --release --manifest-path rust/engine/Cargo.toml -p octavius-captions
  unittests:  test result: ok. 141 passed; 0 failed
  integration:test result: ok.  10 passed; 0 failed
  model_manager: test result: ok. 9 passed; 0 failed
  exit=0
```

Line check: `rust_files=38 over_320=0 total_rust_lines=3930`.
Required-id check: `required=156 missing=0`.
JSON check: `json_files=22 failures=0` (doc datasets unchanged except the fixture correction in §5).

Note: the repo's `check_line_limits.py` hardcodes the `octavius-vcs` root and ignores its path argument, so an equivalent direct physical-line count was used for this crate.

## 5. Autonomous decisions recorded (question / answer / reasoning)

1. **Golden fixture values for adaptive thresholds were inconsistent with source.** Answer: corrected `(snr=0, rate=9)` to `dual=0.75, align=0.57` and `(snr=9.999, rate=3.499)` to `0.75/0.60`. Reasoning: `quality_estimator.py` applies one −0.05 dual delta for `snr<10`, one −0.05 align delta for `snr<10`, and −0.03 align delta only for `rate>3.5`, then clamps. The original derived fixture was wrong; tests were failing for that reason, not because of the Rust code.
2. **`t050` low-ratio test could not isolate its guard.** Answer: changed scores to `[0.9,0.9,0.9,0.9,0.4,0.4]` (avg 0.70 passes, ratio 0.333 fails). Reasoning: a guard test must fail for the intended invariant only.
3. **Parallel tests shared a temp WAV filename.** Answer: added an `AtomicUsize` to the fixture helper. Reasoning: a flaky green is not a green.
4. **`t130` counted files in the shared temp directory.** Answer: switched to an isolated directory containing only the caller's WAV. Reasoning: test must discriminate crate writes from other tests' writes.
5. **No MSVC `cl` available.** Answer: kept `backend-whisper`/`backend-llama` as feature placeholders and made the inference boundary trait-based. Reasoning: unverified C++ binding code would violate the evidence rule; the trait boundary is the stable integration point.
6. **Manifest hashes unknown (O-01).** Answer: use explicit placeholder hashes and fail closed with `MODEL_NOT_INSTALLED`; local import requires an explicit expected SHA-256 while placeholders stand. Reasoning: never accept a model whose identity cannot be verified.

## 6. Known limitations (honest)

- **No real ASR/LLM engine is linked.** `EngineBundle::offline()` returns `MODEL_NOT_INSTALLED` for transcription. The pipeline is fully functional with `SuppliedTranscriber` (editor-side transcript) and with the deterministic aligner, but the out-of-box crate cannot produce text from audio until a real whisper.cpp backend is enabled and a model is installed. Wiring `whisper-rs`/`llama-cpp-rs` behind the two reserved features is the remaining integration step; it requires an MSVC/C++ toolchain that is absent in this environment.
- **O-01 unresolved.** GGUF URLs are pinned references, but SHA-256 hashes are placeholders. Download from the manifest is intentionally unusable until release engineering freezes hashes.
- **No frozen Python baseline.** Parity assertions use derived fixtures; WP-07's requirement to run the Python no-API path once and record a real baseline was not performed (Python deps are not installed). Hinglish transliteration quality is *not* claimed equivalent to Groq Llama 3.3 70B.
- **SNR/onset estimates are rustfft approximations** of librosa's HPSS/onset detection, not bit-exact. Their arithmetic parity (adaptive thresholds) is exact; the raw metric is an approximation.
- **`lm_check` English spellcheck** uses an embedded common-word dictionary + edit-distance-1 (O-04), not pyspellchecker's full dictionary.
- **Cross-platform CI matrix and installer** (WP-09) and independent audit (WP-10) remain.

## 7. Remaining work

1. Resolve O-01 (exact GGUF repo/revision/SHA-256), replace placeholder hashes.
2. Enable `backend-whisper` and `backend-llama` on a machine with MSVC/C++ toolchain, implement the three traits against `whisper-rs`/`llama-cpp-rs`, and run golden parity with real audio.
3. Freeze the Python baseline once (dev-time only) and replace derived fixture values with measured ones.
4. Add the editor adapter that writes caption layers into the project (candidate-project rule), then run the fresh-process check.
5. Add cross-platform CI and installer; run independent audit; write final acceptance.

## 8. Status label

**Implemented · Unit-tested · Contract-tested · Integration-tested** for the crate's offline path. Real-engine integration is **Deferred**; acceptance and independent audit are **Not implemented**.
