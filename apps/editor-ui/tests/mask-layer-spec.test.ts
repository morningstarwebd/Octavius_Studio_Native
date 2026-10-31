/**
 * The extracted mask layer spec must be byte-identical to the historical
 * `getCombinedMaskStyle` for geometry-only stacks. The legacy implementation is
 * reproduced verbatim below as the reference, so any drift fails here.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { erodePolygon, flattenMaskPoints } from "../src/features/editor/render/mask-geometry";
import { getCombinedMaskStyle } from "../src/features/editor/player/mask/layer-spec";

function legacyCombinedMaskStyle(masks: any[], width: number, height: number, maskId: string): any {
  const enabled = masks.filter(
    (m) => m.enabled && (m.type !== "custom" || (m.points && m.points.length >= 3)),
  );
  if (enabled.length === 0) return {};

  const blendByMode: Record<string, string> = {
    none: "normal",
    add: "screen",
    subtract: "multiply",
    intersect: "multiply",
    lighten: "lighten",
    darken: "darken",
    difference: "exclusion",
  };
  const firstMode = enabled[0].combine ?? "lighten";
  const seedWhite =
    firstMode === "subtract" || firstMode === "intersect" || firstMode === "darken";

  const layers: string[] = [];
  const filterDefs: string[] = [];
  enabled.forEach((mask, i) => {
    const mode: string = mask.combine ?? "lighten";
    if (mode === "none") return;
    const subtract = mode === "subtract";
    const maskOpacity = (mask.opacity ?? 100) / 100;
    const g = Math.round((1 - maskOpacity) * 255);
    const feather = mask.feather || 0;
    const filterId = `${maskId}-m${i}-blur`;

    let shape = "";
    if (mask.type === "oval") {
      const expansion = mask.expansion || 0;
      const rx = Math.max(0, mask.radiusX + expansion);
      const ry = Math.max(0, mask.radiusY + expansion);
      shape = `<ellipse cx="${mask.centerX}" cy="${mask.centerY}" rx="${rx}" ry="${ry}"/>`;
    } else if (mask.type === "rectangle") {
      const expansion = mask.expansion || 0;
      let x = mask.x || 0;
      let y = mask.y || 0;
      let w = mask.width || 0;
      let h = mask.height || 0;
      const cx = x + w / 2;
      const cy = y + h / 2;
      x = cx - (w / 2 + expansion);
      y = cy - (h / 2 + expansion);
      w = w + expansion * 2;
      h = h + expansion * 2;
      const r = mask.cornerRadius || 0;
      shape = `<rect x="${x}" y="${y}" width="${w}" height="${h}"${r > 0 ? ` rx="${r}" ry="${r}"` : ""}/>`;
    } else if (mask.type === "custom") {
      const pts = mask.points || [];
      const hasHandles = pts.some((p: any) => p.handleIn || p.handleOut);
      const expansion = mask.expansion || 0;
      if (expansion > 0) {
        const flat = hasHandles ? flattenMaskPoints(pts) : pts.map((p: any) => ({ x: p.x, y: p.y }));
        const d = `M ${flat.map((p: any) => `${p.x} ${p.y}`).join(" L ")} Z`;
        shape = `<path d="${d}" stroke-width="${expansion * 2}" stroke-linejoin="round" stroke-linecap="round"/>`;
      } else if (expansion < 0) {
        const flat = hasHandles ? flattenMaskPoints(pts) : pts.map((p: any) => ({ x: p.x, y: p.y }));
        const eroded = erodePolygon(flat, -expansion);
        shape = eroded ? `<polygon points="${eroded.map((p: any) => `${p.x} ${p.y}`).join(" ")}"/>` : "";
      } else if (hasHandles) {
        let d = `M ${pts[0].x} ${pts[0].y}`;
        for (let k = 1; k < pts.length; k++) {
          const prev = pts[k - 1];
          const curr = pts[k];
          const cp1 = prev.handleOut || prev;
          const cp2 = curr.handleIn || curr;
          if (prev.handleOut || curr.handleIn) {
            d += ` C ${cp1.x} ${cp1.y} ${cp2.x} ${cp2.y} ${curr.x} ${curr.y}`;
          } else {
            d += ` L ${curr.x} ${curr.y}`;
          }
        }
        const last = pts[pts.length - 1];
        const first = pts[0];
        const cp1 = last.handleOut || last;
        const cp2 = first.handleIn || first;
        if (last.handleOut || first.handleIn) {
          d += ` C ${cp1.x} ${cp1.y} ${cp2.x} ${cp2.y} ${first.x} ${first.y}`;
        }
        d += " Z";
        shape = `<path d="${d}"/>`;
      } else {
        shape = `<polygon points="${pts.map((p: any) => `${p.x} ${p.y}`).join(" ")}"/>`;
      }
    }

    const blurredShape = feather > 0 ? `<g filter="url(#${filterId})">${shape}</g>` : shape;
    const outsideLum = mask.inverted ? "white" : `rgb(${g},${g},${g})`;
    const insideLum = mask.inverted ? `rgb(${g},${g},${g})` : "white";
    const complement = (lum: string) =>
      lum === "white" ? "rgb(0,0,0)" : `rgb(${255 - g},${255 - g},${255 - g})`;
    const rectFill = subtract ? complement(outsideLum) : outsideLum;
    const shapeFill = subtract ? complement(insideLum) : insideLum;
    const filterDef =
      feather > 0
        ? `<filter id="${filterId}" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur in="SourceGraphic" stdDeviation="${feather / 2}"/></filter>`
        : "";
    const shapeWithFill = blurredShape
      .replace(/^<(\w+)/, `<$1 fill="${shapeFill}"`)
      .replace("stroke-width=", `stroke="${shapeFill}" stroke-width=`);
    layers.push(
      `<g style="mix-blend-mode: ${blendByMode[mode]}"><rect width="${width}" height="${height}" fill="${rectFill}"/>${shapeWithFill}</g>`,
    );
    if (filterDef) filterDefs.push(filterDef);
  });

  const defs = filterDefs.join("");
  const layerBodies = layers.join("");
  const maskSvg = `
    <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
      <defs>${defs}<mask id="${maskId}-union">
        <rect width="${width}" height="${height}" fill="${seedWhite ? "white" : "black"}"/>
        ${layerBodies}
      </mask></defs>
      <rect width="${width}" height="${height}" fill="white" mask="url(#${maskId}-union)"/>
    </svg>
  `.trim().replace(/\s+/g, " ");

  return {
    maskImage: `url("data:image/svg+xml,${encodeURIComponent(maskSvg)}")`,
    maskSize: `${width}px ${height}px`,
    maskPosition: "0 0",
    maskRepeat: "no-repeat",
  };
}

const base = {
  id: "m",
  name: "m",
  enabled: true,
  type: "rectangle" as const,
  shape: "rect" as const,
  centerX: 0,
  centerY: 0,
  radiusX: 0,
  radiusY: 0,
  x: 0,
  y: 0,
  width: 0,
  height: 0,
  cornerRadius: 0,
  points: [],
  closed: true,
  feather: 0,
  opacity: 100,
  expansion: 0,
  inverted: false,
};

const stacks: { name: string; masks: any[] }[] = [
  {
    name: "rectangle lighten",
    masks: [{ ...base, id: "a", type: "rectangle", x: 20, y: 10, width: 120, height: 80 }],
  },
  {
    name: "oval feathered inverted",
    masks: [
      {
        ...base,
        id: "a",
        type: "oval",
        centerX: 160,
        centerY: 90,
        radiusX: 50,
        radiusY: 30,
        feather: 12,
        inverted: true,
        opacity: 75,
        combine: "add",
      },
    ],
  },
  {
    name: "subtract seeds white",
    masks: [
      { ...base, id: "a", type: "rectangle", x: 0, y: 0, width: 100, height: 100, combine: "subtract" },
      { ...base, id: "b", type: "rectangle", x: 40, y: 40, width: 60, height: 60, combine: "intersect" },
      { ...base, id: "c", type: "oval", centerX: 90, centerY: 90, radiusX: 20, radiusY: 20, combine: "difference", opacity: 40 },
    ],
  },
  {
    name: "custom dilation",
    masks: [
      {
        ...base,
        id: "a",
        type: "custom",
        expansion: 6,
        combine: "darken",
        points: [
          { x: 10, y: 10 },
          { x: 90, y: 20 },
          { x: 60, y: 80 },
        ],
      },
    ],
  },
  {
    name: "custom erosion with handles",
    masks: [
      {
        ...base,
        id: "a",
        type: "custom",
        expansion: -4,
        feather: 3,
        points: [
          { x: 10, y: 10, handleOut: { x: 30, y: 0 } },
          { x: 90, y: 20, handleIn: { x: 80, y: 40 } },
          { x: 60, y: 80 },
          { x: 20, y: 60 },
        ],
      },
    ],
  },
  {
    name: "disabled and none",
    masks: [
      { ...base, id: "a", enabled: false, type: "rectangle", width: 50, height: 50 },
      { ...base, id: "b", type: "rectangle", width: 60, height: 60, combine: "none" },
      { ...base, id: "c", type: "rectangle", width: 70, height: 70, combine: "lighten" },
    ],
  },
];

for (const stack of stacks) {
  test(`geometry-only SVG is byte-identical: ${stack.name}`, () => {
    const actual = getCombinedMaskStyle(stack.masks, 320, 180, "clip-1");
    const expected = legacyCombinedMaskStyle(stack.masks, 320, 180, "clip-1");
    assert.deepEqual(actual, expected);
  });
}

test("no enabled masks produces an empty style", () => {
  assert.deepEqual(getCombinedMaskStyle([], 320, 180, "x"), {});
  assert.deepEqual(
    getCombinedMaskStyle([{ ...base, enabled: false }], 320, 180, "x"),
    {},
  );
});
