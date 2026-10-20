/**
 * timeline-ruler-geometry.test.ts
 *
 * The ruler's height is ONE number, and everything that positions itself
 * relative to the ruler uses that one number.
 *
 * The history this prevents: `ruler.tsx` declared `RULER_HEIGHT = 28` and
 * `playhead.tsx` declared its own `RULER_H = 28` — two declarations of one
 * value, and the playhead's copy was not even used. Two constants for one
 * number is two numbers the day one of them changes.
 *
 * The COLLAPSED geometry is the other half: a collapsed ruler must have NO
 * height, so the track workspace gets the space back, and the canvas inside
 * keeps its full height (clipped by the container) so the resize
 * measurement that drives the expand is not destroyed.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

import {
	TIMELINE_RULER_HEIGHT,
	TIMELINE_RULER_COLLAPSED_HEIGHT,
	timelineRulerHeight,
} from "../src/features/editor/timeline/timeline-constants";

const SRC = join(process.cwd(), "src/features/editor/timeline");

function source(file: string): string {
	return readFileSync(join(SRC, file), "utf8");
}

test("the ruler height is one canonical number", () => {
	assert.equal(TIMELINE_RULER_HEIGHT, 28, "the canonical ruler height");
	assert.ok(TIMELINE_RULER_HEIGHT > 0);
});

test("a collapsed ruler has no height", () => {
	assert.equal(TIMELINE_RULER_COLLAPSED_HEIGHT, 0);
	assert.equal(timelineRulerHeight(true), TIMELINE_RULER_HEIGHT);
	assert.equal(timelineRulerHeight(false), TIMELINE_RULER_COLLAPSED_HEIGHT);
});

test("the ruler uses the canonical constant", () => {
	const ruler = source("ruler.tsx");
	assert.match(
		ruler,
		/from "\.\/timeline-constants"/,
		"the ruler must import the canonical height",
	);
	assert.match(ruler, /TIMELINE_RULER_HEIGHT/);
	assert.doesNotMatch(
		ruler,
		/const RULER_HEIGHT\s*=/,
		"the ruler must not declare its own height any more",
	);
});

test("the ruler's container height follows the collapsed geometry", () => {
	const ruler = source("ruler.tsx");
	assert.match(
		ruler,
		/timelineRulerHeight\(visible\)/,
		"the container height must come from the shared helper",
	);
	assert.doesNotMatch(
		ruler,
		/visible \? `\$\{TIMELINE_RULER_HEIGHT\}px` : "0px"/,
		"the inline collapsed ternary is the duplicated geometry",
	);
});

test("the playhead no longer declares its own ruler height", () => {
	const playhead = source("playhead.tsx");
	assert.doesNotMatch(
		playhead,
		/const RULER_H\s*=/,
		"the playhead must not carry a second declaration of the ruler height",
	);
});

test("only the constants module declares a ruler height", () => {
	for (const file of ["ruler.tsx", "playhead.tsx", "timeline.tsx", "header.tsx"]) {
		const text = source(file);
		const declarations = text.match(
			/const\s+(RULER_HEIGHT|RULER_H|TIMELINE_RULER_HEIGHT)\s*=/g,
		);
		assert.equal(
			declarations,
			null,
			`${file} must not declare a ruler height — it belongs in timeline-constants.ts`,
		);
	}
});
