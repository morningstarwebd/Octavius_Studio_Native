# Adobe Premiere Pro — Competitive Research Evidence

Research date: 2026-12-22 (documented product versions not stated on marketing pages)

## Access & tooling limitations (recorded exactly)

- `websearch` (OpenCode Web Search): unavailable in this session — HTTP 402 "requires payment".
- `firecrawl_search`: unavailable in this session — the local Firecrawl server returned `CLOUD_ONLY` (HTTP 501).
- `helpx.adobe.com` (official Premiere Pro user guide): **blocked** to both fetch paths.
  - Firecrawl scrape of `https://helpx.adobe.com/premiere-pro/user-guide.html` → "Access Denied … Reference #18.5fc72c31…"
  - Firecrawl scrape of `https://helpx.adobe.com/premiere/desktop/organize-media/import-files/supported-file-formats.html` → "Access Denied"
  - `webfetch` of the user guide → "Unable to fetch https://helpx.adobe.com/premiere-pro/user-guide.html"
- Consequence: deep official specifications from the user guide could not be extracted. Evidence below comes from reachable official adobe.com product pages. Claims are high-level marketing-level descriptions and are labelled as such; detailed technical parity is `Unknown / insufficient evidence` where the guide was unreachable.

## Source register

| # | URL | Publisher | Product/version | Type |
|---|-----|-----------|-----------------|------|
| P1 | https://www.adobe.com/products/premiere.html | Adobe | Premiere (current) | Official product page |
| P2 | https://www.adobe.com/products/premiere/features.html | Adobe | Premiere (current) | Official features hub |
| P3 | https://www.adobe.com/products/premiere/video-effects | Adobe | Premiere (current) | Official feature page |
| P4 | https://www.adobe.com/products/premiere/edit-audio | Adobe | Premiere (current) | Official feature page |
| P5 | https://www.adobe.com/products/premiere/editing-and-trimming | Adobe | Premiere (current) | Official feature page (thin) |
| P6 | https://www.adobe.com/products/premiere/color-correction | Adobe | Premiere (current) | Official feature page (thin) |
| P7 | https://www.adobe.com/products/premiere/ai-video-editing | Adobe | Premiere (current) | Official feature page (thin) |
| P8 | https://blog.adobe.com/en/topics/premiere-pro | Adobe | Premiere (current) | Official blog topic index |
| P9 | https://helpx.adobe.com/premiere-pro/user-guide.html | Adobe | Premiere (current) | Official user guide — **unreachable** |

## Extracted evidence by category

### Editing & timeline
- Industry-standard editing tools; Text-Based Editing to "refine, reorder, and trim clips just like you'd edit a text document" (P1).
- Precise editing and trimming tooling advertised as "industry-standard trimming and editing capabilities" (P5, P2).
- Premiere on desktop and mobile plus a Premiere beta app (P1).

### Effects, transitions, masks, tracking
- "Over 100 modern, customizable effects and transitions" savable as presets (P1); features hub says "hundreds of built-in transitions and effects" (P2, P3).
- Effects are GPU-accelerated for real-time performance (P3).
- One-click subject isolation and tracking "including hair, hands, and faces" (P1); "AI Object Mask" and redesigned shape masks (P3).
- Compositing/tracking: keying, multi-take combination, object tracking; Dynamic Link to After Effects; Roto Brush referenced as an After Effects capability requiring an After Effects subscription (P3).

### Titles, graphics, captions
- Animated titles, captions and graphics from templates, customisable in-app (P1, P2).
- Captions can be translated into 20+ languages (P1).

### Colour
- "First-of-its-kind color grading system built from the ground up for video editors" (P1); color correction and grading tools (P2, P6).
- Detail beyond marketing copy could not be extracted (P6 thin; user guide blocked).

### Audio
- AI-powered audio cleanup: Enhance Speech, Automatic Click Remover, Reduce Rumble, DeHum, Reduce Noise (P4).
- Auto Ducking (AI lowers music under voices) (P4).
- Auto Match loudness matching across dialogue clips (P4).
- Essential Sound panel for dialogue restoration (P4).
- Voice separation: "separate overlapping voices with AI, put each voice on its own track" (P1, P4).
- Audio-track separation into speech/music/ambience/effects (P4).
- Generative sound effects and background audio from a prompt, with voice-shaped timing/intensity (P4, P1).
- Adobe Stock music access (75,000+ tracks claimed) inside Premiere (P4).
- Adobe Audition integration for advanced audio work (P4).

### AI
- AI Assistant: sort assets into bins, batch-rename clips, identify interview questions, assemble rough cuts (P1).
- Generative clip creation/extension using reference frames and third-party models (Firefly, Kling, Google Veo) (P1).
- Automated transcription, captioning, translation, reframing (P1).
- 25 monthly generative credits in the advertised plan bundle (P1).

### Export & delivery
- "Finalize and share videos fast without ever leaving Premiere" (P2).
- Detailed export format/spec matrix could not be extracted (user guide blocked).

### Ecosystem / deployment
- Creative Cloud integration with Photoshop, After Effects, Illustrator; fonts, templates, Stock; Frame.io for Creative Cloud (P1).
- Subscription product (Adobe Creative Cloud plans) (P1, P2).

## Explicit unknowns (need further sources)
- Exact codec/container support matrix, hardware encoding options, bit-depth and colour-management details.
- Exact effect/transition counts and names; which are GPU accelerated.
- Multicam, proxy, production/collaboration workflows.
- Multitrack limits, performance benchmarks.
- Free vs paid edition structure (Premiere is subscription-only as advertised).
