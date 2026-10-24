/**
 * transition-shaders/families/film-impact-distort.ts
 */

import { shader } from "../types";

// ═════════════════════════════════════════════════════════════
// FILM IMPACT — DISTORTION FAMILY
// ═════════════════════════════════════════════════════════════

export const FI_EARTHQUAKE = shader(`
uniform float u_intensity;    // 0–100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Screen shake — high-frequency tremor with exponential decay
  // No dissolve — just shake on clip A, then hard cut to shake on clip B
  float envelope = sin(t * 3.14159) * exp(-t * 3.0);
  float shakeAmp = strength * 0.06 * envelope;

  // Multi-frequency shake for natural earthquake feel
  vec2 offset = vec2(
    sin(t * 47.0 + 1.3) * shakeAmp + sin(t * 113.0) * shakeAmp * 0.3,
    cos(t * 53.0 + 2.7) * shakeAmp + cos(t * 97.0) * shakeAmp * 0.3
  );

  // Rotation shake — slight angular displacement
  float rotShake = sin(t * 67.0 + 0.5) * shakeAmp * 0.02;
  float cs = cos(rotShake);
  float sn = sin(rotShake);
  vec2 centered = v_uv - 0.5;
  vec2 rotated = vec2(
    centered.x * cs - centered.y * sn,
    centered.x * sn + centered.y * cs
  ) + 0.5;

  // Hard cut at midpoint — no dissolve
  float cut = step(0.5, t);

  if (cut < 0.5) {
    // First half: clip A with shake
    vec2 uvA = rotated + offset;
    bool inBounds = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
    fragColor = inBounds ? texture(u_textureA, uvA) : vec4(0.0, 0.0, 0.0, 1.0);
  } else {
    // Second half: clip B with decaying shake
    vec2 uvB = rotated - offset * 0.5;
    bool inBounds = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
    fragColor = inBounds ? texture(u_textureB, uvB) : vec4(0.0, 0.0, 0.0, 1.0);
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Earthquake — screen shake with hard cut, no dissolve");

export const FI_FLICKER = shader(`
uniform float u_intensity;     // 0–100, default 50
uniform float u_flickerSpeed;  // 1–30, default 5

// Frame-level randomness uses the shared cross-backend deterministic ihash
// (SHARED_HEADER) so frame selection matches the native WGSL port exactly.

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Flicker: rapid A/B alternation with random exposure variation
  // Premiere Pro style: film projector flicker effect

  // Frame-level switching between A and B
  float frameIdx = floor(t * u_flickerSpeed * 60.0);
  float switchP = step(0.5, ihash(vec2(frameIdx, 1.0)));
  vec4 current = mix(a, b, switchP);

  // Random exposure per "frame" — simulates uneven film gate illumination
  float flickerNoise = ihash(vec2(frameIdx, 0.0));
  float exposureBase = 0.6 + flickerNoise * 0.8;
  float exposure = mix(1.0, exposureBase, strength);

  // Occasional dark frames — very brief black flashes for film feel
  float darkChance = ihash(vec2(frameIdx, 3.0));
  float darkFrame = darkChance > 0.9 ? 0.2 : 1.0;

  // Color temperature flicker — slight warm/cool shift
  float tempFlicker = (ihash(vec2(frameIdx, 2.0)) - 0.5) * 0.1 * strength;

  fragColor = current * exposure * darkFrame;
  fragColor.r += tempFlicker;
  fragColor.b -= tempFlicker;

  // Final dissolve to B in the last 15% — smooth lock-in
  if (t > 0.85) {
    float finalBlend = smoothstep(0.85, 1.0, t);
    vec4 finalColor = b * mix(1.0, exposure, 1.0 - finalBlend);
    fragColor = mix(fragColor, finalColor, finalBlend);
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_flickerSpeed: 5 }, "FI: Flicker — film projector flicker with exposure and temperature variation");

export const FI_GLITCH_2 = shader(`
uniform float u_intensity;  // 0–100, default 50
uniform float u_blockSize;  // 1–200 px, default 20
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Advanced digital glitch: block displacement + RGB split + scanlines
  float strength = u_intensity / 100.0;
  float t = u_progress;
  float glitchIntensity = sin(t * 3.14159265) * strength;
  // Block displacement
  vec2 blockSize = vec2(u_blockSize) / u_resolution;
  vec2 grid = floor(v_uv / blockSize);
  float blockRand = hash(grid + floor(t * 60.0));
  float displace = step(1.0 - glitchIntensity * 0.5, blockRand) * (blockRand - 0.5) * 0.1;
  vec2 uv = v_uv + vec2(displace, 0.0);
  // RGB channel split
  float rgbShift = glitchIntensity * 0.02;
  float r = texture(u_textureA, uv + vec2(rgbShift, 0.0)).r;
  float g = texture(u_textureA, uv).g;
  float bl = texture(u_textureA, uv - vec2(rgbShift, 0.0)).b;
  vec4 aGlitch = vec4(r, g, bl, 1.0);
  // Scanline effect
  float scanline = sin(v_uv.y * u_resolution.y * 0.5) * 0.5 + 0.5;
  aGlitch.rgb *= mix(1.0, scanline, glitchIntensity * 0.3);
  // B side with slight glitch
  vec2 uvB = v_uv - vec2(displace * 0.5, 0.0);
  vec4 bGlitch = texture(u_textureB, uvB);
  float dissolve = smoothstep(0.2, 0.8, t);
  fragColor = mix(aGlitch, bGlitch, dissolve);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_blockSize: 20 }, "FI: Glitch 2.0 — advanced digital glitch corruption");

export const FI_LIQUID_DISTORTION = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Liquid distortion: heavy fluid waves that warp both clips
  // Much stronger amplitudes for visible liquid motion
  float wave1 = sin(v_uv.y * 15.0 + t * 8.0) * 0.05 * strength;
  float wave2 = cos(v_uv.x * 12.0 - t * 6.0) * 0.04 * strength;
  float wave3 = sin((v_uv.x + v_uv.y) * 10.0 + t * 5.0) * 0.03 * strength;
  float wave4 = sin(v_uv.y * 30.0 - t * 12.0) * 0.02 * strength;

  vec2 offset = vec2(wave1 + wave3, wave2 + wave4);

  // Liquid flow: distortons peak at mid-transition
  float envelope = sin(t * 3.14159265);
  offset *= envelope;

  vec2 uvA = v_uv + offset;
  vec2 uvB = v_uv - offset * 0.7;

  // Hard cut at midpoint — liquid distortion on both halves
  float cut = step(0.5, t);
  if (cut < 0.5) {
    fragColor = texture(u_textureA, clamp(uvA, 0.0, 1.0));
  } else {
    fragColor = texture(u_textureB, clamp(uvB, 0.0, 1.0));
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Liquid Distortion — heavy fluid wave warp with hard cut");

export const FI_VHS_DAMAGE = shader(`
uniform float u_intensity; // 0–100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // VHS tape damage: tracking errors, color bleed, noise
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Tracking error: horizontal offset per scanline
  float tracking = noise(vec2(v_uv.y * 3.0, t * 10.0)) * 2.0 - 1.0;
  float trackError = tracking * strength * 0.05 * sin(t * 3.14159265);
  // Occasional heavy tracking glitches
  float glitch = step(0.95, hash(vec2(floor(v_uv.y * 20.0), floor(t * 30.0))));
  trackError += glitch * strength * 0.1 * (hash(vec2(v_uv.y, t)) - 0.5);
  vec2 uv = v_uv + vec2(trackError, 0.0);
  // Color bleed: offset R and B channels
  float bleed = strength * 0.015;
  float r = texture(u_textureA, uv + vec2(bleed, 0.0)).r;
  float g = texture(u_textureA, uv).g;
  float bl = texture(u_textureA, uv - vec2(bleed, 0.0)).b;
  vec4 aVHS = vec4(r, g, bl, 1.0);
  // VHS noise overlay
  float vhsNoise = hash(v_uv * u_resolution + t * 100.0) * 0.15 * strength;
  aVHS.rgb += vec3(vhsNoise);
  // B side with less damage
  vec4 bVHS = texture(u_textureB, clamp(uv - vec2(trackError * 0.3, 0.0), 0.0, 1.0));
  float dissolve = smoothstep(0.2, 0.8, t);
  fragColor = mix(aVHS, bVHS, dissolve);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: VHS Damage — VHS tape damage and dropout effect");
