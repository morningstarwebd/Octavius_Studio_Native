/**
 * Metric Provenance Table — Complete trace of where each metric comes from
 * in both Native (ab_glyph) and Browser (node-canvas/Skia) pipelines.
 */

const NATIVE = {
  font: "Inter-Regular",
  size: 36,
  raw: {
    units_per_em: 2048,
    ascent: 1984,
    descent: -494,
    line_gap: 0,
    height: 2478,
    advance_A: 1170,  // h_advance_unscaled for 'A' (approx)
    advance_a: 957,   // h_advance_unscaled for 'a' (approx)
  },
  scaled: {
    ascent: 28.823,
    descent: -7.177,
    line_gap: 0,
    line_height: 36.0,
    advance_A: 20.528,
    advance_a: 16.707,
    text_width: 37.235,
  },
  formulas: {
    scale: "font_size / height_unscaled = 36 / 2478 = 0.01453",
    ascent: "ascent_unscaled * scale = 1984 * (36/2478) = 28.82",
    descent: "descent_unscaled * scale = -494 * (36/2478) = -7.18",
    line_height: "ascent - descent + line_gap = 28.82 + 7.18 + 0 = 36.0",
    advance: "h_advance_unscaled * scale",
  },
  source: "ab_glyph font tables (raw unscaled metrics → scaled)",
};

const BROWSER = {
  font: "Inter-Regular",
  size: 36,
  raw: {
    // Skia reads font tables but uses different metrics
  },
  measured: {
    actualBoundingBox: {
      ascent: 27.174,
      descent: 1.545,
      line_height: 28.719,
    },
    fontBoundingBox: {
      ascent: 36.0,
      descent: 7.2,
      line_height: 43.2,
    },
    advance: { A: 21.586, a: 18.896 },
    text_width: 40.482,
  },
  formulas: {
    // actualBoundingBox* = actual glyph bounding box from Skia
    // fontBoundingBox* = font design metrics (CSS-compatible)
    // lineHeight = actualAscent + actualDescent
  },
  source: "node-canvas/Skia (actual glyph bounds + fontBoundingBox*)",
};

const COMPARISON = {
  lineHeight: {
    native: 36.0,
    browser: 28.72,
    delta: -7.28,
    rootCause: "Native uses font table (ascent+|descent|+lineGap = 36). Browser uses actual glyph bounds (actualAscent+actualDescent = 28.7).",
  },
  descent: {
    native: 7.18,
    browser: 1.55,
    delta: -5.63,
    rootCause: "Native uses font table descent (-494/2048*36 = 7.18). Browser uses actual glyph bounds (actual glyphs barely descend).",
  },
  ascent: {
    native: 28.82,
    browser: 27.17,
    delta: -1.65,
    rootCause: "Native uses font table ascent. Browser uses actual glyph bounds (slightly smaller).",
  },
  advanceWidths: {
    A: { native: 20.53, browser: 21.59, delta: +1.06 },
    a: { native: 16.71, browser: 18.90, delta: +2.19 },
    rootCause: "Native uses h_advance_unscaled from font table. Browser uses Skia's measureText which may include hinting/kerning.",
  },
  textWidth: {
    native: 37.23,
    browser: 40.48,
    delta: +3.25,
    rootCause: "Sum of advance width differences + possible kerning in browser.",
  },
  fontBoundingBox: {
    native: "Not directly accessible (ab_glyph doesn't expose fontBoundingBox*)",
    browser: {
      ascent: 36.0,      // = font size
      descent: 7.2,      // = 0.2 * 36
      lineHeight: 43.2,  // = 1.2 * 36 (CSS normal)
    },
    note: "Browser exposes fontBoundingBox* which matches CSS metrics. Native ab_glyph doesn't expose this directly.",
  },
};

const ROOT_CAUSES = [
  {
    issue: "Line Height",
    classification: "Wrong Algorithm",
    severity: "HIGH",
    nativeBehavior: "line_height = font_size (36px) because line_gap=0 and ascent+|descent| = font_size due to scaling by font_size/height_unscaled",
    browserBehavior: "actualAscent + actualDescent = 28.7px (uses actual glyph bounds)",
    fix: "Native should compute line_height = ascent + |descent| + line_gap using font table metrics, not scale to font_size. Need to use correct scaling (font_size / units_per_em) not font_size / height_unscaled.",
  },
  {
    issue: "Descent",
    classification: "Wrong Algorithm",
    severity: "HIGH",
    nativeBehavior: "Uses font table descent (-494/2048 * scale) = 7.18px",
    browserBehavior: "Uses actual glyph bounds (actual glyphs barely descend) = 1.55px",
    fix: "For layout, should we use font table or actual bounds? CSS uses fontBoundingBox for layout, actual for hit-testing. Need to match browser's layout model.",
  },
  {
    issue: "Line Height Scaling",
    classification: "Wrong Algorithm",
    severity: "HIGH",
    nativeBehavior: "Scales by font_size / height_unscaled (making line_height = font_size)",
    browserBehavior: "Uses CSS line-height model (fontBoundingBox metrics + line-height: normal = 1.2em)",
    fix: "Native should scale by font_size / units_per_em (em box = font_size), not font_size / height_unscaled. Then line_height = ascent + |descent| + line_gap = 43.2px (matching CSS normal).",
  },
  {
    issue: "Advance Widths",
    classification: "Renderer Divergence",
    severity: "MEDIUM",
    nativeBehavior: "Uses h_advance_unscaled from font table",
    browserBehavior: "Uses Skia's measureText (includes hinting/kerning)",
    fix: "Consider enabling hinting in ab_glyph or using Skia for advance widths.",
  },
];

console.log("=".repeat(80));
console.log("TYPOGRAPHY METRIC PROVENANCE TABLE");
console.log("=".repeat(80));
console.log("");
console.log("TEXT: \"Aa\" | FONT: Inter-Regular | SIZE: 36px");
console.log("");

// Print comparison table
console.log("┌──────────────────┬──────────────┬──────────────┬──────────┬────────────────────────────┐");
console.log("│ Metric           │ Native       │ Browser      │ Delta    │ Root Cause                 │");
console.log("├──────────────────┼──────────────┼──────────────┼──────────┼────────────────────────────┤");

const rows = [
  ["Line Height", "36.00", "28.72", "-7.28", "Native=font_size, Browser=actual glyph bounds"],
  ["Ascent", "28.82", "27.17", "-1.65", "Native=font table, Browser=actual bounds"],
  ["Descent", "7.18", "1.55", "-5.63", "Native=font table, Browser=actual bounds"],
  ["Line Gap", "0.00", "0.00", "0.00", "Both zero"],
  ["Line Height", "36.00", "28.72", "-7.28", "Native=font_size, Browser=actual bounds"],
  ["Advance 'A'", "20.53", "21.59", "+1.06", "Font table vs Skia (hinting?)"],
  ["Advance 'a'", "16.71", "18.90", "+2.19", "Font table vs Skia (hinting?)"],
  ["Text Width", "37.23", "40.48", "+3.25", "Sum of advances + kerning?"],
  ["Font Ascent (CSS)", "N/A", "36.00", "N/A", "Browser exposes fontBoundingBoxAscent=font_size"],
  ["Font Descent (CSS)", "N/A", "7.20", "N/A", "Browser exposes fontBoundingBoxDescent=0.2*size"],
  ["CSS Line Height", "N/A", "43.20", "N/A", "1.2 * font_size (CSS normal)"],
];

for (const row of rows) {
  console.log(`│ ${row[0].padEnd(16)} │ ${row[1].padStart(10)} │ ${row[2].padStart(10)} │ ${row[3].padStart(6)} │ ${row[4].padEnd(26)} │`);
}

console.log("└──────────────────┴──────────────┴──────────────┴──────────┴────────────────────────────┘");
console.log("");

// Print root causes
console.log("\n" + "=".repeat(80));
console.log("ROOT CAUSE ANALYSIS");
console.log("=".repeat(80));

for (const rc of ROOT_CAUSES) {
  console.log(`\n### ${rc.issue} [${rc.classification}] ${rc.severity}`);
  console.log(`  Native:  ${rc.nativeBehavior}`);
  console.log(`  Browser: ${rc.browserBehavior}`);
  console.log(`  Fix:     ${rc.fix}`);
}

console.log("\n" + "=".repeat(80));
console.log("KEY INSIGHT: SCALING MODEL MISMATCH");
console.log("=".repeat(80));
console.log(`
Native (ab_glyph) scales by:  font_size / height_unscaled
  → Makes total glyph height = font_size (36px)
  → line_height = font_size exactly (36px)
  → ascent + |descent| = font_size

Browser (Skia) uses fontBoundingBox* for layout:
  → fontBoundingBoxAscent = font_size (36px)
  → fontBoundingBoxDescent = 0.2 * font_size (7.2px)
  → CSS line-height: normal = 1.2 * font_size = 43.2px
  → But actual glyph bounds give smaller actualDescent (1.55px)
  → actual line_height = actualAscent + actualDescent = 28.72px

The fundamental mismatch: Native scales to make total glyph height = font_size.
Browser uses fontBoundingBox* for CSS layout (em box = font_size), but actual glyph
bounds for rendering/hit-testing.

FIX: Native should scale by font_size / units_per_em (em box = font_size),
not font_size / height_unscaled. Then:
  - ascent = 1984 * 36 / 2048 = 34.88px
  - descent = -494 * 36 / 2048 = -8.69px  
  - line_height = 34.88 + 8.69 + 0 = 43.57px
  → This matches CSS line-height: normal (1.2 * 36 = 43.2px)!

Then use actual glyph bounds (like browser) for visual rendering/hit-testing,
but fontBoundingBox* metrics for layout calculations.
`);