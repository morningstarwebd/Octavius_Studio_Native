/**
 * transition-shaders/families/film-impact-transforms.ts
 */

import { shader } from "../types";

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — TRANSFORMERS FAMILY
// ═════════════════════════════════════════════════════════════

export const FI_3D_ROLL = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // 3D cylinder roll: clip wraps around a horizontal cylinder
  float angle = t * 3.14159265;
  float cosA = cos(angle);
  float sinA = sin(angle);
  // Perspective projection
  float perspective = 1.0 / (1.0 + sinA * 0.3 * strength);
  vec2 center = vec2(0.5);
  vec2 uv = (v_uv - center) * perspective + center;
  // Lighting: simulate cylinder shading
  float light = 0.5 + 0.5 * cosA;
  // Which face is visible
  bool front = cosA >= 0.0;
  bool inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
  if (front) {
    fragColor = inBounds ? texture(u_textureA, uv) : vec4(0.0);
    fragColor.rgb *= mix(0.6, 1.0, light);
  } else {
    // Back face: show B, mirrored
    uv.x = 1.0 - uv.x;
    inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
    fragColor = inBounds ? texture(u_textureB, uv) : vec4(0.0);
    fragColor.rgb *= mix(0.6, 1.0, 1.0 - light);
  }
  // Edge shadow at the roll line
  float edgeDist = abs(v_uv.x - 0.5) - abs(cosA) * 0.5;
  float shadow = smoothstep(0.0, 0.05, edgeDist);
  fragColor.rgb *= mix(0.4, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: 3D Roll — 3D cylinder roll between clips");

export const FI_3D_SPIN = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // 3D cube spin: rotate around Y axis like a cube face
  float angle = t * 3.14159265 * 0.5;
  float cosA = cos(angle);
  float sinA = sin(angle);
  // Perspective
  float persp = 1.0 / (1.0 + sinA * 0.4 * strength);
  vec2 center = vec2(0.5);
  vec2 uv = (v_uv - center) * vec2(persp, 1.0) + center;
  // Lighting based on angle
  float light = 0.5 + 0.5 * cosA;
  // Phase 1: A rotates away (0..0.5)
  // Phase 2: B rotates in (0.5..1.0)
  bool inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
  if (t < 0.5) {
    float phaseT = t * 2.0;
    float phaseAngle = phaseT * 3.14159265 * 0.5;
    float pCos = cos(phaseAngle);
    float pPersp = 1.0 / (1.0 + sin(phaseAngle) * 0.4 * strength);
    vec2 uvA = (v_uv - 0.5) * vec2(pPersp, 1.0) + 0.5;
    bool inA = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
    fragColor = inA ? texture(u_textureA, uvA) : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, 0.5 + 0.5 * pCos);
  } else {
    float phaseT = (t - 0.5) * 2.0;
    float phaseAngle = (1.0 - phaseT) * 3.14159265 * 0.5;
    float pCos = cos(phaseAngle);
    float pPersp = 1.0 / (1.0 + sin(phaseAngle) * 0.4 * strength);
    vec2 uvB = (v_uv - 0.5) * vec2(pPersp, 1.0) + 0.5;
    bool inB = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
    fragColor = inB ? texture(u_textureB, uvB) : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, 0.5 + 0.5 * pCos);
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: 3D Spin — 3D cube spin transition");

export const FI_FILM_ROLL = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Classic film roll wind-on: vertical scroll with sprocket holes
  float rollOffset = t * 2.0; // scroll speed
  // Film strip pattern: alternating frames with sprocket margins
  float margin = 0.05;
  float inMargin = step(v_uv.x, margin) + step(1.0 - margin, v_uv.x);
  // Sprocket holes
  float sprocketY = fract(v_uv.y * 8.0 + rollOffset * 2.0);
  float sprocket = step(0.35, sprocketY) * step(sprocketY, 0.65);
  float isSprocket = inMargin * sprocket;
  // Frame area
  float frameArea = 1.0 - inMargin;
  // Scroll the frame content
  float scrollY = fract(v_uv.y + rollOffset);
  vec2 uvFrame = vec2(v_uv.x, scrollY);
  // Alternate frames: even = A, odd = B
  float frameIdx = floor((v_uv.y + rollOffset) * 4.0);
  bool showA = mod(frameIdx, 2.0) < 1.0;
  // Fade through at the seam
  float seamDist = min(abs(fract(v_uv.y + rollOffset) - 0.0), abs(fract(v_uv.y + rollOffset) - 1.0));
  float seam = smoothstep(0.02, 0.0, seamDist);
  vec4 frameColor;
  if (showA) {
    vec2 uvA = vec2((v_uv.x - margin) / (1.0 - 2.0 * margin), scrollY);
    bool inA = uvA.x >= 0.0 && uvA.x <= 1.0;
    frameColor = inA ? texture(u_textureA, uvA) : vec4(0.0);
  } else {
    vec2 uvB = vec2((v_uv.x - margin) / (1.0 - 2.0 * margin), scrollY);
    bool inB = uvB.x >= 0.0 && uvB.x <= 1.0;
    frameColor = inB ? texture(u_textureB, uvB) : vec4(0.0);
  }
  // Sprocket area is dark
  vec4 sprocketColor = vec4(0.05, 0.05, 0.05, 1.0);
  fragColor = frameArea > 0.5 ? frameColor : sprocketColor;
  // Seam darkening
  fragColor.rgb *= 1.0 - seam * 0.5;
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Film Roll — classic film roll wind-on effect");

export const FI_LOUVER = shader(`
uniform float u_intensity; // 0–100, default 50
uniform float u_panels;    // 2–24, default 8
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Venetian blind flip panels with 3D perspective
  float panelSize = 1.0 / u_panels;
  float panelIdx = floor(v_uv.y / panelSize);
  float panelY = fract(v_uv.y / panelSize);
  // Each panel flips with a slight delay
  float delay = panelIdx * 0.03;
  float panelT = clamp((t - delay) / (1.0 - delay * u_panels * 0.03), 0.0, 1.0);
  // 3D flip: cosine-based perspective
  float angle = panelT * 3.14159265;
  float cosA = cos(angle);
  // Lighting: front face lit, back face darker
  float light = 0.5 + 0.5 * cosA;
  // Which face
  bool front = cosA >= 0.0;
  // Scale Y within panel for perspective
  float scaleY = abs(cosA);
  float scaledY = (panelY - 0.5) / max(scaleY, 0.001) + 0.5;
  bool inPanel = scaledY >= 0.0 && scaledY <= 1.0;
  if (front) {
    fragColor = inPanel ? a : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, light);
  } else {
    fragColor = inPanel ? b : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, 1.0 - light);
  }
  // Panel border shadow
  float borderDist = min(panelY, 1.0 - panelY);
  float shadow = smoothstep(0.0, 0.03, borderDist);
  fragColor.rgb *= mix(0.7, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_panels: 8 }, "FI: Louver — venetian blind flip panels");

export const FI_MIRROR_IMPACT = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Mirror reflection: split frame, mirror one half, then dissolve
  float mirrorT = sin(t * 3.14159265) * strength;
  // Left half: normal, right half: mirrored
  vec2 uvA = v_uv;
  vec2 uvB = vec2(1.0 - v_uv.x, v_uv.y);
  // Progressive mirror effect
  float mirrorAmount = smoothstep(0.0, 0.5, t) * strength;
  vec2 uvMirror = mix(v_uv, vec2(1.0 - v_uv.x, v_uv.y), mirrorAmount);
  vec4 aMirror = texture(u_textureA, uvMirror);
  // Dissolve from mirrored A to B
  float dissolve = smoothstep(0.4, 0.8, t);
  fragColor = mix(aMirror, b, dissolve);
  // Add subtle reflection line at center
  float centerLine = smoothstep(0.01, 0.0, abs(v_uv.x - 0.5)) * (1.0 - t) * 0.5;
  fragColor.rgb += vec3(centerLine);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Mirror — mirror reflection transition");

export const FI_PAGE_PEEL_IMPACT = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;

  // Apple Books-style page peel: diagonal curl with bounce and shadow
  // The page curls from bottom-right corner diagonally

  // Diagonal fold position — moves from bottom-right to top-left
  float foldX = 1.0 - t;
  float foldY = 1.0 - t;
  float diagonalDist = (v_uv.x - foldX) + (v_uv.y - foldY);
  float normalizedDist = diagonalDist / 2.0;

  // Page curl radius — wider with higher intensity
  float curlWidth = 0.08 * strength;

  // Bounce at the end — page springs slightly when it lands
  float bounce = 0.0;
  if (t > 0.85) {
    bounce = sin((t - 0.85) * 6.283 / 0.15) * 0.02 * (1.0 - t) / 0.15;
  }
  normalizedDist += bounce;

  if (normalizedDist > curlWidth) {
    // Front of page (A) — with shadow near the fold
    fragColor = a;
    float shadow = smoothstep(curlWidth, curlWidth + 0.15, normalizedDist);
    fragColor.rgb *= 0.4 + 0.6 * shadow;
  } else if (normalizedDist > 0.0) {
    // Fold curl — perspective squeeze, darker to lighter
    float curlT = normalizedDist / curlWidth;
    // The back of the curl shows through (slightly darker A)
    fragColor = vec4(a.rgb * (0.3 + 0.3 * curlT), 1.0);
    // Add subtle highlight on the curl edge catching light
    float highlight = smoothstep(0.0, 0.3, curlT) * smoothstep(1.0, 0.7, curlT);
    fragColor.rgb += vec3(highlight * 0.15);
  } else {
    // Behind page (B) — revealed area with soft shadow from page edge
    fragColor = b;
    float backShadow = smoothstep(-0.2, -curlWidth, normalizedDist);
    fragColor.rgb *= 0.7 + 0.3 * backShadow;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Page Peel Impact — diagonal Apple Books-style page curl with bounce");

export const FI_PANEL_WIPE = shader(`
uniform float u_intensity; // 0–100, default 50
uniform float u_panels;    // 2–12, default 4
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Multi-panel wipe: frame split into panels that wipe sequentially
  float panelSize = 1.0 / u_panels;
  float panelIdx = floor(v_uv.x / panelSize);
  float panelX = fract(v_uv.x / panelSize);
  // Sequential delay per panel
  float delay = panelIdx / u_panels;
  float panelT = clamp((t - delay * 0.5) / (1.0 - delay * 0.5), 0.0, 1.0);
  // Each panel wipes left to right
  float edge = smoothstep(panelT - 0.05, panelT + 0.05, panelX);
  // Panel border shadow
  float borderDist = min(panelX, 1.0 - panelX);
  float shadow = smoothstep(0.0, 0.02, borderDist);
  fragColor = mix(b, a, edge);
  fragColor.rgb *= mix(0.8, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_panels: 4 }, "FI: Panel Wipe — multi-panel wipe across the frame");

export const FI_PLATEAU_WIPE = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Plateau wipe: flat-topped reveal shape with soft edges
  float centerDist = abs(v_uv.x - 0.5) + abs(v_uv.y - 0.5);
  // Plateau shape: flat in center, slopes at edges
  float plateauWidth = t * 1.5;
  float plateauEdge = smoothstep(plateauWidth - 0.1, plateauWidth + 0.1, centerDist);
  // Invert: reveal B in the plateau area
  float edge = 1.0 - plateauEdge;
  // Add glow at the plateau edge
  float edgeDist = abs(centerDist - plateauWidth);
  float glow = exp(-edgeDist * edgeDist * 100.0) * strength * 0.3;
  fragColor = mix(a, b, edge);
  fragColor.rgb += vec3(0.8, 0.9, 1.0) * glow;
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Plateau Wipe — plateau-shaped reveal wipe");

export const FI_SLICE = shader(`
uniform float u_intensity; // 0–100, default 50
uniform float u_slices;    // 2–32, default 8
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Slices: horizontal strips that slide apart
  float sliceSize = 1.0 / u_slices;
  float sliceIdx = floor(v_uv.y / sliceSize);
  float sliceY = fract(v_uv.y / sliceSize);
  // Alternate direction per slice
  float dir = mod(sliceIdx, 2.0) < 1.0 ? 1.0 : -1.0;
  // Slide offset with delay
  float delay = sliceIdx * 0.02;
  float sliceT = clamp((t - delay) / (1.0 - delay * u_slices * 0.02), 0.0, 1.0);
  float offset = sliceT * dir * strength * 0.5;
  // Check if slice has slid far enough to reveal B
  float revealThreshold = 0.3 * strength;
  bool revealed = abs(offset) > revealThreshold;
  // Slice border shadow
  float borderDist = min(sliceY, 1.0 - sliceY);
  float shadow = smoothstep(0.0, 0.03, borderDist);
  if (revealed) {
    fragColor = b;
  } else {
    vec2 uvA = v_uv + vec2(offset, 0.0);
    bool inA = uvA.x >= 0.0 && uvA.x <= 1.0;
    fragColor = inA ? texture(u_textureA, uvA) : b;
  }
  fragColor.rgb *= mix(0.8, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_slices: 8 }, "FI: Slice — slices clip into strips that slide apart");

export const FI_SPLIT_IMPACT = shader(`
uniform float u_intensity;     // 0–100, default 50
uniform float u_orientation;   // 0=horizontal (splits horizontally, gap opens vertically), 1=vertical
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Split: frame splits into sections that separate
  // orientation=0 → horizontal split (top/bottom halves separate vertically)
  // orientation=1 → vertical split (left/right halves separate horizontally)
  float pos = u_orientation < 0.5 ? v_uv.y : v_uv.x;
  float splitCenter = 0.5;
  float dist = abs(pos - splitCenter);
  // Split gap grows with progress
  float gap = t * strength * 0.3;
  // Inside the gap: show B
  float inGap = step(dist, gap);
  // Edge glow at split boundaries
  float edgeDist = abs(dist - gap);
  float glow = exp(-edgeDist * edgeDist * 500.0) * strength * 0.3;
  // Outside gap: A with slight offset away from center
  float offsetDir = pos > splitCenter ? 1.0 : -1.0;
  float offset = gap * offsetDir * 0.5;
  vec2 uvA = u_orientation < 0.5
    ? vec2(v_uv.x, v_uv.y + offset)
    : vec2(v_uv.x + offset, v_uv.y);
  bool inA = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  vec4 cA = inA ? texture(u_textureA, uvA) : vec4(0.0);
  fragColor = inGap > 0.5 ? b : cA;
  fragColor.rgb += vec3(1.0, 0.95, 0.9) * glow;
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_orientation: 0 }, "FI: Split — splits frame into sections that separate");

export const FI_STRETCH_WIPE = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Elastic stretch wipe: A stretches and thins, B appears underneath
  float wipePos = t;
  // Stretch zone: band around wipe position
  float stretchWidth = 0.15 * strength;
  float distToWipe = v_uv.x - wipePos;
  float inStretch = smoothstep(-stretchWidth, -stretchWidth * 0.5, distToWipe)
                  * (1.0 - smoothstep(stretchWidth * 0.5, stretchWidth, distToWipe));
  // Stretch distortion: compress A horizontally near the wipe edge
  float stretchFactor = 1.0 + inStretch * strength * 2.0;
  vec2 uvA = v_uv;
  uvA.x = (v_uv.x - wipePos) / stretchFactor + wipePos;
  bool inA = uvA.x >= 0.0 && uvA.x <= 1.0;
  // Wipe edge
  float edge = smoothstep(wipePos - 0.01, wipePos + 0.01, v_uv.x);
  vec4 cA = inA ? texture(u_textureA, uvA) : vec4(0.0);
  fragColor = mix(b, cA, edge);
  // Add glow at stretch edge
  float glowEdge = exp(-distToWipe * distToWipe * 200.0) * strength * 0.2;
  fragColor.rgb += vec3(1.0) * glowEdge * (1.0 - t);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Stretch Wipe — elastic stretch wipe transition");

export const FI_WAVE = shader(`
uniform float u_intensity; // 0–100, default 50
uniform float u_amplitude; // 0–200, default 50 (px)
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Wave distortion wipe: sine wave front moves across frame
  float ampPx = u_amplitude / u_resolution.y;
  float waveFreq = 6.0;
  float wavePhase = t * 3.14159265 * 2.0;
  // Sine wave displacement
  float wave = sin(v_uv.y * waveFreq * 3.14159265 + wavePhase) * ampPx * strength;
  // Wipe position with wave modulation
  float wipePos = t + wave * sin(t * 3.14159265);
  float edge = smoothstep(wipePos - 0.02, wipePos + 0.02, v_uv.x);
  // Subtle wave distortion on both clips
  float distort = sin(v_uv.y * waveFreq * 3.14159265 + wavePhase) * 0.005 * strength;
  vec2 uvA = clamp(v_uv + vec2(distort, 0.0), 0.0, 1.0);
  vec2 uvB = clamp(v_uv - vec2(distort, 0.0), 0.0, 1.0);
  fragColor = mix(texture(u_textureB, uvB), texture(u_textureA, uvA), edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_amplitude: 50 }, "FI: Wave — wave distortion wipe");
