import { readFileSync } from "node:fs";
import { SnapshotEvaluationInput } from "../src/features/editor/render/shared/evaluation-input";
import { compileScene } from "../src/features/editor/render/shared/compile-scene";
import { evaluateSceneAtTime } from "../src/features/editor/render/shared/preview-evaluation";
import { rustToBrowser } from "./w1-snapshot-codec";

const fx = JSON.parse(readFileSync("../native-export-runtime/tests/parity-fixtures/01-plain.json", "utf8"));
const snapshot = rustToBrowser(fx.snapshot);
const input = new SnapshotEvaluationInput(snapshot);
const scene = compileScene(input);
const evaluated = evaluateSceneAtTime(input, 0);
console.log("scene nodes:", [...scene.nodeIndex.values()].map((n) => ({ kind: n.kind, id: n.id })));
console.log("clips:", evaluated.clips.map((c) => ({ type: c.type, clipId: c.clipId, words: c.canonicalWords?.length, captionLayout: !!c.captionLayout })));
const cap = evaluated.clips.find((c) => c.type === "caption");
console.log("captionLayout:", JSON.stringify(cap?.captionLayout, null, 2)?.slice(0, 800));