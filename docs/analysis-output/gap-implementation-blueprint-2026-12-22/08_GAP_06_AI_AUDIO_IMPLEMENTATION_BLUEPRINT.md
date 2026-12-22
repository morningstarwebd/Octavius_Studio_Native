# 08 · GAP-06 AI AUDIO ENHANCEMENT & VOICE SEPARATION IMPLEMENTATION BLUEPRINT

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell), inspected 2026-12-22.
- **Mode:** read-only repo inspection. No builds, no tests, no source modification.
  This document is one of the only two writes of the session.
- **Target hardware for budgets:** 8 GB RAM, GTX 1650-class GPU, Windows.
  The benchmark baseline names `i5-10300H/GTX 1650`
  (`analysis-output/forensic-2026-12-21/BENCHMARK_BASELINE.json` via draft 07 §6.1).
- **Companion inputs:** drafts 06, 07, 09 and `GAP_ANALYSIS_CODE_LEVEL.md`; this
  blueprint re-verified their GAP-06 anchors against source before citing.

## Evidence legend

| Label | Meaning |
|---|---|
| **VERIFIED** | Read directly in source at the cited `path:line`. |
| **PARTIALLY VERIFIED** | Some anchors read; the rest of the area only sampled. |
| **INFERRED** | Conclusion reasoned from verified facts; not itself in source. |
| **NOT FOUND** | Absent from a stated search boundary; the boundary is recorded. |
| **NOT TESTED** | No runtime/build executed; behaviour unproven. |
| **BLOCKED** | Cannot be settled on this host (no runtime, no model weights, no benchmark). |

Every runtime number in this document is **PROPOSED** and **NOT TESTED**. No quality,
latency or memory figure is measured.

---

## E1 · EXISTING IMPLEMENTATION MAP

### E1.1 DSP architecture

**Two distinct DSP hosts exist** (VERIFIED):

1. **SoundCraft realtime plugin host** (`rust/engine/crates/soundcraft-dsp`).
   The host contract is a Rust trait with a strict realtime rule:

   > `soundcraft-dsp/src/lib.rs:190-194`
   > ```
   > /// A realtime audio processor or instrument.
   > ///
   > /// Contract: `process` never allocates or panics. It processes `min(frames, io[c].len())` frames
   > /// of at most the channel count given to `prepare`; extra channels are left untouched.
   > /// Instruments replace the buffer contents with their output.
   > pub trait Plugin: Send {
   > ```

   31 built-ins are registered statically in menu order
   (`plugins.rs:19-52`, `pub(crate) static REGISTRY: &[&PluginInfo]`), and the
   public factory surface is `plugins()` (`lib.rs:352-355`), `create(id)`
   (`lib.rs:357-363`) and `plugin_info(id)` (`lib.rs:365-368`). The registry and
   `instantiate` are `pub(crate)` (`plugins.rs:20`, `:54-55`): **there is no
   dynamic registration of a plugin from outside the crate** (VERIFIED).

   `PluginInfo` metadata is entirely `&'static str`/`&'static [ParamInfo]`
   (`lib.rs:151-163`), i.e. compiled-in descriptions, not runtime-loaded ones.

2. **Export/render rack** (`rust/export/crates/audio`). Per-clip effects are
   `Stage` objects created by a `match` on the effect kind string
   (`rack/builder.rs:304-572`), processing a whole stereo clip buffer in place:
   `pub trait Stage: Send + Sync` (`rack/types.rs:64`). Effect automation is
   evaluated per 128-frame block (`rack/types.rs:3`, `rack.rs:4-5`).

   The rack already contains **classical** restoration/comprehension stages:
   `noise-reduction` (`builder.rs:501`), `de-click` (`:503`), `speech-focus`
   (`:549`), `dereverb` (`:560`), `vocal-enhancer` (`:567`). They are real DSP,
   not neural:
   - `SpeechFocus` is a biquad + compressor composite
     (`restoration.rs:349-397`: HPF, peaking filters, LPF, compressor).
   - `DeReverb` is STFT/PSD spectral processing with a 1024-sample window and
     256 hop (`dereverb.rs:29-73`, `83-98`), not a learned model.
   - `VocalEnhancer` is the adopted Filmcraft voicing (`rack/adopted/vocal_enhancer.rs:1`).

### E1.2 Audio Lab and RNNoise

The Audio Lab chain is the only place a **neural** denoiser runs (VERIFIED):

> `octavius-audio-lab-core/src/process.rs:155-170`
> ```rust
> if state.get("nrMode").and_then(|v| v.as_str()) == Some("rnnoise") {
>     let orig_sr = sr;
>     if orig_sr != 48_000 {
>         buf.channels =
>             soundcraft_dsp::offline::resample(&buf.channels, orig_sr, 48_000);
>         buf.sample_rate = 48_000;
>     }
>     for ch in buf.channels.iter_mut() {
>         let mut st = rnnoise::RnNoise::new();
>         st.denoise_mono(ch);
>     }
>     if orig_sr != 48_000 {
>         buf.channels =
>             soundcraft_dsp::offline::resample(&buf.channels, 48_000, orig_sr);
>         buf.sample_rate = orig_sr;
>     }
> }
> ```

RNNoise is a 48 kHz mono frame model (480 samples, 10 ms) wrapped in safe Rust
(`rnnoise/src/lib.rs:5-10`); the wrapper converts normalized [-1, 1] to int16
scale and back (`lib.rs:12-20`, `52-76`), and flushes the one-frame synthesis
delay so output stays sample-aligned (`lib.rs:78-103`). It is the **only**
neural audio component in the repository (VERIFIED; see E1.4).

The Audio Lab is whole-buffer and explicitly bounded (VERIFIED):

> `process.rs:62-68`
> ```rust
> // Whole-buffer guard: the chain holds several full-buffer copies.
> if frames > sr as usize * 1800 {
>     return Err(format!(
>         "audio too long for whole-buffer processing ({} min > 30 min max)",
>         frames / sr as usize / 60
>     ));
> }
> ```

Its Tauri commands are `octavius_audio_lab_process` (`commands/audio_lab.rs:186-239`)
and `octavius_audio_lab_apply` (`:244-400`), registered at `app.rs:220-222`.
Renders are **single-flight** (`audio_lab.rs:30-39`, `LAB_PROCESSING.swap(true)`
at `:195`) and apply takes the bounded audio lane with a 45 s budget
(`audio_lab.rs:28`, `:256`; `commands/media.rs:66-76`).

### E1.3 Local inference and model management

- **ONNX Runtime exists only in `rust/export/crates/mask-intel`** (VERIFIED).
  A scoped search of `rust/engine`, `apps/desktop/src-tauri/src` and
  `apps/editor-ui/src` for `onnx`/`onnxruntime` (all `*.rs`, `*.ts`, `*.toml`,
  excluding `target/` and `node_modules/`) returned **0 hits**. `mask-intel`
  pins `ort = "=2.0.0-rc.2"` with `load-dynamic` + `directml`
  (`mask-intel/Cargo.toml:15-16`).
- Dynamic loading is via `libloading` (`ort_probe.rs:6`, `55`), probing
  `ORT_LIB_PATH`, `checkpoints/onnxruntime.dll`, then
  `C:\Windows\System32\onnxruntime.dll` (`ort_probe.rs:27-51`).
- Session creation is DirectML-first with CPU fallback and a fixed
  `intra_threads(4)` (`ort_sys.rs:22-60`), initialised once from the probed DLL
  (`ort_sys.rs:23-29`).
- Model management: `ModelManifest` carries id/name/version/licence/
  commercial-use/file/size/SHA-256/input size/execution providers
  (`mask-intel/src/manifest.rs:15-32`). Captions have a fuller manager:
  canonical root `<app-data>/models` (`octavius-captions/src/models/resolver.rs:16-20`),
  pinned SHA-256 manifest (`models/manifest.rs:49-68`), and a streaming
  256 KiB-buffered download that hashes while writing and only publishes on a
  digest match (`models/download.rs:1-3`, `68-94`).

### E1.4 Audio import/export and command interface

- **Import:** `ner_audio::AudioMixer::decode_audio_file` (symphonia → shared
  FFmpeg fallback) is the single decode path used by preview, export and Audio
  Lab (`commands/audio_lab.rs:3-9`, `:94-97`; draft 06 §2.1).
- **Export:** audio is mixed in the export runtime in bounded 5 s windows
  (`AUDIO_EXPORT_WINDOW_FRAMES = 240_000`, `rust/export/crates/audio/src/lib.rs:184`)
  and written as a temp f32le file before muxing (draft 07 §2.3
  `pipeline.rs:346-482`). The decode cache is capped at 128 MiB
  (`lib.rs:52`, `2165-2172`).
- **Commands:** 34 `octavius_audio_*` Tauri commands in `commands/audio.rs`
  (counted from source), plus 2 Audio Lab commands, plus 2 captions model
  commands and 7 captions commands (draft 06 §6). The command surface is a
  plain Tauri IPC boundary: `octavius_dispatch` accepts untyped
  `serde_json::Value` and deserialises into `EditorCommand`
  (`commands/dispatch.rs:163-184`).

### E1.5 Memory / GPU scheduling

- A 500 ms resource governor thread publishes machine headroom and re-runs
  reclamation at most every 4 s while elevated (`resource_governor.rs:51-65`).
- The preview GPU is one shared wgpu device warmed single-flight
  (`state/core.rs:311`, `:670-681`).
- Realtime audio has a bounded worker/ring architecture; expensive whole-buffer
  re-renders (e.g. noise reduction) are adopted as fallback PCM at block
  boundaries with a 64-frame crossfade (`octavius-playback/src/audio_session.rs:360-364`).
- Audio extraction has its own bounded mutex lane, separate from media imports
  (`commands/media.rs:66-76`).

### E1.6 Capability classification (the honest starting point)

| Capability | State | Evidence |
|---|---|---|
| Classical spectral noise reduction (subtract) | Implemented | `process.rs:171-175`; `rack/builder.rs:501` |
| Classical Wiener NR | Implemented | `process.rs:171-172` |
| Classical de-click/de-hum/pause gate | Implemented | `process.rs:112-128`, `176-207` |
| Classical dereverb (STFT PSD) | Implemented | `rack/dereverb.rs:29-98` |
| Classical speech focus | Implemented | `rack/restoration.rs:349-397` |
| RNNoise neural denoise | Implemented, Audio Lab only | `process.rs:155-170`; `rnnoise/src/lib.rs:1-103` |
| Neural dereverb | **NOT FOUND** | Search boundary below |
| Voice isolation / target-speaker extraction | **NOT FOUND** | Search boundary below |
| Dialogue/music/effects separation | **NOT FOUND** | Search boundary below |
| Speaker diarization | **NOT FOUND** | Search boundary below |
| Neural enhancement preview / stem export | **NOT FOUND** | No model, no command, no UI |

Search boundary for the NOT FOUND rows: `rust/engine`, `rust/export`,
`apps/desktop/src-tauri/src`, `apps/editor-ui/src`, all `*.rs`/`*.ts`/`*.tsx`,
excluding `target/`, `node_modules/`, `vendor/`; patterns
`diarization|diarize|source_separation|stem_split|voice_isolation` (0 hits) and
`stem|separat|enhance` (only unrelated word matches such as "separately",
"SystemTime"). The earlier GAP analysis recorded the same zero result
(`GAP_ANALYSIS_CODE_LEVEL.md`, GAP-06).

**Critical distinction for implementers:** the existing `noise-reduction`,
`dereverb`, `speech-focus` and `vocal-enhancer` stages are *classical* signal
processing. They must never be presented as neural enhancement, and a neural
model must not silently replace them. Each capability below is a separate
product surface with its own label.

---

## E2 · CHANGE INVENTORY

Actions are PROPOSED; nothing here exists yet.

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `rust/engine/crates/octavius-speech-intel/Cargo.toml` (new) | Inference crate: model manifests, runtime context, chunking, capability traits | Create | Mirrors `mask-intel`'s separation of model/backend/runtime instead of growing `soundcraft-dsp` | `ort` pinned like `mask-intel/Cargo.toml:15-16`; PD-09 |
| `.../octavius-speech-intel/src/manifest.rs` (new) | `SpeechModelManifest` (id, licence, sha256, role, sample rate, channels, capabilities) | Create | Reuse the verified `ModelManifest` shape (`mask-intel/src/manifest.rs:15-32`, captions `manifest.rs:49-68`) | Model licences (PD-09) |
| `.../src/runtime.rs` (new) | `SpeechRuntime` owning one `OrtContext`-style session; device selection; thread caps | Create | One place for DirectML/CPU policy; no second ORT probe | `ort_sys.rs:18-60` pattern |
| `.../src/backend.rs` (new) | Capability traits: `Denoise`, `Dereverb`, `IsolateVoice`, `SeparateStems`, `Diarize` | Create | Each capability is separately advertised; no single "AI audio" blob | E3 |
| `.../src/chunker.rs` (new) | Overlap-add windowing with bounded buffers | Create | 8 GB RAM and 30-min sources; existing whole-buffer chain is capped at 30 min (`process.rs:62-68`) | AUDIO-01 |
| `.../src/cache.rs` (new) | Bounded result cache keyed by source fingerprint + settings | Create | Matches Audio Lab dedupe (`audio_lab.rs:272-327`) | MEDIA-01 |
| `octavius-audio-lab-core/src/process.rs` | Add neural modes behind explicit `nrMode`/new keys | Modify | Audio Lab is the existing preview/apply home | `speech-intel`; E3 |
| `octavius-audio-lab-core/src/lib.rs` | Re-export capability descriptors | Modify | Keep one chain implementation | — |
| `rust/export/crates/audio/src/rack/builder.rs` | Map new kinds (`ai-denoise`, `ai-dereverb`, `ai-voice-isolate`) to stages | Modify | Export must support what preview offers | New stages; `rack/types.rs:64` |
| `rust/export/crates/audio/src/rack/ai_speech.rs` (new) | Streaming `Stage` wrappers over `speech-intel` with bounded internal state | Create | Export path is windowed, not whole-buffer | `AUDIO_EXPORT_WINDOW_FRAMES` |
| `rust/engine/crates/octavius-core/src/audio_registry.rs` | Declare the new effect kinds/controls | Modify | Registry is generated from TS; source of truth is `apps/editor-ui/.../audio-effects` | UI registry update |
| `apps/editor-ui/src/features/editor/data/audio-effects/*` | Effect definitions for new kinds | Modify | Registry header says it mirrors these | Design approval |
| `apps/desktop/src-tauri/src/commands/audio_lab.rs` | New typed commands for enhancement/separate/diarize/stems | Modify | Same single-flight + lane pattern (`:28-39`) | E3 commands |
| `apps/desktop/src-tauri/src/app.rs` | Register new commands in the macro | Modify | 274-command surface is explicit (`app.rs:13-407`) | Command names final |
| `apps/desktop/src-tauri/src/state/core.rs` | Hold `SpeechRuntime` + job registry | Modify | One runtime instance per process | Resource governor |
| `rust/engine/crates/octavius-captions/src/models/*` | Either extend the shared model root or add a speech-model root | Modify | Canonical `<app-data>/models` already exists (`resolver.rs:16-20`) | PD-09 |
| `docs/` + SDK docs | Model card, licences, capability matrix | Create | Users must see what is neural vs classical | Legal review |

**Not in this inventory:** training code, model conversion, cloud inference. All
inference is local (requirement: no paid cloud dependency).

---

## E3 · PROPOSED CONTRACTS

All items below are **PROPOSED** and do not exist. Rust shown is a design sketch,
not compiled code.

### E3.1 Capability traits (separate, not one enum)

```rust
// PROPOSED: octavius-speech-intel/src/backend.rs
pub struct SpeechCaps {
    pub denoise: bool,
    pub dereverb: bool,
    pub voice_isolation: bool,
    pub stem_separation: bool,
    pub diarization: bool,
    pub max_channels: u16,
    pub native_sample_rate: u32,
}

pub trait SpeechModel: Send + Sync {
    fn model_id(&self) -> &str;
    fn caps(&self) -> SpeechCaps;
    fn manifest(&self) -> &SpeechModelManifest;
}
```

Each capability gets its own request/result type so a model that only denoises
cannot be asked for stems:

```rust
// PROPOSED
pub struct EnhancementRequest { pub window: AudioWindow, pub strength: f32, pub mix: f32 }
pub struct EnhancementResult { pub audio: AudioBuffer, pub residual: Option<AudioBuffer>, pub metrics: EnhancementMetrics }
pub struct StemSet { pub dialogue: AudioBuffer, pub music: AudioBuffer, pub effects: AudioBuffer }
pub struct DiarizationResult { pub segments: Vec<SpeakerSegment> } // { start_ms, end_ms, speaker_id, confidence }
```

### E3.2 Effect-kind contract (rack + registry)

PROPOSED kinds, each independently disableable:

| Kind | Neural capability | Never conflated with |
|---|---|---|
| `ai-denoise` | dialogue denoise | `noise-reduction` (classical) |
| `ai-dereverb` | neural dereverb | `dereverb` (classical STFT) |
| `ai-voice-isolate` | target voice isolation | `speech-focus` (biquad/compressor) |

Every definition carries an explicit `implementation: "neural-onnx"` and a model
id; the UI shows the model name and licence. A missing model produces a typed
`ModelNotInstalled` error, never a fallback to the classical stage.

### E3.3 Model manifest (PROPOSED)

```json
{
  "schema_version": "1.0.0",
  "model_id": "dialog-denoise-v1",
  "display_name": "Dialogue Denoise",
  "version": "1.0.0",
  "license": "<SPDX>",
  "commercial_use_allowed": true,
  "role": "denoise",
  "file_name": "dialog_denoise.onnx",
  "sha256": "<64 hex chars>",
  "size_bytes": 0,
  "sample_rate": 48000,
  "channels": 1,
  "caps": ["denoise"],
  "execution_providers": ["directml", "cpu"]
}
```

Rules, borrowed from verified precedent:
- `has_real_hash` rejects placeholder hashes (captions `manifest.rs:62-68`).
- Download is streaming, resumable, hashed while writing, and publishes only on
  match (captions `download.rs:1-3`, `68-94`).
- Manual import is supported (captions has an import command,
  `commands/captions.rs` per draft 06 §6).
- Offline: with no verified model installed the command fails closed with
  `ModelNotInstalled`; it never downloads implicitly without user action.

### E3.4 Runtime contract

- Preferred format: **ONNX** (INFERRED as the lowest-risk choice: it is the only
  inference format with working in-repo precedent, `mask-intel/Cargo.toml:15-16`).
  GGUF is a whisper.cpp format and is not a general audio-DSP graph format;
  no GGUF audio-enhancement runtime exists here.
- Runtime: `ort` `load-dynamic` + DirectML, CPU fallback, one session pool of
  size 1-2. `intra_threads` bounded (mask-intel uses 4, `ort_sys.rs:38`, `54`);
  PROPOSED 2-4 on an 8 GB host.
- No cloud execution path is implemented.

### E3.5 Command contract (PROPOSED)

Additive commands, each returning typed JSON and respecting the existing
single-flight pattern:

```
octavius_speech_models_status() -> { installed: [...], active: [...] }
octavius_speech_models_download(model_id, ...) -> progress events (reuse captions pattern)
octavius_speech_models_import(path)
octavius_speech_enhance_preview(native_path, in_ms, out_ms, mode, settings, cancel_token)
octavius_speech_enhance_apply(native_path, in_ms, out_ms, mode, settings) -> ImportResult
octavius_speech_diarize(native_path, in_ms, out_ms) -> DiarizationResult
octavius_speech_separate(native_path, in_ms, out_ms, target) -> StemSetPaths
```

`mode ∈ {denoise, dereverb, isolate, separate}` is validated against the loaded
model's `caps`; asking `separate` of a denoise model is a typed error, not a
best-effort result.

### E3.6 Provenance contract

Baked assets record, in `MediaAsset.probe` (same idea as `audio_lab` provenance,
`audio_lab.rs:366-395`): source fingerprint, range, settings hash, model id,
model hash, capability, and `"neural": true`. This makes an enhanced asset
distinguishable from a classical one forever.

---

## E4 · INTEGRATION PATH

1. **Model layer first.** Extend the single model root (`<app-data>/models`) or
   declare a sibling root; never a second hidden directory (captions
   `resolver.rs:3-7` states this rule). Status/download/import commands mirror
   captions.
2. **Audio Lab preview** (`octavius_audio_lab_process` pattern): decode through
   `ner_audio::AudioMixer` only (`audio_lab.rs:94-97`), slice trim, run the
   neural chain in `spawn_blocking`, write a preview WAV to
   `audio-lab-cache/`, return measurements + A/B residual.
3. **Apply** (`octavius_audio_lab_apply` pattern): register a new asset through
   the staging/hash/register tail (`audio_lab.rs:333-364`), tag provenance,
   leave the original untouched.
4. **Export rack:** implement the streaming `Stage` wrappers so the same
   capability is available in the export windowed path. Stage state must carry
   overlap across windows; it must not allocate per block beyond a prepared
   scratch (`rack/types.rs:27-37`, `soundcraft-dsp/src/lib.rs:192-194`).
5. **Stem export:** stems are ordinary audio assets written to the project
   assets dir and registered like any import, so export/muxing needs no new
   format work.
6. **Diarization** feeds two consumers: captions (speaker labels on existing
   segments, `octavius-captions/src/word.rs`) and voice isolation (target
   speaker selection).
7. **UI:** the effect panel lists the new kinds with a "Neural" badge and model
   status; Audio Lab hosts the A/B preview. No hidden auto-enhancement.

---

## E5 · LIFECYCLE

### E5.1 Model lifecycle (PROPOSED; mirrors captions `manifest.rs:113-120`)

```
NotInstalled -> Downloading -> Verifying -> Installed -> Loaded -> Installed
                     |            |            |           |
                     v            v            v           v
                  Failed      Failed       Failed      Unloaded (idle/LRU)
```

- Exactly one verified model per capability is "active" at a time; activation is
  user-visible and persisted.
- Session unload after an idle timeout or under memory pressure (resource
  governor tier Elevated/Critical), then reload on demand.

### E5.2 Job lifecycle (PROPOSED)

```
Queued -> ResolvingModel -> Decoding -> Enhancing(window n/N) -> Encoding -> Registering -> Done
                                     \-> Cancelling -> Cancelled
                                     \-> Failed(typed)
```

- A job owns a cancel token checked **per window** (same discipline as export,
  draft 07 §4.2, and clipping, `clipping_worker.rs:87-97`).
- Cancel discards partial output and removes temp files (captions' `TempWavDir`
  pattern, draft 06 §6).
- One heavy speech job at a time; the audio lane mutex bounds extraction
  (`media.rs:71-76`).

---

## E6 · CONCURRENCY / PERFORMANCE

Constraints: 8 GB RAM, GTX 1650-class GPU shared with preview rendering.

### E6.1 Rules

1. **Never on the audio callback.** Inference runs in `spawn_blocking` or a
   dedicated worker; the realtime callback only drains the ring
   (`audio_session.rs:385-408` fields document the callback/worker split).
2. **Bounded inference.** Windowed processing (PROPOSED 5-10 s windows with
   0.5-1 s crossfade), never whole-buffer for long media. The existing Audio Lab
   whole-buffer cap is 30 min (`process.rs:62-68`); the neural path should be
   stricter, not looser.
3. **One model session resident.** At ~tens to low hundreds of MB per model
   (UNKNOWN until weights are chosen and measured), a single session plus
   activations is the only defensible default on 8 GB. An LRU of 1-2.
4. **GPU arbitration.** DirectML and the wgpu preview device are separate
   consumers of one GPU. There is no existing cross-subsystem arbiter. PROPOSED:
   speech inference acquires a shared "heavy GPU" permit that the resource
   governor tier can revoke; preview always wins on contention because it is
   interactive.
5. **CPU fallback is a first-class mode**, not an error: `intra_threads` 2-4,
   and the job reports which provider actually ran (mask-intel returns
   `(session, directml_active)`, `ort_sys.rs:31-60`).
6. **Disk-backed intermediates** for long jobs (f32le temp, like export audio
   `pipeline.rs:346-482`), not RAM-resident full stems.
7. **Cache bound.** Reuse the 128 MiB-style cap and fingerprint keys
   (`audio/lib.rs:52`; `audio_lab.rs:257-327`).

### E6.2 Budget table (PROPOSED, NOT TESTED)

| Resource | Budget | Rationale |
|---|---|---|
| Resident model weights | ≤ 300 MB total active | 8 GB host, preview + browser also resident |
| Activation/scratch per window | ≤ 256 MB | 10 s stereo f32 is ~3.8 MB; models need headroom |
| Worker threads | 2-4 | `ort_sys.rs:38` precedent |
| Concurrent speech jobs | 1 heavy (+1 preview) | Audio Lab already single-flights (`audio_lab.rs:32`) |
| Temp disk | source length × channels × 4 B × stems | Stem export needs disk, not RAM |
| GPU VRAM | UNKNOWN; must be measured | No VRAM telemetry found in source |

---

## E7 · FAILURE HANDLING

| Failure | Behaviour | Never do |
|---|---|---|
| No model installed | `ModelNotInstalled` typed error; UI offers download/import | Silently substitute classical NR |
| Hash mismatch | Delete staging file, `ModelChecksumMismatch` (captions `download.rs:86-93`) | Publish unverified weights |
| Corrupt/incompatible ONNX | Fail at session creation with model id + reason (`ort_sys.rs:12-14` pattern) | Panic inside the audio worker |
| DirectML unavailable | Fall back to CPU and report provider | Claim GPU speed |
| Out of memory | Abort the window, free session, return typed `OutOfMemory`; no partial asset registration | Swap to classical processing |
| Cancelled | Drop partial output, remove temp, `Cancelled` | Register a partial stem |
| Inference NaN/inf | Per-window sanitisation; fail the window with diagnostics | Write non-finite samples to the project |
| Model unloaded mid-job | Job holds an `Arc` to the session for its duration | Reload racing the job |
| Crash in worker | Shell survives (worker thread/supervisor pattern, draft 09 §6.2); job marked failed | Take down the editor |
| Unsupported capability | Typed `UnsupportedCapability` from `caps` | Guess |

All errors are typed and surfaced; the project is untouched on failure
(the Audio Lab apply path already follows "fail-closed: any error leaves the
project untouched", `audio_lab.rs:17-18`).

---

## E8 · MEASURABLE TESTS / ACCEPTANCE

No test exists today; all are PROPOSED. Build/runtime execution is **BLOCKED** on
this host (EN-01/EN-04 in `21_UNRESOLVED_DECISIONS_AND_EVIDENCE_GAPS.md`).

### E8.1 Unit / contract tests

| Test | Assertion |
|---|---|
| Manifest rejects placeholder hash | `has_real_hash` false for `"0"*64` (captions `manifest.rs:62-68`) |
| Download publishes only on match | Injected corrupt byte stream leaves no installed file |
| Capability gating | `separate` on a denoise-only model returns `UnsupportedCapability` |
| Chunker overlap-add | Constant signal round-trips within -120 dBFS error; length preserved |
| Resampler round-trip | 44.1 k → 48 k → 44.1 k null residual below a stated threshold |
| Determinism | Same input + settings → byte-identical output on CPU |
| Cancellation | Cancel at window k leaves no temp file and no asset |
| Provenance | Baked asset `probe.audio_lab`/`speech` records model id and hash |
| No classical fallback | Removing the model makes the command fail, not degrade |

### E8.2 Integration tests

- **Bounded memory:** process a 30-minute synthetic source under a hard RSS cap
  (e.g. 1 GB) and assert completion by window; the cap is enforced by the test
  harness, not by hope.
- **Export parity:** the rack stage output for a clip equals the Audio Lab
  preview output for the same window/settings within a stated tolerance (the
  classical rack has block-parity tests, `rack_block_parity_test.rs`; the neural
  stage needs the same).
- **Thread discipline:** a test-only guard that panics on allocation inside the
  realtime callback (the SoundCraft contract, `lib.rs:192-194`) stays green.
- **Concurrent load:** preview render + speech job + export do not deadlock;
  the audio lane is bounded (`media.rs:71-76`).

### E8.3 A/B quality evaluation plan

Two arms minimum: **A = existing classical chain** (best available combination
of `noise-reduction` + `dereverb` + `speech-focus`), **B = neural capability**.
Also include **C = unprocessed** and **D = hidden clean reference** for
subjective tests.

**Corpus (PROPOSED):** held-out clean speech (multiple speakers, genders,
languages represented by the product), convolved with measured RIRs
(T60 ≈ 0.3/0.6/0.9 s) and mixed with real noise at SNR ∈ {-5, 0, 5, 10} dB and
with music/effects beds. No overlap with any model's training data (verify per
model).

**Objective measures:**

| Capability | Measures |
|---|---|
| Dialogue denoise | SI-SDR ↑, PESQ (WB) ↑, STOI/ESTOI ↑, segmental SNR ↑, log-spectral distance ↓, WER of the existing whisper path on enhanced audio (should not regress) |
| Dereverb | T60 estimate error, SRMR ↓ (where available), PESQ ↑, WER ↓ |
| Voice isolation | SI-SDR of target ↑, SIR ↑, leakage of interfering speaker ↓, null-test residual |
| Stem separation | BSS Eval SDR/SIR/SAR per stem, energy conservation, null test on a 2-stem mix |
| Diarization | DER (miss + false alarm + confusion), speaker-attributed WER |
| Real-time safety | No allocation in callback; xRT factor (PROPOSED ≥ 1× on GTX 1650 for preview, ≥ 0.5× on CPU is not acceptable for preview but may be for batch) |

Metrics must be computed locally with permissively licensed implementations; no
paid API. If a metric implementation is unavailable, that cell is reported
`NOT MEASURED`, never estimated.

**Subjective measures:** MUSHRA (ITU-R BS.1534) with hidden reference and two
anchors for enhancement; ABX or 5-point MOS for separation/isolation; 10-15
listeners, blind and randomised, screened headphones; report median and
confidence interval. Diarization is scored objectively only.

**Acceptance gate (PROPOSED, to be approved):** neural B must beat classical A
on median PESQ by a pre-registered margin and on MUSHRA by ≥ 5 points, with no
statistically significant WER regression, on at least 3 of 4 noise conditions
before any UI exposure beyond "Beta". Otherwise the feature ships labelled with
its measured result or not at all.

---

## Mermaid · target data flow

```mermaid
flowchart TD
  UI[Editor UI<br/>Audio Lab / Effects panel] -->|Tauri command| CMD[commands/audio_lab.rs<br/>single-flight + audio lane]
  CMD --> DEC[ner_audio decode<br/>symphonia → ffmpeg]
  DEC --> WIN[Bounded windower<br/>5-10 s + crossfade]
  WIN --> RT[octavius-speech-intel<br/>OrtContext session pool]
  RT --> CAP{capability}
  CAP -->|denoise| DN[EnhancementResult]
  CAP -->|dereverb| DR[EnhancementResult]
  CAP -->|isolate| VI[Target voice + residual]
  CAP -->|separate| ST[Dialogue / Music / FX]
  CAP -->|diarize| DI[Speaker segments]
  DN --> PV[Preview WAV cache + A/B]
  DR --> PV
  VI --> PV
  ST --> REG[Asset registration<br/>staging → hash → probe]
  DI --> CAPT[Caption speaker labels]
  REG --> RACK[Export rack Stage]
  RACK --> EXP[Windowed audio export]
  PV --> APPLY[Apply → registered asset]
  APPLY --> RACK
  subgraph Models
    MDL[(app-data/models<br/>pinned sha256)] --> RT
  end
  GOV[Resource governor<br/>500 ms/4 s] -.->|pressure tier| RT
  GOV -.-> WIN
```

---

## Unresolved decisions

| ID | Decision | Current evidence | Options | Owner |
|---|---|---|---|---|
| G6-01 | Which models and licences ship? | PD-09 open; only RNNoise/whisper/SAM2 locally present | Bundle · user-supplied · both | Product + legal |
| G6-02 | ONNX Runtime vs another local runtime? | ORT is the only in-repo precedent (`mask-intel/Cargo.toml:15-16`) | ORT · whisper.cpp-style C++ · other | Engineering |
| G6-03 | Shared inference crate or per-domain ORT? | `mask-intel` owns its own `OrtContext` (`ort_sys.rs`) | Extract shared crate · duplicate carefully | Architecture |
| G6-04 | Realtime or offline only? | Audio callback split verified; no neural realtime evidence | Offline first (recommended) · realtime | Product |
| G6-05 | GPU arbitration policy with preview? | No cross-subsystem arbiter found | Governor permit · serialize · CPU-only for audio | Architecture |
| G6-6 | Maximum source duration for neural jobs? | 30-min whole-buffer cap today | Windowed no fixed cap · a job cap | Product |
| G6-07 | Where do diarization labels live in the project model? | Captions store word/segment data only | Caption metadata · new field · sidecar | Architecture |
| G6-08 | Stem naming/registration and export layout | Asset registry supports audio assets | Fixed names · user-named set | Product |
| G6-09 | Quality gate thresholds | No measurement possible here (EN-01) | Approve after benchmark station | Product |

*End of blueprint. No repository files were modified besides this document.*
