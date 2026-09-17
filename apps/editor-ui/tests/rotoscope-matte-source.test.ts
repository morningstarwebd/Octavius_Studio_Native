import { test } from "node:test";
import assert from "node:assert/strict";
import {
  resolveChunkIndex,
  resolveMatteFrameIndex,
} from "../src/features/editor/rotoscope/render/matte-source";

test("resolveChunkIndex maps frame to correct chunk (interactive + 90-frame segments)", () => {
  const total = 300;
  assert.equal(resolveChunkIndex(total, 0), 0);
  assert.equal(resolveChunkIndex(total, 29), 0);
  assert.equal(resolveChunkIndex(total, 30), 1);
  assert.equal(resolveChunkIndex(total, 119), 1);
  assert.equal(resolveChunkIndex(total, 120), 2);
  assert.equal(resolveChunkIndex(total, 210), 3);
  assert.equal(resolveChunkIndex(total, 299), 4);
});

test("resolveChunkIndex handles single-chunk clips", () => {
  assert.equal(resolveChunkIndex(20, 0), 0);
  assert.equal(resolveChunkIndex(20, 19), 0);
});

test("resolveMatteFrameIndex maps source time to frame using actual fps, clamped", () => {
  const total = 300;
  const fps = 30;
  assert.equal(resolveMatteFrameIndex(0, fps, total), 0);
  assert.equal(resolveMatteFrameIndex(1.0, fps, total), 30);
  assert.equal(resolveMatteFrameIndex(10.0, fps, total), 299);
  assert.equal(resolveMatteFrameIndex(-1, fps, total), 0);
  // never assumes 30fps: a 24fps clip maps differently
  assert.equal(resolveMatteFrameIndex(1.0, 24, total), 24);
});
