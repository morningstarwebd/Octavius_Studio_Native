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
transcriber: real speech recognition requires an installed GGUF model.
`EngineBundle::installed(profile, data_dir, language)` loads the verified model
and builds a real whisper.cpp transcriber when the `backend-whisper` feature is
on (the desktop shell enables it). `SuppliedTranscriber` is provided for
deterministic end-to-end tests. Grammar refinement is intentionally the honest
`IdentityRefiner`; no LLM is downloaded or advertised.

## Features

| Feature | Default | Purpose |
|---|---|---|
| `model-download` | off | One-time, user-triggered GGUF download (`reqwest`, SHA-256 verified) |
| `backend-whisper` | off | Real whisper.cpp transcription (`whisper-rs`); enabled by the desktop shell |
| `backend-llama` | off | Reserved for a future grammar-refinement engine; no code linked |
| `content-cache` | off | Optional unused-in-source cache |
| `jsonl-logs` | off | Optional best-effort JSONL logs |

Inference never uses the network. Downloading is a separate explicit action via
`models::manager::download_model` (requires `model-download`).

## Model installation

`models::manifest` pins two profiles: `quality` (`ggml-large-v3-q5_0.bin`,
~1.08 GB, 4 GB RAM) and `lite` (`ggml-small-q5_1.bin`, ~190 MB, 2 GB RAM).
**O-01 is resolved:** SHA-256 values are the real HuggingFace LFS OIDs for the
pinned revisions; downloads are streamed and verified before atomic publish.
For air-gapped installs use
`models::manager::import_local(path, role, profile, Some(expected_sha256), data_dir)`.

## Editor wiring

The desktop shell exposes this crate to React through seven typed Tauri
commands (`octavius_captions_*`) and two events. The model is never bundled in
the installer: the editor offers an explicit capability-based choice, downloads
with live progress/cancel, and verifies locally before use. All inference is
offline; no Python service or port 8000 is involved. See
`docs/20_SUBSYSTEM_SPECS/CAPTION_ENGINE_OFFLINE_PORT/12_WIRING_DECISION_AND_REPORT.md`.

## Verification

```
cargo test  --manifest-path rust/engine/Cargo.toml -p octavius-captions
cargo test  --all-features --manifest-path rust/engine/Cargo.toml -p octavius-captions
cargo test  --release --manifest-path rust/engine/Cargo.toml -p octavius-captions
```

All 156 contracted test ids (`T-001`…`T-156`) are implemented. See
`docs/20_SUBSYSTEM_SPECS/CAPTION_ENGINE_OFFLINE_PORT/11_IMPLEMENTATION_REPORT.md`.
