/**
 * transition-shaders/families/slides.ts
 */

import { shader } from "../types";

// ═════════════════════════════════════════════════════════════
// SLIDE / PUSH FAMILY
// ═════════════════════════════════════════════════════════════

export const SLIDE = shader(`
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
void main() {
  vec2 uv = v_uv;
  float dx = 0.0, dy = 0.0;
  if (u_direction < 0.5)       dx = u_progress;
  else if (u_direction < 1.5)  dx = -u_progress;
  else if (u_direction < 2.5)  dy = u_progress;
  else                         dy = -u_progress;
  // Clip A slides out
  vec2 uvA = uv - vec2(dx, dy);
  vec2 uvB = uv - vec2(dx, dy) + vec2(
    u_direction < 0.5 ? -1.0 : u_direction < 1.5 ? 1.0 : 0.0,
    u_direction < 2.5 ? (u_direction < 1.5 ? 0.0 : -1.0) : 1.0
  );
  // Simpler: just offset both clips
  vec4 a = texture(u_textureA, uv + vec2(dx, dy));
  vec4 b = texture(u_textureB, uv + vec2(dx, dy) - vec2(
    u_direction < 0.5 ? 1.0 : u_direction < 1.5 ? -1.0 : 0.0,
    u_direction >= 2.0 ? (u_direction < 2.5 ? 1.0 : -1.0) : 0.0
  ));
  // Blend based on which is in bounds
  bool aInBounds = (uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0);
  vec4 colorA = (uv.x - dx >= 0.0 && uv.x - dx <= 1.0) ? texture(u_textureA, vec2(uv.x - dx, uv.y)) : vec4(0.0);
  vec4 colorB;
  if (u_direction < 0.5) {
    colorB = (uv.x - dx + 1.0 >= 0.0 && uv.x - dx + 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x - dx + 1.0, uv.y)) : vec4(0.0);
  } else if (u_direction < 1.5) {
    colorB = (uv.x - dx - 1.0 >= 0.0 && uv.x - dx - 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x - dx - 1.0, uv.y)) : vec4(0.0);
  } else if (u_direction < 2.5) {
    colorB = (uv.y - dy + 1.0 >= 0.0 && uv.y - dy + 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x, uv.y - dy + 1.0)) : vec4(0.0);
  } else {
    colorB = (uv.y - dy - 1.0 >= 0.0 && uv.y - dy - 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x, uv.y - dy - 1.0)) : vec4(0.0);
  }
  fragColor = u_direction < 0.5 || u_direction < 1.5
    ? (uv.x < dx ? colorB : colorA)
    : (uv.y < dy ? colorB : colorA);
}
`, { u_direction: 1 }, "Slide — new clip slides over old clip");

export const PUSH = shader(`
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
void main() {
  vec4 a, b;
  if (u_direction < 0.5) {
    // Push from left: A moves right, B enters from left
    float off = u_progress;
    a = (v_uv.x - off >= 0.0 && v_uv.x - off <= 1.0) ? texture(u_textureA, vec2(v_uv.x - off, v_uv.y)) : vec4(0.0);
    b = (v_uv.x + 1.0 - off >= 0.0 && v_uv.x + 1.0 - off <= 1.0) ? texture(u_textureB, vec2(v_uv.x + 1.0 - off, v_uv.y)) : vec4(0.0);
  } else if (u_direction < 1.5) {
    float off = u_progress;
    a = (v_uv.x + off >= 0.0 && v_uv.x + off <= 1.0) ? texture(u_textureA, vec2(v_uv.x + off, v_uv.y)) : vec4(0.0);
    b = (v_uv.x - 1.0 + off >= 0.0 && v_uv.x - 1.0 + off <= 1.0) ? texture(u_textureB, vec2(v_uv.x - 1.0 + off, v_uv.y)) : vec4(0.0);
  } else if (u_direction < 2.5) {
    float off = u_progress;
    a = (v_uv.y - off >= 0.0 && v_uv.y - off <= 1.0) ? texture(u_textureA, vec2(v_uv.x, v_uv.y - off)) : vec4(0.0);
    b = (v_uv.y + 1.0 - off >= 0.0 && v_uv.y + 1.0 - off <= 1.0) ? texture(u_textureB, vec2(v_uv.x, v_uv.y + 1.0 - off)) : vec4(0.0);
  } else {
    float off = u_progress;
    a = (v_uv.y + off >= 0.0 && v_uv.y + off <= 1.0) ? texture(u_textureA, vec2(v_uv.x, v_uv.y + off)) : vec4(0.0);
    b = (v_uv.y - 1.0 + off >= 0.0 && v_uv.y - 1.0 + off <= 1.0) ? texture(u_textureB, vec2(v_uv.x, v_uv.y - 1.0 + off)) : vec4(0.0);
  }
  fragColor = a + b;
  fragColor.a = 1.0;
}
`, { u_direction: 1 }, "Push — new clip pushes old clip off edge");

export const CENTER_SPLIT = shader(`
uniform float u_splitDir; // 0=horizontal, 1=vertical
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float split = u_progress * 0.5;
  float s = u_softness * 0.33333333;
  float edge;
  if (u_splitDir < 0.5) {
    float leftEdge = 0.5 - split;
    float rightEdge = 0.5 + split;
    if (s > 0.0) {
      float left = smoothstep(leftEdge - s, leftEdge + s, v_uv.x);
      float right = 1.0 - smoothstep(rightEdge - s, rightEdge + s, v_uv.x);
      edge = 1.0 - left * right;
    } else {
      edge = step(leftEdge, v_uv.x) * step(v_uv.x, rightEdge);
    }
  } else {
    float topEdge = 0.5 - split;
    float bottomEdge = 0.5 + split;
    if (s > 0.0) {
      float top = smoothstep(topEdge - s, topEdge + s, v_uv.y);
      float bottom = 1.0 - smoothstep(bottomEdge - s, bottomEdge + s, v_uv.y);
      edge = 1.0 - top * bottom;
    } else {
      edge = step(topEdge, v_uv.y) * step(v_uv.y, bottomEdge);
    }
  }
  fragColor = mix(a, b, edge);
}
`, { u_splitDir: 0, u_softness: 0 }, "Center split — clip splits from center with optional softness");

export const WHIP = shader(`
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
uniform float u_blur;      // 0–100, default 30
void main() {
  // High-speed slide with directional motion blur
  float blurPx = u_blur / 100.0 * 20.0;
  vec4 color = vec4(0.0);
  float total = 0.0;
  for (float i = -4.0; i <= 4.0; i += 1.0) {
    float weight = 1.0 - abs(i) / 5.0;
    float t = u_progress + i * blurPx / u_resolution.x * 0.1;
    t = clamp(t, 0.0, 1.0);
    vec2 off = vec2(0.0);
    if (u_direction < 0.5)       off.x = t;
    else if (u_direction < 1.5)  off.x = -t;
    else if (u_direction < 2.5)  off.y = t;
    else                         off.y = -t;
    vec4 a = texture(u_textureA, v_uv + off);
    vec4 b = texture(u_textureB, v_uv + off - vec2(
      u_direction < 0.5 ? 1.0 : u_direction < 1.5 ? -1.0 : 0.0,
      u_direction >= 2.0 ? (u_direction < 2.5 ? 1.0 : -1.0) : 0.0
    ));
    float edge = step(v_uv.x + off.x, u_progress);
    color += mix(a, b, edge) * weight;
    total += weight;
  }
  fragColor = color / total;
  fragColor.a = 1.0;
}
`, { u_direction: 1, u_blur: 30 }, "Whip — high-speed slide with motion blur");

export const BAND_SLIDE = shader(`
uniform float u_bands;     // 2–20, default 4
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float band;
  if (u_direction < 2.0) {
    band = floor(v_uv.y * u_bands);
    float localUV = fract(v_uv.y * u_bands);
    float dir = mod(band, 2.0) < 1.0 ? 1.0 : -1.0;
    float off = u_progress * dir;
    float shifted = v_uv.x + off;
    bool inA = shifted >= 0.0 && shifted <= 1.0;
    fragColor = inA ? texture(u_textureA, vec2(shifted, v_uv.y)) : texture(u_textureB, vec2(shifted - dir, v_uv.y));
  } else {
    band = floor(v_uv.x * u_bands);
    float localUV = fract(v_uv.x * u_bands);
    float dir = mod(band, 2.0) < 1.0 ? 1.0 : -1.0;
    float off = u_progress * dir;
    float shifted = v_uv.y + off;
    bool inA = shifted >= 0.0 && shifted <= 1.0;
    fragColor = inA ? texture(u_textureA, vec2(v_uv.x, shifted)) : texture(u_textureB, vec2(v_uv.x, shifted - dir));
  }
}
`, { u_bands: 4, u_direction: 0 }, "Band slide — multiple strips slide in opposite directions");



// ═════════════════════════════════════════════════════════════
// ZOOM FAMILY
// ═════════════════════════════════════════════════════════════

export const CROSS_ZOOM = shader(`
uniform float u_zoomAmount; // 100–500, default 200 (%)
void main() {
  float zoom = u_zoomAmount / 100.0;
  float sinP = sin(u_progress * 3.14159265);

  // Step 1: Zoom — scale A in, B in from far
  float scaleA = 1.0 + u_progress * (zoom - 1.0);
  float scaleB = zoom - u_progress * (zoom - 1.0);
  vec2 center = vec2(0.5);
  vec2 uvA = (v_uv - center) / scaleA + center;
  vec2 uvB = (v_uv - center) / scaleB + center;

  // Step 2: Directional blur toward center (24 samples)
  vec2 dir = center - v_uv;
  float blurStrength = sinP * 0.03;
  vec3 colorA = vec3(0.0);
  vec3 colorB = vec3(0.0);
  float totalWeight = 0.0;
  for (int i = 0; i < 24; i++) {
    float t = float(i) / 24.0;
    float weight = 1.0 - abs(t - 0.5) * 0.5; // center-weighted
    vec2 off = dir * t * blurStrength;
    vec2 sampleA = uvA + off;
    vec2 sampleB = uvB + off;
    if (sampleA.x >= 0.0 && sampleA.x <= 1.0 && sampleA.y >= 0.0 && sampleA.y <= 1.0) {
      colorA += texture(u_textureA, sampleA).rgb * weight;
    }
    if (sampleB.x >= 0.0 && sampleB.x <= 1.0 && sampleB.y >= 0.0 && sampleB.y <= 1.0) {
      colorB += texture(u_textureB, sampleB).rgb * weight;
    }
    totalWeight += weight;
  }
  colorA /= totalWeight;
  colorB /= totalWeight;

  // Step 3: Chromatic aberration — offset R and B along blur direction
  vec2 chromShift = dir * 0.008 * sinP;
  vec2 sampleAR = uvA + chromShift;
  vec2 sampleAB = uvA - chromShift;
  vec2 sampleBR = uvB + chromShift;
  vec2 sampleBB = uvB - chromShift;
  if (sampleAR.x >= 0.0 && sampleAR.x <= 1.0 && sampleAR.y >= 0.0 && sampleAR.y <= 1.0) {
    colorA.r = texture(u_textureA, sampleAR).r;
  }
  if (sampleAB.x >= 0.0 && sampleAB.x <= 1.0 && sampleAB.y >= 0.0 && sampleAB.y <= 1.0) {
    colorA.b = texture(u_textureA, sampleAB).b;
  }
  if (sampleBR.x >= 0.0 && sampleBR.x <= 1.0 && sampleBR.y >= 0.0 && sampleBR.y <= 1.0) {
    colorB.r = texture(u_textureB, sampleBR).r;
  }
  if (sampleBB.x >= 0.0 && sampleBB.x <= 1.0 && sampleBB.y >= 0.0 && sampleBB.y <= 1.0) {
    colorB.b = texture(u_textureB, sampleBB).b;
  }

  // Step 4: Cross blend
  float dissolve = smoothstep(0.3, 0.7, u_progress);
  vec3 blended = mix(colorA, colorB, dissolve);

  // Step 5: Exposure pulse — slight brightness boost at peak
  float exposure = 1.0 + 0.15 * sinP;
  fragColor = vec4(blended * exposure, 1.0);
}
`, { u_zoomAmount: 200 }, "Cross zoom — directional blur + chromatic aberration + exposure pulse");

// ═════════════════════════════════════════════════════════════
// PAGE PEEL FAMILY
// ═════════════════════════════════════════════════════════════

export const PAGE_PEEL = shader(`
uniform float u_shadow; // 0 or 1, default 1
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Simulate page peel with fold line moving diagonally
  float foldPos = 1.0 - u_progress;
  float distToFold = v_uv.x - foldPos;
  if (distToFold > 0.0) {
    // Front side of page (still showing A)
    fragColor = a;
    // Shadow near fold line
    if (u_shadow > 0.5) {
      float shadow = smoothstep(0.0, 0.15, distToFold);
      fragColor.rgb *= 0.5 + 0.5 * shadow;
    }
  } else {
    // Behind page: show B
    fragColor = b;
  }
  fragColor.a = 1.0;
}
`, { u_shadow: 1 }, "Page peel — peels clip back like a page");

export const PAGE_TURN = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Page turn with visible underside
  float foldPos = 1.0 - u_progress;
  float distToFold = v_uv.x - foldPos;
  if (distToFold > 0.0) {
    // Front of page
    fragColor = a;
    // Shadow gradient near fold
    float shadow = smoothstep(0.0, 0.2, distToFold);
    fragColor.rgb *= 0.4 + 0.6 * shadow;
  } else if (distToFold > -0.08) {
    // Folded backside — slightly darker version of A
    fragColor = vec4(a.rgb * 0.6, 1.0);
  } else {
    fragColor = b;
  }
  fragColor.a = 1.0;
}
`, {}, "Page turn — full page turn showing underside");
