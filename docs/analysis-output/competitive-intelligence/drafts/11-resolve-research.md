# Blackmagic Design DaVinci Resolve — Competitive Research Evidence

Research date: 2026-12-22. Version referenced by official pages: **DaVinci Resolve 21 / 21.1** ("What's New in 21.1").

## Access & tooling limitations
- `websearch` unavailable (HTTP 402, no credits). `firecrawl_search` unavailable (`CLOUD_ONLY`, HTTP 501).
- All Resolve evidence below was fetched directly with `firecrawl_scrape` from blackmagicdesign.com (official).
- The full Reference Manual PDF was not parsed in this pass (very large); technical claims come from official product pages.

## Source register

| # | URL | Publisher | Product/version | Type |
|---|-----|-----------|-----------------|------|
| R1 | https://www.blackmagicdesign.com/products/davinciresolve | Blackmagic Design | DaVinci Resolve 21 | Official product page |
| R2 | https://www.blackmagicdesign.com/products/davinciresolve/whatsnew | Blackmagic Design | 21.1 | Official what's-new |
| R3 | https://www.blackmagicdesign.com/products/davinciresolve/edit | Blackmagic Design | 21 | Official feature page |
| R4 | https://www.blackmagicdesign.com/products/davinciresolve/cut | Blackmagic Design | 21 | Official feature page |
| R5 | https://www.blackmagicdesign.com/products/davinciresolve/color | Blackmagic Design | 21 | Official feature page |
| R6 | https://www.blackmagicdesign.com/products/davinciresolve/fusion | Blackmagic Design | 21 | Official feature page |
| R7 | https://www.blackmagicdesign.com/products/davinciresolve/fairlight | Blackmagic Design | 21 | Official feature page |
| R8 | https://www.blackmagicdesign.com/products/davinciresolve/media | Blackmagic Design | 21 | Official feature page |
| R9 | https://www.blackmagicdesign.com/products/davinciresolve/studio | Blackmagic Design | 21 | Official Studio feature page |
| R10 | https://www.blackmagicdesign.com/products/davinciresolve/collaboration | Blackmagic Design | 21 | Official collaboration page |
| R11 | https://www.blackmagicdesign.com/products/davinciresolve/training | Blackmagic Design | 21 | Official training page |
| R12 | https://www.blackmagicdesign.com/products/davinciresolve/techspecs | Blackmagic Design | 21 | Official tech specs (hardware/panels) |

## Editions
- **DaVinci Resolve (free)** and **DaVinci Resolve Studio ($295)** (R1, R9). Features such as multi-GPU, 32K/120fps, HDR10+/Dolby Vision, 45+ extra Resolve FX, Neural Engine features, scripting APIs and immersive audio are described as Studio capabilities (R9). Edition distinctions must be preserved in every comparison.

## Extracted evidence by category

### Editing & timeline
- Edit page: drag-and-drop plus traditional three-point editing; context-sensitive "smart" trim that switches between ripple, roll, slip and slide based on pointer position; trimming during live playback; multi-point trimming across tracks (R3).
- Insert, overwrite, replace, fit-to-fill (with automatic speed change), place-on-top, append-at-end, ripple overwrite; swap and shuffle (R3).
- Audio/video marked separately for split edits; tape-style audio scrubbing; waveform display (R3).
- Cut page: source tape, sync bin, dual timelines, smart insert, close-up (AI face detection auto-zoom), source overwrite (R4).
- Multicam editing (R11 training curriculum).
- Transitions, effects and titles library on the edit page (R3).

### Media management
- Media pool with bins, Smart Bins (metadata-driven), Power Bins (cross-project) (R8).
- 200+ metadata parameters, file and frame-level metadata, custom metadata views (R8).
- Clone/backup of camera media with checksum verification (XXHash64) and multiple destinations (R8).
- Audio/video sync by timecode or waveform on media page and timeline (R8).
- Wide format support: H.264/H.265, ProRes, Blackmagic RAW, EXR, etc. (R3, R8).
- AI Neural Engine media organisation by detected people (R8); AI IntelliSearch content search (R2).
- Sync with AI Slate ID: slate/clapperboard metadata extraction (R2).

### Playback & rendering
- GPU acceleration via Metal/Apple Silicon, OpenCL and CUDA; multi-GPU in Studio (R9).
- Studio: up to 120fps at 32K; 10-bit real-time playback; H.264/H.265 hardware decode/encode (R9).
- 32-bit image processing on the Color page (R5).

### Effects, transitions, motion graphics
- Dozens of transitions, effects and titles on the edit page (R3).
- Fusion page: node-based 2D/3D compositor with 200+ tools; Text+ 2D text and Text3D extrusion/bevels; tracked masks usable by the color page (R6).
- Studio adds 45+ additional GPU/CPU accelerated Resolve FX (film look, restoration, patch replacer, object removal, lens flares…), plus Magic Mask, object removal, 3D depth map (R9).
- Resolve 21.1: Fusion gets 70+ new graphics via the Krokodove toolset (R2).

### Colour
- Node-based colour page; hundreds of tools (R5).
- 32-bit image processing; wide colour gamut and HDR support (R5).
- Primary wheels (lift/gamma/gain/offset), primary bars, log grading wheels, adjustment controls (contrast, saturation, hue, temperature, tint, midtone detail, colour boost) (R5).
- Auto balance and shot match; chart-based colour match (R5).
- Curves: custom RGB/luma + Hue vs Hue, Hue vs Sat, Hue vs Lum, Lum vs Sat, Sat vs Sat (R5).
- Qualifier for secondary corrections (hue/sat/luma keying) (R5).
- 21.1: MultiMaster trim passes, layer list node graphs, group versions (R2); HDR scopes (Studio), Dolby Vision and HDR10+ grading/rendering (R9); DaVinci Color Transform Language (R9).

### Audio (Fairlight)
- Fairlight: full audio post inside the NLE; designed for projects "over a thousand tracks" (R7).
- Per-clip volume, pan, pitch and 6-band parametric EQ; fade handles; clip gain; real-time waveform update; normalization (R7).
- Automation recording of virtually any parameter; graphical automation editing (R7).
- Waveform editing at sample level with pencil redraw (R7).
- Mixer channel strips for tracks + busses: fader, pan/3D panners, 6 effects slots, dynamics, 6-band EQ (R7).
- Immersive 3D audio: Dolby Atmos mastering, IAB/ADM import/export, ambisonics up to 5th order (R7, R9).

### Captions/text
- Titles and graphics via Fusion Text+/Text3D; Krokodove additions (R2, R6).
- AI speech generator for voiceovers (R2). Caption workflows exist in the product but were not extracted from these pages in this pass.

### Export & delivery
- Deliver page with render queue; Quick Export to YouTube/Vimeo/TikTok with direct upload; ProRes masters, H.264/H.265, audio-only; custom presets (R8).
- DCP creation for theatrical distribution (R8).
- Workflow integration plugins, encoder plugin support (R9).

### AI (DaVinci Neural Engine)
- AI IntelliSearch, speech generator, CineFocus, face age transformer, face reshaper, blemish removal, slate ID, UltraSharpen, motion deblur (R2).
- Studio: facial recognition, SuperScale, speed warp/optical flow, de-interlacing, Magic Mask, smart reframe, object removal, scene cut detection, 3D depth map (R9).
- 21.1 Photo page brings color tools to stills (R2).

### Collaboration & workflow
- Blackmagic Cloud multiuser: several artists on one project simultaneously across pages; change review/accept; timeline compare and merge (R10).
- Blackmagic Cloud ID, organisations, SSO, project servers (R10).
- Scripting: Python and LUA APIs (Studio) (R9); workflow integration plug-ins with JavaScript APIs (R9).
- Remote monitoring and remote grading (Studio) (R9).
- Hardware panels/consoles ecosystem (R12).

### UX
- Five dedicated pages (Cut, Edit, Fusion, Color, Fairlight) + Media/Deliver + new Photo page in 21.1 (R2).
- Training: certified curriculum, books and videos, 250+ trainers claim (R11).

## Explicit unknowns
- Exact frame-rate/resolution limits of the free edition vs Studio for Resolve 21.
- Codec export matrix details beyond those named above.
- Specific captioning features and their AI models.
- Details of project database internals (not public).
