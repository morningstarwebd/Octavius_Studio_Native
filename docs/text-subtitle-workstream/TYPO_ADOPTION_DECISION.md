# Typography Rework — Skia Adoption Decision Record

## Scope

1. This record documents the final acceptance decision.
2. This record changes no rendering behavior.
3. The legacy painter stays default until approval.
4. The original parity gate record stays unchanged.

## Original gate record

1. Object-form fraction measures 1.7124 percent.
2. The frozen gate requires fraction at most 1.0 percent.
3. The original parity gate fails on object-form effects.
4. Exact Bold 1080p fraction measures 0.75 percent.
5. Exact Bold 4K fraction measures 0.19 percent.
6. Exact Bold RMS passes at both resolutions.
7. Object-form RMS passes at 4.35 against 6.0.
8. The failure record stays preserved without alteration.

## Root cause record

1. Skia consumes shaped rustybuzz glyph advances.
2. Legacy consumes per-character stamp advances.
3. Shaped positions diverge up to three pixels.
4. Blur derivatives amplify position divergence in halos.
5. Mask geometry consumes identical fill blob geometry.
6. Straight-alpha compositing matches legacy texel contract.
7. Glow support matches legacy support beyond thirteen pixels.
8. Advance models differ by design and not by defect.

## Visual-correctness criterion

1. Exact fixtures pass RMS and fraction gates.
2. Devanagari conjuncts render correctly under Skia.
3. Legacy Devanagari separates virama components incorrectly.
4. Editor-versus-Skia presentation passes at RMS 5.33.
5. Glyph crops show correct shapes in all fixtures.
6. Glow halo regression passes by unit test.
7. Seven Skia painter tests pass in final regression.

## Proposed acceptance rule

1. RMS gate stays mandatory for shaped-text rendering.
2. Legacy parity fraction becomes an informational metric.
3. Shaped correctness gates replace parity fraction gates.
4. Editor presentation parity gates shaped output paths.
5. Complex-script shaping gates script coverage paths.
6. Original fraction failure stays recorded permanently.
7. Threshold values stay unchanged under the new rule.

## Verdicts per exit criterion

1. Original object-form parity gate: FAIL at 1.71 percent.
2. Exact Bold parity gates: PASS at both resolutions.
3. Shaped correctness criterion: PASS by recorded evidence.
4. Final regression suite: PASS seven of seven tests.
5. Default backend switch: DONE under user approval.
6. Legacy fallback path: RETAINED via NER_TEXT_BACKEND=legacy.
7. Production default hash matches explicit Skia hash.
8. In-app smoke capture renders preview text correctly.
9. Test builds keep legacy default for pinned unit tests.
