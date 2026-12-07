import assert from "node:assert/strict";
import { test } from "node:test";
import { planCaptionWordsEdit, type CaptionLike } from "../src/features/editor/control-item/common/caption-words-edit";

const caption = (id: string, details: Record<string, unknown> = {}): CaptionLike => ({ id, details });

test("showObject: one caption produces one in-place patch, id preserved", () => {
  const plan = planCaptionWordsEdit("showObject", "word", [caption("cap-1", { color: "#fff" })]);
  assert.equal(plan.kind, "in-place");
  if (plan.kind !== "in-place") return;
  assert.deepEqual(plan.patches, [{ id: "cap-1", details: { showObject: "word" } }]);
});

test("showObject: multiple captions keep order and produce one batch", () => {
  const plan = planCaptionWordsEdit("showObject", "line", [caption("a"), caption("b"), caption("c")]);
  assert.equal(plan.kind, "in-place");
  if (plan.kind !== "in-place") return;
  assert.deepEqual(plan.patches.map((p) => p.id), ["a", "b", "c"]);
  assert.equal(plan.patches.length, 3);
});

test("showObject: the patch touches no other property", () => {
  const details = {
    effects: { glow: { enabled: true, layers: [{ color: "#fff", blur: 4 }] } },
    wordColors: { 0: "#f00" },
    boxBackgroundEnabled: true,
    animation: "karaoke",
  };
  const plan = planCaptionWordsEdit("showObject", "page", [caption("cap", details)]);
  assert.equal(plan.kind, "in-place");
  if (plan.kind !== "in-place") return;
  assert.deepEqual(plan.patches[0].details, { showObject: "page" });
  // The source caption object is not mutated.
  assert.equal(details.animation, "karaoke");
});

test("regrouping is reported as restructure, never as an in-place patch", () => {
  assert.deepEqual(planCaptionWordsEdit("linesPerCaption", 2, [caption("a")]), {
    kind: "restructure",
    type: "linesPerCaption",
    linesPerCaption: 2,
  });
  assert.deepEqual(planCaptionWordsEdit("wordsPerLine", "singleWord", [caption("a")]), {
    kind: "restructure",
    type: "wordsPerLine",
    wordsPerLine: "singleWord",
  });
});

test("unknown edit types are a noop", () => {
  assert.deepEqual(planCaptionWordsEdit("mystery", 1, [caption("a")]), { kind: "noop" });
});

test("empty caption list yields an empty in-place batch", () => {
  const plan = planCaptionWordsEdit("showObject", "word", []);
  assert.equal(plan.kind, "in-place");
  if (plan.kind !== "in-place") return;
  assert.deepEqual(plan.patches, []);
});
