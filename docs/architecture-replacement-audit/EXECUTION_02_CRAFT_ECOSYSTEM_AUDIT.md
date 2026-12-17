# EXECUTION ORDER 02 — CRAFT ECOSYSTEM PROVENANCE, DEPENDENCY AND INTEGRATION AUDIT

**Status:** READ-ONLY investigation. No source, manifest, lockfile, test, build script or packaging file was modified. No dependency was upgraded, no component renamed, no file deleted, and **no commit was created**. This report itself is uncommitted.
**Branch / HEAD:** `rename/catalogue-rebrand` at `6e531fa13` (EO01 commits `0ce17d349`, `c35357604`, `6e531fa13` remain untouched; EO01 is not reopened).
**Gravitas policy record:** `planning: deep`, `context_depth: dependency`, `verification_depth: impact` (static + metadata evidence only; no implementation), `delegation: none`, reason codes `multiple-files`, `shared-module`, `read-only-investigation`.
**Evidence tags:** `[SRC]` source/manifest read directly; `[CMD]` command output observed in this session; `[UNV]` not verified / requires a future implementation batch.

---

## 0. What changed / what did not

**What changed:** one new untracked report file (`docs/architecture-replacement-audit/EXECUTION_02_CRAFT_ECOSYSTEM_AUDIT.md`).
**What did not change:** no tracked file; `git status --short` before writing showed only the two pre-existing untracked paths `docs/quality-audit/` and `packaging/output.msi`, and the same three commits at HEAD as after EO01 closure. `[CMD]`

**Why:** the corrected EO02 explicitly separates provenance/integration mapping from removal. Components are not to be deleted, renamed or replaced because of their origin; only proven unnecessary complexity is identified, with parity requirements recorded before any future approval.

---

## 1. Provenance map — which component came from where

| Component (exact path) | Upstream / provenance evidence | Licence / notice in tree | Runtime status |
|---|---|---|---|
| `rust/engine/crates/craft-audio` | `NOTICE:1-3`: "craft-libs", Copyright (c) 2026 ArtCraft Team and the craft-libs contributors; triple-licence choice MIT OR Apache-2.0 `[SRC]` | `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE` (796 lines, sha256 prefix `84e489e212115c88`) `[SRC]` | Active: WAV float32 encode/decode + `AudioBuffer` (see §2) |
| `rust/engine/crates/craft-media` | Same `craft-libs` notice, identical 796-line `NOTICE` (same hash as above) `[SRC]` | `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE` | Active only transitively through `craft-audio`; its demux/mux capabilities are not called by product code `[SRC][CMD]` |
| `rust/engine/crates/craft-xml` | Same `craft-libs` notice, identical `NOTICE` `[SRC]` | `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE` | Active only transitively through `craft-audio` `decode-native` (WAV iXML/BWF fallback at `src/read/wav.rs:124-150`) `[SRC]` |
| `rust/engine/crates/soundcraft-dsp` | `NOTICE:1-8`: "SoundCraft", ArtCraft Team; trademark notice for ArtCraft brand `[SRC]` | `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE` (353 lines). `NOTICE` references an `ATTRIBUTION.md` **not present in the crate directory** `[SRC]` | Active: Audio Lab plugin chain + meters via `octavius-audio-lab-core` `[CMD]` |
| `rust/engine/crates/rnnoise` | `COPYING`: Jean-Marc Valin / Amazon / Mozilla / Xiph.Org / Mark Borgerding; BSD-style redistribution terms `[SRC]` | `COPYING` | Active: Audio Lab cleanup (`cleanup/nr.rs`) `[SRC]` |
| `rust/vendor/cpal` | Pinned fork from `derekmwright/cpal`, revision recorded in EO01 notices; Apache-2.0 `[SRC]` | `LICENSE`; 89 files hash-pinned by EO01 CI gate | Active: `octavius-playback` `audio-device`; EO01 accepted, not reopened |
| `rust/engine/vendor/transit/` (4 retained records) | Transit 0.7.2 snapshot, upstream SoundCraft; EO01 retained attribution only `[SRC]` | `TRANSIT-ATTRIBUTION.md`, `TRANSIT-NOTICE.md`, `TRANSIT-LICENSE-MIT`, `TRANSIT-LICENSE-APACHE`; hash-pinned by editor test + CI gate | No code; attribution obligation only; not reopened |
| `rust/export/crates/color` (`ner-color`) | `ADOPTION.md:1-15`: direct port of FilmCraft `crates/color`, donor commit in `filmcraft-main/`; "no bridge, wrapper, subprocess" `[SRC]` | `NOTICE` (FilmCraft/ArtCraft, MIT OR Apache-2.0), `LICENSE-MIT`, `LICENSE-APACHE`, `ADOPTION.md` | Active: renderer Lumetri/grading, evaluation canonicalisation, GPU helpers `[SRC]` |
| `rust/export/crates/renderer/src/vendor/` | `VENDOR.md:1-58`: 25 modules copied from FilmCraft `render/`, `vfx/`, `geom/`, `transitions/`; per-file donor paths and line ranges; no Cargo/`use` dependency on `filmcraft-main` `[SRC]` | `VENDOR.md` hash-pinned by `third-party-attribution-preservation.test.ts`; donor licences MIT OR Apache-2.0 | Active: 25 declared modules dispatched from `src/effects/*`, `src/timeline/effects.rs`, `src/transitions.rs` `[SRC]` |
| `rust/export/crates/audio/src/rack/adopted/` | `adopted/mod.rs:1-22`: 11 audio effects ported from FilmCraft `crates/audio-dsp`, 2026-11-12 batch; FilmCraft DSP math preserved, host trait translated `[SRC]` | Covered by FilmCraft donor notice set (see §9) | Active: `rack/builder.rs:562-572` constructs all 11 effect ids `[SRC]` |
| `rust/export/crates/evaluation/src/types/time_interpolation.rs`, `…/params.rs`, `octavius-core/src/transitions.rs`, `lumetri.rs` | Code comments cite FilmCraft donor files/lines (e.g. `time_interpolation.rs:3-7`, `params.rs:480-481`) `[SRC]` | Same FilmCraft notice set | Active: evaluation/registry/canonicalisation `[SRC]` |
| `filmcraft-main/` (ignored) | Donor reference folder; `.gitignore:210`. In this checkout it contains **only 14 ignored H.264 oracle fixtures** under `crates/h264enc/target/...`; no Cargo manifests and no tracked files `[CMD]` | Required by attribution test: `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `ATTRIBUTION.md` — **all four are missing** `[CMD]` | Not a build dependency: no `path` dependency, no `use filmcraft_*`, no `include!` from donor folder in Rust/Cargo sources `[CMD]` |
| Empty `rust/export/crates/{h264enc,h264-backend,bitstream}/` | Placeholder directories with empty `src/` (and `tests/` for h264enc); no `Cargo.toml`, not workspace members `[CMD]` | None | No code; investigate only, no action in EO02 |

**Important provenance conflict:** `docs/20_SUBSYSTEM_SPECS/integration/ADOPTION_MATRIX.md:75-81` states "None of this is FilmCraft-adopted" for `ner-audio` DSP, but `rust/export/crates/audio/src/rack/adopted/mod.rs:1-16` explicitly says those modules are ports from FilmCraft `audio-dsp`. The code-level header is authoritative for this audit. No documentation was edited. `[SRC]`

---

## 2. Actual dependency usage — direct vs transitive

### 2.1 Craft crates

`[CMD] cargo tree --locked … -i <crate> -e normal,build,dev --prefix none`:

- engine `craft-audio` ← only `octavius-audio-lab-core`.
- engine/shell `craft-media` ← only `craft-audio` (then `octavius-audio-lab-core`); no product caller.
- engine/shell `craft-xml` ← only `craft-audio` (then `octavius-audio-lab-core`); no product caller.
- shell `craft-audio` ← `octavius-audio-lab-core` **and** `octavius-tauri-shell` directly.

Product call sites, exhaustively (Rust sources outside the three crates):

| File:line | Call | Purpose |
|---|---|---|
| `apps/desktop/src-tauri/Cargo.toml:108-111` | `craft-audio = { path = ..., features = ["encode"] }` | Direct shell dependency; comment says WAV float32 encode only |
| `apps/desktop/src-tauri/src/commands/audio_lab.rs:22` | `use octavius_audio_lab_core::AudioBuffer;` | Buffer type (re-export of `craft_audio::AudioBuffer`) |
| `…/audio_lab.rs:89-129` | `ner_audio::AudioMixer::decode_audio_file` → planar `AudioBuffer` | Source decode is **ner-audio**, not craft-audio |
| `…/audio_lab.rs:131-138` | `craft_audio::encode(buf, EncodeOptions::new(Wav).with_bit_depth(Float32))` | Writes preview and cleaned WAV bytes |
| `…/audio_lab.rs:142-146` | `craft_audio::decode(bytes, Some("wav"))` | Re-decodes the encoded WAV to measure exported true peak, with fallback |
| `…/audio_lab.rs:205-206, 331` | Call sites of the above | `octavius_audio_lab_process` (cache WAV) and `octavius_audio_lab_apply` (staged asset WAV) |
| `rust/engine/crates/octavius-audio-lab-core/Cargo.toml:13` | `craft-audio` with `features = ["decode", "encode", "peaks", "serde"]` | Enables the shell's decode path by feature unification |
| `…/src/lib.rs:13`, `process.rs:7`, `process/stages.rs:4`, `cleanup/{nr.rs:3,restore.rs:3,tests.rs:3}` | `use craft_audio::AudioBuffer` / `pub use craft_audio::AudioBuffer` | **Only** `AudioBuffer` is used by this crate; no encode/decode/peaks/serde API call was found `[SRC]` |

No direct product reference to `craft_media::*`, `craft_xml::*`, `craft-audio` codecs (AAC/MP3/FLAC/Opus/Vorbis/AC-3/ALAC/VMD), `wav_float_header`, `repair_wav`, `FileEncoder`, or `craft_audio::peaks` was found. `[SRC][CMD]`

Feature unification in the shell build `[CMD] cargo tree … -i craft-audio -e features`: despite the shell declaring only `encode`, the final feature set includes `decode`, `decode-native`, `symphonia`, all native codecs (`aac-*`, `mp3-*`, `flac-*`, `opus-*`, `vorbis-*`, `ac3-*`, `eac3-*`, `alac-*`), `craft-media/{isobmff,matroska,ogg,bitstream}`, `craft-xml` via `decode-native`, plus `peaks` and `serde` from `octavius-audio-lab-core`. This is real compiled complexity, not merely a lockfile entry.

### 2.2 Adopted but retained functionality

- `soundcraft-dsp` and `rnnoise` have exactly one reverse dependency each: `octavius-audio-lab-core` `[CMD]`. Both are active processing capabilities, not naming artefacts.
- `ner-color` reverse dependencies include `ner-evaluation`, `ner-gpu`, `ner-renderer`, `ner-runtime`, `ner-preflight`, `ner-render-graph`, `integration-tests` `[CMD]`; calls at `renderer/src/lumetri.rs:116,308-312,385-387,428-433,502` and `evaluation/src/effect_eval/bridges.rs:163,183`.
- `renderer` vendor modules are actively dispatched: `src/effects/distort.rs`, `effects/color.rs`, `effects/blur.rs`, `timeline/effects.rs:642-999`, `transitions.rs:868-932` (and `vendor/transitions/*` internal dispatch). `[SRC]`
- `ner-audio` `rack/adopted` modules are actively instantiated at `rack/builder.rs:562-572`. `[SRC]`

---

## 3. Existing WAV implementation — capability contract

Source: `craft-audio/src/write/{mod.rs,wav.rs,pcm.rs}`, `read/{mod.rs,wav.rs}`, `pcm.rs`, `lib.rs`. `[SRC]`

| Capability | Current implementation | Used by Octavius? |
|---|---|---|
| PCM formats | Writer: `BitDepth::{Int16,Int24,Int32,Float32}` (`write/pcm.rs:63-69`). Reader: `WAVE_FORMAT_PCM` 1–32 bits → Int8/16/24/32; `WAVE_FORMAT_IEEE_FLOAT` 32/64 → Float32/Float64; `WAVE_FORMAT_EXTENSIBLE` with cbSize/valid-bits/channel-mask validation (`read/wav.rs:53-97,280-299`) | **Only Float32** write; read only the WAV bytes Octavius just wrote (see below) |
| Sample rates | Any non-zero `u32` accepted; `sample_rate × block_align` overflow rejected (`write/wav.rs:194-196`); zero rate rejected on read (`read/wav.rs:383-385`) | 48 kHz from `AudioMixer::new(48_000, 2)` in `audio_lab.rs:94`; no other rate used |
| Channels | 1..=u16::MAX; WAV extensible header when `channels > 2`, bits > 16, or explicit mask (`write/wav.rs:184-206`) | Planar channels from ner-audio decode; mono and stereo paths reachable; no explicit layout/mask |
| Bit depth / endianness | Integer depths quantised with optional TPDF dither; float path writes `sample.to_le_bytes()` after `sanitize_float` (NaN→0, ±inf→±1) (`write/pcm.rs:75-116`); all RIFF fields little-endian | Float32, no dither (`EncodeOptions::new` defaults `dither=false`, `bwf=None`, `layout=None`, `force_rf64=false`; `lib.rs:821-826`) |
| Metadata | Optional 602-byte BWF `bext`, optional `dwChannelMask`, `fact` chunk for float, `ds64` RF64 repair; reader parses `bext`, iXML BEXT fallback, `LIST/INFO`, `cue`, `smpl`, `PEAK`, `JUNK` (`read/wav.rs:99-150,262,303-392`) | **None** written or consumed by Audio Lab; encoded bytes are decoded only for true-peak measurement |
| Streaming vs whole-buffer | `encode()` is whole-buffer to `Vec<u8>` with `try_reserve_exact` and a 4,096-frame scratch (`write/wav.rs:152-171`, `write/pcm.rs:86-103`); `FileEncoder`/`Writer` support block streaming; `decode()` is whole-buffer, `Decoder` supports blocks (`read/mod.rs:405-465`) | Whole-buffer only; Audio Lab holds full-buffer copies and serialises renders (`audio_lab.rs:30-32`) |
| Error handling | Typed `AudioError::{Malformed, Unsupported, TooLarge, Encode, Io}`; overflow and allocation failures are errors, not panics (`write/wav.rs:165-168`, `read/mod.rs:426-453`) | Errors mapped to strings (`audio_lab.rs:137`); decode failure falls back to in-memory true peak (`audio_lab.rs:142-146`) |
| Memory / limits | `DEFAULT_MAX_SAMPLES = 2^30` samples (`pcm.rs:7`, `read/mod.rs:34`); `decode_with` rejects declared and decoded excess and uses `try_reserve`; writer reserves exact whole-file size up front | Audio Lab caps a clip at **1,800 s** (`audio_lab.rs:112-117`). At 48 kHz stereo float32 this is ≈ 691 MB, below the 4 GiB RIFF/RF64 boundary, so RF64 is not exercised |

**Relevant existing tests:** `craft-audio/src/read/wav.rs:414-415` (chunk-walk test), `src/pcm_export.rs` two WAV tests, `src/essence_pcm.rs:125,143`, plus doctests in `write/mod.rs:43-52` and `read/mod.rs:413-424`. There is no dedicated test file for `craft_audio::encode(BitDepth::Float32)` round-trips, and no shell-side Audio Lab WAV test was found (`apps/editor-ui/tests/native-audio-lab-contract.test.ts` tests only the IPC shape). `[CMD][SRC]`

---

## 4. AudioBuffer ownership

`craft-audio/src/buffer.rs:7-13` defines a plain planar structure:

```rust
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioBuffer { pub sample_rate: u32, pub channels: Vec<Vec<f32>> }
```

Helpers at `buffer.rs:15-71`: `new`, `frames` (shortest channel), `num_channels`, `duration_secs`, `interleaved`, `from_interleaved`, `peak`. `[SRC]`

Product usage outside the defining crate needs only the two public fields (`sample_rate`, `channels`); no helper method call was found in `octavius-audio-lab-core` or the shell. `[CMD]` The shell converts ner-audio's interleaved `DecodedAudioData { sample_rate, channels: u16, samples: Vec<f32> }` (`rust/export/crates/audio/src/lib.rs:2801-2804`) into planar form manually at `audio_lab.rs:118-128`. `[SRC]`

Candidate assessment:

1. **Existing Octavius-native buffer:** `ner_audio::DecodedAudioData` is interleaved and decode-specific; adopting it would force a shape change across all Audio Lab stages and would still require conversion from the existing decode path. No benefit demonstrated. `[SRC]`
2. **Minimal local struct:** a two-field struct in `octavius-audio-lab-core` is sufficient for every observed call site. It would remove the `AudioBuffer` re-export edge and make the type locally owned, but it is a real API change to a provenanced crate boundary and needs a parity batch. `[SRC][UNV]`
3. **Keep the alias:** currently correct and zero-risk; `AudioBuffer` is not a large abstraction and carries no hidden state. `[SRC]`

**Decision for EO02:** keep the type as-is; do not introduce a new abstraction. Record option 2 as a conditional CONSOLIDATE candidate only if a later batch also delivers the WAV replacement and byte-level parity tests. `[REC]`

---

## 5. True scope if a narrow WAV replacement is ever approved

This section is an **estimate for planning**, not an authorization and not a performed deletion.

**Conditional direct removals:** the three workspace members `crates/craft-media`, `crates/craft-xml`, `crates/craft-audio` (`rust/engine/Cargo.toml:16-18`), the shell dependency line `Cargo.toml:111`, the lab-core dependency line `…/Cargo.toml:13`, and the two product call sites in `audio_lab.rs:132-145`. Accounting only: craft-audio 171 files / 60,183 Rust lines; craft-media 94 / 35,444; craft-xml 10 / 3,116 `[CMD]` — line counts are **not** a removal justification.

**Conditional transitive removals:** `symphonia 0.6.1` is reachable in the engine/shell **only** through craft-audio `[CMD]`; `quick-xml 0.41` only through craft-xml `[CMD]`; craft-audio's `decode-native` feature set (and its craft-media `isobmff/matroska/ogg` and craft-xml edges) would disappear. `ner-audio` keeps `symphonia 0.5.5` — it is a separate version and remains active. `thiserror`, `serde`, `log` and `rayon` are used elsewhere and are not automatically removable. `[CMD]`

**Functionality that must be preserved:** float32 WAV byte layout (RIFF/WAVE, `WAVE_FORMAT_IEEE_FLOAT`/extensible behaviour, little-endian samples, NaN/infinity sanitisation, exact frame/sample counts), planar AudioBuffer semantics, `truePeakDbExported` behaviour, Audio Lab process/apply IPC shape, staged asset registration, and all adopted DSP/effect/transition algorithms. `[SRC]`

**Must not be touched:** RNNoise, cpal fork, GStreamer/FFmpeg decode and encode paths, `AudioSession`/`AudioMixer`, `ner-audio`, renderer vendor kernels, `ner-color`, audio-device smoke, EO01 CI gate and retained attribution records, user project files/media. `[REC]`

**Alternative with less churn:** narrow craft-audio's feature set to the actual subset (`pcm-encode` + a WAV-only decode path) instead of replacing the crate. That requires upstream-style feature work in craft-audio and new parity tests; it preserves the provenanced implementation and avoids a new abstraction. `[UNV]`

---

## 6. Decision register for EO02

No component is classified REMOVE in this report. The corrected rules require proven redundancy and parity evidence first; the audit found product use or legitimate capability in every adopted component inspected.

| ID | Component | Decision | Evidence / proposed next step (not executed) |
|---|---|---|---|
| D-01 | `craft-audio` WAV float32 subset | **RETAIN + INVESTIGATE (conditional REPLACE)** | Active at `audio_lab.rs:131-145`; all codecs enabled by feature unification. A narrow local WAV codec or feature-narrowing is justified only by parity tests and a proven reduction (removes symphonia 0.6.1 / quick-xml / unused codecs). Do not replace with a large media framework. |
| D-02 | `craft-media` | **RETAIN + INVESTIGATE** | No product caller; transitive support for craft-audio codecs. Consolidation belongs with the later media-foundation work, not with naming cleanup. |
| D-03 | `craft-xml` | **RETAIN + INVESTIGATE** | Only used by `read/wav.rs:124-150` under `decode-native`; supports BWF/iXML metadata fallback. Keep while craft-audio decode is retained. |
| D-04 | `soundcraft-dsp` | **RETAIN** | Active Audio Lab plugin chain/meters; useful adopted functionality regardless of upstream name. |
| D-05 | `rnnoise` | **RETAIN** | Active noise cleanup; third-party notice must remain. |
| D-06 | `octavius-audio-lab-core` | **RETAIN + CONSOLIDATE candidate** | Real Octavius-owned processing chain; only the `AudioBuffer` re-export is a thin wrapper. Local struct only with D-01 parity evidence. |
| D-07 | `ner-audio/src/rack/adopted/*` | **RETAIN** | 11 FilmCraft DSP ports actively built by `rack/builder.rs:562-572`; preserve algorithms. |
| D-08 | `ner-renderer/src/vendor/*` | **RETAIN** | 25 FilmCraft modules actively dispatched; donor line ranges recorded in `VENDOR.md`. |
| D-09 | `ner-color` | **RETAIN** | Direct FilmCraft port used by renderer/evaluation/GPU; no wrapper to remove. |
| D-10 | `evaluation` FilmCraft-derived helpers / registries | **RETAIN + INVESTIGATE** | Active; investigate registry consolidation separately (ownership contract required before replacement). |
| D-11 | `filmcraft-main/` ignored donor fixtures | **INVESTIGATE** | Not a build dependency; four attribution/licence files required by the editor test are missing. Restore notices from the pinned upstream source; do not delete fixtures until provenance is recorded. |
| D-12 | Empty `h264enc`, `h264-backend`, `bitstream` directories | **INVESTIGATE** | Empty `src/`; no manifest/workspace member. No tracked deletion candidate exists. |
| D-13 | Upstream-specific internal names | **INVESTIGATE (separate task)** | See §7; renaming must not touch attribution files or their pinned hashes. |
| D-14 | Licence/notice records | **RETAIN + INVESTIGATE gaps** | See §9; no attribution may be removed. |

---

## 7. Naming candidates — separate from removal

Only a list; no rename was performed. Each candidate is an internal identifier or path carrying an upstream repository identity:

| Candidate | Evidence | Constraint |
|---|---|---|
| Crate names `craft-audio`, `craft-media`, `craft-xml`, `soundcraft-dsp` | `Cargo.toml` `name` fields; workspace members at `rust/engine/Cargo.toml:16-18` | Renaming changes manifests, lockfiles and all `use` paths; a future task, not EO02 |
| `rust/export/crates/renderer/src/vendor/` and symbols `vendor::adopted`, `donor_*`, `fi-*` panel ids | `vendor/mod.rs:1-25`, `transitions.rs:868-932`, TS panel contract | `vendor/VENDOR.md` and two `.attribution` fixtures are hash-pinned by `third-party-attribution-preservation.test.ts:28-30` |
| `rust/export/crates/audio/src/rack/adopted/` | `adopted/mod.rs:1-22`, `rack/builder.rs:562-572` | Donor provenance comments are the attribution trail for ported DSP; keep or migrate them intact |
| `filmcraft-main/` folder and `filmcraft_*` comments | `.gitignore:210`; per-file donor comments in vendor modules | Folder name is external provenance; do not remove attribution references |
| `docs/20_SUBSYSTEM_SPECS/audio/THIRD-PARTY-NOTICES.md` title/scope | File is Transit-centric and pinned by the editor test at line 31 | Any rename/rewrite must preserve required text and update the gated baseline deliberately |

---

## 8. Replacement parity tests — define before implementation

Thresholds below are taken from existing behaviour, not invented. `[SRC]`

1. **WAV decode:** feed `craft_audio::encode(Float32)` bytes into the replacement decoder; assert the same sample rate, channel count, frame count and **bit-identical f32 samples** (current float path writes raw `to_le_bytes()` after sanitisation). Include mono and stereo; extend to Int16/Int24/Int32/Float64 only if the replacement claims those capabilities.
2. **WAV encode:** compare output bytes with the current encoder for the exact Audio Lab option set (`Wav`, `Float32`, `dither=false`, `bwf=None`, `layout=None`, `force_rf64=false`): RIFF/WAVE tags, fmt tag (IEEE float / extensible as currently chosen), byte rate, block align, bits, `fact` chunk, data length, and little-endian sample bytes. Assert NaN→0 and ±inf→±1 behaviour from `write/pcm.rs:106-116`.
3. **Round-trip:** buffer → encode → decode → buffer equals original for 48 kHz mono and stereo, including non-full-scale values (documented `BitDepth::Float32` behaviour "preserve finite samples, including values above full scale", `lib.rs:772-773`).
4. **Invalid / truncated input:** reproduce current typed-error behaviour for bad RIFF/WAVE tags, missing `fmt`/`data`, zero channels/rate, short `fmt`, invalid `WAVE_FORMAT_EXTENSIBLE` sizes and declared data larger than the file (`read/wav.rs:303-392`); assert an error, not a panic or silent skip.
5. **Large file:** current writer switches to RF64 above 4 GiB and `decode_with` rejects more than `2^30` samples by default. Audio Lab's 1,800 s × 48 kHz × 2 × 4-byte cap (≈691 MB) stays below that boundary; a replacement must at minimum preserve the cap and either implement RF64 or explicitly document and test that the cap cannot be exceeded. Do not assert a new threshold without an approved contract.
6. **Audio Lab end-to-end:** run `octavius_audio_lab_process` and `octavius_audio_lab_apply` on the same trimmed clip/settings; compare cache WAV bytes, staged asset bytes, `lufsAfter`, `peakDbAfter`, `truePeakDbAfter`, `truePeakDbExported`, peaks/spectrogram/spectrum shapes and IPC field presence against `native-audio-lab-contract.test.ts:43-69`.
7. **Existing audio-device/playback regressions:** no craft change may alter the EO01 audio-device WASAPI smoke (`default_host=Wasapi`, Realtek 48 kHz stereo F32, stream start/drop) or the 253-case playback suite (244 pass / 8 pre-existing failures / 1 ignored). These are regression gates, not new acceptance thresholds.
8. **Attribution preservation:** run `third-party-attribution-preservation.test.ts` plus the EO01 vendored-deps gate; both must remain unchanged in behaviour. `[UNV]` — implementing these tests is outside this read-only order.

---

## 9. Licence and attribution obligations — preserve, do not delete

| Obligation | Current state / gap | Required action in a later approved task |
|---|---|---|
| craft-libs MIT OR Apache-2.0 (`craft-audio`, `craft-media`, `craft-xml`) | Three `LICENSE-MIT`, three `LICENSE-APACHE`, three byte-identical 796-line `NOTICE` files present `[SRC]` | Keep all three copies; do not deduplicate away a crate's notice |
| craft `NOTICE` third-party material | Mentions `process-wrap` (Apache-2.0 OR MIT) and optional `acadrust` MPL-2.0 with `licenses/dwg/`; no `licenses/dwg/` directory exists in `craft-audio` `[SRC]` | Verify whether the optional DWG bridge source is absent from this checkout; if absent, keep the notice text and record the gap, do not delete the MPL mention |
| SoundCraft MIT OR Apache-2.0 | `NOTICE` references `ATTRIBUTION.md`, absent from `soundcraft-dsp/` `[SRC]` | Locate or restore the per-file attribution before any rename |
| FilmCraft MIT OR Apache-2.0 | `ner-color/{NOTICE,LICENSE-*,ADOPTION.md}`, `renderer/src/vendor/VENDOR.md`, two `.attribution` fixtures present and hash-pinned `[SRC]` | Keep paths and bytes; any rename requires deliberate baseline regeneration with reviewed diff |
| FilmCraft root notices | `filmcraft-main/{LICENSE-MIT,LICENSE-APACHE,NOTICE,ATTRIBUTION.md}` required by editor test but **missing**; targeted test fails with `missing attribution file: filmcraft-main/ATTRIBUTION.md` (exit 1) `[CMD]` | Restore the pinned upstream notice files; this is a compliance gap, not a reason to delete the fixtures |
| cpal / Transit | EO01 retained 89-file fork + four attribution/licence records; hash-pinned by `scripts/ci/vendored-deps-gate.mjs` `[SRC][CMD]` | No action; EO01 closed |
| `docs/20_SUBSYSTEM_SPECS/audio/THIRD-PARTY-NOTICES.md` | Pinned by editor test; describes the removed Transit tree and old cpal path `[SRC]` | Update only with a reviewed baseline change; preserve required text |

**Hard rule for any future task:** renaming internal identifiers must never remove or rewrite copyright statements, licence texts, donor path citations, `.attribution` fixtures, or the gated baseline hashes. `[REC]`

---

## 10. Limitations and requested decision

- This was static/metadata evidence only. No build, test suite, audio-device session, or editor playback session was run as part of EO02, and no replacement was implemented. `[UNV]`
- No GitHub Actions result was observed; EO01's workflow existence and local validation remain as recorded in the closure addendum. Not reopened. `[UNV]`
- The transitive-removal figures in §5 are conditional and assume a future replacement has passed §8; they are not a claim that removal is safe today.
- The `filmcraft-main` notice gap is a real, reproducible compliance defect in this checkout; it was recorded, not fixed.

**Requested decision:** approve or reject the individual decisions D-01…D-14. In particular: do **not** treat the craft-libs names as a deletion trigger; do **not** replace `craft-audio` without the §8 parity suite; do **not** rename any attribution-bearing path without a baseline-reviewed change. No implementation, rename, deletion, upgrade or commit has been performed. Await explicit approval.

**VERDICT: PASS** — read-only provenance/usage audit delivered with source and command evidence; no out-of-scope mutation detected by `git status`.
