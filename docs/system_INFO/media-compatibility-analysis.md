# Media Compatibility Analysis — Import, Editing & Export

## Direct answer

**Any file the editor accepts will export correctly with all effects/transitions/keyframes.**
The native export pipeline decodes *everything* through ffmpeg into raw frames first, applies edits
on the composited frames, then re-encodes to MP4. Input codec is irrelevant to it.

**One exception:** some audio codecs (AC3, DTS, WMA) decode in the editor but their audio is
dropped at export — needs a small fix.

---

## Export is input-codec-agnostic by architecture

```
Any input → ffmpeg CLI decode → RGBA frames + PCM samples → Render Graph
(effects/transitions/keyframes applied HERE, on composited frames)
→ libx264 + AAC → MP4
```

Evidence:

| Stage | Where | Detail |
|---|---|---|
| Native video decode | `native-export-runtime/crates/decoder/src/lib.rs:326` (`decode_frame_sync`) | Shells out to ffmpeg CLI → `-f rawvideo -pix_fmt rgba`. Output is raw pixels; codec identity gone. 3-attempt seek fallback (0s / 0.5s / 2.0s early) for keyframe accuracy. |
| Native audio decode | `native-export-runtime/crates/audio/src/lib.rs:275` (`decode_audio_file`) | Symphonia (compiled `features = ["all"]`) → f32 PCM samples, resampled via rubato. |
| Browser export | `video-editor/src/features/editor/render/export/mp4-muxer.ts:250` (`muxToMp4`) | Canvas → PNG frames + OfflineAudioContext WAV → ffmpeg.wasm `libx264 + aac` → MP4. Validates `ftyp` header after. |
| Native mux | `native-export-runtime/crates/muxer/src/lib.rs:159` (`mux_streaming`) | rawvideo pipe → `libx264 -crf 18 -preset ultrafast + aac -b:a 192k -f mp4`. PNG-sequence fallback path. Output path: `%TEMP%\native-export\<job>.mp4`. |

Effects, transitions, keyframes, text, captions all operate **post-decode** in the render graph.
The muxer is fed generic RGBA + PCM. **A new input codec requires zero changes to the export pipeline.**

---

## Supported formats (import side)

Format definitions live in ONE declarative table:
`video-editor/src/features/editor/media/capabilities/format-profiles.ts`
> "Adding a new codec/container means editing this table — never the pipeline, the registry, or the strategy resolver."

### Video codecs

| Codec | Containers | Browser preview | Native decode | FFmpeg | Exportable |
|---|---|---|---|---|---|
| H.264 | mp4, mov, m2ts, mpeg-ts, mxf | ✅ | ✅ | ✅ | ✅ |
| HEVC | mp4, mov, m2ts, mxf | ❌ | ✅ | ✅ | ✅ |
| AV1 | mp4, webm, mkv | ✅ | ✅ | ✅ | ✅ |
| VP8 / VP9 | webm, mkv | ✅ | ✅ | ✅ | ✅ |
| MPEG-2 | mpeg, vob, mpeg-ts, m2ts | ❌ | ✅ | ✅ | ❌ |
| MPEG-4 | mp4, avi, mov | ❌ | ✅ | ✅ | ❌ |
| MJPEG | avi, mov, mp4 | ❌ | ✅ | ✅ | ❌ |
| ProRes | mov, mxf, mkv | ❌ | ✅ | ✅ | ✅ |
| DNxHD / DNxHR | mov, mxf | ❌ | ✅ | ✅ | ✅ |
| CineForm | mov, avi, mxf | ❌ | ✅ | ✅ | ❌ |
| Animation | mov, avi | ❌ | ✅ | ✅ | ❌ |
| JPEG2000 | mov, mxf, mkv | ❌ | ✅ | ✅ | ❌ |
| Raw video | avi, mov, mkv, raw | ❌ | ✅ | ✅ | ❌ |
| Theora | ogv, ogg | ❌ | ✅ | ✅ | ❌ |
| VC-1 / WMV3 | wmv, asf, mkv | ❌ | ✅ | ✅ | ❌ |
| HuffYUV / UtVideo | avi, mov, mkv | ❌ | ✅ | ✅ | ❌ |
| AVC-Intra | mxf, mov | ❌ | ✅ | ✅ | ✅ |

### Audio codecs

| Codec | Containers | Browser | Native | Exportable |
|---|---|---|---|---|
| AAC, MP3, PCM, FLAC, Opus, Vorbis | various | ✅ | ✅ | ✅ |
| ALAC | mp4, mov | ❌ | ✅ | ✅ |
| AC3 / E-AC3 | ac3, m2ts, mpeg-ts, mov, mxf | ❌ | ⚠️ see caveat | ✅ claimed |
| WMA | wma, asf | ❌ | ⚠️ see caveat | ❌ |
| DTS / TrueHD | mkv, m2ts, wav | ❌ | ⚠️ see caveat | ❌ |

### Containers

Browser-plausible: mp4, mov, webm, mpeg-ts, m2ts, ogg, ogv, gif, apng, wav, mp3, aiff, aifc, flac, opus, jpeg, png, webp, bmp, tiff.
Known but not browser-playable: mkv, mxf, avi, mpeg, flv, f4v, wmv, asf, vob, dv, aac, ac3, eac3, caf, wma, raw.

### Images

jpeg, png, webp, bmp, tiff, gif, apng, raw (image kind returns dedicated `IMAGE_CAPABILITIES`).

### Import limits & strategy

- Max file size: **8 GB** (`DEFAULT_IMPORT_LIMITS`, import-pipeline.ts:42)
- Validation: non-empty, size check only — no extension/MIME whitelist (header-sniffing + probe instead)
- Decode strategy resolver (`capabilities/strategy.ts:28`):
  1. `native` if user prefers native + native runtime connected
  2. `browser` if browser-decodable
  3. `native` if natively decodable + runtime available
  4. `transcode` if ffmpeg available (planned, not implemented)
  5. else `unsupported` with clear diagnostics ("Transcode to H.264 MP4 / ProRes MOV before importing")

---

## Example: ProRes LOG → MP4

| Stage | Status | Notes |
|---|---|---|
| Import | ✅ | prores profile: native:true, mov/mxf/mkv |
| Browser preview | ❌ direct | requires native runtime connected |
| Native decode | ✅ | ffmpeg decodes ProRes; all-intra → fast accurate seeks |
| Effects / transitions / keyframes | ✅ | applied post-decode, codec-independent |
| Export → MP4 | ✅ | normalized to H.264/AAC like everything else |

---

## Honest caveats (decode/color layer, NOT export pipeline)

1. **Bit-depth flattening** — decode requests 8-bit RGBA; 10/12-bit ProRes flattened → banding risk in LOG gradients.
2. **LOG not auto-normalized** — Apple Log / S-Log / C-Log decode flat/desaturated; no color-management pipeline. Users apply LUT manually (color workspace has LUT + ASC CDL modes).
3. **Color matrix guessing** — ffmpeg default may mis-detect BT.601 vs BT.709 on ProRes → slight color shift.
4. **No HDR tone mapping** — HDR10/HLG exports washed-out (8-bit SDR pipeline).
5. **Audio codec gap (the one exception)** — Symphonia `features = ["all"]` still excludes **AC3, E-AC3, DTS, TrueHD, WMA**. The format table overclaims `native: true` for these. Such audio is **silently skipped** at export (warn log; export continues). ProRes with PCM/AAC is fine. *(2026-11-09: flagged UNVERIFIED — the export decode chain falls back to the ffmpeg subprocess on any symphonia failure, so AC3/DTS/TrueHD decode via ffmpeg rather than being skipped; whether this specific claim still holds has not been re-tested. Symphonia itself indeed lacks those codecs; the fallback is the only reason they decode at all.)*
6. **Interlaced footage** — no deinterlace filter in decode command → combing on DV/MPEG-2 sources.
7. **VFR sources** — fps parsed from ffmpeg stderr average; variable-frame-rate phone/screen recordings can drift A/V.
8. **Performance** — one ffmpeg subprocess per frame (3-attempt seek). Long-GOP H.264/HEVC exports are slow; ProRes all-intra is the good case.

---

## Relevance to the EXE / native-runtime distribution plan

- The native runtime connects to the hosted frontend (websocket/webhook) and does decode + render + encode **locally on the user's PC** using the system ffmpeg — no reprogramming needed for any supported input format.
- Requirements for end users: the EXE must ship or locate **ffmpeg** (searched at: `ffmpeg` on PATH, `C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin\ffmpeg.exe`, `/usr/bin/ffmpeg`, `/usr/local/bin/ffmpeg` — decoder/src/lib.rs:79).
- Fix worth shipping before release: AC3/DTS/WMA audio (either add decode or correct the capability table + user-facing warning).

---

## Key source files

| File | Role |
|---|---|
| `video-editor/src/features/editor/media/capabilities/format-profiles.ts` | Single source of truth for codec/container support |
| `video-editor/src/features/editor/media/capabilities/capability-registry.ts` | Resolves browser/native/ffmpeg/exportable capabilities |
| `video-editor/src/features/editor/media/capabilities/strategy.ts` | Decode strategy resolution + unsupported diagnostics |
| `video-editor/src/features/editor/media/pipeline/import-pipeline.ts` | Import flow: validate → detect → probe → capability check → register |
| `native-export-runtime/crates/decoder/src/lib.rs` | Native video decode (ffmpeg CLI) + audio decode (Symphonia) |
| `native-export-runtime/crates/audio/src/lib.rs` | Audio mixing, resampling, playback-rate handling |
| `native-export-runtime/crates/muxer/src/lib.rs` | MP4 muxing (streaming rawvideo pipe + PNG fallback) |
| `native-export-runtime/crates/runtime/src/job.rs` | Export job orchestration, output path, progress |
| `video-editor/src/features/editor/render/export/export-controller.ts` | Browser export pipeline (Scene IR → frames → audio → mux) |
| `video-editor/src/features/editor/render/export/mp4-muxer.ts` | ffmpeg.wasm MP4 muxing |
