/**
 * A5 — drivers declare capabilities and never approximate unsupported ones.
 * Run: node --import tsx --test tests/animation-drivers.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
	checkCapabilities,
	type MotionSpec,
} from "../src/lib/animation/drivers/types";
import { cssDriver, easingToCss } from "../src/lib/animation/drivers/css";
import { waapiDriver } from "../src/lib/animation/drivers/waapi";
import {
	FRAMER_DRAWER,
	FRAMER_SPRING,
	framerDriver,
} from "../src/lib/animation/drivers/framer";
import { getPanelAnimation } from "../src/lib/animation/catalog";

const src = (p: string) => readFileSync(p, "utf8");

const springSpec: MotionSpec = {
	id: "test.spring",
	domain: "ui",
	durationMs: 100,
	easing: { kind: "spring" },
	features: ["springPhysics"],
};

test("capability checks are typed and domain-specific", () => {
	const cssCheck = cssDriver.check(springSpec);
	assert.equal(cssCheck.ok, false);
	if (!cssCheck.ok) assert.equal(cssCheck.capability, "springPhysics");

	assert.equal(waapiDriver.check(springSpec).ok, false);
	assert.equal(framerDriver.check(springSpec).ok, true);

	const pathSpec: MotionSpec = { ...springSpec, features: ["path"] };
	assert.equal(cssDriver.check(pathSpec).ok, false);
	assert.equal(waapiDriver.check(pathSpec).ok, true);
	assert.equal(checkCapabilities(framerDriver, pathSpec).ok, false);
});

test("easingToCss is exact for bezier and null for non-CSS curves", () => {
	assert.equal(easingToCss({ kind: "linear" }), "linear");
	assert.equal(
		easingToCss({ kind: "bezier", points: [0.32, 0.72, 0, 1] }),
		"cubic-bezier(0.32, 0.72, 0, 1)",
	);
	assert.equal(easingToCss({ kind: "spring" }), null);
});

test("AUDIT: transition easings that are not CSS functions fail closed", () => {
	assert.equal(easingToCss({ kind: "transition", id: "linear" }), "linear");
	// The authority's polynomial/damped-cosine curves differ from same-named
	// CSS keywords — all of these must fail closed, not be approximated.
	for (const id of ["ease-in", "ease-out", "ease-in-out", "ease-in-out-cubic", "spring"] as const) {
		assert.equal(easingToCss({ kind: "transition", id }), null, `${id} must not be approximated`);
	}
});

test("WAAPI driver returns an unsupported result instead of faking a spring", () => {
	const result = waapiDriver.run({} as Element, springSpec, []);
	assert.equal("ok" in result, true);
	if ("ok" in result && !result.ok) {
		assert.equal(result.driver, "waapi");
		assert.equal(result.capability, "springPhysics");
	}
});

test("panel catalog emits the exact Genie duration and easing tokens", () => {
	const vars = cssDriver.variables(getPanelAnimation("genie.show")!);
	assert.ok("ok" in vars === false);
	if (!("ok" in vars)) {
		assert.deepEqual(vars, {
			"--anim-duration": "380ms",
			"--anim-easing": "cubic-bezier(0.16, 1, 0.3, 1)",
		});
	}
});

test("framer tokens preserve the original drawer numbers", () => {
	assert.deepEqual(FRAMER_SPRING, { damping: 25, stiffness: 300 });
	assert.equal(FRAMER_DRAWER.visibleDuration, 0.3);
	assert.equal(FRAMER_DRAWER.exitDuration, 0.2);
	assert.equal(FRAMER_DRAWER.dismissOffsetPx, 50);
	assert.equal(FRAMER_DRAWER.dismissVelocity, 500);
});

test("source contract: Genie uses the WAAPI driver, framer uses shared tokens", () => {
	const layer = src("src/features/editor/panels/panel-animation-layer.tsx");
	assert.match(layer, /waapiDriver\.run\(host, spec/);
	assert.match(layer, /getPanelAnimation\(/);
	assert.doesNotMatch(layer, /GENIE_DURATIONS|GENIE_EASINGS/);

	const prompt = src("src/components/ui/interrupt-prompt.tsx");
	assert.match(prompt, /FRAMER_DEFAULT_SPRING/);

	const drawer = src("src/features/editor/control-item-horizontal/part_02.tsx");
	assert.match(drawer, /FRAMER_SPRING/);
	assert.match(drawer, /FRAMER_DRAWER/);
	assert.doesNotMatch(drawer, /damping: 25, stiffness: 300/);
});
