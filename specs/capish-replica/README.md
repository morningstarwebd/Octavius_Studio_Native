# Capish Studio (`capish.in/editor`) — Replicable Architecture & Preset Specification

Reverse-engineered from live inspection of `https://www.capish.in/editor` (logged-in Capish Studio session) for replication inside **Octavius Studio**.

## Files in This Folder

| File | Purpose |
| :--- | :--- |
| [README.md](./README.md) | Overview, tech stack, asset origins, masking summary, and preset counts |
| [ARCHITECTURE_AND_MASKING.md](./ARCHITECTURE_AND_MASKING.md) | Exact 7-layer preview compositing stack, MediaPipe masking pipeline, performance tricks, and export/timeline mechanics |
| [presets-catalog.json](./presets-catalog.json) | Complete catalog of all 72 Templates, 31 In + 47 Out Transitions, 7 3D Presets, 4 Video Effects, 68/72 SFX, 3 Music tracks, 8 Audio Presets, and 4 Voice profiles |
| [caption-motion-schema.json](./caption-motion-schema.json) | Complete JSON Schema for Caption Templates, Motion Graphics FX, Transitions, 3D Transforms, and Audio/Voice settings |

---

## 1. High-Level Tech Stack

- **Frontend Framework**: React + Vite SPA (`index-wYFr6dJw.js`, `react-vendor-CkVs2zfV.js`, `motion-vendor-Bn3JOdqn.js`, `ui-vendor-Dqsss2bo.js`, `icons-vendor-CP0bJ1f4.js`), Tailwind CSS, `animate.min.css`.
- **Backend / Auth / Cloud Sync**: Supabase (`supabase-vendor-DEhR-P66.js`, `https://tlwouxvzpntsmsmvaayf.supabase.co/rest/v1/` with `capshot_user_projects` and `capshot_subscriptions`).
- **Client-Side Video Export & Muxing**: `mediabunny-vendor-Kni40__0.js` (WebCodecs-based client-side MP4/WebM muxing & rendering; supports `Original`, `4K UHD`, `2K QHD`, `1080p FHD`, `720p HD` in `MP4 / WebM`, plus `.SRT` and `.VTT`).
- **Client-Side Subject Masking**: `@mediapipe/selfie_segmentation@0.1.1675465747` (SIMD WASM + TFLite model).
- **Client-Side Voice Noise Suppression**: `rnnoise-vendor-s2Kj4xA3.js` (RNNoise WASM).

---

## 2. Where Assets Come From

| Asset Type | Origin / Endpoint | Format / Examples |
| :--- | :--- | :--- |
| **App Bundles** | `https://www.capish.in/assets/` | Vite JS chunks & CSS (`index-*.js`, `*-vendor-*.js`) |
| **Template Previews** | `https://www.capish.in/template-previews/` | `.webp` static thumbnails (59 observed) + `.mp4` hover previews |
| **Self-Hosted Fonts** | `https://www.capish.in/fonts/` | `template-fonts.css` + `.woff`, `.woff2`, `.ttf` (`EditorialGold-*`, `LiquidGold-*`, `SideJustified-*`, `NeonPulse-Nasalization.ttf`, `KomikaAxis.woff`, `AmberNeon-Hero.ttf`, `BrittanySignature.woff`, `BebasNeue-Regular.ttf`, `BluuNext-Bold.woff`, `ScarletVibes-GreatVibes.ttf`, `CapishCyberSciFi.woff`, `MrDafoe-Regular.ttf`, etc.) |
| **External Fonts & CSS** | `fonts.googleapis.com`, `fonts.gstatic.com`, `cdnjs.cloudflare.com` | Google Fonts stylesheets + `animate.min.css` |
| **SFX Audio** | `https://www.capish.in/sfx/` | `.mp3` files (e.g. `/sfx/whoosh.mp3`) |
| **ML Segmentation** | `https://cdn.jsdelivr.net/npm/@mediapipe/selfie_segmentation@0.1.1675465747/` | `selfie_segmentation_solution_simd_wasm_bin.wasm`, `simd_wasm_bin.js`, `selfie_segmentation.binarypb`, `selfie_segmentation.tflite` |
| **Watermark & Geo** | `https://www.capish.in/api/capshot/watermark`, `/api/geo`, `/watermark.mp4` | Project watermark config & video asset |
| **User Video Media** | Local `blob:https://www.capish.in/...` | Preloaded into browser memory (`preload="auto"`) |

---

## 3. Preset Counts Summary

| Category | Count | Notes |
| :--- | :--- | :--- |
| **Templates (Captions + Motion Graphics)** | **72** | Unified under `Templates · 72 presets` across 8 filters (`Popular`: 47, `Multiline`: 45, `Trending`: 44, `Behind the Person`: 11, `Editorial`: 8, `Neon & FX`: 2, `Real Estate`: 2, `Creators`: 1) |
| **Entrance Transitions (`In`)** | **31** | `Whole Line` or `Per Word`, plus `Dynamic Speech Timing` |
| **Exit Transitions (`Out`)** | **47** | `All`, `Featured`, `Fading`, `Sliding`, `Bouncing`, `Rotating`, `Special` |
| **Caption 3D Presets** | **7** | `Flat`, `Tilt Left`, `Tilt Right`, `Floor`, `Ceiling`, `Lean Back`, `Angled` |
| **Video Motion Effects** | **4** | `Off`, `Zoom In`, `Zoom Out`, `In & Out` |
| **Built-in SFX** | **72** | `All`, `Transitions`, `Impacts`, `UI`, `Foley`, `Imported` (+ custom import) |
| **Built-in Music Tracks** | **3** | `Night Pulse`, `Warm Keys`, `Paper Groove` (`16.00s` each) + custom import |
| **Audio Presets** | **8** | `Motion graphics` (5) + `Basic` (3) |
| **Studio Voice Enhancer Profiles** | **4** | `Studio Mic`, `Crowd Killer`, `Creator Punch`, `Natural Clean` |
