import assert from "node:assert/strict";
import test from "node:test";
import { INPUT_LUT_OPTIONS } from "../src/features/editor/engine/lumetri-types/model";
import { LUMETRI_COLOR } from "../src/features/editor/data/video-effects/categories/color";

test("Input LUT options have one authority across the Lumetri panel and effect rack", () => {
  const active = INPUT_LUT_OPTIONS.map((o) => o.value);
  assert.ok(active.includes("arri-logc4"));
  assert.ok(active.includes("apple-log"));
  // Legacy values are still accepted from old projects but must not be
  // advertised as selectable transforms.
  for (const legacy of ["sony-slog2", "red-log", "red-log3g", "fuji-flog"]) {
    assert.ok(!active.includes(legacy), `${legacy} must not be offered`);
  }

  const rack = LUMETRI_COLOR.controls.find((c) => c.key === "basicCorrection.inputLut");
  assert.ok(rack, "generic effect rack must expose the Input LUT control");
  assert.deepEqual(
    (rack as { options: { value: string }[] }).options.map((o) => o.value),
    ["none", ...active],
    "effect rack must reuse the shared option list, not a stale copy",
  );
});
