# Capish Studio — Architecture, Masking & Performance Blueprint

This document details the exact DOM/Canvas compositing stack, subject masking pipeline, and performance optimizations observed in `https://www.capish.in/editor` so they can be replicated in **Octavius Studio**.

---

## 1. The 7-Layer Preview Compositing Stack

Inside the `Adjust video in frame` preview container (observed with `Violet Funnel FX` active on a `9:16` project), Capish layers `<video>`, `<canvas>`, and HTML/CSS overlays in a strict `z-index` sandwich:

```text
[z-45] .capish-gemini-border                     (Frame border)
[z-35] div[data-testid="capish-watermark-overlay"] -> <canvas 158x281>
[z-32] Perspective Wrapper (perspective-origin: 50% 50%)
       ├── [z-10] .caption-3d-tilt-wrapper -> <canvas data-violet-funnel="foreground" 158x281>
       └── [z-30] [data-caption-drag-target]     (Draggable HTML/CSS foreground captions, --capish-track)
[z-20] <canvas 608x1080>                         (Foreground Segmented Subject Cutout + CSS drop-shadow aura)
[z-11] div[data-caption-depth-drag-target]       (Interactive drag target at top: 25%, left: 32%)
[z-10] Wrapper (transform-origin: 32% 25%) -> <canvas data-violet-funnel="behind" 158x281>
[z-1 ] <canvas 608x1080>                         (Base canvas)
[z-0 ] <video src="blob:..." preload="auto" playsinline class="w-full h-full object-contain">
```

### How Behind-Subject Masking & Depth Aura Work
1. **Subject Segmentation**: `@mediapipe/selfie_segmentation@0.1.1675465747` runs client-side using the SIMD WASM binary (`selfie_segmentation_solution_simd_wasm_bin.wasm`) and `selfie_segmentation.tflite`.
2. **Foreground Cutout (`z-20`)**: The segmented person is drawn onto the `608x1080` `z-20` canvas.
3. **Depth Sandwich**:
   - **Behind-Subject (`z-10`)**: Giant depth words, 3D floating spheres, funnel ribbons, and concept cards are drawn on `<canvas data-violet-funnel="behind">` *below* `z-20`, so the speaker naturally occludes them.
   - **Foreground (`z-32` / `z-35`)**: Foreground captions and foreground FX (`<canvas data-violet-funnel="foreground">`) sit *above* `z-20`, appearing in front of the speaker.
4. **Mask Boundary Glow (Depth Aura)**: Instead of computing an expensive shader glow on every pixel in JS, Capish applies an inline CSS `filter` directly to the `z-20` cutout `<canvas>`:
   ```css
   filter: drop-shadow(rgba(216, 194, 255, 0.46) 0px 0px 8px)
           drop-shadow(rgba(142, 75, 255, 0.263) 0px 0px 22px);
   ```
   This gives the speaker's silhouette a GPU-composited neon/purple aura controlled by the `Mask Boundary Glow` color and `Mask Boundary Purple Glow` (`%`) slider.

---

## 2. Why Playback & Scrubbing Feel Fast and Smooth

1. **Local `blob:` Video Caching (`preload="auto"`)**:
   - Uploaded/cloud-synced video is materialized as a local `blob:` URL (`blob:https://www.capish.in/...`) with `preload="auto"` and `playsinline`, eliminating network seek latency during scrubbing.
   - A `"Loading video… Optimizing playback"` overlay appears only during initial decode/buffering.
2. **Asymmetric Canvas Resolution Split**:
   - Video/subject segmentation canvases run at `608x1080` (for `9:16`), while motion-graphics FX overlays (`behind`, `foreground`) and watermark canvases run at scaled preview resolution (`158x281` / `171x306`), cutting fill-rate and JS draw cost dramatically.
3. **SIMD WASM Acceleration**:
   - Both MediaPipe Selfie Segmentation (`selfie_segmentation_solution_simd_wasm_bin.wasm`) and RNNoise (`rnnoise-vendor-s2Kj4xA3.js`) use WASM/SIMD for near-native client-side inference without server round-trips.
4. **CSS `clip-path` Timeline Waveform Scrubbing**:
   - The timeline audio waveform is rendered **once** onto two stacked `2890x40` canvases (`z-10` base + `z-20` active).
   - During playback, progress is animated by updating `clip-path: inset(0px ...)` on the `z-20` canvas rather than redrawing thousands of waveform bars per frame.
5. **Hybrid Template Preview Strategy**:
   - 59+ standard templates render lightweight static `.webp` thumbnails + `.mp4` hover previews from `/template-previews/`.
   - Flagship interactive motion-graphics templates (e.g. `Violet Funnel FX`) render live mini-canvases (`399x710` / `data-violet-funnel="thumbnail"`).

---

## 3. Editor Workspace, Timeline & Export Capabilities

- **Aspect Ratios**: `9:16`, `16:9`, `1:1`, `4:5`, `Orig`.
- **Framing Guides**: `None`, `Instagram Reels`, `YouTube Shorts`, `TikTok`.
- **Timeline Controls**:
  - `Line` vs `Word` granularity toggle, `Group` / `Para` / `1 Line` / `2 Lines` / `Sync` modes, Language selector (e.g. `Hinglish`), `Line Template` override, `Split Line at Playhead`, `Split into 2 parts on this frame`, `Frame` mode, `Magnetic Snap`, `Zoom` (`150%`), `SFX Audio Lane`, and `Original Audio` waveform.
- **Export Pipeline (`mediabunny-vendor` WebCodecs)**:
  - Resolutions: `Original`, `4K UHD`, `2K QHD`, `1080p FHD`, `720p HD`.
  - Video Formats: `MP4`, `WebM`.
  - Subtitle Formats: `.SRT`, `.VTT`.

---

## 4. Replication Checklist for Octavius Studio

1. **Compositor**: Implement the 7-layer z-index stack (Base Video -> Base Canvas -> Behind-Subject FX/Depth Canvas -> Segmented Subject Cutout Canvas with GPU `drop-shadow` aura -> Foreground 3D Tilt/FX Canvas -> Draggable HTML/Canvas Caption Layer -> Watermark/Guides).
2. **Masking**: Cache or run segmentation at preview resolution (`~608x1080` max) using SIMD WASM / GPU, and apply boundary glow via composited `drop-shadow` / shader pass.
3. **Timeline**: Render static waveform once and animate playhead progress via `clip-path` / scissor rect rather than per-frame sample redraws.
4. **Unified Preset Engine**: Store both standard Caption Templates and interactive Motion Graphics Templates under one schema with optional `motionGraphics` FX blocks (concept cards, palette tokens, depth aura, floating spheres, orbiting icons, ribbon glow).
