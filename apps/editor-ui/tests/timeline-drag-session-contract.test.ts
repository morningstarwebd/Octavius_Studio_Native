/**
 * tests/timeline-drag-session-contract.test.ts
 *
 * D12: `finalizeDrag` commits a drag through a planner + several dispatches.
 * Before the fix, any exception in that sequence skipped `endBatch`, the
 * preview commit, the UI reset AND the native mirror - leaving the local store
 * permanently batched (all later history suppressed) and Rust describing a
 * different timeline. The commit is now wrapped in try/finally.
 *
 * There is no DOM harness for the hook itself, so the structural guarantee is
 * pinned at the source level, like the other UI lifecycle contracts.
 *
 * RUN: node --import tsx --test tests/timeline-drag-session-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const code = readFileSync(
	join(HERE, "../src/features/editor/timeline/timeline-drag-session.ts"),
	"utf8",
);

test("D12: finalizeDrag closes the batch and mirrors inside a finally", () => {
	const finalize = code.slice(
		code.indexOf("const finalizeDrag"),
		code.indexOf("// Latest-callback refs"),
	);
	assert.match(finalize, /try \{/, "the commit is guarded");
	assert.match(finalize, /\} finally \{/, "cleanup is guaranteed");
	const cleanup = finalize.slice(finalize.indexOf("} finally {"));
	assert.match(cleanup, /engineStore\.endBatch\("Move clip"\)/, "batch always closes");
	assert.match(cleanup, /mirrorGestureToNative\(commands\)/, "native mirror always runs");
});

test("D12: cancelDrag rolls the batch back to the pre-drag snapshot", () => {
	const cancel = code.slice(
		code.indexOf("const cancelDrag"),
		code.indexOf("const finalizeDrag"),
	);
	assert.match(cancel, /engineStore\.cancelBatch\(session\.snapshot\)/);
});
