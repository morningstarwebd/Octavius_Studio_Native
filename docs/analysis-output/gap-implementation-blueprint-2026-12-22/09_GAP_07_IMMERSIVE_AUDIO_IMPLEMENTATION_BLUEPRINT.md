# 09 · GAP-07 IMMERSIVE AUDIO IMPLEMENTATION BLUEPRINT

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell)
- **Role:** repo-inspection subagent producing an implementation blueprint
- **Date:** 2026-12-22
- **Method:** source-only inspection. No build, no test run, no audio device opened. Every claim is anchored to `path:line` or explicitly classified.
- **Write scope:** this document only. No application source, test, configuration or manifest was modified.
- **Classification vocabulary:** **VERIFIED** (read in source), **PARTIALLY VERIFIED**, **INFERRED**, **NOT FOUND** (searched and absent, boundary stated), **NOT TESTED**, **BLOCKED**.

---

## 0. Executive summary

The product is a **stereo mixer with multichannel format-awareness**. There is real multichannel knowledge in the media layer (`craft-audio` models 18 speaker positions, 5.1, 7.1, 7.1.4 and unordered ambisonic layouts), but every mix path collapses to stereo, and the output device path caps at two channels.

| Capability | Current reality | Evidence | Class |
|---|---|---|---|
| Mono | Supported | `downmix.rs:20-25`; export mono interleave `lib.rs:1725-1728` | VERIFIED |
| Stereo | The product format everywhere | `audio_export.rs:43-44`; `audio_session.rs:82-83` | VERIFIED |
| 5.1 / 7.1 **decode** | Source is decoded, then immediately folded to stereo | `downmix.rs:46-55`; `lib.rs:1466` | VERIFIED |
| 5.1 / 7.1 **mix bus** | Absent | `SESSION_CHANNELS = 2`; `AudioMixer` accumulates only L/R (`lib.rs:1320-1321`) | VERIFIED |
| 5.1 **track format** | Declared in the document model, not honoured | `model.rs:233-245`; only `"mono"` is read (`audio_session.rs:3681-3684`, `lib.rs:2042-2053`) | VERIFIED |
| 7.1.4 / height layouts | Parsed from WAV masks; no consumer | `craft-audio/src/layout.rs:54-73`, `199-213` | VERIFIED |
| Ambisonics | WAV subtype detected, channels unordered; no decoder/encoder/monitor | `craft-audio/src/read/wav.rs:42-49`, `84-88`; `wav.rs:8-9` | VERIFIED |
| Object audio | Absent | No object/bed model; grep `object audio`/`bed channel` = 0 in `rust/` | NOT FOUND |
| ADM BWF | Absent | No `axml`/`chna`/`adm_` anywhere in `rust/`; WAV reader handles `bext`/`iXML` only (`read/wav.rs:2`, `99-163`) | NOT FOUND |
| Binaural monitoring | Only a stereo-to-stereo rack effect, not a monitor chain | `rack/adopted/binauralizer.rs:1-5` | PARTIALLY VERIFIED |
| Spatial panning | Stereo equal-power balance only | `audio_session.rs:6166-6174`; `rack/adopted/ambisonics_panner.rs:1-6` | VERIFIED |
| Multichannel export | Absent | `export_config.rs:45-51` (Mono/Stereo only); `muxer/src/lib.rs:265` (1 or 2) | VERIFIED |
| Multichannel device output | Absent (channels > 2 get silence) | `audio_sink.rs:372`; `audio_session.rs:4470-4507` | VERIFIED |
| Downmix to stereo | Implemented (ITU-R BS.775-style for 4/5/6/8) | `downmix.rs:1-15`, `29-72` | VERIFIED |
| Upmix | Only mono→stereo replication; no multichannel upmix | `downmix.rs:20-25`; `octavius-playback/tests/export_mp4_audio_validation.rs:769` ("mono source must upmix to stereo") | VERIFIED (no general upmix) |
| Multi-channel limiter | Algorithm supports up to 16 channels; product uses 2 | `master_limiter.rs:199`; `lib.rs:1739-1744` | VERIFIED |
| Loudness meter (BS.1770) | Implemented in `soundcraft-dsp` | draft 06 §2.2 (`meter.rs:139-165`, `372-395`) | PARTIALLY VERIFIED |

**Staging principle.** Correctness and parity first: the same project must produce the same samples in preview and export before any new channel is added. Immersive features come after the bus model exists.

**Explicit non-goal.** This blueprint does **not** plan an Atmos/Dolby delivery implementation. Dolby Atmos is licensed technology with certification and standards obligations; a delivery implementation requires a licensing decision, the Dolby specification, and standards research (EBU Tech 3388 ADM, ITU-R BS.2076, BS.2088 BW64, BS.2127 ADM renderer). Until that decision exists, the plan targets open, standards-readable deliverables (multichannel WAV/BW64, ADM BWF XML only after the standards work).

---

## E1 · Existing implementation map

### E1.1 Playback session: stereo by construction

```rust
// audio_session.rs:79-85
/// Session sample rate. Identical to the export mixer's target so preview and
/// export share one timeline domain.
pub const SESSION_RATE: u32 = AUDIO_TARGET_RATE;
/// Session channel count (stereo).
pub const SESSION_CHANNELS: u16 = AUDIO_TARGET_CHANNELS;
/// DSP quantum for block production. Matches `ner_audio::rack::BLOCK`.
pub const BLOCK_FRAMES: usize = 128;
```

`AUDIO_TARGET_RATE = 48_000` and `AUDIO_TARGET_CHANNELS = 2` (`octavius-playback/src/audio_export.rs:43-44`).

Clip preparation shares the export mixer's decode path by construction:

```rust
// audio_session.rs:9-13
//! * `create()` decodes each audible clip's dry PCM ONCE (via
//!   `ner_audio::AudioMixer::prepare_dry_clip`, the same decode → resample →
//!   trim → rate → stereo pipeline `render_audio` uses) and renders each clip
//!   through its own `ner_audio` rack ONCE ...
```

The mixer output is planar L/R (`PreparedDryClip { l, r }`, `rust/export/crates/audio/src/lib.rs:2704-2711`). The session's pan stage is a stereo equal-power balance:

```rust
// audio_session.rs:6166-6173
if clip.pan_current.abs() >= 1e-6 {
    let angle = ((clip.pan_current + 1.0) * std::f64::consts::FRAC_PI_4) as f32;
    let lg = angle.cos();
    let rg = angle.sin();
    for k in 0..count {
        l[k] *= lg;
        r[k] *= rg;
    }
}
```

Only `"mono"` is honoured among track formats; `"5.1"`, `"adaptive"` and `"stereo"` all take the stereo path (`audio_session.rs:3524-3529`, `3681-3684`).

### E1.2 Device sink: channels capped at two

```rust
// audio_sink.rs:361-372
// Prefer a config that supports our target rate and >= 2 channels.
let chosen = configs
    .iter()
    .find(|c| {
        c.channels() >= AUDIO_TARGET_CHANNELS
            && c.min_sample_rate().0 <= AUDIO_TARGET_RATE
            && c.max_sample_rate().0 >= AUDIO_TARGET_RATE
    })
    .or_else(|| configs.first())
    .ok_or_else(|| anyhow::anyhow!("no supported output config"))?;

let device_channels = chosen.channels().min(AUDIO_TARGET_CHANNELS);
```

Even when the device is 5.1/7.1, the stream is opened with two channels. The device-free fill is explicit about the layout:

```rust
// audio_session.rs:4470-4473
/// Core device-free fill (and the f32 twin of the device callback): drain the
/// ring into `out`, applying master volume, and lay out for
/// `device_channels` (mono → L; stereo → L,R; >2 → L,R + silence). ...
```

```rust
// audio_session.rs:4500-4507
for c in 0..dv_ch {
    let v = match c {
        0 => l,
        1 => r,
        _ => 0.0,
    } * vol;
    out[base + c] = v;
}
```

`render_into(device_channels, frames)` (`audio_sink.rs:252-264`) makes this testable headlessly.

### E1.3 Export mixer: stereo accumulators

`AudioMixer { target_sample_rate, target_channels }` (`lib.rs:1300-1311`) accepts a channel count, but `render_audio` accumulates only two planes:

```rust
// lib.rs:1320-1321
let mut all_l: Vec<f32> = Vec::new();
let mut all_r: Vec<f32> = Vec::new();
```

Every decoded clip is deinterleaved to stereo before its rack:

```rust
// lib.rs:1465-1466
// 4. Deinterleave to planar stereo (mono → replicated).
let mut stereo = to_stereo(&rated, channels);
```

Final interleave only understands mono or stereo; for `target_channels > 2` the buffer is sized for N channels but written as a contiguous stereo stream:

```rust
// lib.rs:1720-1738
let frames = total_samples.max(all_l.len());
let channel_samples = frames * self.target_channels as usize;

let master_volume = snapshot.master_volume.clamp(0.0, 4.0);
let mut samples: Vec<f32> = vec![0.0f32; channel_samples];
if self.target_channels == 1 {
    for i in 0..all_l.len() {
        samples[i] = (all_l[i] + all_r[i]) * 0.5 * master_volume;
    }
} else {
    for i in 0..all_l.len() {
        let base = i * 2;
        if base + 1 < samples.len() {
            // Contract §16: pure summation, NO per-sample soft clip.
            samples[base] = all_l[i] * master_volume;
            samples[base + 1] = all_r[i] * master_volume;
        }
    }
}
```

The streaming path is likewise stereo/mono only (`lib.rs:2063-2078`), and its range-slice stride is 1 or 2 (`lib.rs:939-940`).

The per-clip mix is a planar stereo sum:

```rust
// lib.rs:2628-2631
/// Pure additive stereo mix into planar deinterleaved accumulators.
/// Contract §16: NO per-sample soft clip ...
fn mix_stereo(
```

### E1.4 Downmix: the only layout-aware DSP

```rust
// downmix.rs:1-11
//! Stereo downmix for decoded source audio.
//!
//! The decoder exposes only a channel *count*, so the layout is assumed to
//! follow the canonical WAV/ITU order for the counts where that order is
//! standard: FL, FR, FC, LFE, BL, BR, SL, SR. Fold gains follow ITU-R BS.775
//! (centre and surrounds at -3 dB); LFE is excluded from the stereo fold, as
//! is conventional.
//!
//! For counts without a standard assumption the first two channels stay
//! direct and every remaining channel is folded into both sides at -6 dB.
```

Counts 1, 2, 3, 4, 5, 6, 8 have explicit cases (`downmix.rs:20-72`); 7 and >8 fall into the unknown-layout case. The decoder exposes a count, not a `ChannelLayout`, at this boundary.

### E1.5 The strongest existing asset: `craft-audio` channel layouts

```rust
// layout.rs:4-7
//! ... Decoded audio is in WAV order: one channel per set bit, lowest bit first ...
//! A layout with no mask is *unordered*: the channels are not assigned to
//! speakers (Ambisonics, discrete multitrack, or a codec layout with no WAV
//! equivalent) ...
```

- `Speaker` covers 18 WAVE_FORMAT_EXTENSIBLE positions including height channels (`layout.rs:13-50`).
- Named layouts: mono, stereo, 3.0, quad, 5.0, 5.1, 5.1 side, 6.1, 7.1 (`layout.rs:162-180`).
- `default_for` maps 1-8 and 12 channels, including 7.1.4 (`layout.rs:199-213`).
- `name()` recognises 2.1, quad, 5.0/5.1, 6.1, 7.1, 7.1.4 (`layout.rs:245-261`).
- `channel_map` maps between layouts by speaker identity with surround side/back twins (`layout.rs:288-320`).

This type is the natural canonical layout for the whole product; today it lives only inside `craft-audio` (with a `serde` feature, `layout.rs:10-12`, `110-116`).

### E1.6 WAV / BWF / ambisonics parsing

```rust
// read/wav.rs:42-49
fn layout(&self) -> ChannelLayout {
    let channels = usize::from(self.channels);
    match self.mask {
        _ if self.ambisonic => ChannelLayout::unordered(crate::layout::count(channels)),
        Some(mask) => ChannelLayout::from_mask_and_channels(mask, crate::layout::count(channels)),
        None => ChannelLayout::default_for(crate::layout::count(channels)),
    }
}
```

```rust
// read/wav.rs:84-88
if tail == GUID_TAIL || tail == AMBISONIC_TAIL {
    fmt.tag = sub;
}
fmt.mask = le_u32(c, 20);
fmt.ambisonic = tail == AMBISONIC_TAIL;
```

The reader parses `bext` (EBU Tech 3285) and iXML's BEXT mirror (`read/wav.rs:2`, `99-163`). No `axml` (ADM XML) or `chna` chunk is parsed anywhere; a case-insensitive search for `axml|chna|adm_` over all `.rs` under `rust/` returned zero matches.

The writer already emits a channel mask (`write/wav.rs:13-20`, `187-203`), so multichannel WAV I/O is technically ready on the media side.

### E1.7 Track format and export configuration

```rust
// octavius-core/src/model.rs:233-245
/// TS `Track["format"]` union. Present only on audio lanes; absent = stereo.
/// Wire literals match TS and the Add Tracks dialog exactly.
pub enum AudioTrackFormat {
    #[serde(rename = "stereo")]
    Stereo,
    #[serde(rename = "mono")]
    Mono,
    #[serde(rename = "adaptive")]
    Adaptive,
    #[serde(rename = "5.1")]
    FivePointOne,
}
```

`5.1` is a first-class document value. It reaches the snapshot as a string (`audio_export.rs:75-83`, `96`) but neither mixer reads it as a layout: playback only checks `Some("mono")` (`audio_session.rs:3681-3684`), export only checks `"mono"` (`lib.rs:2042-2053`).

```rust
// export_config.rs:45-51
pub enum ChannelLayout {
    Mono,
    #[default]
    Stereo,
}
```

```rust
// runtime/src/pipeline.rs:344-358
// Sample rate and channel layout come from the canonical config when the
// new workspace submitted the job; legacy callers keep 48 kHz stereo.
let (audio_rate, audio_channels) = config
    .as_ref()
    .map(|c| {
        (
            c.audio.sample_rate,
            if c.audio.channels == ner_protocol::export_config::ChannelLayout::Mono {
                1u16
            } else {
                2u16
            },
        )
    })
    .unwrap_or((48_000, 2));
```

The muxer is the last gate and maps the same two values:

```rust
// muxer/src/lib.rs:265
audio_channels: Some(if config.audio.channels == ner_protocol::export_config::ChannelLayout::Mono { 1 } else { 2 }),
```

### E1.8 Spatial rack effects are stereo approximations

```rust
// rack/adopted/ambisonics_panner.rs:1-4
//! Filmcraft `AmbisonicsPanner` (special.rs): rotates the sound field (pan /
//! tilt / roll) of a stereo source pair placed at ±30° and re-renders to
//! stereo with constant-power panning. ...
```

```rust
// rack/adopted/binauralizer.rs:1-3
//! Filmcraft `Binauralizer` (special.rs): renders a stereo pair through a
//! head-related model — per-ear shadow low-pass (source-angle dependent) and
//! an interaural time difference (ITD) into a delayed, summed mix.
```

```rust
// rack/adopted/channel_volume.rs:1-3
//! Filmcraft `ChannelVolume` (channel.rs): per-channel volume in dB.
//! Adopted 2026-11-12. Stereo-only — the six Filmcraft params are accepted
//! (so projects round-trip), only `left` / `right` are audible.
```

These are useful stereo effects, not an immersive pipeline: no ambisonic channel format (ACN/SN3D/FuMa), no HRTF, no object position, no speaker feed.

### E1.9 Master limiter and metering

`MasterTruePeakLimiter` is channel-generic: it takes `channels` at construction (`master_limiter.rs:63`) and asserts up to 16 channels (`:199`). It is fed 2 channels today (`lib.rs:1739-1744`). The BS.1770 loudness meter lives in `soundcraft-dsp` (`meter.rs`, draft 06 §2.2).

### E1.10 Tauri audio command surface

`apps/desktop/src-tauri/src/commands/audio.rs` exposes 34 audio commands (draft 06 §6) including session lifecycle, live parameter edits, taps and analysis. The header states the sink contract:

```rust
// commands/audio.rs:5-15
// The device sink (`CpalSink`, behind the `audio-device` feature) renders the
// whole project's mixed PCM once via `ner_audio::AudioMixer` and streams it
// through cpal in real time. Device ownership + wall-clock A/V sync are the
// deferred manual verification gate (real hardware) ...
```

There is no command to select an output layout, monitor mode or deliverable.

### E1.11 What is absent, and how that was established

| Claim | Method | Result | Class |
|---|---|---|---|
| No object/bed audio model | case-insensitive grep `object audio`, `audio object`, `bed channel` over `rust/**/*.rs` | only "audio object type" in AAC codec config and CoreAudio comments | NOT FOUND |
| No ADM BWF | grep `axml`, `chna`, `adm_` over `rust/**/*.rs` | 0 matches | NOT FOUND |
| No Atmos subsystem | grep `Atmos` over `rust/**/*.rs` | 0 matches (the achievement "atmos" hit in the gap analysis is not a subsystem) | NOT FOUND |
| No multichannel upmix | grep `upmix` over `rust/**/*.rs` | 3 matches, all in one MP4 audio test asserting mono→stereo replication (`octavius-playback/tests/export_mp4_audio_validation.rs:723,769,783`); no 2.0→5.1 or 5.1→7.1 path | NOT FOUND (general upmix) |
| No multichannel product path | read `export_config.rs:45-51`, `muxer:265`, `audio_sink.rs:372` | mono/stereo only | VERIFIED |

Search boundary: first-party `.rs` under `rust/`, excluding `vendor`, `target`, `node_modules`.

---

## E2 · Change inventory

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `rust/engine/crates/craft-audio/src/layout.rs` | Canonical speaker layout, mask, mapping | EXTEND (promote to a shared dependency; add object/ambisonic metadata helpers) | Already the most complete layout model (18 speakers, 7.1.4) | `serde` feature |
| `rust/export/crates/protocol/src/export_config.rs` | Export channel layout enum | MODIFY | Mono/Stereo is the delivery bottleneck (`:45-51`) | `craft-audio` layout |
| `rust/export/crates/audio/src/downmix.rs` | Source→bus layout conversion | MODIFY | Today only stereo fold; generalise to `channel_map` | `craft-audio` |
| `rust/export/crates/audio/src/lib.rs` | Mixer accumulators, interleave, limiter | MODIFY | Replace `all_l/all_r` with a planar bus; remove stereo-only stride assumptions (`:939-940`, `:1466`, `:1720-1738`, `:2063-2078`) | `downmix.rs` |
| `rust/engine/crates/octavius-playback/src/audio_session.rs` | Playback mixer and pan | MODIFY | `SESSION_CHANNELS = 2` (`:82-83`); pan is balance (`:6166-6173`); fill drops >2 channels (`:4470-4507`) | shared bus type |
| `rust/engine/crates/octavius-playback/src/audio_sink.rs` | Device negotiation | MODIFY | `device_channels` capped at 2 (`:372`) | `audio_session` |
| `rust/export/crates/runtime/src/pipeline.rs` | Export config → mixer | MODIFY | Mono/stereo resolution (`:344-358`) | `export_config.rs` |
| `rust/export/crates/muxer/src/lib.rs` | Container channel count | MODIFY | 1 or 2 today (`:265`) | `export_config.rs` |
| `rust/engine/crates/octavius-core/src/model.rs` | Track format | EXTEND | `AudioTrackFormat` already has 5.1 (`:233-245`); add 7.1/adaptive semantics or a mask-backed variant | TS mirror |
| `rust/export/crates/audio/src/bus.rs` | Multichannel bus/object types and gain staging | CREATE | No bus abstraction exists | `craft-audio` |
| `rust/export/crates/audio/src/objects.rs` | Object audio model, panner interface | CREATE (Phase C) | No object model exists | `bus.rs` |
| `rust/engine/crates/craft-audio/src/read/wav.rs` | ADM chunk detection/parsing | EXTEND (Phase D, after standards research) | `axml`/`chna` are currently ignored | ADM spec, `craft-xml` |
| `rust/engine/crates/craft-audio/src/write/adm.rs` | ADM BWF writer | CREATE (Phase D, gated) | Nothing exists | standards research |
| `apps/desktop/src-tauri/src/commands/audio.rs` | Layout/monitor commands | EXTEND | No layout command exists | `audio_session` |
| `apps/editor-ui/src/features/editor/panels/audio-workspace/*` | Mixer/bus UI | EXTEND | No bus or monitor UI exists | command surface |
| `rust/export/crates/audio/tests/parity_playback_export.rs` | Preview/export parity fixtures | TEST ONLY | No cross-path parity test exists (draft 06 open question 2) | both mixers |

---

## E3 · Proposed contracts

All items in this section are **PROPOSED**. None exists in the repository today.

### E3.1 Canonical layout (PROPOSED)

- Adopt `craft_audio::layout::ChannelLayout` (already serialisable) as the single layout type across document, snapshot, playback, export and muxer.
- Extend the export config enum rather than inventing a second one:

```rust
// PROPOSED
pub enum ChannelLayout {
    Mono,
    Stereo,
    /// Speaker-mask backed; must round-trip through craft-audio ChannelLayout.
    Multichannel { mask: u32, channels: u16 },
}
```

- An **unordered** layout (`mask == 0`) is legal for data but not monitorable: monitoring requires an ordered layout or an explicit renderer (ambisonic decode).

### E3.2 Bus model (PROPOSED)

```rust
// PROPOSED
pub struct BusLayout {
    pub layout: craft_audio::layout::ChannelLayout, // ordered or unordered
    pub sample_rate: u32,
}

pub struct AudioBus {
    pub layout: BusLayout,
    pub planes: Vec<Vec<f32>>,   // one plane per channel, block-sized
}

pub struct AudioObject {
    pub id: String,
    pub source: ObjectSource,       // mono/stereo stem
    pub position: ObjectPosition,   // time-varying
    pub size: f32,                  // spread/width
    pub gain_db: f32,
    pub bed: bool,                  // true = channel-based bed, false = object
}

pub enum ObjectPosition {
    Cartesian { x: f32, y: f32, z: f32 }, // metres, listener at origin
    Polar { azimuth_deg: f32, elevation_deg: f32, distance_m: f32 },
}
```

### E3.3 Monitoring and delivery (PROPOSED)

```rust
// PROPOSED
pub enum MonitorMode {
    Stereo,                         // existing behaviour
    SpeakerLayout(craft_audio::layout::ChannelLayout),
    Binaural,                       // HRTF renderer required
}

pub enum Deliverable {
    Stereo,
    MultichannelWav { layout: craft_audio::layout::ChannelLayout },
    Bw64Wav { layout: craft_audio::layout::ChannelLayout },
    AdmBwf { layout: craft_audio::layout::ChannelLayout }, // gated on standards work
}
```

`MonitorMode::Binaural` is a *monitor* path, separate from the mix bus. The existing `Binauralizer` rack effect is not an HRTF renderer and must not be presented as one.

### E3.4 Parity contract (PROPOSED)

For every fixture project P and every moment t:

```
playback_mix(P, t, layout) == export_mix(P, t, layout)   within 1 LSB (f32)
```

Both paths must call the same layout conversion and the same pan function. The current duplication is acknowledged in source:

```rust
// lib.rs:2700-2703
/// ... The two paths share decode,
/// resample, trim and rate BY CONSTRUCTION (they call the same private
/// helpers); keep the duplicated trim/rate/stereo block in sync with
/// `render_audio` if that pipeline ever changes.
```

The parity contract turns that comment into an executable test.

---

## E4 · Integration path

```mermaid
flowchart TD
    A[Project document<br/>Track.format / bus settings] --> B[Snapshot<br/>ExportSnapshot tracks/clips]
    B --> C1[Playback: AudioSession<br/>48 kHz session]
    B --> C2[Export: AudioMixer<br/>render_audio_streaming]
    C1 --> D1[Per-clip decode → resample → trim → rate]
    C2 --> D2[Per-clip decode → resample → trim → rate]
    D1 --> E1[Layout convert to BUS layout<br/>PROPOSED replaces to_stereo]
    D2 --> E2[Layout convert to BUS layout<br/>PROPOSED replaces to_stereo]
    E1 --> F1[Per-clip rack → pan → fades]
    E2 --> F2[Per-clip rack → pan → fades]
    F1 --> G1[Track/Master buses<br/>PROPOSED N-channel]
    F2 --> G2[Track/Master buses<br/>PROPOSED N-channel]
    G1 --> H1[Monitor render<br/>stereo / speakers / binaural PROPOSED]
    G2 --> H2[Deliverable encode<br/>muxer channels]
    H1 --> I[cpal device<br/>layout negotiated PROPOSED]
    H2 --> J[WAV/BW64/ADM writer PROPOSED]
    D1 -. parity fixture .-> P[(parity_playback_export.rs)]
    D2 -. parity fixture .-> P
```

### E4.1 Staged architecture

**Phase A — Stereo/multichannel correctness and preview/export parity (must come first)**

1. **One parity harness.** Fixed project fixtures (mono/stereo sources, racks, automation, fades, pan) rendered by `AudioSession` and by `AudioMixer` at 48 kHz stereo; compare sample-wise with an explicit tolerance and report the first divergence with clip/time context.
2. **One layout conversion.** Replace the count-based `to_stereo` with a `ChannelLayout`-aware conversion used by both paths. The decoder's layout must be carried (craft-audio already knows it; the export boundary currently drops it to a count, `downmix.rs:3-4`).
3. **Honour track format.** `5.1` and `adaptive` must either be implemented or explicitly rejected at the UI/model boundary. Today `5.1` is accepted and silently treated as stereo (`audio_session.rs:3681-3684`).
4. **Fix the >2 target interleave.** `AudioMixer::render_audio` writes stereo pairs into an N-channel buffer (`lib.rs:1730-1735`); either constrain `target_channels ∈ {1,2}` with a typed error or write proper planar frames. Constrain first, generalise in Phase B.
5. **Fix the two-resampler divergence.** Whole-buffer uses `AudioMixer::resample` (`lib.rs:1413-1414`), streaming uses rubato `SincFixedIn` (`lib.rs:372-397`). Pick one algorithm per sample-rate pair or prove equivalence with a fixture.

**Phase B — Multichannel buses and speaker monitoring**

6. Generalise `AudioBus` to N planes with `ChannelLayout`; the 5.1/7.1 bed becomes first-class.
7. Layout conversion matrix: source layout → bus layout (downmix via `channel_map`; no implicit upmix; upmix requires an explicit policy).
8. LFE policy explicit per bus (excluded from stereo fold today, `downmix.rs:6-7`; in a 5.1 bus LFE is a real channel).
9. Master limiter runs at bus width (algorithm already supports ≤16 channels, `master_limiter.rs:199`).
10. Device negotiation: choose the largest supported layout up to the monitor layout; map bus → device by speaker identity; stereo monitor remains a downmix.
11. Muxer/encoder: encoder capability matrix per layout (which codecs/containers accept 6/8 channels); never silently write a different channel count than the buffer.

**Phase C — Objects, panning, monitoring**

12. Object bus + bed bus; object position automation on the existing keyframe system.
13. Panner interface with at least two implementations: speaker-based (VBAP-like, deterministic) and ambisonic encode (ACN/SN3D) for monitoring.
14. Ambisonic decode for monitoring (stereo/binaural/speakers), using an actual HRTF set for binaural. The adopted stereo `AmbisonicsPanner` is not reused as the object panner.
15. Monitor chain before the device sink (binaural or speaker), with a latency-compensated bypass for A/B.

**Phase D — Delivery (gated)**

16. Multichannel WAV/BW64 with channel mask (craft-audio writer already supports masks, `write/wav.rs:13-20`).
17. ADM BWF import/export only after standards research (ITU-R BS.2076/BS.2127/BS.2088, EBU Tech 3388) and a decision on the ADM renderer.
18. **Do not implement Atmos/Dolby delivery in this programme.** Requires a licensing decision, Dolby's specification and certification.

### E4.2 Why this order

Every immersive feature multiplies the cost of a parity bug: an object panner feeding a bus that disagrees with export is far harder to debug than a stereo gain difference. The existing evidence already shows the two paths are separate implementations (`audio_session.rs:496 KB` vs `rust/export/crates/audio/src/lib.rs:162 KB`), sharing helpers by construction rather than by a common core. Fix the shared facts first.

---

## E5 · Lifecycle

```mermaid
stateDiagram-v2
    [*] --> ProjectLoaded
    ProjectLoaded --> LayoutValidated: track/bus layouts checked
    LayoutValidated --> SessionCreated: AudioSession::create_at (48 kHz)
    LayoutValidated --> ExportConfigured: AudioConfig resolved
    SessionCreated --> DeviceNegotiated: cpal supported configs
    DeviceNegotiated --> Playing: play
    Playing --> Mixing: render worker blocks
    Mixing --> Monitoring: bus → monitor layout
    Monitoring --> Device: cpal callback
    Playing --> Paused: pause
    Paused --> Playing: play
    Playing --> Seeked: seek
    Seeked --> Playing: fallback PCM
    ExportConfigured --> MixingExport: render_audio_streaming
    MixingExport --> Deliverable: encode/mux
    Deliverable --> Validated: decode/ffprobe validation
    Validated --> [*]
```

| Stage | Owner | Contract |
|---|---|---|
| Layout validation | `octavius-core` / `ner-protocol` | Unknown or inconsistent mask/channel count is a typed error, never a silent unordered layout |
| Session creation | `AudioSession::create_at` | Fixed session rate 48 kHz; bus layout fixed for the session lifetime |
| Device negotiation | `audio_sink.rs` | Choose a supported config ≥ monitor layout; if impossible, downmix to the best supported layout and report it |
| Block production | render worker | 128-frame quantum, no allocation in callback (`audio_session.rs:27-39`) |
| Monitoring | monitor chain | Binaural/speaker/stereo; bypassable; never changes the delivered mix |
| Export | `AudioMixer` | Same layout conversion and pan as playback |
| Delivery | muxer/writer | Channel count in the container equals the buffer layout |
| Invalidation | parameter mailboxes | Live param changes re-render only the affected clip (`audio_session.rs:22-25`) |

Lifetime rules: bus layout is per project/session; object positions are per-frame evaluated; monitor mode is per user session and must not be persisted into the deliverable; decoded PCM is cached and cloned on hit (`lib.rs:2156`, draft 06 defect 2).

---

## E6 · Concurrency and performance (8 GB RAM baseline)

### E6.1 Memory

| Item | Current | At 5.1 | At 7.1.4 |
|---|---|---|---|
| Export streaming window (5 s @ 48k) | 240,000 × 2 × 4 B ≈ 1.9 MB (`lib.rs:180-184`) | ≈5.8 MB | ≈11.5 MB |
| Playback ring (32 blocks × 128 frames) | 4,096 frames × 2 ch × 4 B ≈ 32 KB (`audio_session.rs:97-101`) | ≈96 KB | ≈192 KB |
| Whole-buffer render | duration × 2 ch | × 3 | × 6 |

The streaming path is O(window) and stays cheap; the whole-buffer path is the memory risk and should remain a fallback only. At the 8 GB RAM baseline, a 1-hour project at 7.1.4 in the whole-buffer path is ~11.5 GB of f32 and cannot fit; the streaming path is mandatory for multichannel export. Decoded-clip cache cloning (`lib.rs:2156`) multiplies this per cache hit and should be fixed to `Arc` slices before adding channels.

### E6.2 CPU

- Layout conversion is O(channels) per frame (a matrix multiply in the general case); at 48 kHz × 12 channels it is negligible against the per-clip rack DSP.
- The rack DSP is per-channel in its internal design but the product stages are stereo (`StereoBuf`, `rack/types.rs`), so a multichannel bus must either instantiate racks per channel pair or extend `Stage` to N channels. Extending the stage trait is the larger change; instantiating per pair duplicates state (reverb tails must be shared, not duplicated). This is an unresolved decision (U-4).
- Object panning cost scales with objects × channels; a 128-object Atmos-class scene is out of scope, but a 32-object budget should be benchmarked.

### E6.3 Real-time constraints

- The device callback performs no DSP, allocation or locking (`audio_session.rs:27-39`); a monitor chain must stay on the render worker, not move into the callback.
- The cpal stream is `!Send` on Windows and owned by a dedicated thread (`audio_sink.rs:20-24`); layout renegotiation requires stream rebuild on that thread, which is a glitch point. Negotiate at session start, not during playback.
- Lock order: store ⊥ playback (never together, `state/core.rs:54-60`). Bus/layout state should live on the playback side, not in the Store lock.

---

## E7 · Failure handling

| Failure | Detection | Behaviour | Precedent |
|---|---|---|---|
| Source layout unknown (mask 0, non-ambisonic) | Layout conversion | Treat as discrete channels; fold to bus by count with an explicit warning, never assume 5.1 | `downmix.rs:61-71` already folds extras |
| Ambisonic source without a decoder | Layout conversion | Typed `AmbisonicRequiresRenderer`; do not fold unordered channels as speakers | `read/wav.rs:45` produces unordered |
| ADM chunk present in a WAV | WAV reader (Phase D) | Surface "ADM metadata ignored" warning; never silently drop | Nothing parses it today |
| Unsupported bus layout on device | Device negotiation | Downmix to the largest supported layout, report the actual monitor layout | `audio_sink.rs:372` currently forces 2 |
| Encoder cannot carry the layout | Muxer preflight | Typed error before rendering | `muxer/src/lib.rs:265` |
| Audio-only clip undecodable | Export mix | Fatal failure, named (AU-3) | `lib.rs:1328-1332`; `runtime/src/pipeline.rs:411-420` |
| Video-embedded audio undecodable | Export mix | Warning, named, export continues | same |
| Device unavailable | Sink init | NullSink (silent) today; PROPOSED: user-visible status | `commands/audio.rs:5-15`, `audio_sink.rs:294-316` |
| Device sample rate ≠ 48 kHz | Device negotiation | Currently plays at device rate with pitch/speed shift (`audio_sink.rs:381-385`); PROPOSED: resample the monitor output | VERIFIED current behaviour |
| Limiter over 16 channels | Construction | Typed refusal | `master_limiter.rs:199` debug assert only |
| Layout mismatch playback vs export | Parity harness | Test failure, blocking | New |

Rule: **no silent layout change.** Every conversion (downmix, upmix, monitor fold) must be reported with source layout → target layout in the export log and the UI.

---

## E8 · Measurable tests and acceptance

### E8.1 Parity (Phase A gate)

1. **Stereo parity:** 20 fixture projects (mono/stereo sources, 3 rack chains, automation, fades, pan ±1) rendered by playback and export; max abs error ≤ 1e-6 per sample, or a documented per-stage tolerance with the first divergence reported.
2. **Mono parity:** same fixtures with a mono track format.
3. **5.1 source, stereo bus:** both paths produce identical stereo after layout conversion (replaces the count-based `to_stereo`).
4. **Track format honoured:** a `"5.1"` track either produces a 5.1 bus or is rejected at the boundary; a test asserts it is never silently stereo.
5. **Non-native sample rate:** source 44.1 kHz → 48 kHz on both paths; the two resamplers must agree within tolerance or the test documents the chosen single algorithm.
6. **Resampler identity:** whole-buffer and streaming export paths compared at 44.1→48 and 96→48.

### E8.2 Layout correctness (Phase A/B)

7. `channel_map` round-trip: 5.1 (0x3F) → stereo folds C and surrounds at −3 dB, LFE excluded (mirrors `downmix.rs:96-114`).
8. 5.1-side (0x60F) maps to the same stereo fold as 5.1 back (surround twins, `layout.rs:288-298`).
9. 7.1.4 (0x2D63F) preserves speaker order L R C LFE Lb Rb Ls Rs Tfl Tfc Tfr Tbl Tbc Tbr.
10. Unknown mask with N channels is never treated as 5.1.
11. No implicit upmix: stereo source on a 5.1 bus fills FL/FR and leaves others silent, with a reported policy.

### E8.3 Device and monitor (Phase B/C)

12. `render_into(device_channels = 6)` places L/R in channels 0/1 and silence elsewhere **today** (regression anchor), and after Phase B places bus channels by speaker identity.
13. Monitor stereo downmix from a 5.1 bus matches the E8.2 fold.
14. Binaural monitor output is stereo, latency-compensated, and bypass produces bit-identical stereo.

### E8.4 Export/delivery (Phase B/D)

15. 5.1 WAV export has `channels = 6`, a correct WAVE_FORMAT_EXTENSIBLE mask, and decodes back to the same 6 channels in the same order (craft-audio writer already supports the mask, `write/wav.rs:13-20`).
16. Muxer container channel count equals the buffer layout for every supported codec/container pair; unsupported pairs fail before rendering.
17. 7.1 WAV round-trip through craft-audio preserves the mask.
18. A BW64/ADM fixture (once Phase D exists) parses `chna`/`axml` and reports objects and beds; a negative fixture with a malformed `axml` is refused by name.

### E8.5 Resource and real-time

19. Streaming 7.1.4 export of a 10-minute fixture stays under a documented peak RSS (target: window-bound, < 100 MB over baseline), measured on the 8 GB machine.
20. Device callback performs no allocation (existing structural contract; a multichannel monitor chain must not break it).
21. Object count 32 at 7.1.4 renders faster than real time on the reference machine (target; not measured in this blueprint).

### E8.6 Acceptance gate

- Phase A: tests 1-6 pass; no stereo regression in existing audio tests.
- Phase B: tests 7-12, 15-17 pass.
- Phase C: tests 13-14 pass and binaural is clearly labelled as an HRTF approximation until a measured HRTF set exists.
- Phase D: gated on a written standards/licensing decision; no Atmos claim may appear in product copy before that decision.

---

## Unresolved decisions

| # | Decision | Options | Evidence | Recommendation |
|---|---|---|---|---|
| U-1 | What is the product's target bus topology | stereo only; fixed 7.1.4 bed; bed + objects | `5.1` already in the model (`model.rs:233-245`); no bus exists | Bed + objects, with 5.1/7.1 beds first |
| U-2 | Where the layout lives | `Track.format` string; export config enum; both; new project field | Three separate enums today (`model.rs:236`, `export_config.rs:47`, `craft-audio/layout.rs:112`) | Adopt craft-audio `ChannelLayout` everywhere; keep the string as a UI alias |
| U-3 | Whether the playback and export mixers are unified into one core | share helpers (today); one core, two drivers; keep separate | They are separate implementations (`audio_session.rs` vs export `lib.rs`) sharing helpers by construction (`lib.rs:2700-2703`) | One core with two drivers, after parity fixtures exist |
| U-4 | Multichannel rack strategy | extend `Stage` to N channels; instantiate per pair; per-channel with shared reverb state | `StereoBuf` is the stage contract (`rack/types.rs`) | Extend to N-channel buffers with shared state |
| U-5 | Ambisonic order/format | first order ACN/SN3D; higher order; FuMa import | Only WAV subtype detection exists (`read/wav.rs:84-88`) | ACN/SN3D first order for monitoring; FuMa only on import |
| U-6 | Binaural HRTF source | built-in set; measured set; licensed set | Existing binauralizer is a shadow+ITD approximation (`binauralizer.rs:1-3`) | A permissively licensed HRTF set, measured and documented |
| U-7 | Whether ADM is in scope at all | no; import only; import+export | No ADM code exists | Import first, after standards research; export later |
| U-8 | Dolby/Atmos | never; licensing later | No licensed technology in the repo | **Out of scope** until a licensing decision exists |
| U-9 | Monitor layout persistence | project; per-user session; device-derived | Nothing exists | Per-user session, never in the deliverable |
| U-10 | Whether the 5.1 track format means "bus width" or "source grouping" | bus width; grouping only | `model.rs:233` says "audio lane format" | Bus width, but confirm with the TS product owner |

## Open evidence gaps

1. The cpal device path is feature-gated and was never opened here; real underrun/latency behaviour is NOT TESTED (`commands/audio.rs:10-13`).
2. The exact channel handling of every `craft-audio` codec was not audited; the layout model was read, the codec matrix was not. Class: PARTIALLY VERIFIED.
3. Encoder/container support for 6/8-channel audio in the FFmpeg-backed muxer was not verified; it is a Phase B preflight item. Class: NOT TESTED.
4. Whether the `surround-reverb` adopted effect is a true multichannel structure or a stereo effect with surround parameters was only partially read (`rack/adopted/surround_reverb.rs:1-6`); it is classified PARTIALLY VERIFIED.
5. No fixture exists for ambisonic WAV beyond the parser's unit tests; decoding behaviour is unproven. Class: NOT TESTED.
