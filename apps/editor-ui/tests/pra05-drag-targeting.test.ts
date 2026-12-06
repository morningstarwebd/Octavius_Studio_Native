import { test, describe } from "node:test";
import assert from "node:assert/strict";
import {
  PREVIEW_TRACK_ID,
  PUSH_ZONE_HALF_PX,
  computePushZoneKind,
  getBottomAudioLaneBottomY,
  getTopVideoLaneTopY,
  resolveDropDestination,
} from "../src/features/editor/timeline/new-track-drop-resolver";
import {
  detectTrackFromMousePosition,
  resolveLiveTrackInfo,
} from "../src/features/editor/timeline/timeline-drop-helpers";

/**
 * PRA-05 drag targeting regression coverage (D1 + D2).
 *
 * D1: the new-track push zone is strictly OUTSIDE the lane stack — aiming
 *     inside any existing lane (incl. the top lane's upper region) can
 *     never arm new-track creation.
 * D2: hover preview and final drop share ONE authoritative resolver
 *     (resolveDropDestination) over real tracks only; element hit-testing
 *     and the geometry fallback agree; the preview strip can never become
 *     a destination or shift resolved geometry.
 *
 * Layout constants mirrored here: lane height 36, group separator 4
 * (segmentHeights {} → defaults). Rendered order (getTrackGroups): video
 * reversed (V2 above V1), then separator, then audio.
 */

const V1 = { id: "v1", type: "video", group: "video", name: "V1", order: 0 };
const V2 = { id: "v2", type: "video", group: "video", name: "V2", order: 1 };
const T1 = { id: "t1", type: "text", group: "text", name: "T1", order: 0 };
const A1 = { id: "a1", type: "audio", group: "audio", name: "A1", order: 0 };
const STACK = [V1, V2, A1];
const SEG: Record<string, number> = {};
// Geometry anchors for STACK: video top = 0; V2 0..36, V1 36..72,
// separator 72..76, A1 76..112, audio bottom = 112.
const AUDIO_BOTTOM = 112;

describe("PRA-05 D1: push-zone geometry is disjoint from lane interiors", () => {
  test("geometry anchors: topmost video top is 0, audio bottom is 112", () => {
    assert.equal(getTopVideoLaneTopY(STACK as any, SEG), 0);
    assert.equal(getBottomAudioLaneBottomY(STACK as any, SEG), AUDIO_BOTTOM);
  });

  test("video: NO point inside V1 or V2 arms new-video-track creation", () => {
    for (let relY = 0; relY < 72; relY += 1) {
      assert.equal(
        computePushZoneKind({ group: "video", relativeY: relY, tracks: STACK as any, segmentHeights: SEG }),
        null,
        `relY=${relY} is inside a video lane and must not arm creation`,
      );
    }
  });

  test("video: the external band above the stack arms creation, bounded at 28px", () => {
    assert.equal(PUSH_ZONE_HALF_PX, 28);
    assert.equal(computePushZoneKind({ group: "video", relativeY: -1, tracks: STACK as any, segmentHeights: SEG }), "video");
    assert.equal(computePushZoneKind({ group: "video", relativeY: -28, tracks: STACK as any, segmentHeights: SEG }), "video");
    assert.equal(computePushZoneKind({ group: "video", relativeY: -29, tracks: STACK as any, segmentHeights: SEG }), null);
  });

  test("video with a text group above: V1 interior still never arms", () => {
    const tracks = [T1, V1, A1];
    // Resolver convention (see existing getTopVideoLaneTopY tests): text
    // lane 0..36, top of video = 36; V1 interior = 36..72.
    assert.equal(getTopVideoLaneTopY(tracks as any, SEG), 36);
    for (let relY = 36; relY < 72; relY += 1) {
      assert.equal(
        computePushZoneKind({ group: "video", relativeY: relY, tracks: tracks as any, segmentHeights: SEG }),
        null,
        `relY=${relY} is inside V1`,
      );
    }
    // Rows just above the top edge (external to the video stack) stay in-band.
    assert.equal(computePushZoneKind({ group: "video", relativeY: 35, tracks: tracks as any, segmentHeights: SEG }), "video");
    assert.equal(computePushZoneKind({ group: "video", relativeY: 7, tracks: tracks as any, segmentHeights: SEG }), null);
  });

  test("audio: bottom-lane interior never arms; external band below does", () => {
    for (let relY = 76; relY < AUDIO_BOTTOM; relY += 1) {
      assert.equal(
        computePushZoneKind({ group: "audio", relativeY: relY, tracks: STACK as any, segmentHeights: SEG }),
        null,
        `relY=${relY} is inside A1`,
      );
    }
    assert.equal(computePushZoneKind({ group: "audio", relativeY: AUDIO_BOTTOM, tracks: STACK as any, segmentHeights: SEG }), "audio");
    assert.equal(computePushZoneKind({ group: "audio", relativeY: AUDIO_BOTTOM + 27, tracks: STACK as any, segmentHeights: SEG }), "audio");
    assert.equal(computePushZoneKind({ group: "audio", relativeY: AUDIO_BOTTOM + 28, tracks: STACK as any, segmentHeights: SEG }), null);
  });

  test("zone is inert without a stack or for non-video/audio payloads", () => {
    assert.equal(computePushZoneKind({ group: "video", relativeY: -5, tracks: [A1] as any, segmentHeights: SEG }), null);
    assert.equal(computePushZoneKind({ group: "audio", relativeY: 500, tracks: [V1] as any, segmentHeights: SEG }), null);
    assert.equal(computePushZoneKind({ group: "text", relativeY: -5, tracks: STACK as any, segmentHeights: SEG }), null);
    assert.equal(computePushZoneKind({ group: null, relativeY: -5, tracks: STACK as any, segmentHeights: SEG }), null);
    assert.equal(computePushZoneKind({ group: "video", relativeY: null, tracks: STACK as any, segmentHeights: SEG }), null);
  });
});

describe("PRA-05 D2: one authoritative resolver for hover and drop", () => {
  test("a real lane hit always wins over the new-track band", () => {
    // Even with the pointer numerically inside the external band, an
    // existing-lane hit owns the destination (e.g. text lane occupying
    // the rows above the video stack).
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "video", hitTrackId: "v1", relativeY: -10, tracks: STACK as any, segmentHeights: SEG }),
      { kind: "lane", trackId: "v1", trackGroup: "video" },
    );
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "audio", hitTrackId: "a1", relativeY: AUDIO_BOTTOM + 10, tracks: STACK as any, segmentHeights: SEG }),
      { kind: "lane", trackId: "a1", trackGroup: "audio" },
    );
  });

  test("no lane hit + pointer in external band → intentional new track", () => {
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "video", hitTrackId: null, relativeY: -10, tracks: STACK as any, segmentHeights: SEG }),
      { kind: "new-track", group: "video" },
    );
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "audio", hitTrackId: null, relativeY: AUDIO_BOTTOM + 10, tracks: STACK as any, segmentHeights: SEG }),
      { kind: "new-track", group: "audio" },
    );
  });

  test("no lane hit + pointer inside a lane region → none (caller fallback), never creation", () => {
    // e.g. element hit-test missed (pointer over a clip) but geometry says
    // the pointer is inside V1: no creation; the caller's deterministic
    // fallback (best-lane append / gap-fit) applies downstream.
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "video", hitTrackId: null, relativeY: 50, tracks: STACK as any, segmentHeights: SEG }),
      { kind: "none" },
    );
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "audio", hitTrackId: null, relativeY: 90, tracks: STACK as any, segmentHeights: SEG }),
      { kind: "none" },
    );
  });

  test("the preview strip can never become a destination", () => {
    // PREVIEW hit treated as no-hit...
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "video", hitTrackId: PREVIEW_TRACK_ID, relativeY: 10, tracks: STACK as any, segmentHeights: SEG }),
      { kind: "none" },
    );
    // ...and a preview entry inside the track list is filtered out of
    // every computation (identity/geometry unaffected by its presence).
    const withPreview = [V1, V2, { id: PREVIEW_TRACK_ID, type: "video", group: "video", name: "V3", order: 99 }, A1];
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "video", hitTrackId: PREVIEW_TRACK_ID, relativeY: 10, tracks: withPreview as any, segmentHeights: SEG }),
      { kind: "none" },
    );
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "video", hitTrackId: null, relativeY: -5, tracks: withPreview as any, segmentHeights: SEG }),
      { kind: "new-track", group: "video" },
    );
    assert.equal(computePushZoneKind({ group: "video", relativeY: 5, tracks: withPreview as any, segmentHeights: SEG }), null);
  });

  test("stale hit id (track removed mid-drag) falls through to geometry", () => {
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "video", hitTrackId: "gone", relativeY: -5, tracks: STACK as any, segmentHeights: SEG }),
      { kind: "new-track", group: "video" },
    );
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "video", hitTrackId: "gone", relativeY: 10, tracks: STACK as any, segmentHeights: SEG }),
      { kind: "none" },
    );
  });
});

// --- DOM-stub hit-testing -------------------------------------------------
// detectTrackFromMousePosition only needs matches/querySelector/
// getBoundingClientRect/scrollTop on the timeline element.
const TL_TOP = 100;
function fakeTimelineEl(scrollTop = 0) {
  return {
    matches: (sel: string) => sel === "[data-timeline]",
    querySelector: () => null,
    getBoundingClientRect: () => ({ top: TL_TOP, left: 0, right: 1200, bottom: 700, width: 1200, height: 600, x: 0, y: TL_TOP, toJSON: () => ({}) }),
    scrollTop,
  } as any;
}
const laneEl = (trackId: string) =>
  ({ dataset: { trackId }, closest: (sel: string) => (sel === "[data-track-id]" ? laneEl(trackId) : null) }) as any;
const clipEl = () => ({ closest: () => null }) as any; // over a clip: no lane ancestor

describe("PRA-05 D2: element hit-test and geometry fallback agree", () => {
  test("geometry walk: V2 (top) / V1 / separator / A1 bands", () => {
    const el = fakeTimelineEl();
    const at = (relY: number) => detectTrackFromMousePosition(TL_TOP + relY, el, STACK as any, SEG);
    assert.equal(at(10)?.trackId, "v2");
    assert.equal(at(50)?.trackId, "v1");
    assert.equal(at(74), null, "separator gap resolves to no lane");
    assert.equal(at(90)?.trackId, "a1");
    assert.equal(at(200), null, "below the stack resolves to no lane");
  });

  test("preview entry in displayTracks changes NO resolved geometry (stationary pointer)", () => {
    const el = fakeTimelineEl();
    const withPreview = [V1, V2, { id: PREVIEW_TRACK_ID, type: "video", group: "video", name: "V3", order: 99 }, A1];
    for (let relY = -10; relY <= 200; relY += 3) {
      const plain = detectTrackFromMousePosition(TL_TOP + relY, el, STACK as any, SEG)?.trackId ?? null;
      const striped = detectTrackFromMousePosition(TL_TOP + relY, el, withPreview as any, SEG)?.trackId ?? null;
      assert.equal(striped, plain, `relY=${relY}: strip appearance must not move the target`);
      assert.notEqual(striped, PREVIEW_TRACK_ID);
    }
  });

  test("resolveLiveTrackInfo: element hit and geometry fallback give the same lane", () => {
    const el = fakeTimelineEl();
    const records = { v1: V1, v2: V2, a1: A1 } as any;
    const probes: Array<{ relY: number; lane: string }> = [
      { relY: 10, lane: "v2" },
      { relY: 50, lane: "v1" },
      { relY: 90, lane: "a1" },
    ];
    for (const { relY, lane } of probes) {
      const viaElement = resolveLiveTrackInfo(TL_TOP + relY, laneEl(lane), el, records, STACK as any, SEG);
      const viaGeometryOverClip = resolveLiveTrackInfo(TL_TOP + relY, clipEl(), el, records, STACK as any, SEG);
      assert.equal(viaElement?.trackId, lane);
      assert.equal(viaGeometryOverClip?.trackId, lane, `relY=${relY}: over-clip geometry must match element hit`);
    }
  });

  test("hover-shaped and drop-shaped inputs resolve identically through the resolver", () => {
    // Simulate both event paths feeding resolveDropDestination: hover gets
    // its hit from resolveLiveTrackInfo during dragover; the drop gets the
    // same from prepareMediaDrop. For every probe row the destinations
    // must be deep-equal — including inside-lane rows with no element hit.
    const el = fakeTimelineEl();
    const records = { v1: V1, v2: V2, a1: A1 } as any;
    for (const relY of [-20, -5, 0, 10, 35, 36, 50, 71, 74, 76, 90, 111, 112, 130, 200]) {
      const hoverHit = resolveLiveTrackInfo(TL_TOP + relY, clipEl(), el, records, STACK as any, SEG)?.trackId ?? null;
      const dropHit = resolveLiveTrackInfo(TL_TOP + relY, clipEl(), el, records, STACK as any, SEG)?.trackId ?? null;
      const hoverDest = resolveDropDestination({ fileGroup: "video", hitTrackId: hoverHit, relativeY: relY, tracks: STACK as any, segmentHeights: SEG });
      const dropDest = resolveDropDestination({ fileGroup: "video", hitTrackId: dropHit, relativeY: relY, tracks: STACK as any, segmentHeights: SEG });
      assert.deepEqual(dropDest, hoverDest, `relY=${relY}`);
      // And no in-lane probe may ever resolve to new-track creation.
      const insideLane = (relY >= 0 && relY < 72) || (relY >= 76 && relY < AUDIO_BOTTOM);
      if (insideLane) assert.notEqual(dropDest.kind, "new-track", `relY=${relY} inside a lane`);
    }
  });

  test("vertical scroll shifts geometry identically for hit-test and resolver", () => {
    const scrollTop = 40;
    const el = fakeTimelineEl(scrollTop);
    // ClientY at viewport top +10 with scrollTop 40 → content relY 50 → V1.
    const hit = detectTrackFromMousePosition(TL_TOP + 10, el, STACK as any, SEG);
    assert.equal(hit?.trackId, "v1");
    assert.deepEqual(
      resolveDropDestination({ fileGroup: "video", hitTrackId: hit?.trackId ?? null, relativeY: 10 + scrollTop, tracks: STACK as any, segmentHeights: SEG }),
      { kind: "lane", trackId: "v1", trackGroup: "video" },
    );
  });
});
