# Typography Rework — Phase 1T Glow Compositing Investigation

## Scope

1. Phase 1T keeps the Skia branch opt-in.
2. The legacy painter path stays unchanged.
3. Frozen fixtures and thresholds stay unchanged.
4. Phase 1T traces glow alpha through compositing only.

## Root cause found

1. Skia surface readback returns premultiplied BGRA bytes.
2. The composite loop unpremultiplies source colors correctly.
3. The loop writes premultiplied results into straight canvases.
4. Transparent GPU texture buffers receive darkened texels.
5. Halo texels store premultiplied bytes as straight bytes.
6. GPU sampling darkens halo color values in final frames.
7. Legacy compositing divides by output alpha correctly.
8. Legacy texels store straight colors with correct alpha.
9. Phase 1T writes straight-alpha source-over results.
10. The fix lives in the `skia_paint.rs` composite loop.

## Layer attribution after fix

1. Stroke-only fraction measures 0.92 percent before fix.
2. Shadow-only fraction measures 0.83 percent before fix.
3. Glow-only RMS improves from 5.10 to 3.46 after fix.
4. Glow-only fraction improves from 2.08 to 1.67 percent.
5. Combined effects RMS improves from 5.03 to 4.35.
6. Combined fraction improves from 2.14 to 1.71 percent.
7. Glow remains the sole fraction gate failure.
8. Exact fixtures stay passing after the fix.

## Residual analysis

1. Halo row samples differ by 8 to 16 red levels.
2. Skia mask edges sit fractionally versus legacy floored stamps.
3. Blurred alpha derivatives amplify subpixel edge shifts.
4. Sigma scaling worsens fraction at 1.5, 2.0, and 2.5.
5. Duplication worsens fraction from 2.08 to 2.21 percent.
6. No tested fractional alignment passes the 1.0 percent gate.
7. Mask-origin snapping remains the only known gate path.
8. Snapping contradicts the fractional preservation constraint.

## Acceptance results

1. Exact Bold 1080p measures RMS 4.75 and fraction 0.75 percent.
2. Exact Bold 4K measures RMS 2.37 and fraction 0.19 percent.
3. Object-form effects measure RMS 4.35 after fix.
4. Object-form fraction measures 1.71 percent after fix.
5. Glow halo unit test passes after fix.
6. All seven Skia painter tests pass in this run.
7. Stroke and shadow gates pass unchanged.

## Evidence

1. Frames live in `evidence/typo-phase1t/`.
2. Composite fix lives in `skia_paint.rs` readback loop.
3. Mask helper lives in `skia_paint.rs` `draw_blurred_blob`.
4. Temporary instrumentation stands removed after measurement.

## Verdicts per exit criterion

1. Compositing root cause: PASS, premultiplied-as-straight bug fixed.
2. Exact Bold 1080p gate: PASS at RMS 4.75.
3. Exact Bold 4K gate: PASS at RMS 2.37.
4. Object-form RMS gate: PASS at RMS 4.35.
5. Object-form fraction gate: FAIL at 1.71 percent.
6. Glow halo regression: PASS by unit test.
7. Legacy path unchanged: PASS by construction.
8. Adoption: PENDING waiver or snapping authorization.
