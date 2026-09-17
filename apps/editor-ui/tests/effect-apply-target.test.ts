import { test } from "node:test";
import assert from "node:assert";
import { pickApplyTargetClip, type ClipLike } from "../src/features/editor/utils/effect-apply-target";

const clip = (id: string, type: ClipLike["type"]): ClipLike => ({ id, type });
const V = clip("v1", "video");
const A = clip("a1", "audio");

const store = (...cs: ClipLike[]) => {
  const map: Record<string, ClipLike> = {};
  for (const c of cs) map[c.id] = c;
  return map;
};

test("prefers audio clip in selection for an audio effect", () => {
  const r = pickApplyTargetClip({
    selectionIds: [V.id, A.id],
    allClips: store(V, A),
    interactionClip: null,
    preferredType: "audio",
  });
  assert.strictEqual(r, A.id);
});

test("selection order does NOT determine the target", () => {
  const r = pickApplyTargetClip({
    selectionIds: [A.id, V.id],
    allClips: store(A, V),
    interactionClip: null,
    preferredType: "audio",
  });
  assert.strictEqual(r, A.id);
});

test("prefers video clip in selection for a video effect", () => {
  const r = pickApplyTargetClip({
    selectionIds: [V.id, A.id],
    allClips: store(V, A),
    interactionClip: null,
    preferredType: "video",
  });
  assert.strictEqual(r, V.id);
});

test("prefer-but-allow: video effect on audio-only selection lands on audio", () => {
  const r = pickApplyTargetClip({
    selectionIds: [A.id],
    allClips: store(A),
    interactionClip: A,
    preferredType: "video",
  });
  assert.strictEqual(r, A.id);
});

test("audio effect on video-only selection lands on video (prefer-but-allow)", () => {
  const r = pickApplyTargetClip({
    selectionIds: [V.id],
    allClips: store(V),
    interactionClip: V,
    preferredType: "audio",
  });
  assert.strictEqual(r, V.id);
});

test("no selection: prefers the playhead clip of the preferred type", () => {
  const a = clip("a2", "audio");
  const r = pickApplyTargetClip({
    selectionIds: [],
    allClips: store(a),
    interactionClip: a,
    preferredType: "audio",
  });
  assert.strictEqual(r, a.id);
});

test("no selection, playhead is non-preferred type: falls back to that clip", () => {
  const v = clip("v2", "video");
  const r = pickApplyTargetClip({
    selectionIds: [],
    allClips: store(v),
    interactionClip: v,
    preferredType: "audio",
  });
  assert.strictEqual(r, v.id);
});

test("no selection and no playhead clip: returns null", () => {
  const r = pickApplyTargetClip({
    selectionIds: [],
    allClips: store(V, A),
    interactionClip: null,
    preferredType: "audio",
  });
  assert.strictEqual(r, null);
});

test("selection preferred wins over a non-preferred playhead clip", () => {
  const r = pickApplyTargetClip({
    selectionIds: [V.id, A.id],
    allClips: store(V, A),
    interactionClip: V, // playhead over video, but audio preferred
    preferredType: "audio",
  });
  assert.strictEqual(r, A.id);
});

test("null preferredType: legacy fallback to first selection", () => {
  const r = pickApplyTargetClip({
    selectionIds: [V.id, A.id],
    allClips: store(V, A),
    interactionClip: null,
    preferredType: null,
  });
  assert.strictEqual(r, V.id);
});
