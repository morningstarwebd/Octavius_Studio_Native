/**
 * transition-shaders/families/wipes.ts
 */

import { shader } from "../types";

// ═════════════════════════════════════════════════════════════
// WIPE FAMILY
// ═════════════════════════════════════════════════════════════

export const WIPE = shader(`
uniform float u_softness;  // 0–100, default 0
uniform float u_direction; // 0=left-to-right, 1=right-to-left, 2=top-to-bottom, 3=bottom-to-top
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 uv = v_uv;
  float edge;
  float s = u_softness;
  if (u_direction < 0.5) {
    edge = smoothstep(u_progress - s, u_progress + s, uv.x);
  } else if (u_direction < 1.5) {
    edge = smoothstep(1.0 - u_progress - s, 1.0 - u_progress + s, uv.x);
  } else if (u_direction < 2.5) {
    edge = smoothstep(u_progress - s, u_progress + s, uv.y);
  } else {
    edge = smoothstep(1.0 - u_progress - s, 1.0 - u_progress + s, uv.y);
  }
  fragColor = mix(b, a, edge);
}
`, { u_softness: 0, u_direction: 0 }, "Clean directional wipe with optional softness");

export const CHECKERBOARD = shader(`
uniform float u_width;  // 5–200 px, default 50
uniform float u_height; // 5–200 px, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;

  // Checkerboard: staggered reveal per cell
  vec2 blockSize = vec2(u_width, u_height) / u_resolution;
  vec2 grid = floor(v_uv / blockSize);

  // Random stagger delay per cell
  float delay = hash(grid) * 0.5;
  float localP = clamp((t - delay) / (1.0 - delay), 0.0, 1.0);

  // Smooth reveal
  float edge = smoothstep(0.3, 0.7, localP);

  fragColor = mix(a, b, edge);
  fragColor.a = 1.0;
}
`, { u_width: 50, u_height: 50 }, "Checkerboard — staggered cell reveal");

export const CLOCK_WIPE = shader(`
uniform float u_startAngle; // -180 to 180, default -90 (top)
uniform float u_softness;   // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float angle = atan(center.y, center.x) + 3.14159265;
  float startRad = (u_startAngle + 180.0) * 3.14159265 / 180.0;
  float relAngle = mod(angle - startRad, 6.2831853);
  float sweepAngle = u_progress * 6.2831853;
  float s = u_softness * 2.0;
  float edge = s > 0.0
    ? smoothstep(sweepAngle - s, sweepAngle + s, relAngle)
    : step(relAngle, sweepAngle);
  fragColor = mix(a, b, edge);
}
`, { u_startAngle: -90, u_softness: 0 }, "Clock wipe — radial sweep with optional softness");

export const INSET = shader(`
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float scale = 1.0 - u_progress;
  vec2 halfSize = vec2(scale * 0.5);
  vec2 center = vec2(0.5);
  vec2 dist = abs(v_uv - center);
  float s = u_softness * 0.53333333;
  float edgeX = s > 0.0 ? smoothstep(halfSize.x - s, halfSize.x + s, dist.x) : step(dist.x, halfSize.x);
  float edgeY = s > 0.0 ? smoothstep(halfSize.y - s, halfSize.y + s, dist.y) : step(dist.y, halfSize.y);
  float edge = edgeX * edgeY;
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Inset — small box expanding from center with optional softness");

export const PINWHEEL = shader(`
uniform float u_blades;  // 2–12, default 4
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float angle = atan(center.y, center.x) + 3.14159265;
  float bladeAngle = 6.2831853 / u_blades;
  float relAngle = mod(angle, bladeAngle);
  float bladeP = relAngle / bladeAngle;
  float s = u_softness;
  float edge = s > 0.0
    ? smoothstep(u_progress - s, u_progress + s, bladeP)
    : step(bladeP, u_progress);
  fragColor = mix(a, b, edge);
}
`, { u_blades: 4, u_softness: 0 }, "Pinwheel — spinning sectors reveal with optional softness");

export const RADIAL_WIPE = shader(`
uniform float u_angle;    // 0–360, default 0 (start angle)
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float theta = atan(center.y, center.x);
  float startRad = u_angle * 3.14159265 / 180.0;
  float relAngle = mod(theta - startRad, 6.2831853);
  float sweep = u_progress * 6.2831853;
  float s = u_softness * 2.0;
  float edge = s > 0.0
    ? smoothstep(sweep - s, sweep + s, relAngle)
    : step(relAngle, sweep);
  fragColor = mix(a, b, edge);
}
`, { u_angle: 0, u_softness: 0 }, "Radial wipe — configurable start angle with optional softness");

export const RANDOM_BLOCKS = shader(`
uniform float u_blockSize; // 5–200 px, default 30
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 blockPx = vec2(u_blockSize) / u_resolution;
  vec2 grid = floor(v_uv / blockPx);
  float delay = hash(grid);
  float localP = clamp((u_progress - delay) / (1.0 - delay * 0.8), 0.0, 1.0);
  float edge = step(0.5, localP);
  fragColor = mix(a, b, edge);
}
`, { u_blockSize: 30 }, "Random blocks dissolve to reveal");

export const RANDOM_WIPE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Random per-column wipe
  float n = hash(vec2(floor(v_uv.x * u_resolution.x), 0.0));
  float localP = clamp((u_progress - n * 0.5) / (1.0 - n * 0.5), 0.0, 1.0);
  float edge = step(v_uv.y, localP);
  fragColor = mix(a, b, edge);
}
`, {}, "Random wipe — random per-column dissolve");

export const SPIRAL_BOXES = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Spiral pattern using polar coordinates
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  float theta = atan(center.y, center.x);
  // Spiral arm
  float spiral = fract(theta / 6.2831853 + r * 3.0 - u_progress * 2.0);
  float edge = step(spiral, 0.5);
  fragColor = mix(a, b, edge);
}
`, {}, "Spiral boxes — spiral inward reveal");

export const WEDGE_WIPE = shader(`
uniform float u_softness; // 0–100, default 0 (feather wedge edge)
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Wedge: two opposing triangular sectors
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float angle = atan(center.y, center.x);
  float wedge = abs(sin(angle));
  // Professional addition: feather the wedge edge
  float s = u_softness * 1.33333333;
  float edge = s > 0.0
    ? smoothstep(u_progress - s, u_progress + s, wedge)
    : step(wedge, u_progress);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Wedge wipe — wedge-shaped radial wipe with optional feather");



// ═════════════════════════════════════════════════════════════
// IRIS FAMILY
// ═════════════════════════════════════════════════════════════

export const IRIS_ROUND = shader(`
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float maxR = length(vec2(0.5 * u_resolution.x / u_resolution.y, 0.5));
  float r = length(center);
  float radius = u_progress * maxR;
  float s = u_softness * maxR;
  float edge = s > 0.0
    ? smoothstep(radius - s, radius + s, r)
    : step(r, radius);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris round — circular reveal from center with optional softness");

export const IRIS_BOX = shader(`
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = abs(v_uv - 0.5);
  float size = u_progress * 0.5;
  float s = u_softness * 0.66666667;
  float edgeX = s > 0.0 ? smoothstep(size - s, size + s, center.x) : step(center.x, size);
  float edgeY = s > 0.0 ? smoothstep(size - s, size + s, center.y) : step(center.y, size);
  float edge = edgeX * edgeY;
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris box — rectangular reveal from center with optional softness");

export const IRIS_DIAMOND = shader(`
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = abs(v_uv - 0.5);
  float dist = center.x + center.y;
  float radius = u_progress * 1.0;
  float s = u_softness;
  float edge = s > 0.0
    ? smoothstep(radius - s, radius + s, dist)
    : step(dist, radius);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris diamond — diamond-shaped reveal with optional softness");

export const IRIS_CROSS = shader(`
uniform float u_softness; // 0–100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = abs(v_uv - 0.5);
  float width = u_progress * 0.5;
  float s = u_softness * 0.66666667;
  float hBar = s > 0.0 ? smoothstep(width - s, width + s, center.y) : step(center.y, width);
  float vBar = s > 0.0 ? smoothstep(width - s, width + s, center.x) : step(center.x, width);
  float edge = max(hBar, vBar);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris cross — cross-shaped reveal with optional softness");
