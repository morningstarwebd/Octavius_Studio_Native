import { readFileSync } from "node:fs";
import { SnapshotEvaluationInput } from "../src/features/editor/render/shared/evaluation-input";
import { compileScene } from "../src/features/editor/render/shared/compile-scene";
import { evaluateSceneAtTime } from "../src/features/editor/render/shared/preview-evaluation";
import { buildRenderInstructions } from "../src/features/editor/render/shared/render-instruction-builder";
import { rustToBrowser } from "./w1-snapshot-codec";

for (const file of ["01-plain.json", "03-effects.json", "06-transform.json"]) {
  const fx = JSON.parse(readFileSync(`../native-export-runtime/tests/parity-fixtures/${file}`, "utf8"));
  const snapshot = rustToBrowser(fx.snapshot);
  const input = new SnapshotEvaluationInput(snapshot);
  const scene = compileScene(input);
  const evaluated = evaluateSceneAtTime(input, 0);
  const insts = buildRenderInstructions(evaluated, []);
  const cap = evaluated.clips.find((c) => c.type === "caption");
  console.log("=== " + file + " ===");
  console.log("instr kinds:", insts.map((i) => i.kind + "@" + i.renderOrder));
  for (const i of insts.filter((i) => i.kind === "drawText")) {
    console.log("  words:", i.words.length, "first:", JSON.stringify(i.words[0]));
    console.log("  transform:", JSON.stringify(i.transform));
    console.log("  layout:", JSON.stringify(i.layout));
    console.log("  typography:", JSON.stringify({ fontSize: i.typography.fontSize, color: i.typography.color, textShadow: i.typography.textShadow, WebkitTextStroke: i.typography.WebkitTextStroke }));
  }
  console.log("  canonicalWords[0]:", JSON.stringify(cap?.canonicalWords?.[0]));
}