# 09 — Phase 2: Caption accuracy and quality integrity (2026-11-27)

## 1. Investigation: what whisper.cpp actually exposes

Read from the installed crate sources, not assumed:

| Capability | Available? | Evidence |
|---|---|---|
| Token timestamps | **Yes**, but marked EXPERIMENTAL; must be enabled with `FullParams::set_token_timestamps(true)` (default `false`). | `whisper-rs-0.14.4/src/whisper_params.rs:171-178` |
| Token timing values | `WhisperTokenData { t0, t1, t_dtw, p, plog, pt, ptsum, id, tid, vlen }`; times are Whisper centiseconds (10 ms units). | `whisper-rs-sys-0.13.1/src/bindings.rs:4650-4663` |
| Segment timestamps | `WhisperState::full_get_segment_t0/t1` (centiseconds). | `whisper-rs-0.14.4/src/whisper_state.rs:331-346` |
| Token text / probability | `full_get_token_text_lossy`, `full_get_token_data`, `full_get_token_prob`, `full_n_tokens`. | `whisper_state.rs:418-572` |
| DTW token timestamps | `DtwParameters`, `DtwMode::{TopMost, Custom, ModelPreset, None}`; a separate, more accurate path that was **not** enabled. | `whisper_ctx.rs:481-619,625-640` |
| Special tokens | Represented as token text such as `<|0.00|>`; Whisper control IDs also exposed (`token_eot`, `token_sot`, …). | `whisper_ctx.rs:349-421` |
| Token probability == word confidence | **No.** `p` is a token prediction probability; `pt` is a timestamp probability. Neither is a calibrated word-boundary confidence. We label the derived value `timing_confidence` and never call it ground truth. | source above |

**Configuration before Phase 2:** `whisper.rs` built `FullParams` but never called `set_token_timestamps`, read only `full_get_segment_text_lossy`, and discarded every token and probability. That is exactly why word timing was interpolated and all scores were 1.0.

No ASR engine was replaced. whisper.cpp remains the only backend.

## 2. What changed

| Area | Change | Files |
|---|---|---|
| Evidence extraction | `WhisperTranscriber` enables token timestamps, reads segment + token t0/t1 and token probabilities, converts centiseconds to seconds, adds the source-chunk offset, filters token times outside their owning segment, and returns raw tokens through `TimedTranscript`. | `inference/whisper.rs`, `inference/mod.rs` |
| Word reconstruction | New `alignment/evidence.rs`: `RawToken`, `WordEvidence`, BPE/subword assembly, punctuation attachment, overlap deduplication, monotonic boundary enforcement, invalid-timestamp rejection, and an explicitly labelled interpolated fallback. | `alignment/evidence.rs` (new), `alignment/mod.rs` |
| Provenance contract | `AlignmentMethod::{WhisperToken, ForcedAlignment, Interpolated}` and `Word { alignment, timing_confidence }`. Serde defaults make old projects load as `Interpolated` with `None` confidence — never as acoustic. Provenance now reaches the editor DTO (`alignment`, `timingConfidence`). | `word.rs` (new), `types.rs`, `caption_layer.rs`, `lib.rs`, `captions_dto.rs`, `captions.rs`, `native-captions-client.ts` |
| Pipeline | Chunks now call `transcribe_timed(samples, chunk_start)`; evidence is collected per chunk; genuine evidence replaces interpolated alignment when available; otherwise the existing aligner output is kept and remains labelled interpolated. | `pipeline.rs` |
| Quality gate | New `quality_validate.rs` with `Accept / AcceptWithWarnings / Reject` and seven independent dimensions: transcript integrity, ASR confidence, speech coverage/timing provenance, timing integrity, language consistency, hallucination/repetition, chunk-boundary consistency. Missing evidence yields warnings, not a perfect score. The pipeline can now reject a chunk (`final_text = ""`, score 0). | `quality_validate.rs` (new), `pipeline.rs` |
| Tests/fixtures | 12 required regression tests, 3 provenance/serde tests, and an ignored real-audio harness with a labelled reference JSON computing WER/CER/boundary error. | `tests/evidence_and_quality.rs`, `tests/fixtures/labelled_audio.json`, `tests/eval_real_audio.rs`, `word.rs` |

## 3. Honest behaviour

- **With a real installed model:** Whisper token timestamps are requested. Valid token timings are reassembled into words, matched to sentence windows, deduplicated across chunk overlaps, and emitted with `AlignmentMethod::WhisperToken` plus a `timing_confidence` derived from token probabilities.
- **Without valid token timings** (model returns zero/absent t0/t1, or a supplied transcript): every word is `AlignmentMethod::Interpolated` with `timing_confidence: None`. This is never upgraded silently.
- **Quality:** a repetitive/empty transcript, low token confidence (<0.40), invalid word boundaries, or a failing hallucination check produces `Reject`. Missing confidence/timing evidence produces warnings. Nothing gets a free pass for absent evidence.
- **Helpful warnings are visible in the engine log** (`ChunkLog` retains text/score), but are not yet surfaced in the editor results UI — that is Phase 3/4.

## 4. Verification

| Command | Exact result |
|---|---|
| `cargo test -p octavius-captions --test evidence_and_quality` | **12 passed, 0 failed** |
| Full engine suite (`-p octavius-captions -p octavius-clipping`) | **223 passed, 0 failed, 1 ignored** (149 caption unit + 12 evidence + 11 integration + 9 model manager + 29 clipping unit + 5 ranking + 1 real ffmpeg + 7 segment); exit 0 |
| `cargo check -p octavius-captions --all-features` | exit 0 (whisper backend compiles) |
| `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --lib` | exit 0 |
| `cargo check ... --examples` | exit 0 |
| `pnpm --dir apps/editor-ui typecheck` | clean, exit 0 |
| Caption + clipping contract tests | **11 passed, 0 failed** (added "timing provenance crosses the native bridge") |
| `node verify/bridge-wiring-gate.mjs` | At the time of the original Phase 2 run: **FAIL — 374 problems**. The regression is external to Phase 2: `apps/desktop/src-tauri/src/app.rs` was modified by another process at 16:04 (after Phase 1 verification at 56 problems) and now places `#[cfg(not(test))]` attributes between entries in `generate_handler!`, which the unchanged gate parser cannot read. The Phase 2 edits never touched `app.rs`; the shell compiles and the contract tests pass. After the workspace recovery documented in `10_WORKSPACE_RECOVERY_AND_PHASE3_AUDIT.md`, a fresh run is **FAIL — 57 pre-existing problems, none caption/clipping-related**. |

Line limits: `types.rs` was split into `types.rs` (266) + `word.rs` (90); all new files are under 320 lines.

## 5. Eight-state status

- **Implemented · Unit-tested:** token evidence extraction, word reconstruction, provenance, quality validator, DTO propagation.
- **Contract-tested:** provenance fields and whisper configuration (static tests).
- **Not E2E-tested:** no GGUF model installed, no real speech fixture.
- **Deferred:** DTW token timestamps (`DtwMode`), forced alignment, surfacing warnings in the editor UI, calibrated boundary confidence.
- **Not implemented / not claimed:** LLM refinement, cloud services.

## 6. Limitations and traps

1. **WER/CER/timing error are NOT measured.** The fixture file explicitly says `REFERENCE_ONLY`; the harness is `#[ignore]` and prints "not measured" without a model/real WAV. Do not quote accuracy numbers from this phase.
2. `set_token_timestamps(true)` is documented EXPERIMENTAL in whisper-rs. DTW (`DtwMode`) is available and may be more accurate but adds cost and was not enabled; that is a deliberate, documented decision, not an omission hidden as parity.
3. `timing_confidence` is derived from token probabilities. It is evidence-based but **not** a calibrated word-boundary accuracy measure; `pt`/`ptsum` were not used.
4. Language consistency currently produces a warning, not a rejection.
5. The quality validator runs per chunk; coverage across the whole recording is not yet evaluated.
6. Existing pipeline tests use `SuppliedTranscriber`, so they exercise the interpolated path. The acoustic path is compile-verified but not runtime-verified here.

## 7. Next

Phase 2 is complete at the code/test level. The remaining sequence is unchanged: Phase 3 clipping ranking/candidate quality, then the unified results dock, then native lifecycle/recovery, then real-media acceptance. Caption accuracy and clipping intelligence stay specialized; they share only infrastructure and result presentation.
