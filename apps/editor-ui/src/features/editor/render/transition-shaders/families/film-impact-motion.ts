/**
 * transition-shaders/families/film-impact-motion.ts
 */

import { shader } from "../types";

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — ANIMATION FAMILY
// ═════════════════════════════════════════════════════════════

export const FI_BLOCK_MOTION = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Grid resolution scales with intensity (more blocks at higher intensity)
  float gridRes = mix(4.0, 12.0, strength);
  vec2 gridUV = v_uv * gridRes;
  vec2 cellID = floor(gridUV);
  vec2 cellUV = fract(gridUV);

  // Random stagger delay per block — each block starts at a different time
  float randDelay = hash(cellID) * 0.6;

  // Per-block local progress with stagger
  float localT = clamp((t - randDelay * 0.4) / (1.0 - randDelay * 0.4), 0.0, 1.0);

  // Smooth easing for block entrance (ease-out for snappy feel)
  float easedT = 1.0 - pow(1.0 - localT, 2.5);

  // Block scales up from 0 with slight overshoot
  float overshoot = 1.0 + 0.08 * sin(easedT * 3.14159);
  float blockScale = easedT * overshoot;
  blockScale = clamp(blockScale, 0.0, 1.0);

  // Block slides in from random direction
  float angle = hash(cellID + 7.77) * 6.2832;
  vec2 slideDir = vec2(cos(angle), sin(angle));
  float slideOffset = (1.0 - easedT) * 0.5;

  // Check if pixel is inside the scaled/translates block
  vec2 blockCenter = vec2(0.5) + slideDir * slideOffset;
  vec2 halfSize = vec2(blockScale * 0.5);
  vec2 dist = abs(cellUV - blockCenter);
  float inBlock = step(dist.x, halfSize.x) * step(dist.y, halfSize.y);

  // Blend: inside block shows B, outside shows A
  // Smooth edge for anti-aliasing
  float edgeX = smoothstep(halfSize.x, halfSize.x - 0.02, dist.x);
  float edgeY = smoothstep(halfSize.y, halfSize.y - 0.02, dist.y);
  float mask = inBlock * edgeX * edgeY;

  fragColor = mix(a, b, mask);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Block Motion — staggered block scale-up reveal");

export const FI_FLIP_MOTION = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // 3D card flip — flip around vertical center axis
  // Intensity controls number of flips (1.0 = single flip, higher = multi-flip)
  float numFlips = mix(1.0, 2.0, strength);
  float angle = t * 3.14159265 * numFlips;
  float cosA = cos(angle);

  // Perspective scale — narrower at edges simulates 3D depth
  float scaleX = abs(cosA);
  float perspective = 1.0 + (1.0 - scaleX) * 0.3 * strength;

  vec2 center = vec2(0.5);
  vec2 uv = (v_uv - center);
  uv.x /= max(scaleX * perspective, 0.001);
  uv += center;

  bool inFront = cosA >= 0.0;
  bool inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;

  vec4 color;
  if (inFront) {
    color = inBounds ? texture(u_textureA, uv) : vec4(0.0, 0.0, 0.0, 1.0);
  } else {
    // Back side: mirror X for correct orientation
    vec2 backUV = uv;
    backUV.x = 1.0 - backUV.x;
    color = (backUV.x >= 0.0 && backUV.x <= 1.0 && backUV.y >= 0.0 && backUV.y <= 1.0)
      ? texture(u_textureB, backUV) : vec4(0.0, 0.0, 0.0, 1.0);
  }

  // Edge shadow for 3D depth perception
  float edgeDist = abs(v_uv.x - 0.5);
  float edgeShadow = smoothstep(scaleX * 0.45, scaleX * 0.5, edgeDist);

  // Apply lighting — darken edges slightly for depth
  color.rgb *= mix(1.0, 0.65, edgeShadow * 0.5);
  color.a = 1.0;

  fragColor = color;
}
`, { u_intensity: 50 }, "FI: Flip Motion — 3D card flip with perspective and spine highlight");

export const FI_FOLD_MOTION = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Accordion fold — fold wave sweeps left-to-right
  // Both clips keep playing; the fold is a visual wipe with 3D depth
  float numFolds = max(3.0, mix(4.0, 10.0, strength));
  float x = v_uv.x;

  // Fold wave position — sweeps from 0 to 1 over the transition
  float foldPos = t;
  float panelID = floor(x * numFolds);
  float panelUV = fract(x * numFolds);

  // Each panel folds when the wave reaches it
  float panelFold = clamp((foldPos * numFolds - panelID), 0.0, 1.0);

  // Fold angle — panel rotates from 0 to PI
  float foldAngle = panelFold * 3.14159265;
  float cosF = cos(foldAngle);
  float sinF = sin(foldAngle);

  // 3D perspective: compress panel horizontally based on fold angle
  float foldScaleX = abs(cosF);
  float perspUV = (panelUV - 0.5) / max(foldScaleX, 0.001) + 0.5;

  // Fold crease shadow — darker at fold edges for 3D depth
  float creaseDist = min(abs(panelUV), abs(1.0 - panelUV));
  float creaseShadow = smoothstep(0.0, 0.12, creaseDist);

  // Ambient occlusion — deeper folds are darker
  float ao = 0.7 + 0.3 * abs(cosF);

  // Specular highlight on fold edge
  float specular = pow(max(0.0, abs(sinF)), 6.0) * 0.25 * panelFold;

  // Blend between clips based on fold progress
  // A is visible when unfolded, B is revealed as panels fold away
  float blend = smoothstep(0.3, 0.7, panelFold);

  // Sample both clips with perspective-distorted UVs
  vec2 sampleA = vec2(perspUV / numFolds + panelID / numFolds, v_uv.y);
  vec2 sampleB = vec2((1.0 - perspUV) / numFolds + panelID / numFolds, v_uv.y);

  bool aInBounds = sampleA.x >= 0.0 && sampleA.x <= 1.0;
  bool bInBounds = sampleB.x >= 0.0 && sampleB.x <= 1.0;

  vec4 colorA = aInBounds ? texture(u_textureA, sampleA) : a;
  vec4 colorB = bInBounds ? texture(u_textureB, sampleB) : b;

  // Blend between clips — both keep playing during the fold
  vec4 color = mix(colorA, colorB, blend);

  // Apply fold lighting
  color.rgb *= creaseShadow * ao;
  color.rgb += vec3(specular);
  color.a = 1.0;

  fragColor = color;
}
`, { u_intensity: 50 }, "FI: Fold Motion — accordion fold wipe with 3D depth");

export const FI_POP_MOTION = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Pop: clip B pops in from center with elastic overshoot
  // Premiere Pro style: fast pop-in with bounce, then settle

  // Elastic ease-out curve for pop feel
  float elastic = 1.0 - pow(2.0, -10.0 * t) * cos(t * 3.14159265 * 4.0);

  // Overshoot: scales past 1.0 then settles back
  // Intensity controls how much overshoot
  float overshootAmp = mix(0.05, 0.25, strength);
  float overshoot = 1.0 + overshootAmp * sin(t * 3.14159265 * 3.0) * pow(1.0 - t, 2.0);
  float scale = elastic * overshoot;

  // Minimum scale to avoid division explosion
  scale = max(scale, 0.01);

  vec2 center = vec2(0.5);
  vec2 uvB = (v_uv - center) / scale + center;
  bool inBounds = uvB.x >= -0.01 && uvB.x <= 1.01 && uvB.y >= -0.01 && uvB.y <= 1.01;

  // Clip A fades out as B pops in
  float fadeA = 1.0 - smoothstep(0.0, 0.4, t);

  if (inBounds) {
    vec4 bSample = texture(u_textureB, uvB);
    fragColor = mix(a, bSample, smoothstep(0.0, 0.3, t));
  } else {
    fragColor = a * fadeA;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Pop Motion — elastic pop-in with edge glow");

export const FI_PULL_MOTION = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Pull: clip A slides off to the left with motion blur and feathered edge
  // Premiere Pro style: smooth pull with slight scale-down and blur

  // Ease-out for natural deceleration (fast start, smooth stop)
  float pull = 1.0 - pow(1.0 - t, 2.5);

  // A moves left, compresses vertically slightly
  vec2 uvA = v_uv;
  uvA.x += pull * strength * 1.2;
  uvA.y = (uvA.y - 0.5) * (1.0 + pull * strength * 0.15) + 0.5;

  // Motion blur — horizontal blur that increases with pull speed
  float blurAmount = pull * strength * 4.0;
  vec4 aPulled = vec4(0.0);
  float total = 0.0;
  for (int i = -3; i <= 3; i++) {
    float w = 1.0 - abs(float(i)) / 4.0;
    vec2 off = vec2(float(i) * blurAmount / u_resolution.x, 0.0);
    vec2 s = uvA + off;
    if (s.x >= 0.0 && s.x <= 1.0 && s.y >= 0.0 && s.y <= 1.0) {
      aPulled += texture(u_textureA, s) * w;
    }
    total += w;
  }
  aPulled /= total;

  // Feathered edge — smooth fade near the right boundary of A
  // This prevents the harsh hard edge
  float edgeFade = smoothstep(0.0, 0.08, uvA.x);
  float pullFade = 1.0 - smoothstep(0.85, 1.0, t);

  bool aInBounds = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;

  if (aInBounds) {
    vec4 aColor = aPulled * edgeFade * pullFade;
    // Blend A over B with feathered edge
    fragColor = mix(b, aColor, aColor.a);
  } else {
    // A has fully pulled away — show B
    fragColor = b;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Pull Motion — smooth pull with feathered edge and motion blur");

export const FI_SPIN_MOTION = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Spinning exit/enter: A spins out, B spins in
  float speed = u_intensity / 50.0;
  float angleA = -u_progress * 3.14159265 * speed;
  float angleB = (1.0 - u_progress) * 3.14159265 * speed;
  vec2 center = vec2(0.5);
  // Rotate A
  float cA = cos(angleA), sA = sin(angleA);
  vec2 uvA = v_uv - center;
  uvA = vec2(uvA.x * cA - uvA.y * sA, uvA.x * sA + uvA.y * cA) + center;
  // Rotate B
  float cB = cos(angleB), sB = sin(angleB);
  vec2 uvB = v_uv - center;
  uvB = vec2(uvB.x * cB - uvB.y * sB, uvB.x * sB + uvB.y * cB) + center;
  // Scale A out, B in
  float scaleA = 1.0 - u_progress * 0.5;
  float scaleB = 0.5 + u_progress * 0.5;
  uvA = (uvA - center) / scaleA + center;
  uvB = (uvB - center) / scaleB + center;
  float dissolve = smoothstep(0.3, 0.7, u_progress);
  bool aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  vec4 cA2 = aIn ? texture(u_textureA, uvA) : vec4(0.0);
  vec4 cB2 = bIn ? texture(u_textureB, uvB) : vec4(0.0);
  fragColor = mix(cA2, cB2, dissolve);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Spin Motion — spinning enter/exit");

export const FI_SPRING_MOTION = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Spring overshoot: B enters with springy bounce
  float t = u_progress;
  float spring = 1.0 - cos(t * 3.14159265 * 2.5) * exp(-t * 4.0);
  float overshoot = u_intensity / 100.0 * 0.15;
  float scale = spring + overshoot * sin(t * 3.14159265 * 3.0) * exp(-t * 3.0);
  // B scales from small to full
  vec2 center = vec2(0.5);
  vec2 uvB = (v_uv - center) / max(scale, 0.001) + center;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  float reveal = smoothstep(0.2, 0.6, t);
  if (reveal > 0.01 && bIn) {
    fragColor = mix(a, texture(u_textureB, uvB), reveal);
  } else {
    fragColor = a;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Spring Motion — springy overshoot motion");

export const FI_TYPEWRITER = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Typewriter: horizontal scanline reveal with slight glitch
  // ihash (SHARED_HEADER): deterministic cross-backend hash so scanline
  // delays/jitter match the native export exactly.
  float scanline = floor(v_uv.y * u_resolution.y);
  float delay = ihash(vec2(scanline, 0.0)) * 0.3;
  float localP = clamp((u_progress - delay) / (1.0 - delay), 0.0, 1.0);
  // Sharp reveal edge with slight jitter
  float jitter = ihash(vec2(scanline, floor(u_progress * 100.0))) * 0.02;
  float edge = step(v_uv.x + jitter, localP);
  // Cursor effect: bright line at reveal edge
  float cursorDist = abs(v_uv.x - localP);
  float cursor = smoothstep(0.02, 0.0, cursorDist) * (1.0 - u_progress) * 0.5;
  fragColor = mix(a, b, edge);
  fragColor.rgb += vec3(cursor);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Typewriter — text typewriter reveal transition");
