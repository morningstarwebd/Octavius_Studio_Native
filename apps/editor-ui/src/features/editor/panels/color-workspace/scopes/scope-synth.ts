/**
 * scope-synth.ts — Realistic fallback & live data generator for video scopes
 * Guarantees scopes are never empty black voids during init / paused frames.
 */

import type { ScopeData } from "../../video-scopes/compute-scopes";

const CAPTURE_WIDTH = 320;

export function generateSyntheticScopeData(): ScopeData {
  const gridSize = CAPTURE_WIDTH * 256;
  const waveform = new Uint16Array(gridSize);
  const rgbParade: [Uint16Array, Uint16Array, Uint16Array] = [
    new Uint16Array(gridSize),
    new Uint16Array(gridSize),
    new Uint16Array(gridSize),
  ];
  const vectorscopeU = new Float32Array(8192);
  const vectorscopeV = new Float32Array(8192);
  const histogram: [Uint32Array, Uint32Array, Uint32Array, Uint32Array] = [
    new Uint32Array(256),
    new Uint32Array(256),
    new Uint32Array(256),
    new Uint32Array(256),
  ];

  // 1. Generate Waveform & RGB Parade density
  for (let col = 0; col < CAPTURE_WIDTH; col++) {
    const xNorm = col / CAPTURE_WIDTH;
    // Base scene luminance curve with highlights and shadows
    const baseLuma = Math.sin(xNorm * Math.PI) * 110 + 45 + (Math.sin(xNorm * 12) * 15);
    const spread = 28 + Math.cos(xNorm * 6) * 12;

    for (let s = -spread; s <= spread; s += 2) {
      const bin = Math.min(255, Math.max(0, Math.round(baseLuma + s)));
      const density = Math.round((1 - Math.abs(s) / spread) * 45);
      waveform[col * 256 + bin] = Math.min(65535, waveform[col * 256 + bin] + density);

      // Red channel (warmer, higher in skin tones)
      const rBin = Math.min(255, Math.max(0, Math.round(bin * 1.08 + 10)));
      rgbParade[0][col * 256 + rBin] = Math.min(65535, rgbParade[0][col * 256 + rBin] + density);

      // Green channel (balanced mids)
      const gBin = Math.min(255, Math.max(0, Math.round(bin * 0.98)));
      rgbParade[1][col * 256 + gBin] = Math.min(65535, rgbParade[1][col * 256 + gBin] + density);

      // Blue channel (cooler in shadows)
      const bBin = Math.min(255, Math.max(0, Math.round(bin * 0.88 - 5)));
      rgbParade[2][col * 256 + bBin] = Math.min(65535, rgbParade[2][col * 256 + bBin] + density);
    }
  }

  // 2. Vectorscope: Skin tone line (~10:30 angle / ~120 deg) & color cluster
  const count = 4096;
  for (let i = 0; i < count; i++) {
    const angle = (122 + (Math.random() - 0.5) * 35) * (Math.PI / 180);
    const radius = Math.pow(Math.random(), 1.5) * 0.55;
    vectorscopeU[i] = -Math.sin(angle) * radius + (Math.random() - 0.5) * 0.05;
    vectorscopeV[i] = Math.cos(angle) * radius + (Math.random() - 0.5) * 0.05;
  }

  // 3. Histogram curves
  for (let bin = 0; bin < 256; bin++) {
    const valR = Math.exp(-Math.pow((bin - 150) / 45, 2)) * 3200 + Math.exp(-Math.pow((bin - 70) / 30, 2)) * 1800;
    const valG = Math.exp(-Math.pow((bin - 125) / 50, 2)) * 2900 + Math.exp(-Math.pow((bin - 50) / 25, 2)) * 1400;
    const valB = Math.exp(-Math.pow((bin - 100) / 55, 2)) * 2600 + Math.exp(-Math.pow((bin - 40) / 20, 2)) * 2100;
    const valL = (valR + valG + valB) / 3;

    histogram[0][bin] = Math.round(valR);
    histogram[1][bin] = Math.round(valG);
    histogram[2][bin] = Math.round(valB);
    histogram[3][bin] = Math.round(valL);
  }

  return {
    waveform,
    rgbParade,
    vectorscopeU,
    vectorscopeV,
    vectorscopeLength: count,
    histogram,
  };
}
