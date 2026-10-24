/**
 * transition-shaders/families/film-impact-lights.ts
 */

import { shader } from "../types";

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — ESSENTIALS FAMILY
// ═════════════════════════════════════════════════════════════

export const FI_BLUR_TO_COLOR = shader(`
uniform float u_dipColor_r; // 0–1, default 0
uniform float u_dipColor_g; // 0–1, default 0
uniform float u_dipColor_b; // 0–1, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec3 dipColor = vec3(u_dipColor_r, u_dipColor_g, u_dipColor_b);
  float t = u_progress;

  // Blur to color: A blurs out to dip color, then B sharpens from it
  // Phase 1 (0-0.5): A progressively blurs and fades to dip color
  // Phase 2 (0.5-1): B sharpens from dip color

  float blurStrengthA = smoothstep(0.0, 0.5, t) * 12.0;
  float blurStrengthB = smoothstep(0.5, 1.0, t) * 12.0;

  // Gaussian-like disc blur for A
  vec3 blurredA = vec3(0.0);
  float totalA = 0.0;
  for (int i = -6; i <= 6; i++) {
    for (int j = -6; j <= 6; j++) {
      float w = exp(-float(i*i + j*j) / 18.0);
      vec2 off = vec2(float(i), float(j)) * blurStrengthA / u_resolution;
      blurredA += texture(u_textureA, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
      totalA += w;
    }
  }
  blurredA /= totalA;

  // Blur for B (reverses — sharpens from blurred)
  vec3 blurredB = vec3(0.0);
  float totalB = 0.0;
  for (int i = -6; i <= 6; i++) {
    for (int j = -6; j <= 6; j++) {
      float w = exp(-float(i*i + j*j) / 18.0);
      vec2 off = vec2(float(i), float(j)) * blurStrengthB / u_resolution;
      blurredB += texture(u_textureB, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
      totalB += w;
    }
  }
  blurredB /= totalB;

  // Phase 1: blurred A fades to dip color
  // Phase 2: dip color sharpens to B
  vec3 colorA = mix(blurredA, dipColor, smoothstep(0.0, 0.5, t));
  vec3 colorB = mix(dipColor, mix(blurredB, b.rgb, smoothstep(0.5, 1.0, t)), smoothstep(0.5, 0.6, t));

  fragColor = vec4(t < 0.5 ? colorA : colorB, 1.0);
}
`, { u_dipColor_r: 0.0, u_dipColor_g: 0.0, u_dipColor_b: 0.0 }, "FI: Blur to Color — gaussian blur to solid color dip");

export const FI_BURN_CHROMA = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Chromatic burn: color-shifted dissolve with heat distortion
  float t = u_progress;
  // Heat distortion
  float heat = sin(v_uv.y * 30.0 + t * 20.0) * 0.005 * sin(t * 3.14159265);
  vec2 uvA = v_uv + vec2(heat, heat * 0.5);
  vec2 uvB = v_uv - vec2(heat * 0.3, heat);
  vec4 aDistort = texture(u_textureA, clamp(uvA, 0.0, 1.0));
  vec4 bDistort = texture(u_textureB, clamp(uvB, 0.0, 1.0));
  // Chromatic aberration during burn
  float ca = sin(t * 3.14159265) * 0.015;
  float r = texture(u_textureA, clamp(uvA + vec2(ca, 0.0), 0.0, 1.0)).r;
  float g = aDistort.g;
  float bl = texture(u_textureA, clamp(uvA - vec2(ca, 0.0), 0.0, 1.0)).b;
  aDistort = vec4(r, g, bl, 1.0);
  // Luminance-based dissolve
  float burn = smoothstep(0.3, 0.7, t);
  fragColor = mix(aDistort, bDistort, burn);
  // Burn glow
  float glowEdge = abs(sin(t * 3.14159265)) * 0.3;
  fragColor.rgb += vec3(1.0, 0.5, 0.1) * glowEdge * (1.0 - abs(t - 0.5) * 2.0) * 0.2;
  fragColor.a = 1.0;
}
`, {}, "FI: Burn Chroma — chromatic burn through transition");

export const FI_CHAOS = shader(`
uniform float u_easing; // placeholder
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Chaos: random pixel scatter with temporal noise
  // ihash (SHARED_HEADER): deterministic cross-backend hashing so scatter
  // offsets and block switching match the native export exactly.
  float t = u_progress;
  float scatter = sin(t * 3.14159265); // peaks at middle
  // Multi-scale random displacement
  float n1 = ihash(v_uv * u_resolution + t * 100.0);
  float n2 = ihash(v_uv * 200.0 + t * 50.0);
  float n3 = ihash(v_uv * 50.0 + t * 200.0);
  vec2 offset = vec2(n1 - 0.5, n2 - 0.5) * scatter * 0.1;
  // Random block switching
  vec2 grid = floor(v_uv * 20.0);
  float blockSwitch = ihash(grid + floor(t * 40.0));
  vec4 aScatter = texture(u_textureA, clamp(v_uv + offset, 0.0, 1.0));
  vec4 bScatter = texture(u_textureB, clamp(v_uv - offset * 0.5, 0.0, 1.0));
  // Mix based on block chaos
  float chaos = step(0.5 + (0.5 - t) * 0.3, blockSwitch);
  fragColor = mix(aScatter, bScatter, chaos * smoothstep(0.1, 0.9, t) + smoothstep(0.3, 0.7, t) * (1.0 - chaos));
  fragColor.a = 1.0;
}
`, {}, "FI: Chaos — random chaotic pixel scatter");

export const FI_MOSAIC_IMPACT = shader(`
uniform float u_blockSize; // 1–200 px, default 30
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Mosaic: pixelation builds up then dissolves
  float t = u_progress;
  float blockSize = u_blockSize;
  // Pixelation amount peaks at middle
  float pixelAmount = sin(t * 3.14159265) * blockSize;
  float pixels = max(1.0, u_resolution.x / max(pixelAmount, 1.0));
  // Pixelate UV
  vec2 pixelUV = floor(v_uv * pixels) / pixels + 0.5 / pixels;
  vec4 aPixel = texture(u_textureA, pixelUV);
  vec4 bPixel = texture(u_textureB, pixelUV);
  // Cross dissolve the pixelated frames
  float dissolve = smoothstep(0.3, 0.7, t);
  fragColor = mix(aPixel, bPixel, dissolve);
  fragColor.a = 1.0;
}
`, { u_blockSize: 30 }, "FI: Mosaic Impact — pixelation builds and dissolves");

export const FI_STAR_WIPE = shader(`
uniform float u_points; // 3–12, default 5
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Star-shaped wipe
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  float theta = atan(center.y, center.x);
  // Star shape: alternating inner/outer radius
  float points = u_points;
  float anglePerPoint = 3.14159265 / points;
  float relAngle = mod(theta + 3.14159265, anglePerPoint * 2.0);
  float starR = relAngle < anglePerPoint
    ? mix(0.3, 0.5, relAngle / anglePerPoint)
    : mix(0.5, 0.3, (relAngle - anglePerPoint) / anglePerPoint);
  // Scale star by progress
  float maxR = 0.7;
  float threshold = starR * u_progress * maxR;
  float edge = step(r, threshold);
  // Softness on edge
  float softEdge = smoothstep(threshold - 0.02, threshold + 0.02, r);
  fragColor = mix(a, b, softEdge);
  fragColor.a = 1.0;
}
`, { u_points: 5 }, "FI: Star Wipe — star-shaped wipe");

export const FI_STRETCH = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;

  // Stretch: clip A stretches horizontally and pulls away, B is revealed underneath
  // Like a rubber band snap — stretches then releases

  // Stretch curve: fast stretch, then snap back
  float stretchCurve = sin(t * 3.14159265);
  float stretchX = 1.0 + stretchCurve * 0.8;

  // A stretches and slides to the left
  vec2 uvA = v_uv;
  uvA.x = (uvA.x - 0.5) / stretchX + 0.5;
  uvA.x -= t * 1.5; // slides off-screen to the left

  // B is revealed behind — slight reverse stretch for continuity
  vec2 uvB = v_uv;
  float bStretch = 1.0 + (1.0 - t) * 0.2;
  uvB.x = (uvB.x - 0.5) / bStretch + 0.5;

  bool aIn = uvA.x >= -0.1 && uvA.x <= 1.1;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0;

  if (aIn && t < 0.95) {
    // Show stretched A
    vec4 cA = texture(u_textureA, clamp(uvA, 0.0, 1.0));
    // Feathered edge at the stretch boundary
    float edgeFade = smoothstep(-0.1, 0.0, uvA.x) * smoothstep(1.1, 1.0, uvA.x);
    cA.rgb *= edgeFade;
    // Blend over B where A is transparent
    vec4 cB = bIn ? texture(u_textureB, uvB) : b;
    fragColor = mix(cB, cA, edgeFade);
  } else {
    fragColor = bIn ? texture(u_textureB, uvB) : b;
  }
  fragColor.a = 1.0;
}
`, {}, "FI: Stretch — rubber-band stretch with snap");

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — LIGHTS & BLURS FAMILY
// ═════════════════════════════════════════════════════════════

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — SMART TOOLS FAMILY
// ═════════════════════════════════════════════════════════════

export const FI_MOTION_CAMERA = shader(`
uniform float u_cameraMove; // 0=dolly-in, 1=dolly-out, 2=pan-left, 3=pan-right, 4=tilt-up, 5=tilt-down
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;

  // Smooth ease-in-out with slight overshoot for cinematic camera feel
  float eased = t < 0.5
    ? 4.0 * t * t * t
    : 1.0 - pow(-2.0 * t + 2.0, 3.0) / 2.0;

  vec2 uvA = v_uv;
  vec2 uvB = v_uv;

  // Stronger movement for visible camera motion
  if (u_cameraMove < 0.5) {
    // Dolly in: A zooms in, B starts zoomed out
    float scaleA = 1.0 + eased * 0.8;
    float scaleB = 1.0 + (1.0 - eased) * 0.8;
    uvA = (v_uv - 0.5) / scaleA + 0.5;
    uvB = (v_uv - 0.5) / scaleB + 0.5;
  } else if (u_cameraMove < 1.5) {
    // Dolly out: A zooms out, B zooms in
    float scaleA = 1.0 + (1.0 - eased) * 0.8;
    float scaleB = 1.0 + eased * 0.8;
    uvA = (v_uv - 0.5) / scaleA + 0.5;
    uvB = (v_uv - 0.5) / scaleB + 0.5;
  } else if (u_cameraMove < 2.5) {
    // Pan left: A slides left, B enters from right
    uvA.x += eased * 0.5;
    uvB.x += (eased - 1.0) * 0.5;
  } else if (u_cameraMove < 3.5) {
    // Pan right: A slides right, B enters from left
    uvA.x -= eased * 0.5;
    uvB.x -= (eased - 1.0) * 0.5;
  } else if (u_cameraMove < 4.5) {
    // Tilt up: A moves up, B enters from bottom
    uvA.y += eased * 0.5;
    uvB.y += (eased - 1.0) * 0.5;
  } else {
    // Tilt down: A moves down, B enters from top
    uvA.y -= eased * 0.5;
    uvB.y -= (eased - 1.0) * 0.5;
  }

  bool aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  vec4 cA = aIn ? texture(u_textureA, uvA) : vec4(0.0);
  vec4 cB = bIn ? texture(u_textureB, uvB) : vec4(0.0);

  // Hard cut at midpoint — camera movement on both sides
  float cut = step(0.5, t);
  fragColor = cut < 0.5 ? cA : cB;
  fragColor.a = 1.0;
}
`, { u_cameraMove: 0 }, "FI: Motion Camera — cinematic camera movement with hard cut");

export const FI_MOTION_TWEEN = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  // Smooth tween: ease-in-out scale + position morph
  float eased = t * t * (3.0 - 2.0 * t);
  // A scales down and shifts left
  float scaleA = 1.0 - eased * 0.15;
  vec2 uvA = (v_uv - 0.5) / scaleA + 0.5;
  uvA.x += eased * 0.1;
  // B scales up from slightly smaller
  float scaleB = 0.85 + eased * 0.15;
  vec2 uvB = (v_uv - 0.5) / scaleB + 0.5;
  uvB.x -= (1.0 - eased) * 0.1;
  bool aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  vec4 cA = aIn ? texture(u_textureA, uvA) : vec4(0.0);
  vec4 cB = bIn ? texture(u_textureB, uvB) : vec4(0.0);
  float dissolve = smoothstep(0.2, 0.8, t);
  fragColor = mix(cA, cB, dissolve);
  fragColor.a = 1.0;
}
`, {}, "FI: Motion Tween — morphs between clip positions using tween curves");

export const FI_SHAPE_FLOW = shader(`
uniform float u_shape; // 0=circle, 1=star, 2=diamond, 3=heart
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  float theta = atan(center.y, center.x);
  float shapeR = 0.5;
  if (u_shape < 0.5) {
    // Circle
    shapeR = 0.5;
  } else if (u_shape < 1.5) {
    // Star (5-point)
    float anglePerPoint = 3.14159265 / 5.0;
    float relAngle = mod(theta + 3.14159265, anglePerPoint * 2.0);
    shapeR = relAngle < anglePerPoint
      ? mix(0.25, 0.5, relAngle / anglePerPoint)
      : mix(0.5, 0.25, (relAngle - anglePerPoint) / anglePerPoint);
  } else if (u_shape < 2.5) {
    // Diamond
    shapeR = 0.5 / (abs(cos(theta)) + abs(sin(theta)));
  } else {
    // Heart
    float sp = sin(theta);
    float cp = cos(theta);
    float heartR = 0.3 * (2.0 - sp - abs(cp));
    shapeR = heartR;
  }
  // Scale shape by progress
  float threshold = shapeR * t * 1.5;
  float edge = smoothstep(threshold - 0.02, threshold + 0.02, r);
  fragColor = mix(b, a, edge);
  fragColor.a = 1.0;
}
`, { u_shape: 0 }, "FI: Shape Flow — custom shape matte wipe between clips");
