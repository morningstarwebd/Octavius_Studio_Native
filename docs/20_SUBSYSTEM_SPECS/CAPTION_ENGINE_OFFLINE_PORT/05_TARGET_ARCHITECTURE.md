# 05 — Target Architecture

## 1. Crate

- **Name:** `octavius-captions`
- **Path:** `rust/engine/crates/octavius-captions/` (new crate, joins the engine workspace alongside `octavius-media`, `octavius-format`)
- **Kind:** `lib`, in-process, no server, no subprocess, no temp files
- **Line limit:** ≤320 lines per source file (hard 400) — enforced by splitting by responsibility

## 2. Public API (design contract, not implementation)

```
CaptionOptions {
    target_lang: Enum{En, Hi, Bn, Hinglish},
    intensity: Enum{Light, Medium, Aggressive},
    profile: Enum{Quality, Lite},
    source_lang_override: Option<String>,
    data_dir: Option<PathBuf>,
}

PipelineResult {
    status: Success,
    segments: Vec<Segment>,
    metrics: PipelineMetrics,
    audio_duration_s: f64,
}

ProgressEvent { stage: String, percent: i32 (-1..100), details: String, phase: Enum }
CaptionError  { code: Enum, message: String, stage: String, recoverable: bool }

run_pipeline(audio_path: &Path, options: &CaptionOptions,
             progress: impl Fn(ProgressEvent),
             cancel: impl Fn() -> bool) -> Result<PipelineResult, CaptionError>
```

**No SRT/VTT fields. No job id. No file outputs.** `segments` is the entire product (D-11).

Model manager API (separate, called before pipeline):
```
ensure_installed(profile, progress) -> Result<InstalledModels, CaptionError>
import_local(path, role, progress) -> Result<InstalledModels, CaptionError>
list_installed() -> InstalledModelsState
```

## 3. Module boundaries

See `02_DATASETS/target-modules.json` (27 modules, `M-01`…`M-27`) and the diagram in `03_VISUALIZATION/plan-visualization.md` §3. Boundaries that must not blur:

| Responsibility | Owner | Never owned by |
|---|---|---|
| thresholds, weights, word lists | `M-02 config.rs` | callers, editor |
| `Word.is_power` | `M-19 power/detect.rs` | alignment, renderer, adapter |
| word timestamps | `M-07` then `M-08` | text/scoring modules |
| raw transcript text | `M-06` | `M-20` (it only refines) |
| audio samples and chunk times | `M-04` | pipeline |
| installed model paths/state | `M-21` | inference wrappers |
| caption-layer mapping | `M-26` adapter | core crate |

## 4. Request lifecycle

```mermaid
sequenceDiagram
    participant E as Editor adapter
    participant MM as Model Manager M-21
    participant P as Pipeline M-03
    participant A as Audio M-04
    participant W as whisper.cpp M-06/M-07
    participant L as llama.cpp M-20
    participant PW as Power M-19

    E->>MM: ensure_installed(profile)
    MM-->>E: local GGUF paths
    E->>P: run_pipeline(timeline_wav, options, progress, cancel)
    P->>A: decode_wav + overlap_chunk + fade
    loop chunks
        P->>W: transcribe_chunk(samples)
        P->>L: refine_transcript(text, lang, mode)
        P->>P: hallucination + score + confidence gate
    end
    P->>P: merge + sentence split
    P->>W: align_text(timed sentences, audio) -> words
    P->>P: drift clamp + validation
    P->>PW: detect_power_words(segments, intensity)
    PW-->>P: segments with is_power
    P-->>E: PipelineResult {segments, metrics}
    E->>E: place caption layers on timeline
```

**No network call appears in this sequence.** Model download happens earlier, on explicit user action.

## 5. Inference layer

### 5.1 whisper.cpp / `whisper-rs` (`M-06`, `M-07`)
- Load `whisper-large-v3` GGUF Q5 (~1.2 GB) from Model Manager path.
- Transcription: chunk samples → text; strip whitespace.
- Alignment: enable word-level timestamps; map upstream segments to `Vec<Word>` with `start`, `end`, `score`.
- Device: config-driven — CUDA / Vulkan / Metal / CPU. Explicit log on fallback. Never silently assume GPU.
- Retry: 2 attempts for transient engine errors (`RETRY_GROQ`/`RETRY_ALIGN` legacy values).

### 5.2 llama.cpp / `llama-cpp-rs` (`M-20`)
- Quality: Qwen3-8B Q4_K_M (~5 GB). Lite: Qwen3-1.7B Q4 (~1 GB). Thinking off by default.
- Used **only** for grammar/spelling refinement and Hinglish transliteration (source `llm_judge.py`).
- Temperature 0.1. Prompts byte-exact from `power-word-rules` companion dataset? No — prompt constants live in `src/llm/prompts.rs` and are covered by T-118…T-121.
- Generation is bounded (max tokens) and cancelable.

### 5.3 Power words (`M-19`)
- 100% deterministic. No model, no sleep.
- Word lists and priority weights are loaded from embedded `assets/power_words.json` (data change, not code change).
- Default parity mode reproduces the source heuristic exactly (length-desc, stable index tie-break, filler skip, divisor 3/2/1, guarantee).
- Priority weights are metadata until an explicit `enable_priority_ranking` flag is approved (O-07).

## 6. Model Manager (`M-21`)

- Manifest schema: `01_SCHEMA/model-manifest.schema.json`; per-profile model list with `sha256`, `url`, `revision`, `approx_bytes`.
- User-triggered download with resume, progress, cancel, disk-space check.
- Verify SHA-256 **before** publishing the file into the install location; partial files are discarded.
- Local import path for air-gapped installs; same verification.
- Profiles: `quality` (default) and `lite` (opt-in). Missing model → `MODEL_NOT_INSTALLED`; never auto-downgrade (D-07).
- Install location: editor app-data dir, path-validated (repo §13).

## 7. Audio contract (`M-04`)

- Input: 16 kHz mono 16-bit PCM WAV path, or in-memory sample buffer supplied by the editor adapter.
- Decoding: `hound` (pure Rust). `symphonia` behind a feature for compressed formats if later needed.
- Chunking: sample ranges `[start*16000 .. end*16000]`, same overlap math as source.
- Fade: linear 50 ms in/out on samples. Errors are typed, not swallowed.
- No temp files, no ffmpeg binary, no subprocess.

## 8. Error and failure semantics

- `Result<_, CaptionError>` everywhere; no `unwrap` on user input or model files.
- Fail closed: invalid audio, missing model, checksum mismatch → typed error, no partial `PipelineResult`.
- Logging never fails the pipeline.
- Cancellation checked between chunks and between segments; returns `CANCELLED`.
- Validation failures (alignment quality) remain warnings, matching source.

## 9. Cross-platform and distribution

| Target | Engine backend | Notes |
|---|---|---|
| Windows x64 | CUDA (if available) / CPU | MSVC toolchain already pinned in repo |
| Linux x64 / ARM64 | CUDA or Vulkan / CPU | CI build |
| macOS x64 / ARM64 | Metal / CPU | CI build |

- C/C++ dependencies built in CI; no Python, no pip, no Node at runtime.
- GGUF models are distributed via the one-time Model Manager download, or imported locally.
- Installer stays small (Quality profile models ~6.2 GB are not bundled by default).
- All runtime paths resolved relative to app-data / `current_exe()`, never the source repo.

## 10. Editor adapter (`M-26`, phase 4)

- Consumes `PipelineResult.segments` only.
- Maps each `Word` to a caption-layer token with `text`, `start`, `end`, `score`, `bold = is_power`.
- Uses the editor's existing caption-clip model (`clip_type: "caption"`, `Clip.details` per-word timings — see `apps/native-gpui` subtitle-tab code and `rust/export` caption tests).
- **Emits no SRT/VTT and performs no export** (D-11). Export stays with the existing system.
- Candidate-project rule (repo §5) applies if the adapter writes into a project: mutate a candidate, validate, then publish.
