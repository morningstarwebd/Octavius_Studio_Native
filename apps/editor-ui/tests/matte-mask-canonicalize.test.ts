import test from "node:test";
import assert from "node:assert/strict";

import { canonicalMatteMask } from "../src/features/editor/rotoscope/bridge/matte-plan";
import {
  canonicalizeClipMasks,
  canonicalizeMask,
} from "../src/features/editor/render/export/mask-canonicalize";

test("canonical matte mask survives the snapshot canonicalizer unchanged", () => {
  const mask = canonicalMatteMask({ setId: "set-a", version: 3, width: 64, height: 36 });
  const details = canonicalizeClipMasks(
    { masks: { masks: [{ ...mask, active: true }] } },
    1920,
    1080,
  );
  const masks = (details.masks as { masks: Array<Record<string, unknown>> }).masks;
  assert.equal(masks.length, 1);
  assert.equal(masks[0].type, "matte");
  assert.equal(masks[0].enabled, undefined);
  assert.equal(masks[0].matteSetId, "set-a");
  assert.equal(masks[0].matteVersion, 3);
  assert.equal(masks[0].matteTimeDomain, "source");
  assert.equal(masks[0].missingMatte, "fail");
});

test("editor geometry masks still canonicalize alongside a matte entry", () => {
  const details = canonicalizeClipMasks(
    {
      masks: {
        masks: [
          { id: "g", type: "oval", enabled: true, centerX: 960, centerY: 540, radiusX: 480, radiusY: 270, feather: 0, opacity: 100 },
          canonicalMatteMask({ setId: "set-a", version: 3, width: 64, height: 36 }),
        ],
      },
    },
    1920,
    1080,
  );
  const masks = (details.masks as { masks: Array<Record<string, unknown>> }).masks;
  assert.deepEqual(masks.map((m) => m.type), ["oval", "matte"]);
  assert.equal(masks[0].x, 0.5);
  assert.equal(masks[0].opacity, 1);
});

/**
 * An editor-authored matte mask: the Mask model ALWAYS carries `enabled`, and
 * `type: "matte"` is not in the editor's geometry union yet, so the entries the
 * selection UI will write arrive through this loose shape.
 */
function editorMatte(extra: Record<string, unknown> = {}) {
  return {
    id: "m-sel",
    name: "Selection",
    enabled: true,
    type: "matte",
    shape: "polygon",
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
    combine: "lighten",
    matteSetId: "select-1",
    matteVersion: 2,
    matteTimeDomain: "source",
    matteWidth: 512,
    matteHeight: 288,
    matteFormat: "r8",
    matteAlpha: "coverage",
    missingMatte: "fail",
    ...extra,
  };
}

const canon = (mask: unknown) =>
  canonicalizeMask(mask as never, 1920, 1080);

test("an enabled editor matte mask keeps its contract", () => {
  const out = canon(editorMatte());
  assert.ok(out, "a matte mask must not be dropped from the snapshot");
  assert.equal(out!.type, "matte");
  assert.equal(out!.enabled, true);
  assert.equal(out!.matteSetId, "select-1");
  assert.equal(out!.matteVersion, 2);
  assert.equal(out!.matteTimeDomain, "source");
  assert.equal(out!.matteWidth, 512);
  assert.equal(out!.combine, "lighten");
  assert.equal(out!.opacity, 1);
  assert.equal(out!.x, 0.5);
  assert.equal(out!.width, 0);
});

test("matte feather and expansion become element fractions like geometry masks", () => {
  const out = canon(editorMatte({ feather: 48, expansion: 24 }))!;
  assert.equal(out.feather, 48 / 1920);
  assert.equal(out.expansion, 24 / 1920);
  const eroded = canon(editorMatte({ expansion: -12 }))!;
  assert.equal(eroded.expansion, -12 / 1920);
});

test("a matte mask naming no set is rejected, never degraded to geometry", () => {
  assert.equal(canon(editorMatte({ matteSetId: undefined })), null);
  assert.equal(canon(editorMatte({ matteSetId: "" })), null);
  assert.equal(canon(editorMatte({ enabled: false })), null);
});

test("the native canonicalizer keeps the same entry", () => {
  // Golden shape shared with `octavius-core::masks_matte`: the two canonicalizers
  // must agree field-for-field or preview and export mask different regions.
  const out = canon(editorMatte({ feather: 48, expansion: 24 }))!;
  assert.deepEqual(out, {
    id: "m-sel",
    enabled: true,
    type: "matte",
    x: 0.5,
    y: 0.5,
    width: 0,
    height: 0,
    rotation: 0,
    cornerRadius: 0,
    feather: 0.025,
    expansion: 0.0125,
    opacity: 1,
    inverted: false,
    combine: "lighten",
    matteSetId: "select-1",
    matteVersion: 2,
    matteTimeDomain: "source",
    matteWidth: 512,
    matteHeight: 288,
    matteFormat: "r8",
    matteAlpha: "coverage",
    missingMatte: "fail",
    points: [],
  });
});
