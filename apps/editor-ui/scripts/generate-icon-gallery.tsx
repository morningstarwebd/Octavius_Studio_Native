/**
 * Documentation tool: renders every Octavius glyph in the v2 family to a
 * standalone HTML contact sheet in docs/20_SUBSYSTEM_SPECS/icons/.
 *
 * Run: npx tsx scripts/generate-icon-gallery.tsx
 */
import * as fs from "node:fs";
import * as path from "node:path";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  OCTAVIUS_GLYPHS,
  type OctaviusIconComponent,
  type OctaviusIconName,
} from "../src/components/shared/octavius-icons";

type GlyphEntry = [OctaviusIconName, OctaviusIconComponent];

const entries = (Object.entries(OCTAVIUS_GLYPHS) as GlyphEntry[]).sort(([a], [b]) =>
  a.localeCompare(b)
);

const renderGlyph = (name: OctaviusIconName, Component: OctaviusIconComponent, size: number) =>
  renderToStaticMarkup(React.createElement(Component, { size })).replace(
    /^<svg/,
    `<svg data-glyph="${name}"`
  );

const cell = ([name, Component]: GlyphEntry) => `
  <div class="cell">
    <div class="row light">${renderGlyph(name, Component, 16)}</div>
    <div class="row dark">${renderGlyph(name, Component, 16)}</div>
    <div class="row dark">${renderGlyph(name, Component, 40)}</div>
    <code>${name}</code>
  </div>`;

const html = `<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<title>Octavius Glyph System v2 — Contact Sheet</title>
<style>
  body { margin: 0; padding: 32px; background: #0d0d11; color: #e7e7ee;
         font: 12px/1.5 ui-monospace, monospace; }
  h1 { font-size: 18px; font-weight: 500; letter-spacing: .04em; margin: 0 0 4px; }
  p { color: #8b8b9a; margin: 0 0 24px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(132px, 1fr)); gap: 12px; }
  .cell { border: 1px solid #2a2a34; border-radius: 8px; padding: 10px; }
  .row { height: 56px; display: flex; align-items: center; justify-content: center; border-radius: 5px; }
  .row.light { background: #f4f4f7; color: #18181f; }
  .row.dark { background: #16161d; color: #a78bfa; }
  .row + .row { margin-top: 4px; }
  code { display: block; margin-top: 8px; font-size: 10px; color: #8b8b9a; text-align: center; }
</style></head><body>
<h1>Octavius Glyph System v2</h1>
<p>${entries.length} hand-crafted inline SVG glyphs · light / dark / 40px · generated contact sheet</p>
<div class="grid">${entries.map(cell).join("")}</div>
</body></html>
`;

const out = path.resolve(__dirname, "../../../docs/20_SUBSYSTEM_SPECS/icons/icon-system-v2-preview.html");
fs.writeFileSync(out, html, "utf8");
console.log(`Wrote ${out} (${entries.length} glyphs)`);
