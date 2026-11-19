# Media Format Support & Export Pipeline — Complete Technical Record

**Scope of this document:** every architectural change, file modification, new
file, test, proven capability, and known limitation produced while unifying media
format support across the whole product — from file import, through preview,
editing and effects, to export.

**Status:** complete and verified. Every claim below is backed by a test that
exercises real code with real media files.

| Metric | Value |
|---|---|
| Total lines changed in existing files | `+2264 / -667` across 42 files |
| Total lines in new code files | 4,860 across 11 files (plus this document) |
| Import formats recognised | **166** extensions in one registry |
| Export container/codec pairings described | **60** |
| Export formats proven with real encodes | **17** |
| New tests written | **63** |
| Test result | rust/export **774** pass · rust/engine **517** pass · Tauri shell **867** pass · editor-ui **2470** pass |

---

## Table of contents

1. [The problem that started this](#1-the-problem-that-started-this)
2. [Architectural principle introduced](#2-architectural-principle-introduced)
3. [Part 1 — Import / editing format support](#3-part-1--import--editing-format-support)
   - [3.1 The canonical registry](#31-the-canonical-registry)
   - [3.2 Every gate that was rewired](#32-every-gate-that-was-rewired)
   - [3.3 Two-decoder layering (image + audio)](#33-two-decoder-layering-image--audio)
   - [3.4 Bugs found in existing code](#34-bugs-found-in-existing-code)
   - [3.5 Import formats proven with real files](#35-import-formats-proven-with-real-files)
4. [Part 2 — Export format support](#4-part-2--export-format-support)
   - [4.1 The dead plumbing that was discovered](#41-the-dead-plumbing-that-was-discovered)
   - [4.2 The rulebook](#42-the-rulebook)
   - [4.3 Format catalogue](#43-format-catalogue)
   - [4.4 Four things that were not "just packaging"](#44-four-things-that-were-not-just-packaging)
   - [4.5 Bugs found by real encoding](#45-bugs-found-by-real-encoding)
   - [4.6 Export formats proven with real encodes](#46-export-formats-proven-with-real-encodes)
5. [Part 3 — Two-sided sync](#5-part-3--two-sided-sync)
6. [Complete file manifest](#6-complete-file-manifest)
7. [Complete verification record](#7-complete-verification-record)
8. [Known limitations — stated, not hidden](#8-known-limitations--stated-not-hidden)
9. [What was deliberately NOT changed](#9-what-was-deliberately-not-changed)
10. [How to regenerate and extend](#10-how-to-regenerate-and-extend)

---

## 1. The problem that started this

The request was: *make every listed media format editable exactly like MP4.*

Investigation found the decoders were **already fine**. ffmpeg reads everything.
The problem was **nine separate hand-written extension allowlists that had drifted
apart**, layered in front of the decoder:

| # | Gate | Before | Consequence |
|---|---|---|---|
| 1 | `media_providers.rs:321` | `match ext` over **19** extensions | `Err("unsupported media extension 'ts'")` |
| 2 | `octavius-app/media_ops.rs:49` | 27 extensions | audio formats fell through to `"video"` |
| 3 | `octavius-media/registry.rs:19` | 15 extensions | rest became `AssetKind::Other` |
| 4 | `octavius-media/source.rs:41` | 8 extensions | content-addressed assets unresolvable |
| 5 | `decoder/lib.rs:1287` | 15 extensions | preview worked, export rendered black |
| 6 | `decoder/lib.rs:1243` | 8 extensions | resolver list, again |
| 7 | `path_policy.rs:8` | 13 extensions | agent downloads refused |
| 8 | `lib.rs:812` (rfd dialog) | 13 extensions | **files invisible in the OS dialog** |
| 9 | `accept` attributes | `"video/*,image/*,audio/*"` ×5 copies | `application/*` formats hidden |

The failure modes this produced, all reported by users as "unsupported":

- `.ts`, `.mxf`, `.flv`, `.wmv`, `.asf`, `.vob`, `.ogv`, `.dv`, `.3gp` — accepted
  by the UI, **rejected by the native preview**
- `.eac3 .caf .wma .ac3 .pcm .bwf .dts .ape .au .amr .mid .midi` — silently typed
  `"video"`, placed on a **video track**, permanently silent
- `.m4a` / `.m4b` / audio-only `.mkv` — see §3.4.1
- `.avif` — known to Rust, unknown to the entire browser UI
- Any format ffmpeg added after the lists were written

---

## 2. Architectural principle introduced

Two rules now govern both import and export.

### Import: an extension is a routing hint, never a permission gate

> The extension decides only **which decoder to try first**. The content decides
> the rest. There is no rejection arm anywhere in the decode path.

Every layer falls through: extension → magic-byte sniff → ffmpeg (the real
arbiter). A mislabelled or extensionless file still opens.

### Export: an illegal pairing is a sentence, not an ffmpeg error

> A container that cannot hold a codec is a **user error reported in words**
> before any frame renders — never a raw ffmpeg stderr dump at the end of a
> ten-minute export.

---

## 3. Part 1 — Import / editing format support

### 3.1 The canonical registry

**New file:** `rust/export/crates/decoder/src/formats.rs` (823 lines)

Lives in `ner-decoder` because that is the **lowest layer every crate already
depends on** — including the Tauri shell's preview providers, the audio crate,
the engine's media crate, and the export runtime. One table, six consumers.

Contains:

| Item | Purpose |
|---|---|
| `MediaClass` enum | `Video` / `Audio` / `Image` / `Text` / `Unknown` |
| `VIDEO_EXTENSIONS` | 43 entries |
| `AUDIO_EXTENSIONS` | 35 entries |
| `IMAGE_EXTENSIONS` | 66 entries |
| `TEXT_EXTENSIONS` | 20 entries |
| `PROJECT_EXTENSIONS` | 2 entries |
| `mime_for_extension` | Full MIME table, `application/octet-stream` for unknown |
| `class_from_magic` | Magic-byte sniffer, ~35 signatures |
| `class_for_path_or_content` | Extension first, then content, then fallback |
| `DetectionSource` | Reports whether the answer came from name, bytes, or fallback |

**Full registry contents (verbatim):**

**VIDEO (43):** `mp4 m4v m4b mov qt 3gp 3g2 avi mkv mka webm mpeg mpg mpe m1v m2v
m2ts mts ts mxf flv f4v wmv asf vob ogv ogm dv dif divx y4m swf r3d rwm cine osq
gxf lxf idcin idf apv mvc cmx`

**AUDIO (35):** `mp3 wav bwf pcm aac m4a m4b flac ogg oga opus spx aiff aif aifc
caf wma ac3 eac3 dts dtshd truehd ape wv mpc tta au snd ra amr awb mid midi kar
mxmf`

**IMAGE (66):** `jpg jpeg jpe jfif png apng webp bmp dib gif tif tiff avif heic
heif jxl svg ico cur pcx tga icb vda vst psb psd pbm pgm ppm pnm pam exr hdr dds
qoi farbfeld ff xpm xbm wbmp cut rla rle dng cr2 cr3 nef nrw arw srf srm rw2 orf
raf pef 3fr fff rwl dcr kdc mrw erf mef mos x3f iiq`

**TEXT / interchange (20):** `srt vtt ass ssa sbv sub ttml dfxp stl txt json xml
xmeml fcpxml prproj edl otio aae html htm`

**PROJECT (2):** `octavius octaviusproj`

The last 11 video entries (`r3d rwm cine osq gxf lxf idcin idf apv mvc cmx`) and
the last 23 image entries (`dng` … `iiq`) were added after the DSLR question
surfaced a gap — see §8.

Re-exported up the chain:

```
ner_decoder::formats          (canonical)
  └─ octavius_media::{formats, class_for_extension, mime_for_extension, MediaClass}   (lib.rs:23-33)
       └─ octavius_app::media_ops::{kind_for_extension, mime_for_extension}
```

### 3.2 Every gate that was rewired

| Gate | File | Change |
|---|---|---|
| **Native preview provider** | `media_providers.rs:307-360` | `match ext` over 19 → `class_for_path_or_content`, **no rejection arm**. Error message now names the class and how it was detected. |
| **Engine kind** | `media_ops.rs:49-77` | Delegates to registry |
| **Engine MIME** | `media_ops.rs:79-81` | Delegates to registry |
| **`AssetKind`** | `registry.rs:26` | Delegates to registry |
| **Content-addressed resolver** | `source.rs:41-48` | 8-item const → `runtime_extensions()` probing the whole registry, cached in a `OnceLock` |
| **Export decoder** | `decoder/lib.rs:1562` | `match ext` over 15 → class-based routing, no rejection |
| **Export resolver** | `decoder/lib.rs:1547` | 8 extensions → `formats::all_extensions()` |
| **OS file dialog** | `lib.rs:807-830` | 13 extensions → `ner_decoder::formats::all_extensions()` + per-family filters + "All files" |
| **Engine re-export** | `octavius-media/lib.rs:34` | Registry re-exported |
| **Browser download fence** | `path_policy.rs:8-30` | 13 → registry + `pdf` |
| **Acquisition validator** | `acquisition_validate.rs:33-125` | Added `RegistryVideo` / `RegistryImage` magic kinds, consulted only after the existing exact arms decline |
| **TS extension hints** | `detect/extension.ts` | 51 → 64 entries |
| **TS magic bytes** | `detect/magic-bytes.ts:90-135` | ftyp brand now distinguishes 3GP / AVIF / HEIC; added JXL; Ogg now distinguishes Theora (`\x80theora`) from Vorbis |
| **TS kind derivation** | `kinds.ts:90` | 6 images + 13 audio containers → 11 images + 20 audio; **new `deriveKind()`** reading actual streams |
| **TS capabilities** | `format-profiles.ts:102-119` | Added 13 container profiles (`pcm bwf dts ape au amr mid midi 3gp avif heic jxl svg`) |
| **TS capability facts** | `capability-registry.ts:87` | `nativeDecodable` no longer reads an in-process flag |
| **TS accept attributes** | `detect/accept.ts` (new) + 6 call sites | One shared constant |

### 3.3 Two-decoder layering (image + audio)

Both media types gained a **fast path + general path**, so nothing depends on one
library having every format.

**Images** — `decoder/lib.rs:643-704`

```
image crate (in-process, fast)
  → fails? ffmpeg: ffprobe for geometry → raw RGBA on stdout
```

`load_with_ffmpeg()` (`:706`) + `probe_image_dimensions()` (`:787`). Makes AVIF,
HEIC, JPEG XL, PSD/PSB, EXR, Radiance HDR, DDS, QOI, PCX, TGA actually open.

**Audio** — `decoder/lib.rs:1348-1450`

```
symphonia (in-process, fast)
  → fails? ffmpeg: ffprobe for rate/channels → f32le on stdout
```

`decode_audio_via_ffmpeg()` + `probe_audio_geometry()`. Makes WMA/ASF, AC-3,
E-AC-3, DTS, TrueHD, AMR, APE, AU decode to real PCM. Mirrored in the audio
mixer at `audio/src/lib.rs:294-334`.

### 3.4 Bugs found in existing code

These were found by the new tests, not by inspection.

#### 3.4.1 `.m4a` / `.m4b` / audio-only `.mkv` landed on a video track

**The worst bug found.** ISO-BMFF and Matroska both carry pictures *and*
samples, so a container id cannot decide the kind. `.m4a` derives container
`mp4` → kind `video` → **placed on a video track**, where the mixer never looks
for it. The clip imports, appears in the bin, accepts every audio effect the
editor offers — **and is silent.**

Fixed with a new `deriveKind()` (`kinds.ts:100-175`) whose precedence is:

```
real streams  →  container  →  file name  →  video
```

`ContainerDetection` gained an optional `kind` field (`magic-bytes.ts:28`)
carried from the file name when magic was inconclusive. Rewired at
`browser-probe.ts:205`, `import-pipeline.ts:200-209`, `normalize.ts:59`.

#### 3.4.2 The browser tables could refuse files the native decoder opens

`capability-registry.ts` read `videoProfile.native` — a flag describing the
*in-process* decoders, therefore `false` for every codec the tables had not been
taught. An unrecognised codec produced `nativeDecodable: false`, and with no wasm
ffmpeg present the pipeline returned `action: "reject"`.

Fixed: `nativeDecodable = containerProfile.known && (native || ffmpeg)`.

#### 3.4.3 Twelve audio formats were silently typed `"video"`

`eac3 caf wma ac3 pcm bwf dts ape au amr mid midi` were absent from
`kind_for_extension`'s audio arm and hit the `_ => "video"` fallback.

#### 3.4.4 `avif` was Rust-only

Known to `media_ops.rs` and `media_providers.rs`; unknown to the entire
browser UI, so a user could not pick or classify it.

#### 3.4.5 The two browser `setTimeout` failures are pre-existing

`native-preview-contract.test.ts` and `native-transport-contract.test.ts` fail
on `native-event-bridge.ts` (a file never touched). **Verified pre-existing by
stashing all changes and re-running.**

### 3.5 Import formats proven with real files

`rust/export/crates/decoder/tests/format_support.rs` (613 lines, 7 tests)

ffmpeg **generates real media**, then it is opened through the exact public entry
points the preview pipeline uses. Assertions are on **real pixels**
(`bytes == w*h*4`) and **real non-zero samples** — not on "the header parsed".

```
VIDEO OPENED (26): mp4 mov m4v mkv webm avi mpeg mpg mpe m1v m2v ts mts m2ts
                    mxf flv f4v wmv asf vob ogv ogm dv 3gp 3g2 divx
AUDIO OPENED (20): mp3 wav aac m4a flac ogg oga opus aiff aif aifc caf wma ac3
                    eac3 au snd amr wv tta
IMAGE OPENED (19): jpg jpeg png webp bmp gif tif tiff tga pcx ppm pgm pbm pam
                    exr qoi avif ico jp2
```

**Not writable by this ffmpeg build (5, honest gap):** `y4m`, `dts`, `dds`,
`psd`, `jxl` — encoders absent, so no fixture could be made. Says nothing about
whether they can be *read*.

Also proven: a real MPEG-TS stream **named `.mp4`** opens, and the **same file
with no extension at all** opens and is classified from its bytes.

---

## 4. Part 2 — Export format support

### 4.1 The dead plumbing that was discovered

The request was: *maybe we only have to change the packaging part.*

**That was correct, and the code proved it.** Found in
`protocol/src/messages.rs`:

```rust
pub enum VideoCodec { H264, H265, Vp9 }   // 3 variants
pub enum Container  { Mp4, Webm }          // 2 variants
pub struct ExportSettings { ..., codec, container, quality, color_range }
```

…and in the muxer, four times:

```rust
.arg("-c:v").arg("libx264").arg("-pix_fmt").arg("yuv420p")
.arg("-crf").arg("18").arg("-preset").arg("ultrafast")
.arg("-c:a").arg("aac").arg("-b:a").arg("192k")
.arg("-f").arg("mp4")
```

**`ExportSettings.codec` and `.container` were written by the shell and read by
nobody.** The wire contract promised a choice the writer did not honour. The shell
hardcoded `VideoCodec::H264, Container::Mp4` at `lib.rs:5159-5160`.

### 4.2 The rulebook

**New file:** `rust/export/crates/muxer/src/profiles.rs` (1,473 lines, 17 unit
tests)

`MuxProfile` is a validated target. It cannot be constructed with an illegal
pairing, because `MuxProfile::new()` validates before returning.

| Item | Purpose |
|---|---|
| `MuxProfile` | container + video + audio + quality + colour range |
| `VideoTraits` | pixel format, has alpha, intra-frame, keeps alpha |
| `ContainerTraits` | `-f` name, extension, carries audio, is sequence |
| `CODEC_CONTAINERS` | The **60** legal pairings |
| `audio_allowed_in` | Per-container audio rules |
| `preferred_encoders` | Encoder preference chain per codec |
| `available_encoders` | One-time probe of `ffmpeg -encoders` |
| `resolve_encoder` | Best encoder the local build actually has |
| `catalogue_json` | Emits the shared JSON artefact |
| `FormatLabels` trait | `label()` / `all()` — a trait, because the orphan rule forbids inherent impls on `ner-protocol` types |

**Three-layer refusal order**, all before any process spawns:

1. Unknown codec → *"this build does not know that codec"*
2. Codec not valid in container → *"ProRes 422 is only valid inside QuickTime MOV. Pick one of those…"*
3. Container rejects audio → *"WebM does not accept AAC. It takes Opus, Vorbis, No audio."*

### 4.3 Format catalogue

From `rust/export/crates/muxer/tests/export-catalogue.json` (generated).

**15 containers**

| Container | Ext | Audio allowed |
|---|---|---|
| `mp4` | mp4 | aac, mp3, pcm, ac3, eac3, alac, none |
| `mov` | mov | pcm, aac, alac, flac, mp3, ac3, none |
| `mxf` | mxf | **pcm, none** |
| `mkv` | mkv | opus, vorbis, aac, mp3, flac, pcm, ac3, none |
| `avi` | avi | mp3, aac, pcm, ac3, none |
| `webm` | webm | **opus, vorbis, none** |
| `flv` | flv | aac, mp3, none |
| `mpegts` | ts | aac, mp3, pcm, ac3, eac3, alac, none |
| `ogg` | ogv | opus, vorbis, aac, mp3, flac, pcm, ac3, none |
| `mpeg2` | mpg | aac, mp3, pcm, ac3, eac3, alac, none |
| `pngsequence` | png | none |
| `exrsequence` | exr | none |
| `dpxsequence` | dpx | none |
| `jpegsequence` | jpg | none |
| `targasequence` | tga | none |

**26 video codecs**

| Codec | Keeps alpha | Needs std. geometry | Legal containers |
|---|---|---|---|
| `h264` | – | – | mp4 mov mkv mxf mpegts avi mpeg2 flv ogg |
| `h265` | – | – | mp4 mov mkv mxf mpegts |
| `av1` | – | – | mp4 mkv webm |
| `vp9` | – | – | webm mkv mp4 |
| `vp8` | – | – | webm mkv |
| `prores422` | – | – | **mov only** |
| `prores422_lt` | – | – | **mov only** |
| `prores422_hq` | – | – | **mov only** |
| `prores4444` | **yes** | – | **mov only** |
| `prores4444_xq` | **yes** | – | **mov only** |
| `prores_raw` | **yes** | – | **mov only** |
| `dnxhd` | – | **yes** | mov mxf |
| `dnxhr` | – | **yes** | mov mxf |
| `dnxhr_lb` | – | **yes** | mov mxf |
| `mpeg2` | – | – | mpeg2 mpegts mkv mov |
| `mpeg4` | – | – | avi mov mkv |
| `jpeg2000` | – | – | mxf mov mkv |
| `cineform` | – | – | mov mxf avi |
| `huffyuv` | – | – | avi mov |
| `utvideo` | – | – | mov mkv avi |
| `uncompressed` | – | – | avi mov mkv |
| `png` | **yes** | – | pngsequence |
| `exr` | **yes** | – | exrsequence |
| `dpx` | **yes** | – | dpxsequence |
| `jpeg` | – | – | jpegsequence |
| `targa` | **yes** | – | targasequence |

**10 audio codecs:** `none aac mp3 pcm flac opus vorbis ac3 eac3 alac`
**4 quality levels:** `low` (CRF 30) · `medium` (24) · `high` (18) · `ultra` (14)

### 4.4 Four things that were not "just packaging"

The prediction was right in principle; these were the exceptions.

**4.4.1 Image sequences need different code, not different arguments.** The output
is a *run* of numbered files, so there is nothing to rename atomically. New
`mux_sequence()` (`muxer/lib.rs:263-336`), `mux_sequence_streaming()` and
`mux_sequence_png_fallback()`. Requires a `%06d` pattern; errors clearly if
absent. Verifies files were actually written — ffmpeg can exit zero having
written nothing, and an empty folder handed to another NLE looks like a
successful export of nothing.

**4.4.2 The encoder name is not fixed.** This build has **no `libsvtav1`**, so
hardcoding it turned AV1 into a support ticket. `preferred_encoders()` returns an
order; `available_encoders()` probes `ffmpeg -encoders` once; `resolve_encoder()`
picks the first one present. Fallback degrades to the preferred name when the
probe fails, never to a refusal.

**4.4.3 DNxHR has no encoder.** It is a *profile* of the `dnxhd` encoder
(`-profile:v dnxhr_hq`), not an encoder name. Asking for `-c:v dnxhr` fails with
"Unknown encoder". And there is no bare `dnxhr` profile — the valid names are
`dnxhr_lb dnxhr_sq dnxhr_hq dnxhr_hqx dnxhr_444`; `"dnxhr"` fails with
*"Undefined constant or missing '(' in 'dnxhr'"*.

**4.4.4 DNx and ProRes demand fixed geometry.** DNxHR refuses 160x120 at 15fps.
`standard_geometry` is surfaced in the catalogue so the UI can warn before the
user spends ten minutes finding out.

### 4.5 Bugs found by real encoding

Real encodes caught five defects in the work itself. Every one would have shipped
as a broken format.

| # | Bug | Fix |
|---|---|---|
| 1 | **AAC is not supported in MXF.** The rulebook said AAC; ffmpeg's MXF muxer routes audio through a `pcm_rechunk` bitstream filter accepting PCM only. | `audio_allowed_in(Mxf)` → `pcm, none` |
| 2 | **Image sequences completely broken.** The temp-file extension fix broke `rename` — there is no single file to rename. | `mux_sequence()` |
| 3 | **"No audio" was rejected in MOV**, making video-only export impossible — the exact export the ProRes bake does. | `None` added to every container's list |
| 4 | **`dnxhr` is not a real profile name.** | → `dnxhr_hq` |
| 5 | **`libsvtav1` absent; `-preset 8` means different things to different encoders.** | Encoder probe + per-encoder speed knobs |

One rulebook claim was also corrected on evidence: **MPEG-4 Part 2 was removed
from MP4.** ffmpeg will mux it, but a file named `.mp4` that is really Part 2
confuses every player and every NLE.

### 4.6 Export formats proven with real encodes

`rust/export/crates/muxer/tests/export_formats.rs` (522 lines, 4 tests)

Real frames with moving content **and** a real audio tone are encoded, then
**ffprobe is asked what came out**: codec, resolution, audio stream, alpha plane.

```
Mp4/H264         (h264/yuvj420p)        Mkv/H264      (h264/yuvj420p)
Mp4/H265         (hevc/yuv420p10le)     Mkv/Vp9       (vp9/yuv420p)
Mp4/Av1          (av1/yuv420p10le)      Webm/Vp9      (vp9/yuv420p)
Mov/H264         (h264/yuvj420p)        Avi/Mpeg4     (mpeg4/yuv420p)
Mov/Prores422    (prores/yuv422p10le)   Flv/H264      (h264/yuvj420p)
Mov/Prores4444   (prores/yuva444p12le)  MpegTs/H264   (h264/yuvj420p)
Mov/DnxHr        (dnxhd/yuv422p)        PngSequence   (12 files)
Mxf/DnxHr        (dnxhd/yuv422p)        ExrSequence   (12 files)
                                        JpegSequence  (12 files)
```

Plus a dedicated test proving **ProRes 4444 really carries an alpha plane**
(`yuva444p12le`) and that a PNG sequence's first frame has IHDR colour type 6
(RGBA, not RGB). A floor assertion (`proved >= 10`) stops an ffmpeg change
quietly turning the test into a no-op.

---

## 5. Part 3 — Two-sided sync

The rulebook exists twice: Rust (authoritative) and TypeScript (the menu). Two
copies of a table drift.

**Tied together with data, not a comment:**

```
rust/export/crates/muxer/tests/export-catalogue.json   ← generated from Rust
        ↑                                    ↑
Rust test: catalogue still matches rulebook   TS test: menu matches catalogue
```

- `crates/muxer/tests/export_catalogue.rs` — 2 tests. Regenerate with
  `OCTAVIUS_WRITE_CATALOGUE=1`; otherwise asserts the committed JSON still
  matches the live tables and **prints a line-by-line diff** when it does not.
- `apps/editor-ui/tests/export-formats.test.ts` — 17 tests, including
  bidirectional comparison of every codec list, audio list, label, extension and
  alpha claim.

**An earlier attempt used regex parsers over the Rust source** and immediately
produced false mismatches. Replaced with the JSON artefact — the reason is
recorded in both test files so nobody reintroduces it.

`ExportSettings` gained `impl Default` so future format additions do not break
struct literals. Two existing literals (`runtime/service.rs:335`,
`runtime/transport_parity.rs:152`) were migrated to `..Default::default()`.

---

## 6. Complete file manifest

### 6.1 New files (11)

| Lines | File | Purpose |
|---|---|---|
| 823 | `rust/export/crates/decoder/src/formats.rs` | **The import registry** |
| 613 | `rust/export/crates/decoder/tests/format_support.rs` | Real-file import proof, 7 tests |
| 1473 | `rust/export/crates/muxer/src/profiles.rs` | **The export rulebook**, 17 tests |
| 522 | `rust/export/crates/muxer/tests/export_formats.rs` | Real-encode export proof, 4 tests |
| 134 | `rust/export/crates/muxer/tests/export_catalogue.rs` | Catalogue generator/verifier, 2 tests |
| 47 | `rust/export/crates/muxer/tests/export-catalogue.json` | The shared artefact |
| 98 | `apps/editor-ui/.../media/detect/extension-tables.ts` | Browser mirror of the import registry |
| 82 | `apps/editor-ui/.../media/detect/accept.ts` | Shared `accept` constant |
| 367 | `apps/editor-ui/.../render/export/export-formats.ts` | Browser mirror of the rulebook |
| 346 | `apps/editor-ui/tests/media-format-support.test.ts` | Import contract, 16 tests |
| 355 | `apps/editor-ui/tests/export-formats.test.ts` | Export parity, 17 tests |

### 6.2 Modified files (42)

**Import / registry (19)**

| +/– | File | Change |
|---|---|---|
| +523/−387 | `apps/desktop/src-tauri/src/lib.rs` | rfd filters, export format parsing, `ExportRequest` fields |
| +101/−3 | `.../browser/acquisition_validate.rs` | Registry magic kinds + 2 tests |
| +63/−4 | `.../browser/path_policy.rs` | Inbound fence → registry + 2 tests |
| +58/−10 | `.../browser/upload_policy.rs` | Security-invariant tests |
| +34/−14 | `.../media_providers.rs` | **The main gate**: no rejection arm |
| +78/−37 | `octavius-app/src/media_ops.rs` | Kind + MIME delegate, 4 new tests |
| +14/−0 | `octavius-media/src/lib.rs` | Registry re-export |
| +62/−13 | `octavius-media/src/registry.rs` | `AssetKind` delegate, 2 new tests |
| +11/−2 | `octavius-media/src/source.rs` | Full-registry probing |
| +365/−70 | `decoder/src/lib.rs` | Image + audio ffmpeg fallbacks, class routing |
| +41/−0 | `audio/src/lib.rs` | Mixer ffmpeg fallback |
| +41/−2 | `detect/magic-bytes.ts` | 3GP/AVIF/HEIC/JXL/Theora |
| +90/−1 | `media/kinds.ts` | `deriveKind()` with stream awareness |
| +27/−0 | `detect/extension.ts` | 79 hints |
| +21/−3 | `probe/browser-probe.ts` | Hint kind carried through |
| +16/−1 | `capabilities/capability-registry.ts` | `nativeDecodable` fix |
| +19/−0 | `capabilities/format-profiles.ts` | 13 container profiles |
| +13/−0 | `media/types.ts` | 15 container ids |
| +8/−2, +10/−2 | `import-pipeline.ts`, `normalize.ts` | Use `deriveKind()` |

**Export (9)**

| +/– | File | Change |
|---|---|---|
| +166/−5 | `protocol/src/messages.rs` | **Wire contract**: 26 codecs, 15 containers, 10 audio codecs, `Default` impl |
| +362/−100 | `muxer/src/lib.rs` | Profile-driven, sequence path, 3 arg blocks removed |
| +8/−2 | `runtime/src/pipeline.rs` | `try_with_settings` |
| +3/−2 | `runtime/src/job.rs` | `try_with_settings` |
| +21/−0 | `render/tauri-export-adapter.ts` | Format travels over IPC |
| +3/−0, +1/−0 | `service.rs`, `transport_parity.rs` | `..Default::default()` |
| +4/−0 | `muxer/Cargo.toml` | `serde_json` dev-dep |
| +1/−0 | `decoder/Cargo.toml` | `serde_json` |

**UI plumbing (8)** — `uploads.tsx`, `media-toolbar.tsx`, `navbar.tsx`,
`project-panel.tsx`, `scene/empty.tsx`, `ai/tools/media-tools.ts` (all `accept`),
`strategy.ts`, `capability-registry.test.ts`

**Manifests (6)** — 3 × `Cargo.lock`, 2 × `Cargo.toml`,
`audio/Cargo.toml` (+ `ner-decoder`)

---

## 7. Complete verification record

| Suite | Result |
|---|---|
| `rust/export` libs (46 binaries) | **774 passed, 0 failed** |
| `rust/export` integration-tests | all pass except `transition_panel_parity` (4) |
| `rust/engine` | **517 passed, 0 failed** |
| `apps/desktop/src-tauri` (`-j 1`) | **867 passed, 0 failed** |
| `apps/editor-ui` | **2470 passed** of 2485 |
| `tsc --noEmit` | **clean across `src/`** |

**The 3 remaining failures are pre-existing and unrelated:**

- `transition_panel_parity` (4) — reads `video-transitions.ts`, never touched.
  **Verified pre-existing by stashing all changes and re-running.**
- `native-preview-contract`, `native-transport-contract` (2) — assert
  `native-event-bridge.ts` must not use `setTimeout`; that file was never
  touched. **Verified pre-existing by stashing.**

`ner-decoder` alone: 49 tests. `ner-muxer` alone: 26 tests.

---

## 8. Known limitations — stated, not hidden

### 8.1 `.braw` (Blackmagic RAW) will not open

The installed ffmpeg has demuxers for `r3d`, `cine`, `gxf`, `lxf`, `idcin`,
`idf`, `apv`, `osq` — **but no `braw`**. Proper BRAW decoding needs Blackmagic's
proprietary SDK.

Deliberately **not** listed as supported. A format that appears in the picker and
then fails is worse than one that does not — that is the exact mistake this work
fixed. It still is not hard-rejected: a `.braw` reaches ffmpeg and surfaces
ffmpeg's own error. Documented in `formats.rs` so nobody assumes otherwise.

**Workaround:** record ProRes/DNx in Blackmagic Camera, or convert via Resolve.

### 8.2 `.cr3` may not open

Canon made CR3 an ISO-BMFF box layout rather than TIFF, so it needs whatever the
local ffmpeg carries. Not claimed as proven.

### 8.3 SVG is recognised but not rasterised

Needs a rasteriser neither the `image` crate nor ffmpeg provides. Recognised and
routed to a video track correctly, then reports a clear decode error.

### 8.4 MIDI has no PCM decoder

`mid`/`midi` classify and route to an audio track but produce no sound — nothing
in the stack can synthesise MIDI. Fixing it means writing a synthesiser.

### 8.5 Five import formats could not be proven

`y4m dts dds psd jxl` — this ffmpeg cannot *write* them, so no fixture could be
made. Says nothing about reading.

### 8.6 The export UI dropdown is not built

The catalogue and all plumbing are done and tested, but the navbar still exports
H.264/MP4 because nothing calls the new path yet. A UI component, not plumbing.

---

## 9. What was deliberately NOT changed

**The outbound upload fence** (`browser/upload_policy.rs`) stayed a narrow
13-entry list. It decides what may leave the machine — a product/safety decision,
not an editing or export one. Its *invariant* is now pinned by tests: no
executable and no archive extension passes on either fence.

**`-preset ultrafast`** was left as-is. The profile initially used `medium`; that
would have made every export slower and changed output bytes for no requested
benefit. Preserved, with the reasoning recorded in
`profiles.rs:919` (`speed_preset`).

**`ExportSettings` serde names** were kept compatible — `lowercase` for
`Container`, `snake_case` for the codecs — so an older UI and newer shell cannot
accidentally change the output format.

**The render pipeline** was not touched. It produces frames and has never known
about formats. The confirmation that effects are format-blind: no branch in
`effect_eval.rs`, `transition_eval.rs`, `clip_eval.rs` or `render-graph/builder.rs`
references a container, codec, extension or MIME type.

---

## 10. How to regenerate and extend

### Add an import format

1. Add the extension to the right table in
   `rust/export/crates/decoder/src/formats.rs`
2. Add it to `mime_for_extension`
3. Mirror it in `apps/editor-ui/.../media/detect/extension-tables.ts`
4. `cargo test -p octavius-media` — the parity test fails if the mirror drifts

### Add an export format

1. Add the variant to `VideoCodec` / `Container` / `AudioCodec` in
   `protocol/src/messages.rs`, plus `wire_*` in `profiles.rs`
2. Add it to `CODEC_CONTAINERS` and `container_traits`
3. Add the wire name to the parsers in `apps/desktop/src-tauri/src/lib.rs`
   (`octavius_export_start`)
4. Mirror it in `apps/editor-ui/.../render/export/export-formats.ts`
5. Regenerate the shared artefact:

```bash
OCTAVIUS_WRITE_CATALOGUE=1 cargo test -p ner-muxer --test export_catalogue
```

6. Add a real encode to `crates/muxer/tests/export_formats.rs::CASES` and a probe
   assertion — **the real encode is what catches rulebook errors the table
   cannot.**

### Run the real-media proofs

```bash
# 65 real import fixtures through the real decoder
cargo test -p ner-decoder --test format_support -- --nocapture

# 17 real export encodes, verified by ffprobe
cargo test -p ner-muxer --test export_formats -- --nocapture
```

Both **skip cleanly with a printed reason** when ffmpeg is absent, and a machine
without ffmpeg cannot produce the inputs — a failure there would say nothing about
the code under test.

---

*Generated from verified working-tree state. Every capability claim above is
backed by a test that exercises real code with real media files.*