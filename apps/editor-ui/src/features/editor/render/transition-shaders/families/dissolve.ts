/**
 * transition-shaders/families/dissolve.ts
 */

import { shader } from "../types";

// ═════════════════════════════════════════════════════════════
// DISSOLVE FAMILY
// ═════════════════════════════════════════════════════════════

export const CROSS_DISSOLVE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Gamma-correct blending: sRGB → linear → blend → sRGB
  vec3 linearA = pow(a.rgb, vec3(2.2));
  vec3 linearB = pow(b.rgb, vec3(2.2));
  vec3 mixed = mix(linearA, linearB, u_progress);
  fragColor = vec4(pow(mixed, vec3(1.0 / 2.2)), 1.0);
}
`, {}, "Classic cross dissolve — gamma-correct linear blend between clips");

export const ADDITIVE_DISSOLVE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Additive dissolve (Premiere Pro-accurate): ADD pixel values together
  // Both clips at full intensity, highlights build up and clip
  // Formula: result = A * (1-progress) + B * progress + A * B (additive accumulation)
  // Simplified: result = A + B * progress (clamped to [0,1])
  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);
  // Additive: sum both clips, with B fading in via progress
  vec3 result = linearA + linearB * u_progress;
  // Clamp in linear space — highlights bloom/clip as in Premiere
  fragColor = vec4(linearToSrgb(clamp(result, 0.0, 1.0)), 1.0);
}
`, {}, "Additive dissolve — pixel values ADD together, highlights bloom and clip. A + B*progress");

export const NON_ADDITIVE_DISSOLVE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);

  // Non-additive dissolve: standard blend but with NORMALIZED weights
  // so total brightness is preserved (doesn't exceed the brighter of the two clips).
  //
  // Cross dissolve at midpoint: 0.5*A + 0.5*B — if both are bright, output is brighter
  // Non-additive: normalizes the weights so total contribution = 1.0, preventing buildup
  //
  // At progress=0.5: both clips contribute 50% but the pixel doesn't get brighter
  // This is different from cross dissolve where 0.5*A + 0.5*B can exceed max(A,B)

  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);

  float weightA = 1.0 - u_progress;
  float weightB = u_progress;

  // Normalize: if both weights are nonzero, scale so total = 1
  // This prevents the "bright flash" that cross dissolve has at midpoint
  float totalWeight = weightA + weightB;
  if (totalWeight > 0.0) {
    weightA /= totalWeight;
    weightB /= totalWeight;
  }

  // Per-pixel normalization: scale by the max luminance contribution
  // This ensures the output never exceeds the brighter of the two input pixels
  float lumA = luma(linearA);
  float lumB = luma(linearB);
  float blendedLum = luma(linearA * weightA + linearB * weightB);
  float maxLum = max(lumA, lumB);

  vec3 mixed = linearA * weightA + linearB * weightB;
  if (blendedLum > maxLum && blendedLum > 0.001) {
    mixed *= maxLum / blendedLum;
  }

  fragColor = vec4(linearToSrgb(mixed), 1.0);
}
`, {}, "Non-additive dissolve — normalized blend that preserves brightness, no additive buildup at midpoint");

export const FILM_DISSOLVE = shader(`
uniform float u_exposure; // 0–100, default 30 — controls how "film-like" the dissolve is
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);

  // Film dissolve mimics optical printer dissolves:
  // 1. Non-linear curve — dissolve accelerates through the middle (optical printer lamp response)
  // 2. Lifted blacks — film stock can't hold pure black during dissolves
  // 3. Compressed highlights — film stock response compresses bright areas
  // 4. Subtle warm shift — optical printer lamp color temperature
  // 5. Desaturation during the dissolve — saturation dip at midpoint

  // Optical printer curve: peaks early (faster brightening, slower fade-out)
  // Using a cubic ease-in that front-loads the dissolve
  float p = u_progress;
  float filmCurve = 1.0 - pow(1.0 - p, 3.0); // ease-out cubic (front-loaded)

  // Film stock response: lifted blacks, compressed highlights
  float lift = 0.03 * (1.0 - abs(2.0 * p - 1.0)); // peak at midpoint
  float compress = 0.95; // film stock can't reach pure white

  // Desaturation during dissolve midpoint
  float satDrop = 1.0 - 0.15 * sin(p * 3.14159); // 15% desaturation at midpoint

  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);

  // Blend with film curve
  vec3 mixed = mix(linearA, linearB, filmCurve);

  // Apply film stock characteristics
  mixed = mixed * compress + lift; // compress highlights, lift blacks

  // Desaturate at midpoint
  float lum = luma(mixed);
  mixed = mix(vec3(lum), mixed, satDrop);

  // Subtle warm shift (optical printer lamp — slight amber tint)
  float warmth = 0.02 * sin(p * 3.14159); // peaks at midpoint
  mixed.r += warmth;
  mixed.g += warmth * 0.5;

  // Blend strength — the film characteristics are strongest at the dissolve midpoint
  float strength = u_exposure / 100.0;
  vec3 straightMix = mix(linearA, linearB, p); // standard blend for comparison
  mixed = mix(straightMix, mixed, strength * sin(p * 3.14159));

  fragColor = vec4(linearToSrgb(clamp(mixed, 0.0, 1.0)), 1.0);
}
`, { u_exposure: 30 }, "Film dissolve — optical printer simulation with lifted blacks, compressed highlights, desaturation, warm shift");

export const DIP_TO_BLACK = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float halfP = u_progress * 2.0;
  if (u_progress < 0.5) {
    fragColor = vec4(a.rgb * (1.0 - halfP), 1.0);
  } else {
    fragColor = vec4(b.rgb * (halfP - 1.0), 1.0);
  }
}
`, {}, "Dip to black — both clips fade through black");

export const DIP_TO_WHITE = shader(`
uniform float u_dipColor_r;
uniform float u_dipColor_g;
uniform float u_dipColor_b;
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec3 dipColor = vec3(u_dipColor_r, u_dipColor_g, u_dipColor_b);
  // Gamma-correct blending through dip color
  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);
  vec3 linearDip = srgbToLinear(dipColor);
  float halfP = u_progress * 2.0;
  vec3 mixed;
  if (u_progress < 0.5) {
    mixed = mix(linearA, linearDip, halfP);
  } else {
    mixed = mix(linearDip, linearB, halfP - 1.0);
  }
  fragColor = vec4(linearToSrgb(mixed), 1.0);
}
`, { u_dipColor_r: 1.0, u_dipColor_g: 1.0, u_dipColor_b: 1.0 }, "Dip to white — gamma-correct blend through white/color");
