/**
 * scope-synth.ts — Realistic fallback & live data generator for video scopes
 * Matches octavius-core/src/scopes.rs contract.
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

  const sliceWidth = CAPTURE_WIDTH / 3; // 106.66 cols per channel

  // 1. Generate Waveform & RGB Parade density matching reference image
  for (let col = 0; col < CAPTURE_WIDTH; col++) {
    const xNorm = col / CAPTURE_WIDTH;
    const baseLuma =
      Math.sin(xNorm * Math.PI) * 115 +
      55 +
      Math.sin(xNorm * 14) * 20 +
      Math.cos(xNorm * 5) * 15;
    const spread = 24 + Math.cos(xNorm * 7) * 12;

    for (let s = -spread; s <= spread; s += 2) {
      const bin = Math.min(255, Math.max(0, Math.round(baseLuma + s)));
      const density = Math.round((1 - Math.abs(s) / spread) * 60);
      waveform[col * 256 + bin] = Math.min(65535, waveform[col * 256 + bin] + density);
    }
  }

  // 2. RGB Parade per channel slice (0..106 for R, 107..213 for G, 214..319 for B)
  for (let c = 0; c < 3; c++) {
    const startCol = Math.floor(c * sliceWidth);
    const endCol = Math.min(CAPTURE_WIDTH, Math.ceil((c + 1) * sliceWidth));

    for (let col = startCol; col < endCol; col++) {
      const norm = (col - startCol) / sliceWidth;
      const chLuma =
        c === 0
          ? Math.sin(norm * Math.PI) * 120 + 65 + Math.sin(norm * 12) * 18 // Red warmer/higher
          : c === 1
          ? Math.sin(norm * Math.PI) * 110 + 52 + Math.sin(norm * 12) * 15 // Green balanced
          : Math.sin(norm * Math.PI) * 105 + 45 + Math.cos(norm * 10) * 16; // Blue cooler

      const spread = 22 + Math.cos(norm * 6) * 10;
      for (let s = -spread; s <= spread; s += 2) {
        const bin = Math.min(255, Math.max(0, Math.round(chLuma + s)));
        const density = Math.round((1 - Math.abs(s) / spread) * 55);
        rgbParade[c][col * 256 + bin] = Math.min(65535, rgbParade[c][col * 256 + bin] + density);
      }
    }
  }

  // 3. Vectorscope: Skin tone line & golden center cluster
  const count = 4096;
  for (let i = 0; i < count; i++) {
    const angle = (122 + (Math.random() - 0.5) * 32) * (Math.PI / 180);
    const radius = Math.pow(Math.random(), 1.6) * 0.52;
    vectorscopeU[i] = -Math.sin(angle) * radius + (Math.random() - 0.5) * 0.04;
    vectorscopeV[i] = Math.cos(angle) * radius + (Math.random() - 0.5) * 0.04;
  }

  // 4. Histogram overlapping area curves matching reference image
  for (let bin = 0; bin < 256; bin++) {
    const valR =
      Math.exp(-Math.pow((bin - 145) / 40, 2)) * 3600 +
      Math.exp(-Math.pow((bin - 65) / 28, 2)) * 2100;
    const valG =
      Math.exp(-Math.pow((bin - 120) / 45, 2)) * 3100 +
      Math.exp(-Math.pow((bin - 48) / 24, 2)) * 1600;
    const valB =
      Math.exp(-Math.pow((bin - 95) / 50, 2)) * 2800 +
      Math.exp(-Math.pow((bin - 38) / 18, 2)) * 2300;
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
