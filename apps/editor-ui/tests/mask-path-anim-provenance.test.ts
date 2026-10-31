import test from "node:test";
import assert from "node:assert/strict";

import { canonicalizeMask } from "../src/features/editor/render/export/mask-canonicalize";
import { sampleMaskPath } from "../src/features/editor/player/mask-tracking";
import type { Mask } from "../src/features/editor/engine/engine-core";

test("stale unversioned matte references (reported preview bug) do not emit matteFields", () => {
  // Reproducing the exact reported failing matte sets
  const mask1: Mask = {
    id: "m1",
    name: "Object Selection (01)",
    enabled: true,
    type: "custom",
    shape: "polygon",
    centerX: 960,
    centerY: 540,
    radiusX: 480,
    radiusY: 270,
    x: 480,
    y: 270,
    width: 960,
    height: 540,
    cornerRadius: 0,
    points: [
      { id: "pt_0", x: 480, y: 270 },
      { id: "pt_1", x: 1440, y: 270 },
      { id: "pt_2", x: 1440, y: 810 },
      { id: "pt_3", x: 480, y: 810 },
    ],
    closed: true,
    feather: 0,
    opacity: 100,
    expansion: 0,
    inverted: false,
    matteSetId: "matte_38f1d99fdfa6401c9442f",
  };

  const canon1 = canonicalizeMask(mask1, 1920, 1080);
  assert.ok(canon1, "mask must canonicalize as valid custom geometry");
  assert.equal(canon1.type, "custom");
  assert.equal(
    canon1.matteSetId,
    undefined,
    "unversioned unstaged matteSetId must NOT be emitted to native renderer",
  );
  assert.ok(Array.isArray(canon1.points) && canon1.points.length === 4);

  const mask2: Mask = {
    ...mask1,
    id: "m2",
    matteSetId: "matte_9c13057dba4c459a93730",
  };
  const canon2 = canonicalizeMask(mask2, 1920, 1080);
  assert.ok(canon2);
  assert.equal(
    canon2.matteSetId,
    undefined,
    "second reported unstaged set must also be suppressed from native matte lookup",
  );
});

test("canonicalizeMask includes normalized bezierPath and pathKeyframes", () => {
  const mask: Mask = {
    id: "m_path",
    name: "Pen Path",
    enabled: true,
    type: "custom",
    shape: "polygon",
    centerX: 960,
    centerY: 540,
    radiusX: 200,
    radiusY: 200,
    x: 760,
    y: 340,
    width: 400,
    height: 400,
    cornerRadius: 0,
    points: [
      { id: "p0", x: 192, y: 108, handleOut: { x: 384, y: 108 } },
      { id: "p1", x: 960, y: 540, handleIn: { x: 768, y: 540 } },
      { id: "p2", x: 192, y: 540 },
    ],
    closed: true,
    feather: 0,
    opacity: 100,
    expansion: 0,
    inverted: false,
    pathKeyframes: [
      {
        id: "pk0",
        time: 0,
        points: [
          { id: "p0", x: 192, y: 108 },
          { id: "p1", x: 960, y: 540 },
          { id: "p2", x: 192, y: 540 },
        ],
        closed: true,
      },
      {
        id: "pk1",
        time: 1000,
        points: [
          { id: "p0", x: 384, y: 216 },
          { id: "p1", x: 1152, y: 648 },
          { id: "p2", x: 384, y: 648 },
        ],
        closed: true,
      },
    ],
  };

  const canon = canonicalizeMask(mask, 1920, 1080);
  assert.ok(canon);
  assert.ok(canon.bezierPath, "canonical mask must carry bezierPath");
  const bp = canon.bezierPath as { closed: boolean; vertices: Array<{ p: [number, number]; id: string }> };
  assert.equal(bp.closed, true);
  assert.equal(bp.vertices[0].p[0], 0.1);
  assert.equal(bp.vertices[0].p[1], 0.1);
  assert.equal(bp.vertices[0].id, "p0");

  assert.ok(canon.pathKeyframes, "canonical mask must carry pathKeyframes");
  const pkfs = canon.pathKeyframes as Array<{ time: number; bezierPath: typeof bp }>;
  assert.equal(pkfs.length, 2);
  assert.equal(pkfs[0].time, 0);
  assert.equal(pkfs[0].bezierPath.vertices[0].p[0], 0.1);
  assert.equal(pkfs[1].time, 1000);
  assert.equal(pkfs[1].bezierPath.vertices[0].p[0], 0.2);
});

test("sampleMaskPath smoothly blends intermediate vertex coordinates", () => {
  const mask: Mask = {
    id: "m_anim",
    name: "Animated Mask",
    enabled: true,
    type: "custom",
    shape: "polygon",
    centerX: 500,
    centerY: 500,
    radiusX: 100,
    radiusY: 100,
    x: 400,
    y: 400,
    width: 200,
    height: 200,
    cornerRadius: 0,
    points: [
      { id: "pt0", x: 100, y: 100 },
      { id: "pt1", x: 200, y: 100 },
      { id: "pt2", x: 200, y: 200 },
    ],
    closed: true,
    feather: 0,
    opacity: 100,
    expansion: 0,
    inverted: false,
    pathKeyframes: [
      {
        id: "kf0",
        time: 0,
        points: [
          { id: "pt0", x: 100, y: 100 },
          { id: "pt1", x: 200, y: 100 },
          { id: "pt2", x: 200, y: 200 },
        ],
      },
      {
        id: "kf1",
        time: 1000,
        points: [
          { id: "pt0", x: 300, y: 300 },
          { id: "pt1", x: 400, y: 300 },
          { id: "pt2", x: 400, y: 400 },
        ],
      },
    ],
  };

  // At t=0
  const pts0 = sampleMaskPath(mask, 0);
  assert.equal(pts0[0].x, 100);

  // At t=500 (interpolated midpoint)
  const ptsMid = sampleMaskPath(mask, 500);
  assert.equal(ptsMid[0].x, 200);
  assert.equal(ptsMid[0].y, 200);
  assert.equal(ptsMid[1].x, 300);

  // At t=1000
  const pts1000 = sampleMaskPath(mask, 1000);
  assert.equal(pts1000[0].x, 300);
});
