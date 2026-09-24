import { test } from "node:test";
import assert from "node:assert/strict";
import {
  MEDIA_DRAG_MIME,
  applyMediaDropEffect,
  hasFileDrag,
  parseJsonRecord,
  parseMediaDragPayload,
  readMediaDragPayload,
} from "../src/components/shared/media-drop-contract";

const media = {
  kind: "media",
  mediaType: "video",
  src: "asset://localhost/clip.mp4",
};

test("media drag prefers the custom MIME payload", () => {
  const transfer = {
    getData: (format: string) =>
      format === MEDIA_DRAG_MIME ? JSON.stringify(media) : JSON.stringify({ kind: "other" }),
  };

  assert.deepEqual(readMediaDragPayload(transfer, null), media);
});

test("media drag falls back to text and then shared drag data", () => {
  const textOnly = { getData: (format: string) => (format === "text/plain" ? JSON.stringify(media) : "") };
  assert.deepEqual(readMediaDragPayload(textOnly, null), media);
  assert.deepEqual(readMediaDragPayload({ getData: () => "" }, media), media);
  assert.equal(readMediaDragPayload({ getData: () => "{invalid" }, null), null);
});

test("malformed or non-media payloads are rejected", () => {
  assert.equal(parseJsonRecord("{invalid"), null);
  assert.equal(parseJsonRecord("[]"), null);
  assert.equal(parseMediaDragPayload({ kind: "transition" }), null);
  assert.ok(parseMediaDragPayload(media));
});

test("file drags are detected without reading protected transfer data", () => {
  assert.equal(hasFileDrag({ files: { length: 1 } }), true);
  assert.equal(hasFileDrag({ types: ["Files"] }), true);
  assert.equal(hasFileDrag({ types: [], files: { length: 0 } }), false);
});

test("drop acceptance uses one copy effect policy", () => {
  let prevented = false;
  const event = {
    preventDefault: () => {
      prevented = true;
    },
    dataTransfer: { dropEffect: "none" },
  };

  applyMediaDropEffect(event, true);
  assert.equal(prevented, true);
  assert.equal(event.dataTransfer.dropEffect, "copy");

  applyMediaDropEffect(event, false);
  assert.equal(event.dataTransfer.dropEffect, "none");
});
