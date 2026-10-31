import test from "node:test";
import assert from "node:assert/strict";

import {
  planMatteSet,
  nativeMatteRequestsForClip,
  canonicalMatteMask,
  type MatteClipTiming,
  type MatteSetMeta,
  type MatteExportWindow,
} from "../src/features/editor/rotoscope/bridge/matte-plan";
import { matteFrameIndexFromSourceMs } from "../src/features/editor/player/mask/matte-time";

const META: MatteSetMeta = {
  setId: "set-a",
  version: 3,
  fps: 10,
  totalFrames: 100,
  width: 64,
  height: 36,
};

function clip(patch: Partial<MatteClipTiming> = {}): MatteClipTiming {
  return {
    clipId: "clip-a",
    setId: META.setId,
    version: META.version,
    display: { from: 0, to: 1000 },
    trim: { from: 0, to: 1000 },
    details: {},
    speedTrack: null,
    ...patch,
  };
}

function window_(patch: Partial<MatteExportWindow> = {}): MatteExportWindow {
  return { startFrame: 0, totalFrames: 10, fps: 10, ...patch };
}

function requestMap(clipTiming: MatteClipTiming, w = window_()) {
  return Object.fromEntries(
    nativeMatteRequestsForClip(clipTiming, META, w).map((r) => [r.ptsUs, r.frameIndex]),
  );
}

test("1x clip stages source timestamps, keyed from the segment start", () => {
  const requests = requestMap(clip());
  assert.deepEqual(Object.keys(requests), [
    "0",
    "100000",
    "200000",
    "300000",
    "400000",
    "500000",
    "600000",
    "700000",
    "800000",
    "900000",
  ]);
  assert.equal(requests[500000], 5);
});

test("trim in-point shifts timestamps but not the matte frame index", () => {
  const requests = requestMap(clip({ trim: { from: 2000, to: 3000 } }));
  assert.equal(requests[2000000], 0);
  assert.equal(requests[2500000], 5);
  assert.equal(requests[2900000], 9);
});

test("forward playback requests ascending source timestamps", () => {
  const requests = requestMap(clip({ trim: { from: 0, to: 1000 } }), window_({ fps: 10 }));
  const pts = Object.keys(requests).map(Number).sort((a, b) => a - b);
  assert.deepEqual(pts, [0, 100000, 200000, 300000, 400000, 500000, 600000, 700000, 800000, 900000]);
});

test("reverse truly mirrors when the flag is set", () => {
  const forward = nativeMatteRequestsForClip(clip(), META, window_());
  const reversed = nativeMatteRequestsForClip(clip({ details: { reverse: true } }), META, window_());
  assert.equal(forward.length, reversed.length);
  // frame 0 of a reversed clip reads the segment end (trim.to - 0.5ms).
  assert.equal(reversed[0].ptsUs, 999500);
  assert.equal(reversed[1].ptsUs, 900000);
  assert.equal(reversed[9].ptsUs, 100000);
});

test("constant speed multiplies the source clock", () => {
  const requests = requestMap(clip({ details: { timeRemap: 50 } }));
  assert.equal(requests[0], 0);
  assert.equal(requests[50000], 1); // 0.5 source frames round up
  assert.equal(requests[100000], 1);
  assert.equal(requests[450000], 5);
});

test("variable-speed track is integrated exactly like the player", () => {
  const speedTrack = {
    property: "timeRemap",
    defaultValue: 200,
    keyframes: [
      { id: "k0", time: 0, value: 200, interpolation: "linear" as const },
      { id: "k1", time: 1000, value: 200, interpolation: "linear" as const },
    ],
  };
  // trim.to must cover the remapped source range or both clocks clamp at the end
  const requests = requestMap(clip({ speedTrack, trim: { from: 0, to: 5000 } }));
  assert.equal(requests[0], 0);
  assert.equal(requests[200000], 2);
  assert.equal(requests[400000], 4);
  assert.equal(requests[1800000], 18);
});

test("mark-in window offsets the timeline clock, not the frame index base", () => {
  const requests = requestMap(clip({ display: { from: 0, to: 3000 }, trim: { from: 0, to: 5000 } }), {
    startFrame: 10,
    totalFrames: 5,
    fps: 10,
  });
  // Exported frames 10..14 map to clip-local 1000..1400ms of source.
  assert.equal(requests[1000000], 10);
  assert.equal(requests[1400000], 14);
  assert.equal(Object.keys(requests).length, 5);
});

test("frames outside the clip display window are not requested", () => {
  const requests = requestMap(clip({ display: { from: 500, to: 800 } }), {
    startFrame: 0,
    totalFrames: 10,
    fps: 10,
  });
  // Keys are source timestamps, not timeline ones: a clip starting at 500ms
  // still requests source 0/100/200ms for the frames it actually displays.
  assert.deepEqual(Object.keys(requests).map(Number).sort((a, b) => a - b), [0, 100000, 200000]);
  assert.deepEqual(Object.values(requests), [0, 1, 2]);
});

test("multiple clips sharing a set merge into one deduplicated request list", () => {
  const plan = planMatteSet(
    [clip({ clipId: "a" }), clip({ clipId: "b", display: { from: 500, to: 1000 } })],
    META,
    window_(),
  );
  assert.deepEqual(plan.clipIds, ["a", "b"]);
  assert.equal(plan.requests.length, 10);
  assert.deepEqual(plan.requests.map((r) => r.ptsUs), [0, 100000, 200000, 300000, 400000, 500000, 600000, 700000, 800000, 900000]);
});

test("a version mismatch or conflicting alpha frame is rejected before staging", () => {
  assert.throws(
    () => planMatteSet([clip({ version: 2 })], META, window_()),
    /v2.*v3|v3.*v2/,
  );
  assert.throws(
    () =>
      planMatteSet(
        [clip({ clipId: "a" }), clip({ clipId: "b", trim: { from: 500, to: 1500 } })],
        META,
        window_(),
      ),
    /resolves to frame/,
  );
});

test("frame index matches the shared preview helper", () => {
  for (const sourceMs of [0, 100, 149, 150, 151, 999, 5000]) {
    assert.equal(
      matteFrameIndexFromSourceMs(sourceMs, 0, 10, 100),
      Math.max(0, Math.min(99, Math.round((sourceMs / 1000) * 10))),
    );
  }
  // Segment-relative indexing: trim.from is the zero of the matte set.
  assert.equal(matteFrameIndexFromSourceMs(2500, 2000, 10, 100), 5);
});

test("canonical mask stays invisible to the browser and explicit to Rust", () => {
  const mask = canonicalMatteMask({ setId: "set-a", version: 3, width: 64, height: 36 });
  assert.equal("enabled" in mask, false);
  assert.equal(mask.type, "matte");
  assert.equal(mask.matteSetId, "set-a");
  assert.equal(mask.matteVersion, 3);
  assert.equal(mask.matteTimeDomain, "source");
  assert.equal(mask.matteWidth, 64);
  assert.equal(mask.matteHeight, 36);
  assert.equal(mask.matteFormat, "r8");
  assert.equal(mask.missingMatte, "fail");
  assert.equal(mask.opacity, 1);
});
