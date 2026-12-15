// TXT-032D red-first: Option A stroke paint-layer resolver (D1/D2) + D3
// first-eligible alignment for clip-compat readStroke consumers.
import assert from "node:assert/strict";
import { test } from "node:test";
import { resolveStrokePaintLayers } from "../src/features/editor/player/styles/part_01";
import {
  clipToTextProperties,
  textStrokePatch,
} from "../src/features/editor/control-item/clip-compat";

const det = (overrides: Record<string, unknown> = {}) =>
  ({
    text: "I",
    color: "#FF0000",
    fontSize: 80,
    borderWidth: 0,
    borderColor: "transparent",
    ...overrides,
  }) as never;

const L = (color: string, width: number, extra: object = {}) => ({
  color,
  width,
  opacity: 1,
  ...extra,
});
const kind = (layers: unknown[]) => ({ enabled: true, layers });
const widths = (ls: { width: number }[]) => ls.map((l) => l.width);

test("asc [blue3, yellow6] -> paint order widest-first [6, 3]", () => {
  const ls = resolveStrokePaintLayers(
    det({ effects: { stroke: kind([L("#0000FF", 3), L("#FFFF00", 6)]) } }),
  );
  assert.deepEqual(widths(ls), [6, 3]);
  assert.ok(ls[1].color.includes("0, 0, 255"), JSON.stringify(ls));
});

test("desc [yellow6, blue3] -> same paint order [6, 3] (authored-order independent)", () => {
  const ls = resolveStrokePaintLayers(
    det({ effects: { stroke: kind([L("#FFFF00", 6), L("#0000FF", 3)]) } }),
  );
  assert.deepEqual(widths(ls), [6, 3]);
  assert.ok(ls[0].color.includes("255, 255, 0"), JSON.stringify(ls));
});

test("equal [blue4, yellow4] -> authored order preserved (stable; last authored paints last/on top, D1)", () => {
  const ls = resolveStrokePaintLayers(
    det({ effects: { stroke: kind([L("#0000FF", 4), L("#FFFF00", 4)]) } }),
  );
  assert.deepEqual(widths(ls), [4, 4]);
  assert.ok(ls[0].color.includes("0, 0, 255"), JSON.stringify(ls));
  assert.ok(ls[1].color.includes("255, 255, 0"), JSON.stringify(ls));
});

test("single layer -> [layer]", () => {
  const ls = resolveStrokePaintLayers(
    det({ effects: { stroke: kind([L("#0000FF", 6)]) } }),
  );
  assert.deepEqual(widths(ls), [6]);
});

test("disabled first/middle layers excluded, eligible preserved", () => {
  const ls = resolveStrokePaintLayers(
    det({
      effects: {
        stroke: kind([
          L("#0000FF", 3, { enabled: false }),
          L("#FFFF00", 6),
          L("#FF00FF", 2, { enabled: false }),
          L("#00FF00", 4),
        ]),
      },
    }),
  );
  assert.deepEqual(widths(ls), [6, 4]);
});

test("all disabled -> [] (no border)", () => {
  const ls = resolveStrokePaintLayers(
    det({
      effects: {
        stroke: kind([L("#0000FF", 3, { enabled: false })]),
      },
    }),
  );
  assert.deepEqual(ls, []);
});

test("border-only -> [border layer]", () => {
  const ls = resolveStrokePaintLayers(det({ borderWidth: 5, borderColor: "#FF0000" }));
  assert.deepEqual(widths(ls), [5]);
});

test("both-present canonical + active border -> both included, width-sorted (D2)", () => {
  const ls = resolveStrokePaintLayers(
    det({
      effects: { stroke: kind([L("#0000FF", 3)]) },
      borderWidth: 8,
      borderColor: "#FF00FF",
    }),
  );
  assert.deepEqual(widths(ls), [8, 3]);
  // Border layer colour passes through raw (existing border-path behaviour);
  // canonical layers are opacity-folded to rgba() by applyOpacityToColor.
  assert.ok(ls[0].color.includes("#FF00FF") || ls[0].color.includes("255, 0, 255"), JSON.stringify(ls));
});

test("neutralised legacy carrier (borderWidth 0 post-migration) never reactivated (D2)", () => {
  const ls = resolveStrokePaintLayers(
    det({
      effects: { stroke: kind([L("#0000FF", 3)]) },
      borderWidth: 0,
      borderColor: "transparent",
    }),
  );
  assert.deepEqual(widths(ls), [3]);
});

test("kind disabled + border -> [border] only", () => {
  const ls = resolveStrokePaintLayers(
    det({
      effects: { stroke: { enabled: false, layers: [L("#0000FF", 3)] } },
      borderWidth: 5,
      borderColor: "#FF0000",
    }),
  );
  assert.deepEqual(widths(ls), [5]);
});

// D3: clip-compat single-value reads use FIRST ELIGIBLE layer.
test("D3: clipToTextProperties surfaces first eligible layer (skips disabled first)", () => {
  const clip = {
    details: {
      color: "#FF0000",
      fontSize: 80,
      effects: {
        stroke: {
          enabled: true,
          layers: [
            { color: "#0000FF", width: 3, opacity: 1, enabled: false },
            { color: "#FFFF00", width: 6, opacity: 1 },
          ],
        },
      },
    },
    transform: { opacity: 1 },
  } as never;
  const props = clipToTextProperties(clip, "Inter");
  assert.equal(props.borderWidth, 6);
  assert.ok(
    props.borderColor.includes("255, 255, 0") || props.borderColor === "#FFFF00",
    props.borderColor,
  );
});

test("D3: textStrokePatch edits first ELIGIBLE layer, disabled layer untouched", () => {
  const d = {
    effects: {
      stroke: {
        enabled: true,
        layers: [
          { color: "#0000FF", width: 3, opacity: 1, enabled: false },
          { color: "#FFFF00", width: 6, opacity: 1 },
        ],
      },
    },
  } as never;
  const patch = textStrokePatch(d, { width: 9 }) as any;
  assert.deepEqual(patch.effects.stroke.layers[0], {
    color: "#0000FF",
    width: 3,
    opacity: 1,
    enabled: false,
  });
  assert.equal(patch.effects.stroke.layers[1].width, 9);
  assert.equal(patch.effects.stroke.layers[1].color, "#FFFF00");
});
