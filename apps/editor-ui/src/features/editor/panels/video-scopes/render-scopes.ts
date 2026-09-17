/**
 * render-scopes.ts — Professional Canvas2D scope rendering
 *
 * Waveform/RGB Parade: cloud (density) rendering via ImageData.
 * Vectorscope: polar plot with Rec.709 YUV, skin tone line, saturation rings.
 * Histogram: filled area chart with R, G, B, Luma overlays.
 */

import type { ScopeData } from "./compute-scopes";

const BG = [13, 14, 16]; // #0D0E10 — scope inner surface
const GRID_COLOR = "rgba(255,255,255,0.06)";
const GRID_COLOR_STRONG = "rgba(255,255,255,0.08)";
const LABEL_COLOR = "rgba(255,255,255,0.38)";
const FONT = "11px Inter, system-ui, sans-serif";

// ─── Helpers ────────────────────────────────────────────────────────────────

/**
 * Draw IRE grid lines and labels.
 * @param maxIRE - Maximum IRE value (100 for SDR, 100+ for HDR)
 * @param steps - Number of grid divisions (4 = 5 lines for SDR)
 */
function drawIREGrid(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  steps: number = 4,
  maxIRE: number = 100
): void {
  ctx.strokeStyle = GRID_COLOR;
  ctx.lineWidth = 0.5;
  for (let i = 0; i <= steps; i++) {
    const y = (i / steps) * h;
    ctx.beginPath();
    ctx.moveTo(0, y);
    ctx.lineTo(w, y);
    ctx.stroke();
  }

  // IRE labels (0 at bottom, maxIRE at top)
  ctx.fillStyle = LABEL_COLOR;
  ctx.font = FONT;
  ctx.textAlign = "left";
  for (let i = 0; i <= steps; i++) {
    const ire = maxIRE - (i / steps) * maxIRE;
    const y = (i / steps) * h + 3;
    ctx.fillText(`${Math.round(ire)} IRE`, 2, y);
  }
}

/**
 * Render a 2D density buffer as a heatmap using ImageData.
 * Buffer layout: [col * 256 + brightness] = count
 * maxVal = highest count for normalization.
 */
function renderDensityCloud(
  imgData: Uint8ClampedArray,
  w: number,
  h: number,
  bufW: number,       // source buffer width (CAPTURE_WIDTH)
  density: Uint16Array,
  color: [number, number, number], // RGB for the scope
): void {
  // Find max density for normalization
  let maxVal = 1;
  for (let i = 0; i < density.length; i++) {
    if (density[i] > maxVal) maxVal = density[i];
  }

  // Map buffer columns → canvas pixels
  const colScale = bufW / w;

  for (let cx = 0; cx < w; cx++) {
    const srcCol = Math.min(Math.round(cx * colScale), bufW - 1);

    for (let cy = 0; cy < h; cy++) {
      // Canvas y=0 is top (brightest), y=h is bottom (darkest)
      // Buffer bin 0 = black, bin 255 = white
      const bin = Math.round(((h - 1 - cy) / (h - 1)) * 255);
      const count = density[srcCol * 256 + bin];

      if (count > 0) {
        // Log-scaled intensity for better visibility
        const intensity = Math.min(1, Math.log(1 + count) / Math.log(1 + maxVal));

        const pi = (cy * w + cx) * 4;
        // Blend: keep existing pixel brightness, add color
        imgData[pi] = Math.min(255, imgData[pi] + Math.round(color[0] * intensity));
        imgData[pi + 1] = Math.min(255, imgData[pi + 1] + Math.round(color[1] * intensity));
        imgData[pi + 2] = Math.min(255, imgData[pi + 2] + Math.round(color[2] * intensity));
        imgData[pi + 3] = 255;
      }
    }
  }
}

// ─── Waveform (Luma) ────────────────────────────────────────────────────────

export function drawWaveform(
  ctx: CanvasRenderingContext2D,
  density: Uint16Array,
  w: number,
  h: number
): void {
  // Fill background
  ctx.fillStyle = `rgb(${BG[0]},${BG[1]},${BG[2]})`;
  ctx.fillRect(0, 0, w, h);

  // IRE grid
  drawIREGrid(ctx, w, h);

  // Render cloud
  const imgData = ctx.getImageData(0, 0, w, h);
  renderDensityCloud(imgData.data, w, h, 320, density, [64, 228, 128]); // green
  ctx.putImageData(imgData, 0, 0);
}

// ─── RGB Parade ─────────────────────────────────────────────────────────────

export function drawRGBParade(
  ctx: CanvasRenderingContext2D,
  channels: [Uint16Array, Uint16Array, Uint16Array],
  w: number,
  h: number
): void {
  ctx.fillStyle = `rgb(${BG[0]},${BG[1]},${BG[2]})`;
  ctx.fillRect(0, 0, w, h);

  // Reference grid (no IRE labels — plots raw channel values 0-255)
  ctx.strokeStyle = GRID_COLOR;
  ctx.lineWidth = 0.5;
  for (let i = 0; i <= 4; i++) {
    const y = (i / 4) * h;
    ctx.beginPath();
    ctx.moveTo(0, y);
    ctx.lineTo(w, y);
    ctx.stroke();
  }

  // Vertical dividers
  const third = Math.floor(w / 3);
  ctx.strokeStyle = GRID_COLOR_STRONG;
  ctx.lineWidth = 0.5;
  for (let i = 1; i < 3; i++) {
    ctx.beginPath();
    ctx.moveTo(third * i, 0);
    ctx.lineTo(third * i, h);
    ctx.stroke();
  }

  // Channel labels
  ctx.fillStyle = LABEL_COLOR;
  ctx.font = FONT;
  ctx.textAlign = "center";
  ctx.fillText("R", third * 0.5, 10);
  ctx.fillText("G", third * 1.5, 10);
  ctx.fillText("B", third * 2.5, 10);

  const colors: [number, number, number][] = [
    [238, 82, 82],   // Red
    [82, 224, 110],  // Green
    [86, 150, 244],  // Blue
  ];

  const imgData = ctx.getImageData(0, 0, w, h);

  for (let ch = 0; ch < 3; ch++) {
    // Each channel renders into its own 1/3 column region
    // The compute buffer already stores data in 1/3-column bins
    renderDensityCloud(imgData.data, w, h, 320, channels[ch], colors[ch]);
  }

  ctx.putImageData(imgData, 0, 0);
}

// ─── Vectorscope ────────────────────────────────────────────────────────────

const VS_PADDING = 16;

/**
 * Skin tone line at 103° (I-line) — standard for broadcast colorists.
 * In Rec.709 YUV space, human skin clusters around this angle.
 */
const SKIN_LINE_DEG = 31;

/**
 * Target box angles for standard colors (degrees in U/V polar space).
 * These are the broadcast-standard vectorscope targets.
 */
const TARGETS: { angle: number; color: string; label: string }[] = [
  { angle: 9,   color: "#e08a8a", label: "R" },    // Red
  { angle: 151, color: "#8ad0a0", label: "G" },    // Green
  { angle: 262, color: "#8aa8e0", label: "B" },    // Blue
  { angle: 189, color: "#66c9c9", label: "Cy" },   // Cyan
  { angle: 331, color: "#d08ad0", label: "Mg" },   // Magenta
  { angle: 82,  color: "#d0c88a", label: "Yl" },   // Yellow
];

export function drawVectorscope(
  ctx: CanvasRenderingContext2D,
  scopeData: ScopeData,
  size: number
): void {
  ctx.fillStyle = `rgb(${BG[0]},${BG[1]},${BG[2]})`;
  ctx.fillRect(0, 0, size, size);

  const cx = size / 2;
  const cy = size / 2;
  const maxRadius = (size - VS_PADDING * 2) / 2;

  // Max U/V for normalization
  // With normalized inputs (Rn,Gn,Bn ∈ [0,1]):
  //   max |U| = 0.492, max |V| = 0.877
  // Normalize so the full gamut fits inside the circle
  const maxUV = 0.877;

  // ── Saturation rings (25%, 50%, 75%, 100%) ────────────────────────────
  ctx.strokeStyle = GRID_COLOR;
  ctx.lineWidth = 0.5;
  for (let i = 1; i <= 4; i++) {
    const r = (i / 4) * maxRadius;
    ctx.beginPath();
    ctx.arc(cx, cy, r, 0, Math.PI * 2);
    ctx.stroke();
  }

  // ── Crosshair ─────────────────────────────────────────────────────────
  ctx.beginPath();
  ctx.moveTo(cx - maxRadius, cy);
  ctx.lineTo(cx + maxRadius, cy);
  ctx.moveTo(cx, cy - maxRadius);
  ctx.lineTo(cx, cy + maxRadius);
  ctx.stroke();

  // ── Skin tone line (103° I-line) ──────────────────────────────────────
  const skinRad = (SKIN_LINE_DEG * Math.PI) / 180;
  ctx.strokeStyle = "rgba(232,182,130,0.2)";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(cx, cy);
  ctx.lineTo(
    cx + Math.cos(skinRad) * maxRadius,
    cy - Math.sin(skinRad) * maxRadius
  );
  ctx.stroke();

  // ── Target boxes ──────────────────────────────────────────────────────
  ctx.font = FONT;
  ctx.textAlign = "center";
  for (const t of TARGETS) {
    const a = (t.angle * Math.PI) / 180;
    const x = cx + Math.cos(a) * maxRadius * 0.85;
    const y = cy - Math.sin(a) * maxRadius * 0.85;
    ctx.fillStyle = t.color;
    ctx.globalAlpha = 0.45;
    ctx.fillText(t.label, x, y + 3);
    ctx.globalAlpha = 1;
  }

  // ── Axis labels ───────────────────────────────────────────────────────
  ctx.fillStyle = LABEL_COLOR;
  ctx.textAlign = "center";
  ctx.fillText("U-", cx, cy - maxRadius - 3);
  ctx.fillText("U+", cx, cy + maxRadius + 9);
  ctx.textAlign = "left";
  ctx.fillText("V+", cx + maxRadius + 3, cy + 3);
  ctx.textAlign = "right";
  ctx.fillText("V-", cx - maxRadius - 3, cy + 3);

  // ── Plot samples as density cloud ─────────────────────────────────────
  const sampleCount = scopeData.vectorscopeLength;
  if (sampleCount === 0) return;

  const imgData = ctx.getImageData(0, 0, size, size);
  const pixels = imgData.data;

  for (let i = 0; i < sampleCount; i++) {
    const U = scopeData.vectorscopeU[i];
    const V = scopeData.vectorscopeV[i];

    // Map U/V to canvas position
    // U maps to Y-axis (up = positive), V maps to X-axis (right = positive)
    const normR = Math.sqrt(U * U + V * V) / maxUV;
    if (normR > 1) continue; // outside gamut circle

    const angle = Math.atan2(-U, V); // atan2(-U, V) for standard vectorscope orientation
    const px = Math.round(cx + Math.cos(angle) * normR * maxRadius);
    const py = Math.round(cy - Math.sin(angle) * normR * maxRadius);

    if (px >= 0 && px < size && py >= 0 && py < size) {
      // Accumulate with additive blending for density visualization
      const pi = (py * size + px) * 4;
      pixels[pi] = Math.min(255, pixels[pi] + 35);       // R
      pixels[pi + 1] = Math.min(255, pixels[pi + 1] + 125); // G
      pixels[pi + 2] = Math.min(255, pixels[pi + 2] + 35);  // B
      pixels[pi + 3] = 255;

      // 2×2 dot for visibility
      for (let dy = -1; dy <= 1; dy += 2) {
        for (let dx = -1; dx <= 1; dx += 2) {
          const nx = px + dx;
          const ny = py + dy;
          if (nx >= 0 && nx < size && ny >= 0 && ny < size) {
            const npi = (ny * size + nx) * 4;
            pixels[npi] = Math.min(255, pixels[npi] + 12);
            pixels[npi + 1] = Math.min(255, pixels[npi + 1] + 45);
            pixels[npi + 2] = Math.min(255, pixels[npi + 2] + 12);
          }
        }
      }
    }
  }

  ctx.putImageData(imgData, 0, 0);
}

// ─── Histogram ──────────────────────────────────────────────────────────────

export function drawHistogram(
  ctx: CanvasRenderingContext2D,
  channels: [Uint32Array, Uint32Array, Uint32Array, Uint32Array],
  w: number,
  h: number
): void {
  // Plot inset — keeps the data clear of the card's rounded corners
  // so nothing appears clipped at the sides (presentation only).
  const padX = 8;

  ctx.fillStyle = `rgb(${BG[0]},${BG[1]},${BG[2]})`;
  ctx.fillRect(0, 0, w, h);

  // Grid
  ctx.strokeStyle = GRID_COLOR;
  ctx.lineWidth = 0.5;
  for (let i = 0; i <= 4; i++) {
    const y = (i / 4) * h;
    ctx.beginPath();
    ctx.moveTo(padX, y);
    ctx.lineTo(w - padX, y);
    ctx.stroke();
  }

  // Subtle baseline along the bottom of the plotting area
  ctx.strokeStyle = GRID_COLOR_STRONG;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(padX, h - 0.5);
  ctx.lineTo(w - padX, h - 0.5);
  ctx.stroke();

  // Axis labels
  ctx.fillStyle = LABEL_COLOR;
  ctx.font = FONT;
  ctx.textAlign = "center";
  ctx.fillText("0", 8, h - 2);
  ctx.fillText("255", w - 14, h - 2);
  ctx.fillText("Black", 24, h - 11);
  ctx.fillText("White", w - 24, h - 11);

  const colors = [
    "rgba(238,82,82,0.48)",    // R
    "rgba(82,224,110,0.48)",   // G
    "rgba(86,150,244,0.48)",   // B
    "rgba(255,255,255,0.35)",  // Luma
  ];

  // Draw each channel as filled area
  for (let ch = 0; ch < 4; ch++) {
    const data = channels[ch];

    // Find peak for normalization
    let max = 1;
    for (let i = 0; i < 256; i++) {
      if (data[i] > max) max = data[i];
    }

    ctx.fillStyle = colors[ch];
    ctx.beginPath();
    ctx.moveTo(padX, h);

    for (let i = 0; i < 256; i++) {
      const x = padX + (i / 255) * (w - padX * 2);
      const y = h - (data[i] / max) * h * 0.95;
      ctx.lineTo(x, y);
    }

    ctx.lineTo(w - padX, h);
    ctx.closePath();
    ctx.fill();
  }
}
