/**
 * scripts/w1-browser-metrics.ts — Browser font metrics audit using node-canvas.
 */
import { createCanvas, registerFont } from "canvas";
import { readFileSync } from "node:fs";
import { join } from "node:path";

registerFont("../native-export-runtime/crates/evaluation/fonts/Inter-Regular.ttf", {
  family: "Inter",
});

const canvas = createCanvas(512, 512);
const ctx = canvas.getContext("2d");

const fontSize = 36;
const fontFamily = "Inter";
const fontWeight = 400;
const text = "Aa";

ctx.font = `${fontWeight} ${fontSize}px ${fontFamily}`;

// Measure individual glyphs
const advanceWidths: Record<string, number> = {};
const glyphBounds: Record<string, { x: number; y: number; width: number; height: number }> = {};

for (const ch of "Aa") {
  const metrics = ctx.measureText(ch);
  advanceWidths[ch] = metrics.width;
  glyphBounds[ch] = {
    x: metrics.actualBoundingBoxLeft ?? 0,
    y: -(metrics.actualBoundingBoxAscent ?? metrics.fontBoundingBoxAscent ?? fontSize),
    width: metrics.width,
    height: (metrics.actualBoundingBoxAscent ?? 0) + (metrics.actualBoundingBoxDescent ?? 0),
  };
}

const textMetrics = ctx.measureText(text);
const textWidth = textMetrics.width;

// Font-level metrics from actualBoundingBox*
const ascent = textMetrics.actualBoundingBoxAscent ?? textMetrics.fontBoundingBoxAscent ?? fontSize;
const descent = textMetrics.actualBoundingBoxDescent ?? textMetrics.fontBoundingBoxDescent ?? fontSize * 0.2;
const baseline = ascent;
const lineHeight = ascent + descent;

// Also try to get fontBoundingBox* for comparison
const fontAscent = textMetrics.fontBoundingBoxAscent ?? fontSize;
const fontDescent = textMetrics.fontBoundingBoxDescent ?? fontSize * 0.2;
const fontLineHeight = fontAscent + fontDescent;

console.log("=== Browser (node-canvas/Skia) Metrics ===");
console.log(`Text: "${text}"`);
console.log(`Font: Inter, 400, ${fontSize}px`);
console.log("");

console.log("=== Advance Widths (measureText) ===");
for (const [ch, w] of Object.entries(advanceWidths)) {
  console.log(`  '${ch}': ${w.toFixed(3)}px`);
}
console.log(`Text width: ${textWidth.toFixed(3)}px`);
console.log("");

console.log("=== Glyph Bounds (actualBoundingBox*) ===");
for (const [ch, b] of Object.entries(glyphBounds)) {
  console.log(`  '${ch}': x=${b.x.toFixed(3)}, y=${b.y.toFixed(3)}, w=${b.width.toFixed(3)}, h=${b.height.toFixed(3)}`);
}
console.log("");

console.log("=== Font Metrics (actualBoundingBox*) ===");
console.log(`ascent: ${ascent.toFixed(3)}px`);
console.log(`descent: ${descent.toFixed(3)}px`);
console.log(`baseline: ${baseline.toFixed(3)}px`);
console.log(`lineHeight: ${lineHeight.toFixed(3)}px`);
console.log("");

console.log("=== Font Metrics (fontBoundingBox*) ===");
console.log(`fontAscent: ${fontAscent.toFixed(3)}px`);
console.log(`fontDescent: ${fontDescent.toFixed(3)}px`);
console.log(`fontLineHeight: ${fontLineHeight.toFixed(3)}px`);
console.log("");

// Also test with different font sizes
console.log("=== Scaling Test ===");
for (const fs of [12, 16, 24, 36, 48, 72]) {
  ctx.font = `${fontWeight} ${fs}px ${fontFamily}`;
  const m = ctx.measureText("Aa");
  const a = m.actualBoundingBoxAscent ?? m.fontBoundingBoxAscent ?? fs;
  const d = m.actualBoundingBoxDescent ?? m.fontBoundingBoxDescent ?? fs * 0.2;
  console.log(`  ${fs}px: width=${m.width.toFixed(2)}, ascent=${a.toFixed(2)}, descent=${d.toFixed(2)}, lineH=${(a+d).toFixed(2)}`);
}

console.log("");
console.log("=== fontBoundingBoxAscent/Descent at 36px ===");
ctx.font = `${fontWeight} ${fontSize}px ${fontFamily}`;
const m36 = ctx.measureText("A");
console.log(`A: fbAscent=${m36.fontBoundingBoxAscent?.toFixed(2)}, fbDescent=${m36.fontBoundingBoxDescent?.toFixed(2)}`);
const m36a = ctx.measureText("a");
console.log(`a: fbAscent=${m36a.fontBoundingBoxAscent?.toFixed(2)}, fbDescent=${m36a.fontBoundingBoxDescent?.toFixed(2)}`);