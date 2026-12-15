# Typography Rework — Phase 0E Skia Integration Qualification

## Scope

1. Phase 0E changes no production code.
2. Phase 0E keeps all prototype work under `tools/typography-bench/`.
3. Phase 0E upgrades no workspace dependency.
4. Phase 1 stays blocked behind this report.

## Workstream A — Shaping interoperability

1. rustybuzz dumps preserve glyph IDs, advances, offsets, and clusters.
2. TYPO-F09 merges 14 chars into 10 glyphs with shared clusters.
3. Weight 700 shaping widens advances versus weight 400.
4. Skia paths paint external runs without any reshaping step.
5. Skia TextBlob consumes external glyph IDs and fractional points.
6. The blob frame renders हिंदी क्षत्रिय correctly at 1080p.
7. Blob outlines use the default font instance at weight 700 shaping.
8. Advance and outline weights diverge in the blob test frame.
9. No Font variation setter surfaced in skia-safe 0.159 searches.
10. ParagraphBuilder output stays a separate category throughout.

## Workstream B — Path caching

1. Uncached F01 paint averages 5.53ms per frame.
2. Cached F01 paint averages 5.73ms per frame.
3. Caching records 1884 hits and 16 misses over 100 frames.
4. The cache holds 16 entries and 552 outline points.
5. Surface allocation dominates both timing modes.
6. The animated cached loop averages 7.83ms per frame.
7. Path caching shows no benefit at caption scale here.

## Workstream C — GPU qualification

1. skia-safe 0.159 exposes wgpu features for wgpu 30 and 31.
2. The workspace pins wgpu 0.19 in export and GPUI crates.
3. Graphite integration therefore needs a major wgpu upgrade.
4. Ganesh GL, Vulkan, and D3D features exist in the crate.
5. No GPU surface ran in this phase.
6. Upload, synchronization, and readback costs stay unmeasured.
7. Zero-copy sharing with wgpu 0.19 shows no practical path.

## Workstream D — Visual and performance

1. TYPO-F07 glow plus shadow averages 9.06ms per frame.
2. TYPO-F07 renders gold glow, dark shadow, and white fill.
3. TYPO-F09 at 4K averages 15.14ms with p95 at 31.15ms.
4. Gradient and stroke fixtures pass visual checks at 1080p.
5. Animated frames run inside the isolated prototype only.

## Workstream E — Application evidence

1. Manual editor captures at 1080p and 4K remain pending.
2. Export frames above 256px remain pending harness work.
3. Preview versus export parity stays unmeasured in the app.

## Evidence

1. Results live in `evidence/typo-phase0e/bench-results-qual.json`.
2. Frames live beside the results file in the same folder.
3. Phase 0 through 0D evidence stays unchanged.

## Decision inputs

1. Skia consumes external shaped runs through paths and blobs.
2. Skia CPU paint beats naive tiny-skia on identical work.
3. GPU integration needs a wgpu upgrade decision first.
4. Application parity evidence does not exist yet.
