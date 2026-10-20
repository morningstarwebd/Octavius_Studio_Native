/**
 * tests/hsl-eyedropper-mount-contract.test.ts
 *
 * Contract: the HSL Secondary eyedropper must be MOUNTED over the Program
 * Monitor.
 *
 * ── The defect ──────────────────────────────────────────────────────────
 *
 * `panels/components/lumetri-color-panel.tsx` arms the eyedropper
 * (`hslEyedropper.activate("set" | "add" | "remove", …)`) and tells the
 * user "Click to sample color. Esc to cancel." — but the component that
 * captures the click, `player/components/hsl-eyedropper-overlay.tsx`, was
 * imported by NOTHING. The feature was armed, announced and inert: the
 * click went to the monitor and nothing sampled it.
 *
 * A test that only renders the overlay would pass while the feature stayed
 * dead, so this contract is SOURCE-LEVEL: the overlay must be imported AND
 * rendered by the mounted tree, and it must be mounted over the MONITOR's
 * own geometry (the monitor's canvas box, not the whole page).
 */

import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "../src/features/editor");

const OVERLAY_SRC = join(SRC, "player/components/hsl-eyedropper-overlay.tsx");
const SCENE_SRC = join(SRC, "scene/scene.tsx");
const PANEL_SRC = join(SRC, "panels/components/lumetri-color-panel.tsx");

function read(path: string): string {
	return readFileSync(path, "utf8");
}

/** Source with comments stripped, so prose cannot satisfy a code guard. */
function code(path: string): string {
	return read(path)
		.replace(/\/\*[\s\S]*?\*\//g, " ")
		.replace(/(^|[^:])\/\/.*$/gm, "$1 ");
}

test("the overlay is imported by the Program Monitor composition", () => {
	const scene = read(SCENE_SRC);
	assert.ok(
		scene.includes("hsl-eyedropper-overlay"),
		"scene.tsx must import the eyedropper overlay — otherwise the feature is dead",
	);
	assert.ok(
		scene.includes("<HSLEyedropperOverlay"),
		"scene.tsx must RENDER the eyedropper overlay",
	);
});

test("the overlay is mounted over the MONITOR's geometry", () => {
	const scene = read(SCENE_SRC);
	// The monitor's pixel box is the player container: canvasWidth ×
	// canvasHeight, carrying the same zoom transform as the native surface.
	// The overlay must be sized from that same pair, so the normalized
	// click it samples maps onto the frame the user is looking at.
	assert.ok(
		scene.includes("canvasWidth={canvasSize.width}") &&
			scene.includes("canvasHeight={canvasSize.height}"),
		"the overlay must be sized from the monitor's canvas box",
	);
	// …and it must live INSIDE that box (the player container), not in the
	// page chrome: the player container is the element that carries
	// `transform: scale(zoom)`.
	const overlayAt = scene.indexOf("<HSLEyedropperOverlay");
	const containerAt = scene.indexOf("player-container bg-sidebar");
	assert.ok(containerAt > 0, "the player container must exist");
	assert.ok(
		overlayAt > containerAt,
		"the overlay must be mounted inside the monitor's player container",
	);
	const surfaceAt = scene.indexOf("<NativePreviewSurface");
	assert.ok(
		surfaceAt > 0 && surfaceAt < overlayAt,
		"the overlay must be mounted AFTER the native surface so it is on top",
	);
});

test("the overlay is mounted by exactly one call site", () => {
	// One mount point keeps the blast radius to a single place — the same
	// rule the native preview overlay follows.
	const importers: string[] = [];
	const IMPORT_RE = /from\s*["'][^"']*hsl-eyedropper-overlay["']/;
	const walk = (dir: string) => {
		for (const entry of readdirSync(dir)) {
			const full = join(dir, entry);
			if (statSync(full).isDirectory()) {
				walk(full);
				continue;
			}
			if (!/\.(ts|tsx)$/.test(entry)) continue;
			if (full === OVERLAY_SRC) continue;
			if (IMPORT_RE.test(read(full))) {
				importers.push(full.slice(SRC.length + 1).replace(/\\/g, "/"));
			}
		}
	};
	walk(SRC);
	assert.deepEqual(
		importers,
		["scene/scene.tsx"],
		"the Program Monitor is the only mount point for the eyedropper",
	);
});

test("the armed eyedropper and the mounted overlay agree on the context", () => {
	// The panel arms the eyedropper through the same context the overlay
	// reads. The overlay must read it OPTIONALLY (the monitor is mounted in
	// places without the provider — the Color Workspace and the tests), so
	// it renders nothing there instead of throwing.
	const overlay = code(OVERLAY_SRC);
	assert.ok(
		overlay.includes("useOptionalHSLEyedropper"),
		"the overlay must read the context without throwing when no provider is mounted",
	);
	assert.ok(
		!overlay.includes("useHSLEyedropper("),
		"the throwing accessor would take the whole monitor down without a provider",
	);
	const panel = code(PANEL_SRC);
	assert.ok(
		panel.includes("activate("),
		"the panel must still arm the eyedropper",
	);
});

test("the overlay samples the native frame before falling back to a DOM scan", () => {
	const overlay = code(OVERLAY_SRC);
	assert.ok(
		overlay.includes("readLatestNativeFrame") &&
			overlay.includes("sampleNativePixel"),
		"the native frame is the authoritative sample source",
	);
});
