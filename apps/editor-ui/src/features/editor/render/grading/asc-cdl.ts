/**
 * asc-cdl.ts
 * ─────────────────────────────────────────────────────────────
 * Canonical ASC CDL (American Society of Cinematographers
 * Color Decision List) grading transform.
 * 
 * This is the single source of truth for ASC CDL math.
 * Used by: preview, export, fallback renderer.
 * 
 * Transform order (mandatory):
 *   Input RGB → Slope → Offset → Power → Saturation → Output RGB
 */

import { computeLuma } from './color-utils';

export interface CDLParams {
  slopeR: number;
  slopeG: number;
  slopeB: number;
  offsetR: number;
  offsetG: number;
  offsetB: number;
  powerR: number;
  powerG: number;
  powerB: number;
  saturation: number;
}

export interface CDLEffectParams {
  slopeR?: number;
  slopeG?: number;
  slopeB?: number;
  offsetR?: number;
  offsetG?: number;
  offsetB?: number;
  powerR?: number;
  powerG?: number;
  powerB?: number;
  power?: number;
  saturation?: number;
}

export const CDL_DEFAULTS: CDLParams = {
  slopeR: 1.0,
  slopeG: 1.0,
  slopeB: 1.0,
  offsetR: 0,
  offsetG: 0,
  offsetB: 0,
  powerR: 1.0,
  powerG: 1.0,
  powerB: 1.0,
  saturation: 1.0,
};

const REC709_LUMA_R = 0.2126;
const REC709_LUMA_G = 0.7152;
const REC709_LUMA_B = 0.0722;

export function applyCDLTransform(
  input: { r: number; g: number; b: number },
  params: Partial<CDLParams>
): { r: number; g: number; b: number } {
  const p = { ...CDL_DEFAULTS, ...params };
  
  let { r, g, b } = input;
  
  r = Math.max(0, r);
  g = Math.max(0, g);
  b = Math.max(0, b);
  
  r = r * p.slopeR;
  g = g * p.slopeG;
  b = b * p.slopeB;
  
  r = r + p.offsetR;
  g = g + p.offsetG;
  b = b + p.offsetB;
  
  r = Math.max(0, r);
  g = Math.max(0, g);
  b = Math.max(0, b);
  
  r = Math.pow(r, p.powerR);
  g = Math.pow(g, p.powerG);
  b = Math.pow(b, p.powerB);
  
  const luma = REC709_LUMA_R * r + REC709_LUMA_G * g + REC709_LUMA_B * b;
  const sat = p.saturation;
  
  r = luma + sat * (r - luma);
  g = luma + sat * (g - luma);
  b = luma + sat * (b - luma);
  
  return {
    r: Math.max(0, Math.min(1, r)),
    g: Math.max(0, Math.min(1, g)),
    b: Math.max(0, Math.min(1, b)),
  };
}

export function normalizeCDLParams(params: CDLEffectParams): CDLParams {
  const hasPerChannelPower = params.powerR !== undefined || params.powerG !== undefined || params.powerB !== undefined;
  
  if (hasPerChannelPower) {
    return {
      slopeR: params.slopeR ?? 1.0,
      slopeG: params.slopeG ?? 1.0,
      slopeB: params.slopeB ?? 1.0,
      offsetR: params.offsetR ?? 0,
      offsetG: params.offsetG ?? 0,
      offsetB: params.offsetB ?? 0,
      powerR: params.powerR ?? 1.0,
      powerG: params.powerG ?? 1.0,
      powerB: params.powerB ?? 1.0,
      saturation: params.saturation ?? 1.0,
    };
  }
  
  const legacyPower = params.power ?? 1.0;
  return {
    slopeR: params.slopeR ?? 1.0,
    slopeG: params.slopeG ?? 1.0,
    slopeB: params.slopeB ?? 1.0,
    offsetR: params.offsetR ?? 0,
    offsetG: params.offsetG ?? 0,
    offsetB: params.offsetB ?? 0,
    powerR: legacyPower,
    powerG: legacyPower,
    powerB: legacyPower,
    saturation: params.saturation ?? 1.0,
  };
}

export function getCDLGLSL(): string {
  return `
uniform vec3 u_slope;
uniform vec3 u_offset;
uniform vec3 u_power;
uniform float u_saturation;

vec3 applyCDL(vec3 color) {
  vec3 c = color;
  
  c = c * u_slope;
  
  c = c + u_offset;
  
  c = max(c, vec3(0.0));
  
  c = pow(c, u_power);
  
  float luma = 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
  c = luma + u_saturation * (c - luma);
  
  return clamp(c, 0.0, 1.0);
}
`;
}

export function createCDLUniforms(params: CDLParams): Record<string, number[]> {
  return {
    u_slope: [params.slopeR, params.slopeG, params.slopeB],
    u_offset: [params.offsetR, params.offsetG, params.offsetB],
    u_power: [params.powerR, params.powerG, params.powerB],
    u_saturation: [params.saturation],
  };
}