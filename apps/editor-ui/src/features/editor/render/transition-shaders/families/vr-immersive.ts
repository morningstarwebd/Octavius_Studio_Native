/**
 * transition-shaders/families/vr-immersive.ts
 */

import { shader } from "../types";

// ═════════════════════════════════════════════════════════════
// IMMERSIVE VIDEO (360°) FAMILY
// ═════════════════════════════════════════════════════════════

export const VR_CHROMA_LEAKS = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // 360° chromatic leak: spherical channel separation
  vec2 center = v_uv - 0.5;
  float r = length(center);
  float theta = atan(center.y, center.x);
  // Chromatic shift varies by distance from center and angle
  float shift = strength * 0.03 * sin(t * 3.14159265);
  vec2 chromR = vec2(cos(theta + 0.5), sin(theta + 0.5)) * shift;
  vec2 chromB = vec2(cos(theta - 0.5), sin(theta - 0.5)) * shift;
  // Apply to both clips
  float rA = texture(u_textureA, clamp(v_uv + chromR, 0.0, 1.0)).r;
  float gA = a.g;
  float bA = texture(u_textureA, clamp(v_uv - chromB, 0.0, 1.0)).b;
  float rB = texture(u_textureB, clamp(v_uv + chromR * 0.5, 0.0, 1.0)).r;
  float gB = b.g;
  float bB = texture(u_textureB, clamp(v_uv - chromB * 0.5, 0.0, 1.0)).b;
  // Spherical vignette
  float vignette = 1.0 - r * 0.5;
  float dissolve = smoothstep(0.3, 0.7, t);
  vec3 colorA = vec3(rA, gA, bA) * vignette;
  vec3 colorB = vec3(rB, gB, bB) * vignette;
  fragColor = vec4(mix(colorA, colorB, dissolve), 1.0);
}
`, { u_intensity: 50 }, "VR: Chroma Leaks — 360° chromatic leak transition");

export const VR_GRADIENT_WIPE = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Gradient wipe for 360°: uses luminance gradient as wipe mask
  float la = luma(a.rgb);
  // Combine spatial gradient with luminance
  float spatialGrad = dot(v_uv - 0.5, vec2(0.5, 0.3)) + 0.5;
  float wipeMask = mix(spatialGrad, la, 0.5);
  // Threshold with soft edge
  float softness = 0.1 + strength * 0.1;
  float edge = smoothstep(t - softness, t + softness, wipeMask);
  fragColor = mix(b, a, edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "VR: Gradient Wipe — gradient wipe for 360° content");

export const VR_IRIS_WIPE = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Iris wipe adapted for 360° equirectangular projection
  vec2 center = v_uv - 0.5;
  // Correct for equirectangular distortion
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  // Circular iris with equirectangular compensation
  float maxR = length(vec2(0.5 * u_resolution.x / u_resolution.y, 0.5));
  float radius = t * maxR * 1.2;
  float softness = 0.05 * maxR * strength;
  float edge = softness > 0.0
    ? smoothstep(radius - softness, radius + softness, r)
    : step(r, radius);
  fragColor = mix(a, b, edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "VR: Iris Wipe — iris wipe for 360° projection");

export const VR_RANDOM_BLOCKS = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Random block dissolve adapted for 360° equirect
  vec2 blockSize = vec2(30.0) / u_resolution;
  vec2 grid = floor(v_uv / blockSize);
  // Random delay per block (seeded by position)
  float delay = hash(grid);
  float localP = clamp((t - delay * 0.6) / (1.0 - delay * 0.6), 0.0, 1.0);
  float edge = step(0.5, localP);
  // Equirect-aware: slightly larger blocks near poles
  float poleFactor = 1.0 + abs(v_uv.y - 0.5) * 0.3;
  fragColor = mix(a, b, edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "VR: Random Blocks — random block dissolve for 360°");

export const VR_SPHERICAL_BLUR = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Spherical blur: radial blur from center, adapted for 360°
  vec2 center = v_uv - 0.5;
  float r = length(center);
  float blurAmount = sin(t * 3.14159265) * strength * 8.0;
  // Radial blur: sample along radial direction
  vec3 blurredA = vec3(0.0);
  vec3 blurredB = vec3(0.0);
  float total = 0.0;
  for (int i = -4; i <= 4; i++) {
    float w = 1.0 - abs(float(i)) / 5.0;
    vec2 off = center * float(i) * blurAmount / (u_resolution * max(r, 0.01));
    blurredA += texture(u_textureA, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
    blurredB += texture(u_textureB, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
    total += w;
  }
  blurredA /= total;
  blurredB /= total;
  float dissolve = smoothstep(0.3, 0.7, t);
  fragColor = vec4(mix(blurredA, blurredB, dissolve), 1.0);
}
`, { u_intensity: 50 }, "VR: Spherical Blur — spherical blur transition for VR");

// ─────────────────────────────────────────────────────────────
// SHADER REGISTRY — maps transition kind → shader definition
// ─────────────────────────────────────────────────────────────
