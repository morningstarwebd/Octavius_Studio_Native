# Octavius Studio — Mask Intelligence Engine: Product & Architecture Specification

**Document:** `docs/20_SUBSYSTEM_SPECS/features/keyframes-masks/MASK_INTELLIGENCE_PRODUCT_SPEC.md`  
**Status:** Approved Architecture Specification  
**Version:** 1.0.0  
**Date:** October 31, 2026  

---

## 1. Executive Summary & Vision

The **Mask Intelligence Engine** in Octavius Studio provides a unified, production-grade masking, rotoscoping, and object-tracking system designed for native desktop performance. It brings together classical geometric vector masking (Bézier curves, rectangles, ellipses) and promptable neural object segmentation (EfficientSAM-Ti, MobileSAM) into a single, cohesive, offline architecture.

### Non-Negotiable Core Tenets:
1. **100% Offline Execution:** Zero cloud dependencies, zero external paid APIs, and zero network calls during segmentation or tracking.
2. **Zero Python Footprint:** Native C++/Rust/DirectML/ONNX execution. No bundled Python runtimes or subprocess wrappers.
3. **Single Authoritative Core:** Geometry math, SDF rasterization, temporal tracking, and keyframe curve evaluation run authoritatively in Rust (`ner-mask-intel`, `ner-curves`, `ner-evaluation`).
4. **First-Class Reusable Mask Assets:** A mask is an independent project asset (`maskAssetId`) that can be simultaneously bound to multiple clip effects (e.g. Blur, Brightness, Color Grading) without duplicating geometry or matte buffers.
5. **Non-Destructive Workflow:** Interactive prompt selections, temporal motion tracking, and direct painted matte corrections live in independent layers so re-inferring a frame does not erase manual painting on adjacent frames.

---

## 2. Core Architecture & Data Models

### 2.1 The Unified Mask Asset Model (`ner_mask_intel::MaskAsset`)
```text
Project State
  ├── maskAssets: Map<AssetId, MaskAsset>
  │     ├── id: "asset-hero-subject"
  │     ├── revision: 3
  │     ├── source: MaskSource::Segmentation / Geometry / Tracked
  │     ├── matteSettings: { feather, expansion, invert, combine }
  │     └── trackingSettings: { method, quality, searchWindow }
  │
  └── Clips & Effects
        ├── Clip (Opacity Mask)      ──> references maskAssetId: "asset-hero-subject"
        ├── Effect 1 (Lumetri Color)  ──> references maskAssetId: "asset-hero-subject"
        └── Effect 2 (Gaussian Blur)  ──> references maskAssetId: "asset-hero-subject"
```

### 2.2 Concurrency & Evaluation Scoping (`MaskAssetScope`)
To ensure thread safety during parallel preview and export rendering (via Rayon and worker thread pools), mask assets are evaluated within a strictly scoped RAII guard:
- **`MaskAssetScope`:** Captures and restores active mask context on enter/drop.
- **Nested Clip Safety:** Inner/compound clip evaluations save the parent asset context and restore it upon completion.
- **Error Unwinding:** In case of early returns or evaluation faults, the RAII guard automatically cleans up context, preventing asset leaks across frames.
- **Thread Isolation:** Evaluated via independent thread-local storage per worker thread; concurrent threads cannot overwrite or inspect each other's active assets.

---

## 3. Intelligent Selection & Offline Neural Models

### 3.1 Model Candidate Matrix & Licensing

| Model | Architecture | Role | License | Weights Size | Offline Viability |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **EfficientSAM-Ti** | Lightweight ViT-Ti Encoder + SAM Decoder | Interactive Click/Box Segmentation | **Apache-2.0** | ~38 MB | **Primary Production Model** |
| **MobileSAM** | TinyViT Encoder + SAM Decoder | Interactive Prompt Segmentation | **Apache-2.0** | ~40 MB | **Alternative Model** |
| **Cutie VOS** | Cascade Memory Network | Video Object Propagation | **MIT** | ~50 MB | **Temporal Tracking Model** |
| **SAM 2 / SAM 3** | Large ViT Foundation | High-End Workstation Reference | Commercial Restrictions | 350 MB+ | Future Optional Pack |

### 3.2 Promptable Interaction Protocol
- **Positive Points (`+`):** Spatial coordinate `[x, y]` attracting the segmentation mask to the target object.
- **Negative Points (`-`):** Spatial coordinate `[x, y]` suppressing background or adjacent objects.
- **Bounding Boxes:** Hard spatial bounding `[x, y, w, h]` constraining segmentation inference.
- **Pixel-Level Alpha Matte:** Output is a continuous 8-bit soft-alpha matte (`MatteFormat::R8Unorm` in `[0..255]`), accurately capturing translucent edges and motion blur without geometric polygon approximation.

---

## 4. Tracking & Temporal Lifecycle State Machine

The tracking engine explicitly differentiates between classical affine motion tracking and neural video object propagation.

```mermaid
stateDiagram-v2
    [*] --> Tracking: Initial Frame Tracked
    Tracking --> NeedsReview: Confidence Drops (0.50 - 0.75)
    NeedsReview --> Tracking: Confidence Restored
    Tracking --> Occluded: Target Disappears (Velocity Projected)
    NeedsReview --> Occluded: Target Disappears
    Occluded --> Reacquiring: Target Boundary Re-emerges (within 5 frames)
    Reacquiring --> Tracking: Seed Feature Match Confirmed
    Occluded --> Lost: Occlusion Exceeds 5 Frames
    Lost --> [*]: User Correction Required
```

### 4.1 Classical Affine Tracker vs Neural Propagation
- **Classical Tracker:** Uses Shi-Tomasi feature corner detection, pyramidal Lucas-Kanade optical flow, and RANSAC 6-scalar affine matrix estimation. Writes keyframe tracks (`mask.{id}.a|b|c|d|tx|ty`).
- **Neural Propagation:** Uses patch-based motion estimation, boundary centroid drift checking, and memory-assisted contour tracking.

---

## 5. UI Integration & User Experience

All functionality is seamlessly integrated into Octavius Studio's existing interface:
1. **Effect Inspector (Mask Section):**
   - Toggle between **Intelligent Selection (AI)** and **Manual Vector Masks**.
   - One-click **Positive (+)** and **Negative (-)** prompt selection buttons.
   - **Generate / Regenerate** buttons with active progress spinners.
   - **Track Forward / Backward / Both** controls with pause/cancel capability.
   - Real-time status indicators displaying tracking state (`Tracking`, `Needs Review`, `Occluded`, `Lost`).
   - **Reuse Asset** button allowing instant sharing of the generated mask with any other effect on the clip or timeline.
2. **Preview Viewer Overlay:**
   - Interactive prompt pins rendered on canvas with distinct color coding (Emerald for Positive, Rose for Negative).
   - Real-time Bézier curve control handles with Catmull-Rom auto-tangents.

---

## 6. Resource & Hardware Targets

- **Baseline Target:** 8 GB RAM / Intel Core i5 / GTX 1650 or modern integrated GPU (DirectML).
- **Execution Providers:** DirectML (Windows GPU acceleration) with automatic, transparent CPU fallback.
- **Memory Controls:** Bounded matte frame caches, disk-backed LRU storage, and automatic model weight unloading when idle.
