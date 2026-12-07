import assert from "node:assert/strict";
import { test } from "node:test";
import { planPresetApplication, type PresetCandidate } from "../src/features/editor/control-item/floating-controls/caption-preset-plan";

const cap = (id: string, words: Array<[string, number, number]>): PresetCandidate => ({
  id,
  details: { words: words.map(([word, start, end]) => ({ word, start, end })), color: "#fff" },
});

test("same word grouping is applied in place, ids preserved", () => {
  const originals = [cap("a", [["one", 0, 100]]), cap("b", [["two", 100, 200]])];
  const transformed = [cap("new-1", [["one", 0, 100]]), cap("new-2", [["two", 100, 200]])];
  const plan = planPresetApplication(originals, transformed, { color: "#f00" });
  assert.equal(plan.kind, "in-place");
  if (plan.kind !== "in-place") return;
  assert.deepEqual(plan.patches, [
    { id: "a", details: { color: "#f00" } },
    { id: "b", details: { color: "#f00" } },
  ]);
});

test("changed grouping requires restructure", () => {
  const originals = [cap("a", [["one", 0, 100], ["two", 100, 200]])];
  const transformed = [cap("x", [["one", 0, 100]]), cap("y", [["two", 100, 200]])];
  assert.deepEqual(planPresetApplication(originals, transformed, {}), { kind: "restructure" });
});

test("duplicate original groups are ambiguous and restructure", () => {
  const originals = [cap("a", [["go", 0, 100]]), cap("b", [["go", 0, 100]])];
  const transformed = [cap("x", [["go", 0, 100]]), cap("y", [["go", 0, 100]])];
  assert.deepEqual(planPresetApplication(originals, transformed, {}), { kind: "restructure" });
});

test("count mismatch or empty input restructures", () => {
  const one = [cap("a", [["one", 0, 1]])];
  assert.deepEqual(planPresetApplication(one, [], {}), { kind: "restructure" });
  assert.deepEqual(planPresetApplication([], [], {}), { kind: "restructure" });
  assert.deepEqual(planPresetApplication(one, [...one, ...one], {}), { kind: "restructure" });
});

test("reordered groups still map to their own identity", () => {
  const originals = [cap("a", [["one", 0, 100]]), cap("b", [["two", 100, 200]])];
  const transformed = [cap("new-b", [["two", 100, 200]]), cap("new-a", [["one", 0, 100]])];
  const plan = planPresetApplication(originals, transformed, { bold: true });
  assert.equal(plan.kind, "in-place");
  if (plan.kind !== "in-place") return;
  assert.deepEqual(plan.patches.map((p) => p.id), ["b", "a"]);
});
