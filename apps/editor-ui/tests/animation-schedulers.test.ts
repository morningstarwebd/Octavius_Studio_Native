/**
 * A4 — scheduler primitives have separate lifecycles and the native clock
 * remains authoritative. Source-contract guards pin the migrations.
 * Run: node --import tsx --test tests/animation-schedulers.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const src = (p: string) => readFileSync(p, "utf8");

test("each primitive owns its own cancellation path", () => {
	for (const file of [
		"src/hooks/animation/use-raf-ticker.ts",
		"src/hooks/animation/use-scope-capture.ts",
		"src/hooks/animation/use-meter-frame.ts",
		"src/hooks/animation/use-canvas-frame.ts",
	]) {
		const code = src(file);
		assert.ok(code.includes("cancelAnimationFrame"), `${file} cancels rAF`);
		assert.ok(code.includes("useEffect"), `${file} has its own effect lifecycle`);
	}
});

test("genie resize throttle migrated to the shared RAF throttle", () => {
	const code = src("src/features/editor/layout/genie-panel.tsx");
	assert.match(code, /import\s*\{\s*useRafThrottle\s*\}\s*from\s*"@\/hooks\/use-raf-throttle"/);
	assert.match(code, /const update = useRafThrottle/);
	assert.doesNotMatch(code, /cancelAnimationFrame\(raf\)/);
});

test("AUDIT: first capture is immediate, meters avoid post-unmount writes", () => {
	const capture = src("src/hooks/animation/use-scope-capture.ts");
	assert.match(capture, /if \(mode === "interval"\) tick\(\);/);

	const meter = src("src/hooks/animation/use-meter-frame.ts");
	assert.match(meter, /sample: \(isActive: \(\) => boolean\)/);
	assert.doesNotMatch(meter, /let inflight = false/);
});

test("AUDIT: RAF throttle exposes cancel and callers drop queued frames", () => {
	const throttle = src("src/hooks/use-raf-throttle.ts");
	assert.match(throttle, /cancel\(\): void/);
	assert.match(throttle, /throttled\.cancel =/);

	const genie = src("src/features/editor/layout/genie-panel.tsx");
	assert.match(genie, /update\.cancel\(\)/);
});

test("native playback clock stays authoritative (rAF is not the time source)", () => {
	const code = src("src/features/editor/player/live-playhead.ts");
	assert.match(code, /authoritative playback clock in Rust/);
	assert.match(code, /media-authoritative writer/);
	assert.match(code, /native-clock-writer/);
});
