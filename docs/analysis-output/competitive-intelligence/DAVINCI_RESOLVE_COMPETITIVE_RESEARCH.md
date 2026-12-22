# DAVINCI RESOLVE COMPETITIVE RESEARCH

Evidence stream 2 · 2026-12-22 · Official Blackmagic Design sources.
Product: DaVinci Resolve 21 (21.1 documented "What's New") · Editions: **DaVinci Resolve
(free)** and **DaVinci Resolve Studio** ($295). Edition is identified for every Studio-only
claim.

## 1. Source access and limitations

- `websearch` unavailable (HTTP 402); Firecrawl search unavailable (`CLOUD_ONLY`).
- All sources fetched directly from blackmagicdesign.com with Firecrawl scrape.
- The Reference Manual PDF was not parsed in this pass; the product pages are the evidence.

## 2. Source register

| # | URL | Publisher | Version | Quality |
|---|---|---|---|---|
| R1 | https://www.blackmagicdesign.com/products/davinciresolve | Blackmagic | 21 | Official product page · high |
| R2 | .../davinciresolve/whatsnew | Blackmagic | 21.1 | Official what's-new · high |
| R3 | .../davinciresolve/edit | Blackmagic | 21 | Official feature page · high |
| R4 | .../davinciresolve/cut | Blackmagic | 21 | Official feature page · high |
| R5 | .../davinciresolve/color | Blackmagic | 21 | Official feature page · high |
| R6 | .../davinciresolve/fusion | Blackmagic | 21 | Official feature page · high |
| R7 | .../davinciresolve/fairlight | Blackmagic | 21 | Official feature page · high |
| R8 | .../davinciresolve/media | Blackmagic | 21 | Official feature page · high |
| R9 | .../davinciresolve/studio | Blackmagic | 21 | Official Studio page · high |
| R10 | .../davinciresolve/collaboration | Blackmagic | 21 | Official collaboration page · high |
| R11 | .../davinciresolve/training | Blackmagic | 21 | Official training page · high |
| R12 | .../davinciresolve/techspecs | Blackmagic | 21 | Hardware/panel specs · high |

## 3. Capability findings by category

### 3.1 Editing and timeline
- **Stated (R3):** drag-and-drop plus traditional three-point editing; insert, overwrite,
  replace, fit-to-fill (with automatic speed change), place-on-top, append-at-end, ripple
  overwrite; swap and shuffle.
- **Stated (R3):** context-sensitive "smart" trim automatically switching between ripple,
  roll, slip and slide by pointer position; trimming during live playback; multi-point
  trimming across tracks; split edits (separate audio/video in/out); tape-style audio
  scrubbing; waveforms.
- **Stated (R4):** Cut page with source tape, sync bin, dual timelines, smart insert, AI close-up
  (face detection auto-zoom), ripple overwrite, source overwrite.
- **Stated (R2, 21.1):** improved keyframing on Edit and Cut pages; greater graphics format
  support.
- Multicam editing is part of the official training curriculum (R11).
- **Unknown:** hard track/sequence limits, large-project behaviour.

### 3.2 Media management
- **Stated (R8):** media pool with bins, Smart Bins (metadata-driven), Power Bins
  (cross-project); 200+ metadata parameters, file and frame metadata, custom metadata views.
- **Stated (R8):** clone/backup of camera media with checksum verification (XXHash64), multiple
  destinations; audio/video sync by timecode or waveform on the media page and timeline.
- **Stated (R3, R8):** wide format support (H.264/H.265, ProRes, Blackmagic RAW, EXR, …).
- **Stated (R2, 21.1):** AI IntelliSearch content search; AI Slate ID metadata extraction.
- **Stated (R8):** AI Neural Engine organisation by detected people.

### 3.3 Playback and rendering
- **Stated (R9, Studio):** up to 120 fps at 32K; multiple GPUs; 10-bit format real-time playback;
  H.264/H.265 hardware decode/encode; Metal/Apple Silicon, OpenCL, CUDA.
- **Stated (R5):** 32-bit image processing on the Colour page.
- **Unknown:** playback engine internals (not public).

### 3.4 Effects, transitions, motion graphics
- **Stated (R3):** dozens of transitions, effects and titles on the Edit page.
- **Stated (R6):** Fusion node-based 2D/3D compositor with 200+ tools; Text+ 2D and Text3D
  extrusion/bevels; tracked masks passed to the Colour page.
- **Stated (R9, Studio):** 45+ additional GPU/CPU Resolve FX (film look, restoration, patch
  replacer, object removal, lens flares, …); Magic Mask; object removal; 3D depth map.
- **Stated (R2, 21.1):** 70+ new Fusion graphics via the Krokodove toolset.

### 3.5 Colour
- **Stated (R5):** node-based page; hundreds of tools; 32-bit processing; wide gamut and HDR.
- **Stated (R5):** primary wheels (lift/gamma/gain/offset), primary bars, log grading,
  adjustment controls (contrast, saturation, hue, temperature, tint, midtone detail, colour
  boost); auto balance; shot match; chart-based colour match.
- **Stated (R5):** custom curves plus Hue-vs-Hue/Sat/Lum, Lum-vs-Sat, Sat-vs-Sat; qualifier
  secondaries.
- **Stated (R2, 21.1):** MultiMaster trim passes, layer-list node graphs, group versions.
- **Stated (R9, Studio):** HDR scopes, Dolby Vision and HDR10+ grading/rendering, DaVinci
  Colour Transform Language.
- **Stated (R5, R6):** Magic Mask / tracked masks; node-based workflow.

### 3.6 Audio (Fairlight)
- **Stated (R7):** full audio post inside the NLE, built for projects "over a thousand tracks".
- **Stated (R7):** per-clip volume, pan, pitch and 6-band parametric EQ; fade handles; clip gain;
  real-time waveform update; normalisation.
- **Stated (R7):** automation recording of virtually any parameter; graphical automation
  editing.
- **Stated (R7):** sample-level waveform editing with pencil redraw.
- **Stated (R7):** mixer channel strips (tracks and busses) with fader, pan/3D panners, 6
  effects slots, dynamics, 6-band EQ.
- **Stated (R7, R9):** immersive 3D audio: Dolby Atmos mastering, IAB/ADM import/export,
  ambisonics up to 5th order, 3D panner and Space View.
- **Stated (R2, 21.1):** Fairlight folder function for track management.
- **Unknown:** exact sample rate/bit-depth matrix in the free edition.

### 3.7 Captions and text
- Fusion Text+ / Text3D titles (R6); Krokodove additions (R2).
- AI speech generator for voiceovers (R2).
- **Unknown:** caption/subtitle workflow specifics were not extracted from these pages.

### 3.8 Export and delivery
- **Stated (R8):** Deliver page with render queue; Quick Export to YouTube/Vimeo/TikTok with
  direct upload; ProRes masters, H.264/H.265, audio-only; custom presets; DCP creation for
  theatrical distribution.
- **Stated (R9, Studio):** encoder plugin support; workflow integration plugins.

### 3.9 AI (DaVinci Neural Engine)
- **Stated (R2, 21.1):** AI IntelliSearch, AI speech generator, CineFocus, face age transformer,
  face reshaper, blemish removal, Slate ID, UltraSharpen, motion deblur; new Photo page.
- **Stated (R9, Studio):** facial recognition, SuperScale, speed warp/optical flow,
  de-interlacing, Magic Mask, smart reframe, object removal, scene cut detection, 3D depth map.
- **Unknown:** local vs cloud execution for each tool (Blackmagic generally markets on-device
  Neural Engine; not explicitly stated per feature in fetched text).

### 3.10 Collaboration and workflow
- **Stated (R10):** Blackmagic Cloud multiuser on one project simultaneously across pages;
  accept/review changes; timeline compare and merge; Cloud ID; organisations with SSO;
  project servers; rental licences.
- **Stated (R9, Studio):** Python and LUA scripting; workflow integration plug-ins with
  JavaScript APIs; remote monitoring and grading.

### 3.11 UX
- Five dedicated pages: Cut, Edit, Fusion, Colour, Fairlight, plus Media/Deliver; Photo page
  added in 21.1 (R2).
- Hardware panel/console ecosystem (R12).
- Official training and certification ecosystem with 250+ trainers claimed (R11).

## 4. Edition distinctions (important)

- **Free edition**: full editing, colour, Fairlight, Fusion toolset per product pages.
- **Studio ($295)**: multi-GPU, 32K/120 fps, HDR10+/Dolby Vision, HDR scopes, additional
  Resolve FX, Neural Engine features (Magic Mask, SuperScale, object removal…), scripting
  APIs, immersive audio depth, encoder plugins, remote grading (R9).

## 5. Evidence-quality assessment

- All claims are Blackmagic's own official statements; none independently measured here.
- The pages are detailed and feature-specific, so capability existence is well supported;
  depth, performance and quality are not measured.
- Version is explicitly 21 / 21.1.
- The reference manual (the authoritative technical document) was not parsed.

## 6. Comparison-relevant implications

1. Resolve has a node-based colour pipeline with 32-bit processing and HDR delivery (Studio);
   Octavius has an HDR-capable colour library but SDR Rec.709 output.
2. Resolve's Fairlight claims 1,000+ track audio post with automation; Octavius has real DSP
   racks and an AudioSession mixer, with multichannel and immersive audio not established.
3. Resolve integrates Fusion compositing; Octavius's composition is clip/effect/mask based
   without a node compositor.
4. Resolve documents multicam and a Cut page; Octavius has tracks, linked clips and a timeline
   but multicam is not established in source.
5. Both Premiere and Resolve market AI masking/tracking; Octavius has SAM2-based mask
   intelligence with heuristic fallback.
