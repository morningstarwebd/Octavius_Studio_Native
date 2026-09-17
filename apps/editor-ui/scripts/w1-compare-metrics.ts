/**
 * scripts/w1-compare-metrics.ts — Compare browser vs native font metrics.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";

interface NativeMetrics {
  font_family: string;
  font_size: number;
  font_weight: number;
  font_style: string;
  advance_widths: Record<string, number>;
  text_width: number;
  line_height: number;
  ascent: number;
  descent: number;
  baseline: number;
}

interface BrowserMetrics {
  advanceWidths: Record<string, number>;
  textWidth: number;
  lineHeight: number;
  ascent: number;
  descent: number;
  baseline: number;
  glyphBounds: Record<string, { x: number; y: number; width: number; height: number }>;
}

async function main(): Promise<void> {
  const native = JSON.parse(readFileSync("../native-export-runtime/tests/parity-fixtures/out/native_metrics.json", "utf8")) as NativeMetrics;

  // Browser metrics from previous run
  const browser: BrowserMetrics = {
    advanceWidths: {
      "A": 21.5859375,
      "a": 18.896484375,
    },
    textWidth: 40.482421875,
    lineHeight: 28.71875,
    ascent: 27.173828125,
    descent: 1.544921875,
    baseline: 27.173828125,
    glyphBounds: {
      "A": { x: -1.17578125, y: -27.173828125, width: 21.5859375, height: 28.173828125 },
      "a": { x: 0.01953125, y: -21.109375, width: 18.896484375, height: 22.654296875 },
    },
  };

  console.log("=== Font Metrics Comparison: Browser (node-canvas) vs Native (ab_glyph) ===");
  console.log(`Text: "Aa", Font: Inter 36px, Weight: 400`);
  console.log("");

  // Advance widths
  console.log("=== Advance Widths ===");
  for (const ch of ["A", "a"]) {
    const b = browser.advanceWidths[ch];
    const n = native.advance_widths[ch];
    const delta = b - n;
    console.log(`  '${ch}': browser=${b.toFixed(3)}px, native=${n.toFixed(3)}px, delta=${delta.toFixed(3)}px (${(delta/b*100).toFixed(1)}%)`);
  }
  console.log("");

  // Text width
  const twDelta = browser.textWidth - native.text_width;
  console.log(`Text width: browser=${browser.textWidth.toFixed(3)}px, native=${native.text_width.toFixed(3)}px, delta=${twDelta.toFixed(3)}px (${(twDelta/browser.textWidth*100).toFixed(1)}%)`);
  console.log("");

  // Line height
  const lhDelta = browser.lineHeight - native.line_height;
  console.log(`Line height: browser=${browser.lineHeight.toFixed(3)}px, native=${native.line_height.toFixed(3)}px, delta=${lhDelta.toFixed(3)}px (${(lhDelta/browser.lineHeight*100).toFixed(1)}%)`);
  console.log("");

  // Ascent
  const ascDelta = browser.ascent - native.ascent;
  console.log(`Ascent: browser=${browser.ascent.toFixed(3)}px, native=${native.ascent.toFixed(3)}px, delta=${ascDelta.toFixed(3)}px (${(ascDelta/browser.ascent*100).toFixed(1)}%)`);
  console.log("");

  // Descent
  const descDelta = browser.descent - native.descent;
  console.log(`Descent: browser=${browser.descent.toFixed(3)}px, native=${native.descent.toFixed(3)}px, delta=${descDelta.toFixed(3)}px (${(descDelta/browser.descent*100).toFixed(1)}%)`);
  console.log("");

  // Baseline
  const baseDelta = browser.baseline - native.baseline;
  console.log(`Baseline: browser=${browser.baseline.toFixed(3)}px, native=${native.baseline.toFixed(3)}px, delta=${baseDelta.toFixed(3)}px (${(baseDelta/browser.baseline*100).toFixed(1)}%)`);
  console.log("");

  // Analysis
  console.log("=== Analysis ===");
  const maxAdvanceDelta = Math.max(...Object.keys(native.advance_widths).map(ch => Math.abs(browser.advanceWidths[ch] - native.advance_widths[ch])));
  console.log(`Max advance width delta: ${maxAdvanceDelta.toFixed(3)}px`);
  console.log(`Text width delta: ${twDelta.toFixed(3)}px (${(twDelta/browser.textWidth*100).toFixed(1)}%)`);
  console.log(`Line height delta: ${lhDelta.toFixed(3)}px (${(lhDelta/browser.lineHeight*100).toFixed(1)}%)`);
  console.log(`Ascent delta: ${ascDelta.toFixed(3)}px (${(ascDelta/browser.ascent*100).toFixed(1)}%)`);
  console.log(`Descent delta: ${descDelta.toFixed(3)}px (${(descDelta/browser.descent*100).toFixed(1)}%)`);

  // Key finding
  console.log("");
  console.log("=== Key Findings ===");
  console.log(`1. Native (ab_glyph) line_height = ${native.line_height}px = font_size exactly`);
  console.log(`   Browser line_height = ${browser.lineHeight.toFixed(2)}px = ${(browser.lineHeight/native.font_size*100).toFixed(1)}% of font_size`);
  console.log(`   Native uses line_gap = 0, ascent+descent = font_size`);
  console.log(`   Browser uses CSS line-height default (likely 1.2em = 43.2px, but measures 28.7px)`);
  console.log("");
  console.log(`2. Native ascent (${native.ascent.toFixed(2)}) > Browser ascent (${browser.ascent.toFixed(2)})`);
  console.log(`   Difference: ${(native.ascent - browser.ascent).toFixed(2)}px`);
  console.log("");
  console.log(`3. Native text_width (${native.text_width.toFixed(2)}) < Browser text_width (${browser.textWidth.toFixed(2)})`);
  console.log(`   Difference: ${(browser.textWidth - native.text_width).toFixed(2)}px`);
  console.log("");
  console.log(`4. Advance widths: Native consistently smaller`);
  console.log(`   'A': ${native.advance_widths.A.toFixed(2)} vs ${browser.advanceWidths.A.toFixed(2)} (${(browser.advanceWidths.A - native.advance_widths.A).toFixed(2)}px diff)`);
  console.log(`   'a': ${native.advance_widths.a.toFixed(2)} vs ${browser.advanceWidths.a.toFixed(2)} (${(browser.advanceWidths.a - native.advance_widths.a).toFixed(2)}px diff)`);
}

main().catch((e: unknown) => { console.error(e); process.exit(1); });

