import { test } from "node:test";
import assert from "node:assert/strict";
import {
  pointerMediaDragSession,
  type MediaPointerDropHit,
  type MediaDragPayload,
} from "../src/features/editor/drag/pointer-media-drag";

const payload: MediaDragPayload = {
  kind: "media",
  mediaType: "video",
  src: "asset://localhost/clip.mp4",
};

function laneElement(trackId: string | null): Element {
  return {
    closest: (selector: string) => {
      if (selector === "[data-track-id]") {
        return trackId ? laneElement(trackId) : null;
      }
      return selector === "[data-timeline]" ? laneElement(trackId) : null;
    },
    getAttribute: (name: string) => (name === "data-track-id" ? trackId : null),
  } as unknown as Element;
}

test("pointer drag activates after movement and resolves timeline lanes", () => {
  const seen: MediaPointerDropHit[] = [];
  const unregister = pointerMediaDragSession.registerTarget({
    id: "pointer-test-timeline",
    kind: "timeline",
    canAccept: () => true,
    onHover: (hit) => {
      seen.push(hit);
    },
    onLeave: () => {},
    onDrop: () => {},
  });
  pointerMediaDragSession.setFromPointResolver(() => laneElement("v1"));

  try {
    pointerMediaDragSession.begin(payload, { source: "project", x: 100, y: 100 });
    assert.equal(pointerMediaDragSession.getSnapshot().status, "pending");
    pointerMediaDragSession.move(102, 102);
    assert.equal(pointerMediaDragSession.getSnapshot().status, "pending");
    pointerMediaDragSession.move(120, 120);
    assert.equal(pointerMediaDragSession.getSnapshot().status, "active");
    assert.deepEqual(seen.at(-1), { zone: "timeline", trackId: "v1", x: 120, y: 120 });
  } finally {
    pointerMediaDragSession.cancel();
    pointerMediaDragSession.setFromPointResolver(null);
    unregister();
  }
  assert.equal(pointerMediaDragSession.getSnapshot().status, "idle");
});
