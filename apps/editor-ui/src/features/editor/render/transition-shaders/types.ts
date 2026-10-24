/**
 * transition-shaders/types.ts
 * Shared GLSL vertex shader, header definitions, and shader constructor helper.
 */

export const TRANSITION_VERTEX_SHADER = `#version 300 es
precision highp float;
in vec2 a_position;
in vec2 a_texCoord;
out vec2 v_uv;
void main() {
  v_uv = a_texCoord;
  gl_Position = vec4(a_position, 0.0, 1.0);
}
`;

// ─────────────────────────────────────────────────────────────
// SHARED GLSL SNIPPETS (included at top of each fragment shader)
// ─────────────────────────────────────────────────────────────

const SHARED_HEADER = `#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 fragColor;

uniform sampler2D u_textureA;
uniform sampler2D u_textureB;
uniform float u_progress;
uniform vec2 u_resolution;

// Rec.709 luma
float luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

// Gamma conversion helpers
vec3 srgbToLinear(vec3 c) { return pow(c, vec3(2.2)); }
vec3 linearToSrgb(vec3 c) { return pow(c, vec3(1.0 / 2.2)); }
vec3 mixLinear(vec3 a, vec3 b, float t) { return linearToSrgb(mix(srgbToLinear(a), srgbToLinear(b), t)); }

// Pseudo-random
float hash(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// Noise
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = hash(i);
  float b = hash(i + vec2(1.0, 0.0));
  float c = hash(i + vec2(0.0, 1.0));
  float d = hash(i + vec2(1.0, 1.0));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// -- Cross-backend deterministic hashing (ihash / iinoise) --
// fract(sin())*K hashes diverge irreducibly between GL drivers and the native
// WGSL backend (ulp differences flip pseudo-random values), which breaks any
// transition whose wipe/threshold decisions consume them. ihash uses only
// integer bit math — bit-reproducible everywhere. iinoise is value noise over
// the ihash lattice with identical smoothstep weights. The native WGSL ports
// implement the exact same functions. Used ONLY by transitions that need
// deterministic cross-backend randomness.
float ihash(vec2 p) {
  int n = int(p.x) * 374761393 + int(p.y) * 668265263;
  n = (n ^ (n >> 13)) * 1274126177;
  n = n ^ (n >> 16);
  return float(n & 0x7fffffff) / 2147483647.0;
}
float iinoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = ihash(i);
  float b = ihash(i + vec2(1.0, 0.0));
  float c = ihash(i + vec2(0.0, 1.0));
  float d = ihash(i + vec2(1.0, 1.0));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
`;

// ─────────────────────────────────────────────────────────────
// TRANSITION SHADER DEFINITION
// ─────────────────────────────────────────────────────────────

export interface TransitionShaderDef {
  /** Fragment shader GLSL source (header is prepended automatically) */
  fragment: string;
  /** Default uniform values (overridable at runtime) */
  defaultUniforms: Record<string, number>;
  /** Human-readable description */
  description: string;
}

// Helper: build a full fragment shader from body (prepends shared header)
function shader(body: string, defaultUniforms: Record<string, number> = {}, description = ""): TransitionShaderDef {
  return {
    fragment: SHARED_HEADER + "\n" + body,
    defaultUniforms,
    description,
  };
}

export { SHARED_HEADER, shader };
