/**
 * tests/native-preview-toggle-contract.test.ts
 *
 * Contract tests for GATE 1.4's user-facing control — the switch that makes
 * `PreviewConfig.enabled` reachable, and therefore the only thing that ever
 * makes the native render loop stream.
 *
 * WHY THE DECISION IS TESTED INSTEAD OF THE BUTTON
 * -----------------------------------------------
 * The control is gated on `clientReady` (see the module's HYDRATION note), and
 * `renderToStaticMarkup` does not run effects — so a DOM-free test can never
 * observe the painted button. Rather than assert nothing, the two rules that
 * can actually be wrong are extracted into `applyNativePreviewToggle` and tested
 * directly:
 *   1. the control mirrors **what the shell stored**, not what was asked for;
 *   2. a rejected command leaves the control exactly where it was (I.3).
 * The remaining claims are structural, and the *painted* behaviour is the manual
 * parity protocol's job (GATE 2).
 *
 * RUN: node --import tsx --test tests/native-preview-toggle-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";

import NativePreviewToggle, {
	NATIVE_PREVIEW_TOGGLE_ATTR,
	applyNativePreviewToggle,
} from "../src/features/editor/scene/native-preview-toggle";
import {
	clearNativePreviewImage,
	getNativePreviewImage,
	getVisibleNativePreviewImage,
	installNativePreview,
	isNativePreviewGateOpen,
	publishNativePreviewImage,
	setNativePreviewGate,
	uninstallNativePreview,
} from "../src/features/editor/player/native-preview";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "../src/features/editor");
const TOGGLE_SRC = join(SRC, "scene/native-preview-toggle.tsx");
const STRIP_SRC = join(SRC, "scene/preview-transport.tsx");
const DRIVER_SRC = join(SRC, "player/native-preview-driver.ts");

/** Source with comments removed, so prose cannot satisfy or break a guard. */
function code(path: string): string {
	return readFileSync(path, "utf8")
		.replace(/\/\*[\s\S]*?\*\//g, " ")
		.replace(/(^|[^:])\/\/.*$/gm, "$1 ");
}

function resetWindow(): void {
	delete (globalThis as unknown as { window?: unknown }).window;
}

// ---------------------------------------------------------------------------
// (f) inert outside the native shell
// ---------------------------------------------------------------------------

test("renders nothing when there is no shell", () => {
	resetWindow();
	assert.equal(
		renderToStaticMarkup(React.createElement(NativePreviewToggle)),
		"",
		"the frozen web DOM must be unchanged — the control does not exist there",
	);
});

test("the first render is empty even inside a shell (hydration safety)", () => {
	resetWindow();
	(globalThis as unknown as { window: unknown }).window = {
		__TAURI_INTERNALS__: {
			invoke: () => Promise.resolve(),
			transformCallback: () => 1,
			unregisterCallback: () => {},
		},
	};
	// The editor is prerendered, so the server HTML has no control. If the first
	// client render disagreed, React would report a hydration mismatch — which is
	// exactly why availability is read after mount, not during render.
	assert.equal(
		renderToStaticMarkup(React.createElement(NativePreviewToggle)),
		"",
		"server and first client render must agree",
	);
	resetWindow();
});

test("toggling outside the shell is a no-op that reports no failure", async () => {
	resetWindow();
	// Uses the PRODUCTION default (`setNativePreviewEnabled`), so this pins the
	// real wiring: with no shell the driver resolves `null`, and the control must
	// stay off without raising an error the user would see as a red dot.
	const outcome = await applyNativePreviewToggle(false);
	assert.deepEqual(outcome, { enabled: false, failed: false });
});

// ---------------------------------------------------------------------------
// The decision rules
// ---------------------------------------------------------------------------

test("sends the negation of the current state", async () => {
	const seen: boolean[] = [];
	const apply = async (enabled: boolean) => {
		seen.push(enabled);
		return { enabled };
	};

	await applyNativePreviewToggle(false, apply);
	await applyNativePreviewToggle(true, apply);
	assert.deepEqual(seen, [true, false]);
});

test("turns on when the shell confirms", async () => {
	const outcome = await applyNativePreviewToggle(false, async () => ({
		enabled: true,
	}));
	assert.deepEqual(outcome, { enabled: true, failed: false });
});

test("mirrors what the shell stored, not what was asked for", async () => {
	// A shell that resolves with the opposite of the request must win — otherwise
	// the control would claim a loop is streaming when it is not.
	const outcome = await applyNativePreviewToggle(false, async () => ({
		enabled: false,
	}));
	assert.equal(outcome.enabled, false);
	assert.equal(outcome.failed, false, "a refusal is not a failure");
});

test("a null answer means off", async () => {
	// `null` is the driver's "no shell" signal. It must not light the control up.
	const outcome = await applyNativePreviewToggle(true, async () => null);
	assert.deepEqual(outcome, { enabled: false, failed: false });
});

test("a rejected command keeps the previous state and reports the failure", async () => {
	const outcome = await applyNativePreviewToggle(true, async () => {
		throw new Error("ipc exploded");
	});
	assert.equal(outcome.enabled, true, "must not optimistically flip");
	assert.equal(outcome.failed, true, "the failure must be visible, not swallowed");
});

test("a rejected command on the way up does not leave the control on", async () => {
	const outcome = await applyNativePreviewToggle(false, async () => {
		throw new Error("ipc exploded");
	});
	assert.deepEqual(outcome, { enabled: false, failed: true });
});

// ---------------------------------------------------------------------------
// Enabling must paint immediately (added 2026-09-18 with the on-demand path)
//
// The stream only runs while PLAYING. So a toggle that merely flips the flag
// leaves the monitor blank until the user presses play — which reads as a broken
// switch. Enabling therefore also asks for one frame.
// ---------------------------------------------------------------------------

test("turning it on immediately asks for a frame", async () => {
	let refreshed = 0;
	const outcome = await applyNativePreviewToggle(
		false,
		async () => ({ enabled: true }),
		() => {
			refreshed += 1;
		},
	);
	assert.equal(outcome.enabled, true);
	assert.equal(
		refreshed,
		1,
		"the stream is silent while paused — the switch must paint something",
	);
});

test("turning it on while playing does not compete with the stream", async () => {
	let refreshed = 0;
	const outcome = await applyNativePreviewToggle(
		false,
		async () => ({ enabled: true }),
		() => {
			refreshed += 1;
		},
		() => {},
		() => {},
		() => true,
	);
	assert.equal(outcome.enabled, true);
	assert.equal(refreshed, 0);
});

test("turning it off does not ask for a frame", async () => {
	let refreshed = 0;
	await applyNativePreviewToggle(
		true,
		async () => ({ enabled: false }),
		() => {
			refreshed += 1;
		},
	);
	assert.equal(refreshed, 0);
});

test("a refused enable does not ask for a frame", async () => {
	// The shell answered `enabled: false`, so no loop is running — there is
	// nothing to paint and no reason to render.
	let refreshed = 0;
	await applyNativePreviewToggle(
		false,
		async () => ({ enabled: false }),
		() => {
			refreshed += 1;
		},
	);
	assert.equal(refreshed, 0);
});

test("a failed enable does not ask for a frame", async () => {
	let refreshed = 0;
	const outcome = await applyNativePreviewToggle(
		false,
		async () => {
			throw new Error("ipc exploded");
		},
		() => {
			refreshed += 1;
		},
	);
	assert.equal(refreshed, 0);
	assert.equal(outcome.failed, true);
});

// ---------------------------------------------------------------------------
// P1 — the disable path clears the lifecycle (no stuck frame after OFF)
// ---------------------------------------------------------------------------

function resetMirror(): void {
	uninstallNativePreview();
	setNativePreviewGate(false);
}

test("turning it on opens the gate and paints", async () => {
	resetMirror();
	let gated: boolean[] = [];
	let refreshed = 0;
	const outcome = await applyNativePreviewToggle(
		false,
		async () => ({ enabled: true }),
		() => {
			refreshed += 1;
		},
		(open: boolean) => {
			gated.push(open);
		},
		() => {},
	);
	assert.equal(outcome.enabled, true);
	assert.deepEqual(gated, [true], "enabling must open the paint gate");
	assert.equal(refreshed, 1);
	resetMirror();
});

test("turning it off closes the gate and clears the pixels", async () => {
	resetMirror();
	// Precondition: a painted frame, as after a real Native-ON session.
	installNativePreview();
	setNativePreviewGate(true);
	publishNativePreviewImage({ width: 640, height: 360, png_base64: "AAAA" });
	assert.notEqual(getVisibleNativePreviewImage(), null, "precondition: painting");

	let gated: boolean[] = [];
	let clears = 0;
	let refreshed = 0;
	const outcome = await applyNativePreviewToggle(
		true,
		async () => ({ enabled: false }),
		() => {
			refreshed += 1;
		},
		(open: boolean) => {
			gated.push(open);
		},
		() => {
			clears += 1;
		},
	);
	assert.deepEqual(outcome, { enabled: false, failed: false });
	assert.deepEqual(gated, [false], "disabling must close the paint gate");
	assert.equal(clears, 1, "disabling must drop the cached pixels");
	assert.equal(refreshed, 0, "disabling still asks for no frame");
	resetMirror();
});

test("the production disable path leaves no visible pixels (default fns)", async () => {
	resetMirror();
	installNativePreview();
	setNativePreviewGate(true);
	publishNativePreviewImage({ width: 640, height: 360, png_base64: "AAAA" });
	assert.notEqual(getVisibleNativePreviewImage(), null, "precondition: painting");

	// Production defaults: the real gate + the real clear.
	const outcome = await applyNativePreviewToggle(true, async () => ({
		enabled: false,
	}));
	assert.deepEqual(outcome, { enabled: false, failed: false });
	assert.equal(isNativePreviewGateOpen(), false);
	assert.equal(getNativePreviewImage(), null, "cached pixels must be gone");
	assert.equal(getVisibleNativePreviewImage(), null, "overlay must have nothing to paint");
	resetMirror();
});

test("a refusal also closes the gate (never paint on a non-running loop)", async () => {
	resetMirror();
	let gated: boolean[] = [];
	await applyNativePreviewToggle(
		false,
		async () => ({ enabled: false }),
		() => {},
		(open: boolean) => {
			gated.push(open);
		},
		() => {},
	);
	assert.deepEqual(gated, [false]);
	resetMirror();
});

test("a failed toggle touches neither gate nor pixels", async () => {
	resetMirror();
	installNativePreview();
	setNativePreviewGate(true);
	publishNativePreviewImage({ width: 640, height: 360, png_base64: "AAAA" });

	let gated: boolean[] = [];
	let clears = 0;
	const outcome = await applyNativePreviewToggle(
		true,
		async () => {
			throw new Error("ipc exploded");
		},
		() => {},
		(open: boolean) => {
			gated.push(open);
		},
		() => {
			clears += 1;
		},
	);
	assert.deepEqual(outcome, { enabled: true, failed: true });
	assert.deepEqual(gated, [], "a failure must not move the gate");
	assert.equal(clears, 0, "a failure must not drop pixels");
	assert.notEqual(
		getVisibleNativePreviewImage(),
		null,
		"the previous state — including its pixels — survives a failure",
	);
	resetMirror();
});

// ---------------------------------------------------------------------------
// Structural guards
// ---------------------------------------------------------------------------

test("the toggle writes native preview state and nothing else", () => {
	const source = code(TOGGLE_SRC);
	for (const forbidden of [
		"engine-core",
		"engine-provider",
		"engine/commands",
		"live-playhead",
		"setInterval",
		"requestAnimationFrame",
	]) {
		assert.ok(
			!source.includes(forbidden),
			`the toggle must not reference "${forbidden}"`,
		);
	}
});

test("the toggle is the only caller of setNativePreviewEnabled", () => {
	const callers: string[] = [];
	const walk = (dir: string) => {
		for (const entry of readdirSync(dir)) {
			const full = join(dir, entry);
			if (statSync(full).isDirectory()) {
				walk(full);
				continue;
			}
			if (!/\.(ts|tsx)$/.test(entry)) continue;
			if (full === DRIVER_SRC) continue; // the definition site
			if (code(full).includes("setNativePreviewEnabled")) {
				callers.push(full.slice(SRC.length + 1).replace(/\\/g, "/"));
			}
		}
	};
	walk(SRC);
	assert.deepEqual(
		callers,
		["scene/native-preview-toggle.tsx"],
		"one writer keeps the control's local state from drifting (I.1)",
	);
});

test("the monitor strip renders the toggle in its VIEW zone", () => {
	const source = readFileSync(STRIP_SRC, "utf8");
	assert.ok(
		source.includes("<NativePreviewToggle />"),
		"preview-transport.tsx must render the control",
	);
	assert.ok(
		source.includes('from "./native-preview-toggle"'),
		"and import it",
	);
});

test("the control is marked with the documented attribute", () => {
	assert.ok(
		code(TOGGLE_SRC).includes(NATIVE_PREVIEW_TOGGLE_ATTR),
		"the attribute constant must actually be applied",
	);
});
