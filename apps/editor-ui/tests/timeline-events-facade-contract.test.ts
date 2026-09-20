/**
 * tests/timeline-events-facade-contract.test.ts
 *
 * Contract: player-bus transport intents in `hooks/use-timeline-events.ts`
 * (`setPlaying` on SEEK/PLAY/PAUSE/TOGGLE_PLAY) route through the ONE dispatch
 * facade (plan V2 Lock 1), so the native store learns transport state instead
 * of the TS store drifting alone. Static guard in the repo's established
 * site-list idiom (cf. native-content-driver-contract.test.ts).
 *
 * RUN: node --import tsx --test tests/timeline-events-facade-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const HOOK_SRC = join(HERE, "../src/features/editor/hooks/use-timeline-events.ts");

function codeOnly(src: string): string {
	return src
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/\/\/.*$/gm, "");
}

test("transport intents do not bypass the facade via bare engineStore.dispatch(setPlaying…)", () => {
	const src = codeOnly(readFileSync(HOOK_SRC, "utf8"));
	assert.ok(
		!src.includes("engineStore.dispatch(setPlaying"),
		"use-timeline-events must route setPlaying through the dispatch facade, " +
			"not engineStore.dispatch directly (native store would never learn transport state)",
	);
});

test("the hook routes through bridge/dispatch-facade.ts", () => {
	const src = readFileSync(HOOK_SRC, "utf8");
	assert.ok(
		src.includes("dispatch-facade"),
		"use-timeline-events must import the ONE dispatch facade (Lock 1)",
	);
});
