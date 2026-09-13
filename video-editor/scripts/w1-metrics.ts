/**
 * scripts/w1-metrics.ts — Font metrics audit for W-1 plain fixture.
 *
 * Collects detailed font metrics from both browser (node-canvas) and native
 * (ab_glyph) for the plain fixture, and outputs a structured comparison.
 *
 * Run from video-editor/ with:
 *   node --import tsx scripts/w1-metrics.ts
 */
import { createCanvas, registerFont } from "canvas";
import { readFileSync } from "node:fs";
import { join } from "node:path";

// Register Inter font
registerFont("../native-export-runtime/crates/evaluation/fonts/Inter-Regular.ttf", {
  family: "Inter",
});

interface FontMetrics {
  fontFamily: string;
  fontSize: number;
  fontWeight: string | number;
  // Browser metrics
  browser: {
    advanceWidths: Record<string, number>;
    textWidth: number;
    lineHeight: number;
    ascent: number;
    descent: number;
    baseline: number;
    glyphBounds: Record<string, { x: number; y: number; width: number; height: number }>;
  };
  // Native-like metrics (computed via ab_glyph if available, else estimated)
  native: {
    advanceWidths: Record<string, number>;
    textWidth: number;
    lineHeight: number;
    ascent: number;
    descent: number;
    baseline: number;
  };
  // Comparison
  diff: {
    advanceWidthDeltas: Record<string, number>;
    textWidthDelta: number;
    lineHeightDelta: number;
    ascentDelta: number;
    descentDelta: number;
    baselineDelta: number;
  };
}

function measureBrowser(text: string, fontSize: number, fontFamily: string, fontWeight: string | number): FontMetrics["browser"] {
  const canvas = createCanvas(512, 512);
  const ctx = canvas.getContext("2d");
  ctx.font = `${fontWeight} ${fontSize}px ${fontFamily}`;

  // Measure individual glyphs
  const advanceWidths: Record<string, number> = {};
  const glyphBounds: Record<string, { x: number; y: number; width: number; height: number }> = {};

  for (const ch of "Aa") {
    const metrics = ctx.measureText(ch);
    advanceWidths[ch] = metrics.width;

    // For glyph bounds, we'd need more advanced canvas features
    // Approximate from actualBoundingBox metrics (if available)
    glyphBounds[ch] = {
      x: metrics.actualBoundingBoxLeft ?? 0,
      y: -(metrics.actualBoundingBoxAscent ?? metrics.fontBoundingBoxAscent ?? fontSize),
      width: metrics.width,
      height: (metrics.actualBoundingBoxAscent ?? 0) + (metrics.actualBoundingBoxDescent ?? 0),
    };
  }

  const textMetrics = ctx.measureText(text);
  const textWidth = textMetrics.width;

  // Line height from font metrics
  const ascent = textMetrics.actualBoundingBoxAscent ?? textMetrics.fontBoundingBoxAscent ?? fontSize;
  const descent = textMetrics.actualBoundingBoxDescent ?? textMetrics.fontBoundingBoxDescent ?? fontSize * 0.2;
  const baseline = ascent;
  const lineHeight = ascent + descent;

  return {
    advanceWidths,
    textWidth,
    lineHeight,
    ascent,
    descent,
    baseline,
    glyphBounds,
  };
}

function measureNative(text: string, fontSize: number): FontMetrics["native"] {
  // These would come from ab_glyph in native code
  // For now, we'll read from the native W-1 producer's output
  // or estimate based on known ab_glyph behavior
  // This is a placeholder - real data would come from native side

  // ab_glyph typically has:
  // - ascent = font.ascent(scale)
  // - descent = font.descent(scale) (negative value)
  // - line_gap = font.line_gap(scale)
  // - h_advance = font.h_advance(glyph_id)

  // We'll read from the native golden fixture if available
  return {
    advanceWidths: { "A": 0, "a": 0 },
    textWidth: 0,
    lineHeight: 0,
    ascent: 0,
    descent: 0,
    baseline: 0,
  };
}

function compare(browser: FontMetrics["browser"], native: FontMetrics["native"]): FontMetrics["diff"] {
  const diff: FontMetrics["diff"] = {
    advanceWidthDeltas: {},
    textWidthDelta: 0,
    lineHeightDelta: 0,
    ascentDelta: 0,
    descentDelta: 0,
    baselineDelta: 0,
  };

  // Compare advance widths
  for (const ch of Object.keys(browser.advanceWidths)) {
    if (native.advanceWidths[ch] !== undefined) {
      diff.advanceWidthDeltas[ch] = browser.advanceWidths[ch] - native.advanceWidths[ch];
    }
  }

  diff.textWidthDelta = browser.textWidth - native.textWidth;
  diff.lineHeightDelta = browser.lineHeight - native.lineHeight;
  diff.ascentDelta = browser.ascent - native.ascent;
  diff.descentDelta = browser.descent - native.descent;
  diff.baselineDelta = browser.baseline - native.baseline;

  return diff;
}

async function main(): Promise<void> {
  const text = "Aa";
  const fontSize = 36;
  const fontFamily = "Inter";
  const fontWeight = 400;

  console.log("=== W-1 Font Metrics Audit ===");
  console.log(`Text: "${text}"`);
  console.log(`Font: ${fontFamily}, ${fontWeight}, ${fontSize}px`);
  console.log("");

  // Browser metrics
  const browser = measureBrowser(text, fontSize, fontFamily, fontWeight);
  console.log("=== Browser (node-canvas) ===");
  console.log(JSON.stringify(browser, null, 2));

  // Native metrics - would need to be populated from native side
  // For now, we'll show what we can measure from browser
  console.log("");
  console.log("=== Native (ab_glyph) ===");
  console.log("TODO: Run native metrics collection via W-1 harness");
  console.log("");

  // Summary
  console.log("=== Summary ===");
  console.log(`Browser textWidth: ${browser.textWidth.toFixed(2)}px`);
  console.log(`Browser lineHeight: ${browser.lineHeight.toFixed(2)}px`);
  console.log(`Browser ascent: ${browser.ascent.toFixed(2)}px`);
  console.log(`Browser descent: ${browser.descent.toFixed(2)}px`);
  console.log(`Browser baseline: ${browser.baseline.toFixed(2)}px`);
  console.log("");
  console.log("Advance widths:");
  for (const [ch, w] of Object.entries(browser.advanceWidths)) {
    console.log(`  '${ch}': ${w.toFixed(2)}px`);
  }
}

main().catch((e) => { console.error(e); process.exit(1); });