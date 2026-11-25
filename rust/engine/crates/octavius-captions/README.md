# octavius-captions

Offline, in-process caption engine for the Octavius Studio timeline.

**Contract:** 16 kHz mono PCM WAV in → typed `PipelineResult { segments, metrics, audio_duration_s }` out. Each `Segment` carries timed `Word`s with `is_power` flags. The editor places them as caption layers. **There is no SRT/VTT, no subtitle burn-in, no export, no ffmpeg, no server, no Python, and no network call during inference.**

## Public API

```rust
use std::path::Path;
use octavius_captions::{
    run_pipeline, CaptionOptions, EngineBundle, Language, PipelineConfig, ProgressEvent,
};

let engines = EngineBundle::offline(); // or with_transcripts(...) for editor-supplied text
let options = CaptionOptions {
    target_lang: Language::En,
    ..Default::default()
};
let result = run_pipeline(
    Path::new("timeline_audio.wav"),
    &options,
    &engines,
    &PipelineConfig::default(),
    |e: ProgressEvent| { /* editor progress UI */ },
    || false, // cancellation token
)?;
let layers = octavius_captions::caption_layer::segments_to_caption_layers(&result);
octavius_captions::caption_layer::validate_layers(&layers)?;
```

`EngineBundle::offline()` deliberately returns `MODEL_NOT_INSTALLED` from its
transcriber: real speech recognition requires an installed GGUF model. The
in-process inference boundary is three traits — `Transcriber`, `WordAligner`,
`TextRefiner` — so the editor can supply its own ASR/LLM implementation without
changing the pipeline. `SuppliedTranscriber` is provided for editor-side
transcripts and for deterministic end-to-end tests.

## Features

| Feature | Default | Purpose |
|---|---|---|
| `model-download` | off | One-time, user-triggered GGUF download (`reqwest`, SHA-256 verified) |
| `backend-whisper` | off | Reserved for the whisper.cpp binding |
| `backend-llama` | off | Reserved for the llama.cpp binding |
| `content-cache` | off | Optional unused-in-source cache |
| `jsonl-logs` | off | Optional best-effort JSONL logs |

Inference never uses the network. Downloading is a separate explicit action via
`models::manager::download_model` (requires `model-download`).

## Model installation

`models::manifest` pins two profiles (`quality`, `lite`) and two roles
(transcription, llm). **O-01 is unresolved:** `sha256` values are marked
placeholders and the manager fails closed with `MODEL_NOT_INSTALLED` until real
hashes are pinned. For air-gapped installs use
`models::manager::import_local(path, role, profile, Some(expected_sha256), data_dir)`.

## Verification

```
cargo test  --manifest-path rust/engine/Cargo.toml -p octavius-captions
cargo test  --all-features --manifest-path rust/engine/Cargo.toml -p octavius-captions
cargo test  --release --manifest-path rust/engine/Cargo.toml -p octavius-captions
```

All 156 contracted test ids (`T-001`…`T-156`) are implemented. See
`docs/20_SUBSYSTEM_SPECS/CAPTION_ENGINE_OFFLINE_PORT/11_IMPLEMENTATION_REPORT.md`.
