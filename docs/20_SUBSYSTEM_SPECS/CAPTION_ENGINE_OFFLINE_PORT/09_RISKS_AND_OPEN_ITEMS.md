# 09 — Risks and Open Items

## 1. Quality risks

| Risk | Severity | Evidence / detail | Mitigation |
|---|---|---|---|
| Hinglish transliteration quality below Groq 70B | **High** | An 8B local model cannot match a 70B cloud model on hard Devanagari→Roman cases. User says quality is non-negotiable. | Measure on fixed samples (WP-07); keep deterministic guardrails; config knob for Qwen3-14B (~10 GB) without rearchitecture; report gap honestly rather than claiming parity. |
| whisper.cpp word timestamps differ from wav2vec2 | Medium | Different alignment algorithm; Hindi/Bengali especially. | Golden timestamp comparison with recorded deltas; language-specific tolerance; keep validation gate. |
| Transcription WER regression | Low-Medium | Same `large-v3` weights, but GGUF quantization + different runtime. | WER measurement on golden audio; Q5 quantization chosen to limit loss. |
| Power-word heuristic feels "less smart" than LLM | Low | Source already had deterministic fallback and 20 tests; LLM path was slow/rate-limited. | Exact parity required; priority ranking kept as opt-in extension. |

## 2. Distribution risks

| Risk | Severity | Mitigation |
|---|---|---|
| Quality profile ~6.2 GB download deters users | Medium | Lite profile (~1.5 GB) opt-in; local-file import; installer stays small; no runtime auto-download. |
| Modest hardware cannot run 8B comfortably | Medium | RAM/disk check; explicit error, never silent downgrade; Lite available. |
| C++ toolchain / GPU backend differs per OS | Medium | CI matrix Windows/Linux/macOS; CPU fallback always available. |
| Model hosting availability | Medium | Pin revision + SHA-256; support local import; treat download as optional path. |

## 3. Correctness / integrity risks

| Risk | Severity | Mitigation |
|---|---|---|
| Partial model file accepted | High | Verify SHA-256 before publishing into install dir; discard partials. |
| Caption layer published from partial result | High | Typed `Result`; no partial `PipelineResult`; candidate-project rule in adapter. |
| Bug fixes mixed into parity port | Medium | `fix-behind-flag` decisions only; T-064 etc. prove compat mode. |
| Source behaviors discovered late | Medium | Ledger coverage check; any new `L-…` requires a decision before closing a package. |

## 4. Open decisions

| Id | Question | Needed by |
|---|---|---|
| O-01 | Exact GGUF repo/revision/hash for Qwen3-8B and whisper-large-v3 | P3 |
| O-02 | Keep `ContentCache` feature? | P2 |
| O-03 | Fix confidence language bug? | P2 |
| O-04 | Implement `lm_check` spellcheck or rely on LLM? | P2 |
| O-05 | Keep JSONL pipeline logs? | P4 |
| O-06 | First shell adapter: Tauri or GPUI? | P4 |
| O-07 | Enable 7-tier priority ranking instead of pure length heuristic? (would break exact parity; default off) | P2 |

## 5. Unknowns / traps

- **Model identity:** the user mentioned a "14 MB thinking model" of unknown origin. Web search was unavailable (HTTP 402) during analysis, so it was not identified. Decision D-06 removes LLM from power words regardless; if the user wants a specific model evaluated later, it needs a name/link.
- **Timeline audio format:** assumed 16 kHz mono PCM WAV supplied by the editor. Confirm with the editor team before WP-02; if a different format is produced, add a documented conversion in the adapter (not in core).
- **Caption layer schema:** the editor's `Clip.details` caption schema is known to exist (`clip_type: "caption"`, per-word timings in `apps/native-gpui` and `rust/export` tests) but the adapter must confirm exact keys before mapping.
- **Source test divisor quirk:** `TestFinalGuarantee` passes an integer where production passes an intensity string; do not "fix" the test helper into production code.
- **Unused frontend concept:** `CaptionRenderer.tsx` is a preview concept only; do not reimplement it in the crate.

## 6. Scope fence reminders

- No SRT/VTT, no burn-in, no caption export (D-11).
- No video input, no ffmpeg, no temp audio files (D-12).
- No HTTP/WebSocket/SQLite job table (D-02).
- No Python runtime (D-01).
- No network during inference (D-03).
