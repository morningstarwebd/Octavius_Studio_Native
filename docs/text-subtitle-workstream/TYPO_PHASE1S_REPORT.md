# Typography Rework — Phase 1S Blur Alignment Fix

## Scope

1. Phase 1S keeps the Skia branch opt-in.
2. The legacy painter path stays unchanged.
3. Frozen fixtures and thresholds stay unchanged.
4. Phase 1S aligns Skia blur masks with legacy masks.

## Implementation

1. `draw_blurred_blob` rasterizes blobs into alpha masks.
2. Fractional glyph origins stay preserved in mask rasterization.
3. The shared `blur_alpha_mask_f32` function blurs masks.
4. Sigma equals glow radius divided by two exactly.
5. Region padding equals glow radius plus two pixels.
6. Premultiplied BGRA mask images draw onto the canvas.
7. Shadow offsets round to integers matching legacy passes.
8. The helper lives in `skia_paint.rs`.

## Layer attribution

1. Stroke-only effects measure RMS 4.79 and fraction 0.92 percent.
2. Shadow-only effects measure RMS 4.72 and fraction 0.83 percent.
3. Glow-only effects measure RMS 5.10 and fraction 2.08 percent.
4. Glow dominates the object-form fraction residual fully.
5. Stroke and shadow layers pass fraction gates already.

## Alignment evidence

1. Legacy mask rows measure alpha 0.18 at distance four.
2. Legacy final pixels measure alpha 0.42 at distance four.
3. Legacy final glow exceeds the legacy mask profile.
4. Two render calls paint glow on separate buffers.
5. Final GPU texture compositing strengthens glow alpha.
6. Duplication improves RMS but worsens fraction to 2.21 percent.
7. Sigma multipliers 1.5, 2.0, and 2.5 worsen fraction.
8. No tested alignment passes the 1.0 percent gate.
9. Single-pass mask alignment remains the correct model.

## Acceptance results

1. Exact Bold 1080p measures RMS 4.72 and fraction 0.73 percent.
2. Exact Bold 4K measures RMS 2.36 and fraction 0.18 percent.
3. Object-form effects measure RMS 5.03 after alignment.
4. Object-form fraction measures 2.1393 percent after alignment.
5. Glow halo unit test passes after alignment.
6. All seven Skia painter tests pass in this run.
7. Exact Skia frame hash matches Phase 1R hash identically.

## Evidence

1. Frames live in `evidence/typo-phase1s/`.
2. Helper lives in `skia_paint.rs` function `draw_blurred_blob`.
3. Legacy mask rows come from temporary pipeline instrumentation.
4. Instrumentation code stands removed after measurement.

## Verdicts per exit criterion

1. Exact Bold 1080p gate: PASS at RMS 4.72.
2. Exact Bold 4K gate: PASS at RMS 2.36.
3. Object-form RMS gate: PASS at RMS 5.03.
4. Object-form fraction gate: FAIL at 2.1393 percent.
5. Glow halo regression: PASS by unit test.
6. Existing Skia tests: PASS seven of seven.
7. Legacy path unchanged: PASS by construction.
8. Adoption: PENDING user decision on fraction residual.
