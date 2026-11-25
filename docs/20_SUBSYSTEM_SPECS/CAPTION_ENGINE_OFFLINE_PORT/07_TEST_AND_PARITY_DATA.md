# 07 — Test and Parity Data

## 1. Test inventory

`02_DATASETS/test-cases.json` holds 156 cases (`T-001`…`T-156`).

| Level | Purpose | Example ids |
|---|---|---|
| `unit` | single function, exact math/strings | T-001, T-084, T-098 |
| `contract` | API shape, typed modes, invariants | T-002, T-063, T-132 |
| `integration` | module interactions | T-126, T-135, T-147 |
| `e2e` | full timeline-audio → caption-layer flow | T-152 (parity E2E), T-147 |
| `parity` | Rust output vs. frozen Python baseline | T-092, T-151…T-155 |
| `negative` | invalid input, failure, recovery | T-105, T-114, T-134, T-137 |

Of the 20 source tests, 19 are ported directly; `test_final_guarantee_*` needed a typed divisor helper because the source test passes an `int` where production passes a string.

## 2. Golden fixtures

`02_DATASETS/parity-golden-fixtures.json` contains:

- **13 Hinglish lines** from `test_every_line_gets_power` with expected power-word indices derived from the source heuristic (T-092, T-151).
- 5 heuristic unit cases (T-084…T-088).
- A sample `Segment`/`Word` shape with `is_power` (the exact data handed to the editor).
- 4 adaptive-threshold cases (T-155).
- 4 chunk-boundary cases (T-098…T-101).
- The timeline audio contract.

**Provenance warning:** expected values are derived by reading source, not by running Python. Before P3 acceptance, run the source's `detect_power_words` with `GROQ_API_KEY=""` once, save its output, and replace/confirm the expected arrays. Record that run as evidence.

## 3. Parity procedure

1. **Freeze baseline (dev-time only):** run the Python pipeline on a fixed set of short audio clips with no API key where possible; for LLM-dependent paths, record the behavior with a stub model. This is a development tool, never a runtime dependency.
2. **Run Rust:** same clips, same options, same config.
3. **Compare:**
   - power flags: exact match required (T-151);
   - detected language: exact match (T-153);
   - merged text: exact match (T-154);
   - adaptive thresholds: exact match (T-155);
   - progress sequence: exact match except dropped 95% event (T-156);
   - word timestamps: within an agreed tolerance (start/end ≤ 1 frame-equivalent, initially 0.05 s) — record measured deltas, do not hide them.
4. **Record:** a parity report with measured values and pass/fail per case.

## 4. Quality parity (the hard part)

| Dimension | Baseline | Target | Acceptance |
|---|---|---|---|
| Transcription text | Groq `whisper-large-v3` | whisper.cpp `large-v3` GGUF | WER delta measured; no systematic regression |
| Word timestamps | WhisperX wav2vec2 | whisper.cpp word timestamps | tolerance as above; document Hindi/Bengali separately |
| Grammar/Hinglish refinement | Groq Llama 3.3 70B | llama.cpp Qwen3-8B | human review on fixed sample set; report differences honestly |
| Power-word selection | heuristic fallback | deterministic rules | exact match |

There is **no claim of equivalence** for Hinglish transliteration until WP-07 reports measurements (see `09_RISKS_AND_OPEN_ITEMS.md`).

## 5. Negative and recovery tests (mandatory)

- Invalid WAV header → `INVALID_AUDIO`, no partial result (T-105).
- Missing/corrupt GGUF → `MODEL_NOT_INSTALLED` / checksum error; no downgrade (T-134, T-137).
- Alignment engine failure → fatal error result, progress `Failed -1` (T-114, T-129).
- Logging failure → pipeline still succeeds (T-142).
- Cancel mid-chunking and mid-segment → `CANCELLED`, no partial output published (T-106).
- Empty audio / empty segments / no word scores → empty but valid result, no panic (T-047, T-051, T-052, T-101).
- Unknown intensity → falls back to medium (T-095).

## 6. End-to-end workflow (P4)

```
editor produces timeline audio WAV
  → ensure_installed(profile) [model manager]
  → run_pipeline(...) with progress + cancel
  → result.segments checked for monotonic word times and is_power flags
  → editor adapter places caption layers
  → verify no SRT/VTT artifact is emitted
  → fresh-process check: reopen project, caption layers intact
```

The final fresh-process check is required by repo §11 for anything that writes into projects.

## 7. Dataset maintenance

| Dataset | Update trigger |
|---|---|
| `pipeline-config.json` | any threshold change |
| `power-word-rules.json` | word list / intensity change |
| `parity-golden-fixtures.json` | new language, changed heuristic, new baseline run |
| `test-cases.json` | new behavior or bug fix |
| `logic-inventory.json` | source behavior discovered late |
| `file-inventory.json` | new/deleted source file |
| `decisions.json` | any architecture decision |
| `plan-graph.json` | re-scoping of work packages |

All JSON files must remain valid against `01_SCHEMA/*.schema.json` (where a schema exists) and must be checked before a work package closes.
