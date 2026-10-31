/**
 * Rendered-frame parity harness (evidence, not part of the fast unit suite).
 *
 * Renders the REAL `layer-spec` SVG (the exact string handed to
 * `mask-image` by the preview) in headless Chromium and compares two things:
 *
 *  A. the SVG's composited alpha channel, and
 *  B. the alpha the browser applies when that SVG is used as a CSS mask,
 *
 * against an independent per-pixel reference that evaluates the canonical
 * native stack: per-layer `apply_mask_semantics`, then the documented combine
 * fold with the same seed rule the SVG uses.
 *
 * Matte frames are produced by the production `PreviewMatteProvider` (fixture
 * adapter, real luminance folding + PNG embedding), so the comparison covers
 * the snapshot → SVG → raster path end to end.
 *
 * Usage:  node --import tsx tests/parity/matte-mask-parity.ts
 * Requires Chromium/Edge. Exits non-zero when a scenario exceeds tolerance.
 */

import assert from "node:assert/strict";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { buildMaskStackRender, maskStackToSvg } from "../../src/features/editor/player/mask/layer-spec";
import { PreviewMatteProvider } from "../../src/features/editor/player/mask/matte-provider";
import { renderAll } from "./browser";
import { FixtureAdapter, H, mask, matteMask, W } from "./fixtures";
import { matteLayer, rectLayer, references, stats, type Layer, type Scenario } from "./reference";

const OUT_DIR = join(dirname(fileURLToPath(import.meta.url)), "out");

interface ScenarioDef {
  name: string;
  masks: ReturnType<typeof mask>[];
  layers: Layer[];
  tolerance: number;
}

const DEFS: ScenarioDef[] = [
  {
    name: "geometry rect (lighten)",
    masks: [mask({ id: "g1", type: "rectangle", x: 36, y: 8, width: 24, height: 32, combine: "lighten" })],
    layers: [rectLayer("lighten", 36, 8, 60, 40)],
    tolerance: 2,
  },
  {
    name: "matte 1:1 coverage (lighten)",
    masks: [matteMask("m1", "set-64x48", "lighten")],
    layers: [],
    tolerance: 2,
  },
  {
    name: "matte upscale, opacity 0.6 (add)",
    masks: [matteMask("m2", "set-8x6", "add", { opacity: 60 })],
    layers: [],
    tolerance: 6,
  },
  {
    name: "matte inverted + subtract",
    masks: [matteMask("m3", "set-8x6", "subtract", { inverted: true })],
    layers: [],
    tolerance: 6,
  },
  {
    name: "matte lighten + rect lighten",
    masks: [
      matteMask("m4", "set-8x6", "lighten"),
      mask({ id: "g2", type: "rectangle", x: 36, y: 8, width: 24, height: 32, combine: "lighten" }),
    ],
    layers: [],
    tolerance: 6,
  },
  {
    name: "matte lighten then matte darken",
    masks: [matteMask("m5", "set-8x6", "lighten"), matteMask("m6", "set-8x6b", "darken")],
    layers: [],
    tolerance: 6,
  },
];

async function buildScenarios(): Promise<Scenario[]> {
  const provider = new PreviewMatteProvider(new FixtureAdapter());
  const out: Scenario[] = [];
  for (const def of DEFS) {
    const urls = new Map<string, string>();
    for (const m of def.masks) {
      if (!m.matteSetId) continue;
      const res = await provider.resolve({
        setId: m.matteSetId,
        version: null,
        timeSec: 0,
        alpha: m.matteAlpha ?? "coverage",
        inverted: !!m.inverted,
        opacity: (m.opacity ?? 100) / 100,
        subtract: (m.combine ?? "lighten") === "subtract",
        missing: "fail",
        matteWidth: m.matteWidth,
        matteHeight: m.matteHeight,
      });
      assert.equal(res.status, "ready", `${def.name}: matte ${m.id} not ready`);
      urls.set(m.id, res.url as string);
    }
    const layers =
      def.layers.length > 0
        ? def.layers
        : def.masks.map((m) =>
            m.matteSetId
              ? matteLayer(m)
              : rectLayer(m.combine ?? "lighten", m.x, m.y, m.x + m.width, m.y + m.height),
          );
    const svg = maskStackToSvg(
      buildMaskStackRender(def.masks, W, H, "parity", {
        matteHref: (m) => urls.get(m.id) ?? null,
      }),
      W,
      H,
    ) as string;
    out.push({ name: def.name, masks: def.masks, layers, svg, tolerance: def.tolerance });
  }
  return out;
}

async function main(): Promise<void> {
  const scenarios = await buildScenarios();
  const rendered = await renderAll(scenarios, OUT_DIR);
  let failed = 0;
  for (let i = 0; i < scenarios.length; i++) {
    const ref = references(scenarios[i]);
    const a = stats(rendered[i].canvasAlpha, ref.l, ref.ignore);
    const b = stats(rendered[i].cssMaskRed, ref.l, ref.ignore);
    const ok = a.max <= scenarios[i].tolerance && b.max <= scenarios[i].tolerance;
    if (!ok) failed += 1;
    console.log(
      `${ok ? "PASS" : "FAIL"} ${scenarios[i].name}\n` +
        `     svg-alpha : max ${a.max.toFixed(1)}  mean ${a.mean.toFixed(2)}  >2 ${a.over}/${a.n}\n` +
        `     css-mask  : max ${b.max.toFixed(1)}  mean ${b.mean.toFixed(2)}  >2 ${b.over}/${b.n}  (tol ${scenarios[i].tolerance})`,
    );
  }
  console.log(`\nEvidence images: ${OUT_DIR}`);
  assert.equal(failed, 0, `${failed} parity scenario(s) exceeded tolerance`);
}

void main().catch((err) => {
  console.error(err);
  process.exit(1);
});
