/**
 * tests/source-monitor-ripple-hydration-contract.test.ts
 *
 * Split-minted-id audit (integrated qualification): the Source Monitor
 * insert flow dispatched planRippleSplits (minting local segment ids), then
 * re-read LOCAL state to plan ripple shifts aimed at those local-only ids.
 * Natively the tails have different ids, so the shifts missed. The fix makes
 * hydration the explicit reconciliation boundary between the two steps.
 *
 * No React harness exists for the controller hook, so the ordering guarantee
 * is pinned at the source level, like the other lifecycle contracts.
 *
 * RUN: node --import tsx --test tests/source-monitor-ripple-hydration-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const code = readFileSync(
	join(HERE, "../src/features/editor/panels/source-monitor-controller.ts"),
	"utf8",
);

test("ripple insert hydrates native truth between splits and shift planning", () => {
	const splitAt = code.indexOf("dispatchEditorCommands(splits)");
	const hydrateAt = code.indexOf("hydrateFromNativeProject(nativeProject)", splitAt);
	const shiftAt = code.indexOf("planRippleShift(engineStore.getState().clips as any, ids, startMs", splitAt);
	assert.ok(splitAt > 0 && hydrateAt > splitAt, "splits dispatch, then hydration");
	assert.ok(shiftAt > hydrateAt, "shift planning happens only after hydration");
});
