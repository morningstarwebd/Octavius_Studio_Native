/**
 * tests/toggle-all-batching-contract.test.ts
 *
 * D33: toggling output for every track dispatched one command per track, so
 * the gesture cost N undo entries on both stacks. It must run inside one local
 * batch and one native batch, like the track-delete gesture in the same file.
 *
 * No DOM harness exists for the component, so the structural guarantee is
 * pinned at the source level.
 *
 * RUN: node --import tsx --test tests/toggle-all-batching-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const code = readFileSync(
	join(HERE, "../src/features/editor/timeline/track-headers/part_02.tsx"),
	"utf8",
);

test("D33: toggle-all runs as one local + native batch", () => {
	const start = code.indexOf("const toggleAllOutput");
	assert.ok(start >= 0, "toggle-all helper exists");
	const body = code.slice(start, code.indexOf("const handleToggleAllVideoOutput"));
	assert.match(body, /engineStore\.beginBatch\(\)/, "local batch opens");
	assert.match(body, /nativeContentRouter\.batchBegin\(\)/, "native batch opens");
	assert.match(body, /\} finally \{/, "cleanup is guaranteed");
	assert.match(body, /engineStore\.endBatch\("Toggle all output"\)/, "local batch closes");
	assert.match(body, /nativeContentRouter\.batchEnd\(\)/, "native batch closes");
});

test("D33: both toolbar handlers delegate to the batched helper", () => {
	assert.match(code, /handleToggleAllVideoOutput[\s\S]*?toggleAllOutput\("video"\)/);
	assert.match(code, /handleToggleAllAudioOutput[\s\S]*?toggleAllOutput\("audio"\)/);
});
