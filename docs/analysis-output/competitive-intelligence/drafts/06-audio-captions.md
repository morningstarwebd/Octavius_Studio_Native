# 06 — Audio, Captions & Clipping

Repo-inspection report for Octavius Studio Native (`D:\Octavius_Studio_Native`).
Evidence-first: every claim below cites source. No code was modified; no build or
test run was executed (see Coverage ledger).

Date of inspection: 2026-12-22.

---

## 1. Scope & coverage ledger

| Area | Path | Depth of inspection | Classification |
|---|---|---|---|
| Audio file I/O & codecs | `rust/engine/crates/craft-audio/src` | `lib.rs` read fully (1-919); codec sub-trees only listed | Surveyed |
| DSP plugin host | `rust/engine/crates/soundcraft-dsp/src` | `lib.rs` (1-432), `plugins.rs` (1-90), `offline.rs` (1-60), `meter.rs` (grep), plugin registry grep | Partially read |
| RNNoise wrapper | `rust/engine/crates/rnnoise/src` | `lib.rs` (1-244) read fully; C sources only listed | Wrapper read, C not audited |
| Audio Lab chain | `rust/engine/crates/octavius-audio-lab-core/src` | `lib.rs` (1-147), `process.rs` (1-220) | Partially read |
| Caption engine | `rust/engine/crates/octavius-captions/src` | `lib.rs`, `pipeline.rs` (1-100), `inference/mod.rs` (1-200), `inference/whisper.rs` (1-120), `evidence.rs` (1-80), `word.rs`, `power/detect.rs`, `config.rs` (1-80), tree listing | Partially read |
| Clipping engine | `rust/engine/crates/octavius-clipping/src` | `lib.rs`, `pipeline.rs` (1-100), `ranking.rs` (1-60), `v101.rs` (1-50), `candidates.rs` (1-60), tree listing | Partially read |
| Export audio | `rust/export/crates/audio/src` | `lib.rs` (1-2528 across two reads), `dsp.rs` (1-120), `master_limiter.rs` (1-80), `automation.rs` (1-80), `downmix.rs` (1-80), `rack.rs` (1-42), `rack/builder.rs` (grep), `restoration.rs` (1-80), `probe.rs` (1-60), tree listings | Partially read |
| Tauri audio commands | `apps/desktop/src-tauri/src/commands/audio.rs`, `audio_lab.rs` | Command inventory (grep), headers (1-100 / 1-80) | Partially read |
| Tauri caption/clipping commands | `captions.rs`, `captions_dto.rs`, `clipping.rs`, `clipping_dto.rs`, `clipping_import.rs`, `clipping_worker.rs` | Command inventory, `clipping.rs` (1-100 via grep), `clipping_worker.rs` (1-120), `clipping_import.rs` (1-80) | Partially read |
| Power-word-detection | `power-word-detection/` | `README.md` (1-415), dir listings, `pipeline_runner.py`/`transcriber.py` greps | Surveyed |

Not covered in this pass: the C internals of RNNoise (`denoise.c`, `nnet.c`, …),
the individual `craft-audio` codec modules (AAC/AC-3/Opus/Vorbis/…), every
`soundcraft-dsp` plugin file, and every `octavius-clipping` sub-module. Those are
listed as open questions, not asserted as known.

No `cargo test`, `cargo build` or benchmark was run (rules: no long builds). Test
evidence below is *test sources present*, not *tests passing*.

---

## 2. Architecture

### 2.1 Audio layers

```
UI (webview)
  │  Tauri commands (audio.rs / audio_lab.rs)
  ▼
AudioSession  (octavius-playback::audio_session)          ← realtime playback
  │   create_at(project, dir, priority_ms)  (audio.rs:56-78)
  ▼
AudioMixer    (rust/export/crates/audio/src/lib.rs:1300)   ← export + sink render
  │   decode → resample → trim → rate → stereo → rack → range fx → volume → pan → fades
  ▼
Rack / Stage (rack.rs, rack/builder.rs)  ── per-clip & per-track effect chains
  │
MasterTruePeakLimiter (master_limiter.rs)  ── final −1 dBTP ceiling
```

Two render paths coexist in the export mixer:

| Path | Location | Memory model |
|---|---|---|
| Whole-buffer `render_audio` | `lib.rs:1314-1788` | Whole timeline in RAM |
| Streaming `render_audio_streaming` | `lib.rs:1800-2133` | O(window), 5 s window (`AUDIO_EXPORT_WINDOW_FRAMES = 240_000`, `lib.rs:184`) |

The streaming path is documented as "mathematically the same mix" as the
whole-buffer path (`lib.rs:1790-1799`). It builds one `ClipVoice` per audible clip
(`lib.rs:807-1297`), each carrying state across windows, then processes tracks in
`(order, id)` order through their insert rack, sums to master, applies
`master_volume`, pushes through the limiter, and emits only frames inside the
export range (`lib.rs:2016-2131`).

Continuity/underrun handling:
- A bounded flush cap prevents an unbounded resampler-drain hang
  (`lib.rs:440-449`, "an unbounded None-feed loop here previously hung the renderer").
- The limiter lookahead is flushed at end-of-stream so emitted frame count equals
  `total_frames` with no missing/duplicated samples (`lib.rs:2101-2131`).
- `RateStage::drop_before` avoids O(n) `VecDeque` drains per frame
  (`lib.rs:603-618`).
- Cancellation is checked per window and per chunk (`lib.rs:2017-2018`, `1270-1281`).

### 2.2 DSP engine (`soundcraft-dsp`)

Host contract in `lib.rs:190-274`: `Plugin { info, prepare, set_offline, reset,
set_param, param, process, latency, idle, tail_samples, gain_reduction_db,
set_transport, note_on/off, midi, all_notes_off, set_sample, save_state,
load_state, open_editor, close_editor, editor, state_reader }`.

- Planar `f32`, `io[channel][frame]` (`lib.rs:14`).
- `process` must not allocate or panic (`lib.rs:192-194`).
- 31 built-in plugins registered in `plugins.rs:20-52` (EQ ×2, dynamics ×4,
  channel strip, reverbs ×2, modulation ×6 incl. auto-pan, freq shifter,
  harmonic ×4, pitch, utilities ×8, synth, drums, sampler).
- Offline (AudioSuite-style) functions are real DSP, not stubs: normalize, gain,
  invert, reverse, DC removal, fades, windowed-sinc `resample`, WSOLA
  `time_stretch`, `pitch_shift`, `speed_ramp`, transient detection, silence
  detection, plugin apply with tail (`offline.rs:56-848`).
- Metering is a real ITU-R BS.1770 loudness meter with K-weighting, integrated
  LUFS and 4× true peak (`meter.rs:1`, `139-165`, `372-395`).

### 2.3 RNNoise

`rnnoise` is the official Xiph C implementation adopted into the repo, wrapped by
safe Rust (`rnnoise/src/lib.rs:1-4`). It is 48 kHz mono, 480-sample frames
(`lib.rs:5-10`). The wrapper converts normalized [−1,1] to int16 scale and back
(`lib.rs:62-76`) because the C API expects int16-scale floats; the module docs
record a 2026-12-14 audit where the wrapper previously passed normalized floats,
which made the network take its silence bypass on nearly every frame
(`lib.rs:16-20`). `denoise_mono` aligns output to input by dropping the first
synthesis frame and compensating the one-frame delay (`lib.rs:85-103`).

### 2.4 Caption engine

`octavius-captions` is an offline engine: input 16 kHz mono WAV, output typed
segments with per-word timings and `is_power` flags; "No SRT/VTT, no export, no
network at inference" (`lib.rs:1-5`).

Pipeline (`pipeline.rs:36-...`), ported from the Python parent:
decode WAV → audio quality (SNR, speech rate) → adaptive thresholds →
overlap chunking (strict if SNR < 10 dB, `pipeline.rs:73-79`) → per chunk:
fade, transcribe (timed), word reconstruction from Whisper tokens → merge →
sentence split → alignment/drift/validation → power words → quality validation.

Inference boundary is trait-based (`inference/mod.rs:33-58`):
`Transcriber`, `WordAligner`, `TextRefiner`.

| Engine | Implementation | Status |
|---|---|---|
| `UnavailableTranscriber` | honest error when no model (`inference/mod.rs:61-71`) | Real (fail-closed) |
| `SuppliedTranscriber` | editor-supplied texts (`:74-94`) | Real |
| `WhisperTranscriber` | whisper.cpp via `whisper-rs`, feature `backend-whisper` (`inference/whisper.rs:1-120`) | Real local ASR |
| `DeterministicAligner` | bounded-token alignment (`:97-103`) | Real |
| `IdentityRefiner` | explicit no-op LLM (`:105-112`) | Stub by design |

The desktop app enables `backend-whisper` and `model-download`
(`apps/desktop/src-tauri/Cargo.toml:102`). Whisper runs locally with
`set_token_timestamps(true)` to obtain word timing evidence
(`inference/whisper.rs:62-64`). There is no cloud transcription in the Rust engine.

Word-timing honesty is a design invariant: `AlignmentMethod` is
`WhisperToken | ForcedAlignment | Interpolated`, defaulting to `Interpolated`
(`word.rs:8-33`); `timing_confidence: Option<f32>` where `None` means no evidence
(`word.rs:50-52`). `evidence.rs` never invents acoustic timing; tokens without
valid t0/t1 are discarded (`evidence.rs:1-5`, `69-80`).

`Profile` has exactly two tiers: `Quality` and `Lite` (`types.rs:158-165`).

### 2.5 Clipping engine

`octavius-clipping` is the native replacement of Trimora's Python pipeline; pure
computation, no HTTP server/Python/API key/webhook/network
(`lib.rs:1-7`). The shell supplies transcript sentences from
`octavius-captions`, runs the pipeline, renders with bundled ffmpeg, and persists
through `ClipSetStore` (`lib.rs:3-6`).

Stages (`pipeline.rs:71-98`): preflight → features → candidates → semantic →
stories → scoring → ranking → rendering, with typed progress phases.

Ported logic includes hook × body × ending candidate generation
(`candidates.rs:1-3`), the full ranking chain (hard constraints → narrative →
context → hook quality → density → retention → novelty → confidence-weighted
rank → tie break → MMR, `ranking.rs:1-11`), and the V10.1 artifact branch kept
as metadata only (`v101.rs:1-7`).

### 2.6 Power-word-detection

`power-word-detection/` is a **standalone Python application**, not part of the
Rust desktop app:
- Its own FastAPI backend (`backend/main.py`, `backend/api/jobs.py`), SQLite
  database, WebSocket progress, React CDN frontend (`README.md:342-402`).
- Cloud ASR through Groq `whisper-large-v3` plus Llama 3.3 70B refinement
  (`README.md:9-13`, `116-126`; `caption_engine/transcriber.py:2-14`).
- Local WhisperX/wav2vec2 forced alignment (`README.md:57-60`).

No Rust crate depends on it: repo-wide grep for `power-word-detection` returns
only the folder itself and documentation (`docs/caption and clipping pipeline/…`,
audit coverage ledger). The in-app equivalent is the Rust port in
`octavius-captions/src/power/detect.rs` (deterministic heuristic of
`power_detector.py`; "No LLM, no sleep, no network", `detect.rs:1-5`).

---

## 3. Audio effects inventory

### 3.1 Export rack stages (`rust/export/crates/audio/src/rack/builder.rs:320-572`)

Effect kinds are mapped to concrete `Stage` implementations. These are real DSP
stages (biquad/FFT/envelope code), not no-op wrappers, unless noted.

| Group | Kinds (builder.rs lines) | Implementation |
|---|---|---|
| Gain / level | `amplify-gain` (320), `normalize` (324), `loudness-normalize` (347) | Real; normalize uses measured peak injected as `__measuredPeakDb` (`lib.rs:994-1013`) |
| EQ | `bass-treble` (351), `parametric-eq` (371), `graphic-eq` (525) | Real RBJ biquad cascades (`dsp.rs:50-120`) |
| Filters | `de-hum` (490), `scientific-filter` (552), `standalone-filter` (556), `fft-filter` (561), `simple-eq` (564), `notch-filter` (563) | Real |
| Dynamics | `compressor` (440), `limiter` (441), `noise-gate` (449), `expander`/`gate-expander` (456), `de-esser` (471), `tube-compressor` (538), `multiband-compressor` (551), `dynamics-rack` (566) | Real; de-esser shown in `restoration.rs:12-61` |
| Restoration | `noise-reduction` (501), `de-click` (503), `dereverb` (560), `speech-focus` (549), `vocal-enhancer` (567) | Real modules (`restoration.rs`, `dereverb.rs`) |
| Pitch / time | `pitch-shift` (502) | Real |
| Modulation | `delay` (506), `chorus` (508), `flanger` (513), `phaser` (517), `multitap-delay` (530), `analog-delay` (531) | Real |
| Reverb | `reverb` (540), `surround-reverb` (572) | Real (live reverb module) |
| Saturation | `audio-saturation` (550), `distortion` (565) | Real |
| Spatial | `channel-mixer` (539), `stereo-tools` (548), `ambisonics-panner` (568), `binauralizer` (569), `channel-volume` (562) | Real |
| Adopted suites | `guitar-suite` (570), `mastering` (571) | Real-in-repo adopted implementations (`rack/adopted/` has 12 modules) |

Per-clip chain order in the streaming path: rack → range effects → volume →
pan → fades (`lib.rs:1150-1244`). Track insert chains run on the track mix
after all clips (`lib.rs:1630-1687`).

Range effects are time-windowed attachments with equal-power edge ramps
(`lib.rs:1158-1222`) and are bit-identical outside their window (test
`range_effect_processes_only_the_window`, `range_effects/tests.rs`).

### 3.2 SoundCraft DSP plugins (`soundcraft-dsp/src/plugins/`)

31 real plugins (`plugins.rs:20-52`): EQ1/EQ7, Compressor, ExpanderGate,
DeEsser, Maximizer, ChannelStrip, Room/Plate Reverb, ModDelay, AutoPan, Chorus,
Flanger, Phaser, RingMod, FreqShifter, Saturator, LoFi, Rectifier, SubHarmonic,
PitchShifter, TimeShift, Gain, Trim, Invert, DcRemoval, SignalGenerator, Dither,
SubtractiveSynth, DrumSynth, Sampler. The module docs claim original textbook DSP
implementations (RBJ biquads, feed-forward log-domain dynamics, FDN reverbs,
WSOLA, windowed-sinc resampling) with no panics on NaN/inf parameters
(`lib.rs:8-12`).

`Sampler` is the only plugin that accepts samples (`lib.rs:416-424`); the three
instruments (synth, drums, sampler) are the generators.

### 3.3 Mixing / mastering

- Downmix to stereo follows ITU-R BS.775 fold gains for 3/4/5/6/8-channel
  canonical layouts, LFE excluded; unknown counts fold extras at −6 dB rather
  than dropping them (`downmix.rs:1-75`).
- Summation is pure addition with no per-sample soft clip; master volume is
  clamped to 0..4 (`lib.rs:1723-1744`, comment "Contract §16").
- `MasterTruePeakLimiter` enforces −1 dBTP default with 4× polyphase true-peak
  detection, ~1.33 ms lookahead, 100 ms release; below-ceiling signals pass at
  exact unity gain (`master_limiter.rs:1-80`).

### 3.4 Automation and keyframes

`ParamAutomation` mirrors the editor's outgoing-segment interpolation (hold,
linear, CSS-style ease presets, bezier, shared preset curves via `ner_curves`),
and exposes a separate `value_at_freq` for frequency-domain params that ramp
exponentially in Hz for Web Audio parity (`automation.rs:1-75`). Automation is
evaluated per 128-frame block (`rack.rs:4-5`). Playback-rate and time-remap
automation feed the rate stage in both render paths (`lib.rs:526-533`, `633-673`).

---

## 4. Caption pipeline

| Capability | Classification | Evidence |
|---|---|---|
| Local ASR (whisper.cpp/GGUF) | Implemented | `inference/whisper.rs:12-120`, feature `backend-whisper` (`Cargo.toml:28`) |
| Cloud ASR | Not present in Rust engine (Python parent uses Groq) | `lib.rs:1-5`; `power-word-detection/README.md:116-126` |
| Model manager / verified download | Implemented | `models/` (download, manager, manifest, resolver); Tauri commands `octavius_captions_download/import/status` (`captions.rs:139-307`) |
| Word-level timing from Whisper tokens | Implemented, evidence-labelled | `alignment/evidence.rs:1-80`; `word.rs:8-52` |
| Forced alignment (wav2vec2) | **Reserved, not linked** | `word.rs:13-14` ("reserved, not linked") |
| Interpolated fallback | Implemented, explicitly labelled | `word.rs:15-17`, `evidence.rs:1-5` |
| Per-token confidence | Implemented when whisper provides finite p∈[0,1] | `whisper.rs:92-96`; `word.rs:50-52` |
| Language detection | Implemented (Rust `language::detect_language`) | `pipeline.rs:15`, `language.rs` |
| Languages | En, Hi, Bn, Hinglish (Hinglish auto-detect, no Whisper code) | `whisper.rs:40-45` |
| Hallucination guard | Implemented | `text/hallucination.rs`, called `pipeline.rs:25` |
| Dual scoring / LM pre-check | Implemented | `scoring/dual.rs`, `scoring/lm_check.rs` (`pipeline.rs:21-23`) |
| Confidence gating | Implemented | `scoring/confidence.rs` (`pipeline.rs:21`) |
| Alignment validation / drift clamp | Implemented | `alignment/validate.rs`, `alignment/drift.rs` (`pipeline.rs:6-10`) |
| Power words | Implemented deterministic heuristic (no LLM) | `power/detect.rs:1-80` |
| LLM refinement | Stub by design (`IdentityRefiner`) | `inference/mod.rs:105-112`, `156-159` |
| Caption templates / SRT-VTT export | Not in crate (caption layers only) | `lib.rs:4-5`; `caption_layer.rs` |
| Multilingual translation | Not observed in engine; language is the transcription target | `whisper.rs:57` (`translate=false`) |

Quality gating is real code: `measure_audio_quality` / `adaptive_thresholds`
(`quality.rs:21`, `105`, `110`) and `validate_chunk` with typed `QualityInput`
(`quality_validate.rs`, called `pipeline.rs:19`). Config thresholds come from
embedded JSON assets, not code (`config.rs:1-9`, `57-80`).

---

## 5. Clipping pipeline

**What it does.** Takes a source media clip, extracts 16 kHz mono WAV with ffmpeg,
transcribes with the local caption engine, converts caption segments into
`TimedSentence`/`TimedWord`, then runs the native clipping analysis over the
whole media duration, renders the selected ranges to MP4 with ffmpeg, and persists
them as a `ClipSet` keyed by clip id (`clipping_worker.rs:1-120+`).

**Worker model** (`apps/desktop/src-tauri/src/commands/clipping.rs`):
- `octavius_clipping_start` (`clipping.rs:111`) resolves ffmpeg (`:117-118`),
  spawns a dedicated OS thread (`:173-175`) that owns extraction, transcription,
  analysis, render and persistence; the command returns a job id immediately.
- Progress is emitted on `octavius://clipping-progress`
  (`clipping_worker.rs:23`, `:78-87`).
- Cancellation: per-job atomic flag; checked between chunks and stages
  (`clipping_worker.rs:87-97`; `pipeline.rs:61-68`).
- `octavius_clipping_cancel` (`:244`), `_status` (`:252`), `_results` (`:265`),
  `_delete` (`:329`).

**Import** (`clipping_import.rs:19-…`): loads the persisted set, resolves each
selected candidate's rendered MP4, re-validates every source range against the
*current* project trim through `SourceRangeGate` (`:69-80`), refuses stale
project revisions (`:55-58`), and inserts all clips in one undo batch via
`commit_external_drop` (`:15-16`). Rejections are typed `EliminationEvidence`
records rather than silent drops (`:74-80`).

**Model requirement**: `resolve_profile` then `EngineBundle::installed`; a
missing model fails the job with `ClippingError::ModelMissing` rather than
silently downgrading (`clipping_worker.rs:40-42`, `63-64`).

---

## 6. Integration evidence (Tauri commands)

Audio (`commands/audio.rs`), 34 commands, including:
- Session lifecycle: `octavius_audio_load` (`:56`), `_session_create` (`:195`),
  `_session_play` (`:302`), `_pause` (`:332`), `_seek` (`:344`), `_playhead`
  (`:359`), `_stats` (`:398`), `_dispose` (`:654`).
- Live parameter edit: `_set_effect_param` (`:440`), `_set_clip_volume` (`:469`),
  `_set_clip_keyframes` (`:504`), `_set_clip_pan` (`:520`),
  `_set_track_effect_param` (`:538`), `_set_clip_range_effects` (`:561`).
- Taps / analysis: `_track_tap` (`:577`), `_tap` (`:594`),
  `octavius_audio_effect_curve` (`:616`), `_clip_preview` (`:630`),
  `octavius_audio_analyze` (`:1288`), waveform bytes/peaks (`:1042`, `:1116`).
- Legacy sink: `octavius_audio_play/pause/seek/set_volume/set_fade/playhead/is_active`
  (`:1316-1398`).

The module header is explicit that the device sink is behind `audio-device` and a
`NullSink` is used when the feature is off, so headless builds stay silent by
design (`audio.rs:5-15`). Mix render is offloaded from the Tauri main thread
because it would starve the presentation path (`audio.rs:32-55`).

Audio Lab (`commands/audio_lab.rs`): `octavius_audio_lab_process` (`:187`) and
`octavius_audio_lab_apply` (`:245`), single-flighted (`:30-39`) and run in
`spawn_blocking`; they decode with the same symphonia→ffmpeg chain as preview and
export (`audio_lab.rs:3-9`).

Captions (`commands/captions.rs`): `octavius_captions_probe` (`:99`), `_status`
(`:139`), `_download` (`:147`), `_cancel_download` (`:187`), `_import` (`:202`),
`_generate` (`:219`), `_cancel_generate` (`:308`). Per-job cancellation tokens;
`TempWavDir` guarantees scratch cleanup; events on
`octavius://captions-model-event` and `octavius://captions-progress`
(`captions.rs:24-60`). The adapter doc states no Python service, no port 8000,
no network at inference (`captions.rs:1-5`).

Clipping: `commands/clipping.rs` (5 commands), `clipping_import.rs` (1),
`clipping_worker.rs` (thread body), `clipping_dto.rs` (wire types).

---

## 7. Defects, stubs, risks

Observed in source (not speculation):

1. **Two resamplers in one mixer.** The whole-buffer path uses `AudioMixer::resample`
   (`lib.rs:1413-1414`), while the streaming path uses rubato `SincFixedIn`
   (`lib.rs:372-397`). Both are real, but bit-parity between the two render paths
   at non-native sample rates is not established by the "mathematically the same
   mix" claim, which is about stage order/math, not resampler identity.
2. **Decoded cache clones on hit.** `decode_audio_file` returns
   `(*entry.data).clone()` (`lib.rs:2156`) despite storing `Arc<DecodedAudioData>`;
   the cache saves I/O but still copies the full PCM on every hit.
3. **RNNoise was silently bypassed before the 2026-12-14 fix** (normalized vs
   int16 scale). The audit is documented in `rnnoise/src/lib.rs:16-20` and locked
   in by tests (`lib.rs:158-174`, `192-211`).
4. **RNNoise is only wired into the Audio Lab**, not the export rack or the
   realtime session: `rnnoise` is depended on solely by `octavius-audio-lab-core`
   (`octavius-audio-lab-core/Cargo.toml:10`; `process.rs:155-170`). The rack's
   `noise-reduction` is a different, non-neural implementation
   (`rack/builder.rs:501`).
5. **Forced alignment is declared but not linked** (`word.rs:13-14`) — the
   `ForcedAlignment` value can be serialized but nothing produces it.
6. **LLM refinement is a deliberate stub** (`IdentityRefiner`,
   `inference/mod.rs:105-112`; comment "not part of the first shippable build",
   `:156-159`).
7. **Craft-audio is a full codec suite but the desktop app only uses it for
   float32 WAV encode** (`apps/desktop/src-tauri/Cargo.toml:107-114`); export
   decoding goes through symphonia plus a shared ffmpeg fallback
   (`lib.rs:2200-2227`). Large adopted surface, narrow integration.
8. **The realtime sink is feature-gated to `NullSink` in headless builds**
   (`audio.rs:5-15`): the device path is real code but not exercised here.
9. **Power-word-detection duplicates the in-app engine in Python and needs
   `GROQ_API_KEY`** (`README.md:126`); it is not wired into Octavius Studio, so
   it is a standalone tool/reference, not a shipped dependency.

No `todo!()`, `unimplemented!()` or panic placeholders were found in the files
read; `soundcraft-dsp` and `craft-audio` deny those lints at crate level
(`lib.rs:1` in both).

---

## 8. Test evidence

Test *sources* present (none executed in this pass):

| Crate | Test sources |
|---|---|
| `soundcraft-dsp` | Unit tests in `biquad`, `meter`, `pan`, `offline`, `pitch_detect`, `spectrum`, `util`, `dynamics`, `freq_shifter`, `synth`, `sampler/tests.rs` (22 tests); integration suite `tests/it/` (transients, speed_ramp, plugins, offline_normalize, offline_meters, fuzz, auto_pan) |
| `rnnoise` | 6 unit tests: frame size, silence, model engagement, noise suppression at normalized levels, first-frame delay, full-scale bound, 1 kHz sine (`lib.rs:146-243`) |
| `octavius-captions` | `tests/integration.rs`, `tests/evidence_and_quality.rs`, `tests/model_manager.rs`, `tests/eval_real_audio.rs` (ignored by default; prints "not measured" without real audio, makes no WER claim, `eval_real_audio.rs:1-10`) |
| `octavius-clipping` | `tests/`: source_range, segment, render_ffmpeg, ranking_evidence, ranking, mmr_boundaries, elimination_reasons, duration_domains, candidate_generation |
| export `audio` | `tests/`: pitch_shift_unity, analysis_pipeline_test, track_chain_test, effect_benchmark, adopted_effects_test, rack_latency_test, standalone_filter_mode_test, rack_shelf_stability_test, rack_block_parity_test (~26 tests); inline tests in `master_limiter.rs:256-308` and `range_effects/tests.rs` |
| `octavius-audio-lab-core` | `cleanup/tests.rs` |

The absence of a real-audio accuracy number for captions is explicit in the
harness itself (`eval_real_audio.rs:9-10`) and is not a hidden claim.

---

## 9. Open questions

1. What is the measured WER/CER of the local whisper.cpp path on real speech?
   Only an ignored harness exists.
2. Are whole-buffer and streaming render paths bit-identical at non-native
   sample rates, given different resamplers? No parity test was found that sets
   a source rate ≠ target rate across both paths.
3. What is the real underrun/latency behaviour of the cpal device sink? The
   device path is feature-gated and the sync gate is described as deferred
   manual verification (`audio.rs:10-13`).
4. Which `craft-audio` codecs are actually exercised at runtime given the app
   only enables `pcm-encode`?
5. Are the RNNoise C sources unmodified upstream (BSD-3-Clause attribution
   present per `rnnoise/src/lib.rs:1-3`)? The C was not audited here.
6. How much of `power-word-detection`'s behaviour is faithfully ported to
   `octavius-captions`? `docs/caption and clipping pipeline/02_PARITY_AND_MISSING_LOGIC.md`
   claims a comparison, but it is documentation and was not verified line by line.
7. Does the clipping V10.1 branch ever affect rendered output? Source says no
   ("persisted as metadata only", `v101.rs:1-7`); a runtime check was not done.
8. Are the adopted rack suites (`guitar-suite`, `mastering`, `surround-reverb`,
   …) independent implementations or wrappers around third-party code? Only
   `rack/adopted/mod.rs` and the builder mapping were surveyed.
