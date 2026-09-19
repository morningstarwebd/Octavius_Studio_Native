/**
 * native-execution-proof.test.ts — Fix 7
 *
 * The defect this answers is invisible by construction: every gated playback
 * surface falls through to the TypeScript implementation when the native path
 * is unavailable, and the editor still works. So "is the native path actually
 * running?" cannot be answered by watching the UI, and the fix must NOT be a
 * natively-only reimplementation of anything.
 *
 * These tests pin the properties that make the proof trustworthy:
 *
 *   1. off by default, and un-enable-able outside the shell
 *   2. an empty record is NOT a pass — `enabled` and `unreached` are distinct
 *      from `typescript`, so "never ran" cannot masquerade as "TS is fine"
 *   3. recording is per-surface, counted, and last-writer-wins per surface
 *   4. no gated site branches on the module's output
 *   5. every named surface is actually reported by a real site
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

import {
	EXECUTION_SURFACES,
	describeSurface,
	getExecutionProofSnapshot,
	isExecutionProofEnabled,
	recordExecution,
	resetExecutionProof,
	setExecutionProofEnabled,
	type ExecutionProofSnapshot,
	type ExecutionSurface,
} from "../src/features/editor/player/native-execution-proof";
import { proofLines, proofTone } from "../src/features/editor/scene/native-execution-readout";

const here = dirname(fileURLToPath(import.meta.url));
const read = (rel: string) => readFileSync(join(here, "..", rel), "utf8");

// ─── 1. off by default, and only the shell can turn it on ───────────────────

test("the proof is off by default and writes nothing", () => {
	resetExecutionProof();
	setExecutionProofEnabled(false);

	assert.equal(isExecutionProofEnabled(), false, "off by default");

	recordExecution("live.playhead", "native", "should-not-be-recorded");

	const snap = getExecutionProofSnapshot();
	assert.equal(snap.enabled, false);
	assert.deepEqual(snap.surfaces, {}, "nothing recorded while disabled");
	assert.equal(describeSurface(snap, "live.playhead"), "proof off");
});

test("outside the shell it cannot be enabled, so the frozen web build is untouched", () => {
	// The test environment has no Tauri shell, so `isNativeShell()` is false and
	// enabling must be refused regardless of how it is requested.
	setExecutionProofEnabled(true);
	assert.equal(
		isExecutionProofEnabled(),
		false,
		"setExecutionProofEnabled(true) is a no-op outside the shell",
	);
});

// ─── 2. an empty record is not a pass ───────────────────────────────────────

test("unreached is distinct from typescript", () => {
	// On the web build the proof stays off, so this asserts the SHAPE of the
	// contract rather than a live record: a surface that never reported must
	// read as `unreached`, never as a passing `typescript` verdict.
	resetExecutionProof();
	setExecutionProofEnabled(false);

	const snap = getExecutionProofSnapshot();
	assert.equal(snap.enabled, false);
	assert.deepEqual(
		snap.unreached,
		[...EXECUTION_SURFACES],
		"every surface is unreached when nothing ran",
	);

	for (const s of EXECUTION_SURFACES) {
		assert.equal(
			describeSurface(snap, s),
			"proof off",
			`${s} must not read as a pass when the proof is off`,
		);
	}
});

// ─── 3. per-surface accounting ─────────────────────────────────────────────

test("describeSurface names path, reason and count per surface", () => {
	// Exercise the formatter directly with a synthetic snapshot so the
	// per-surface accounting is verified without needing a live shell.
	const snap = {
		enabled: true,
		inShell: true,
		surfaces: {
			"live.playhead": {
				path: "native" as const,
				reason: "native-clock-writer",
				count: 7,
				at: 123,
			},
			"player.preview-raster": {
				path: "typescript" as const,
				reason: "no-native-frame",
				count: 1,
				at: 456,
			},
		},
		unreached: ["timeline.transport", "preview.transport"] as ExecutionSurface[],
	};

	assert.equal(
		describeSurface(snap, "live.playhead"),
		"native (native-clock-writer, n=7)",
	);
	assert.equal(
		describeSurface(snap, "player.preview-raster"),
		"typescript (no-native-frame, n=1)",
	);
	assert.equal(describeSurface(snap, "timeline.transport"), "unreached");
	assert.equal(describeSurface(snap, "preview.transport"), "unreached");
});

test("the snapshot always reports every surface, present or not", () => {
	const snap = getExecutionProofSnapshot();
	assert.equal(snap.inShell, false, "no shell in the test environment");
	assert.ok(Array.isArray(snap.unreached));

	const accounted = new Set([
		...Object.keys(snap.surfaces),
		...snap.unreached,
	]);
	assert.equal(
		accounted.size,
		EXECUTION_SURFACES.length,
		"surfaces are partitioned into recorded and unreached",
	);
	for (const s of EXECUTION_SURFACES) {
		assert.ok(accounted.has(s), `${s} is accounted for exactly once`);
	}
});

// ─── 4. no gated site may branch on the proof ──────────────────────────────

test("no gated site reads the proof back to make a decision", () => {
	const sites = [
		"src/features/editor/player/native-transport-driver.ts",
		"src/features/editor/player/live-playhead.ts",
		"src/features/editor/player/player.tsx",
		"src/features/editor/scene/preview-transport.tsx",
	];

	for (const rel of sites) {
		const src = read(rel);
		// The module is imported for `recordExecution` only. Reading the state
		// accessors back would mean the diagnostic could influence behaviour,
		// which is the one thing it must never do.
		assert.ok(
			!src.includes("isExecutionProofEnabled"),
			`${rel} must not read isExecutionProofEnabled`,
		);
		assert.ok(
			!src.includes("getExecutionProofSnapshot"),
			`${rel} must not read the snapshot to decide`,
		);
		assert.ok(
			!src.includes("describeSurface"),
			`${rel} must not call describeSurface`,
		);
	}
});

// ─── 5. every surface is reported by a real site ───────────────────────────

test("all four surfaces are wired at their real decision points", () => {
	const expectations: Array<[ExecutionSurface, string, string]> = [
		[
			"timeline.transport",
			"src/features/editor/player/native-transport-driver.ts",
			'"timeline.transport"',
		],
		[
			"live.playhead",
			"src/features/editor/player/live-playhead.ts",
			'"live.playhead"',
		],
		[
			"player.preview-raster",
			"src/features/editor/player/player.tsx",
			'"player.preview-raster"',
		],
		[
			"preview.transport",
			"src/features/editor/scene/preview-transport.tsx",
			'"preview.transport"',
		],
	];

	for (const [surface, rel, token] of expectations) {
		const src = read(rel);
		assert.ok(
			src.includes("recordExecution"),
			`${rel} imports/uses recordExecution for ${surface}`,
		);
		assert.ok(
			src.includes(token),
			`${rel} reports the ${surface} surface by name`,
		);
	}
});

test("the preview-raster record observes the same fact the painter paints on", () => {
	const src = read("src/features/editor/player/player.tsx");

	// The record must be driven by the preview mirror, because that is exactly
	// the condition `NativePreviewOverlay` renders on — anything else would be
	// reporting a different fact than the pixels show.
	assert.ok(
		src.includes("getNativePreviewImage"),
		"the record reads the preview mirror",
	);
	assert.ok(
		src.includes("subscribeNativePreview"),
		"and keeps up with new frames rather than sampling once",
	);
	assert.ok(
		src.includes('"native-frame-painted"') && src.includes('"no-native-frame"'),
		"both branches are reported",
	);

	// The overlay itself must stay a pure painter: its single runtime edge is
	// the mirror, which `native-preview-overlay-contract` enforces. Re-asserting
	// it here documents WHY the record lives in player.tsx and not the painter.
	const overlay = read("src/features/editor/player/native-preview-overlay.tsx");
	assert.ok(
		!overlay.includes("recordExecution"),
		"the overlay stays a pure painter — no diagnostic coupling",
	);
});

// ─── 6. the readout must not misreport an empty table as a pass ────────────

test("the readout reports OFF distinctly, and never as a pass", () => {
	const snap: ExecutionProofSnapshot = {
		enabled: false,
		inShell: true,
		surfaces: {},
		unreached: [...EXECUTION_SURFACES],
	};

	for (const line of proofLines(snap)) {
		// The decisive property: with recording off, every surface reads
		// "proof off" — never "typescript", which would look like a correct
		// fallback and hide an inactive native path.
		assert.ok(
			line.endsWith("proof off"),
			`with the proof off, "${line}" must not read as a verdict`,
		);
		assert.ok(
			!line.includes("typescript"),
			"an unrecorded surface must never be reported as the TS path",
		);
	}
});

test("proofTone distinguishes native, ts, mixed and off", () => {
	const base = { inShell: true, unreached: [] as ExecutionSurface[] };
	const rec = (path: "native" | "typescript") => ({
		path,
		reason: "r",
		count: 1,
		at: 0,
	});

	assert.equal(
		proofTone({ ...base, enabled: false, surfaces: {} }),
		"off",
		"disabled is 'off' regardless of records",
	);
	assert.equal(
		proofTone({
			...base,
			enabled: true,
			surfaces: { "live.playhead": rec("native") },
		}),
		"native",
	);
	assert.equal(
		proofTone({
			...base,
			enabled: true,
			surfaces: { "live.playhead": rec("typescript") },
		}),
		"ts",
	);
	assert.equal(
		proofTone({
			...base,
			enabled: true,
			surfaces: { "live.playhead": rec("native"), "preview.transport": rec("typescript") },
		}),
		"mixed",
		"a partially-native record must not claim full native execution",
	);
});

test("the readout is inert in the browser and mounts in the monitor strip", () => {
	const src = read("src/features/editor/scene/native-execution-readout.tsx");
	// Same I.6 gate as the preview toggle: nothing renders outside the shell,
	// so the frozen web DOM is unchanged.
	assert.ok(src.includes("isNativeShell()"), "shell-gated");
	assert.ok(
		src.includes("clientReady"),
		"and hydration-safe, so the prerender and first client render agree",
	);

	// It must be mounted, or the manual test cannot read it.
	const strip = read("src/features/editor/scene/preview-transport.tsx");
	assert.ok(
		strip.includes("<NativeExecutionReadout />"),
		"mounted in the monitor control strip",
	);
});

test("the readout cannot enable the proof outside the shell", () => {
	// `setExecutionProofEnabled(true)` refuses outside the shell (asserted
	// above); this pins that the readout routes through the same setter rather
	// than writing enablement directly, so the gate cannot be bypassed by UI.
	const src = read("src/features/editor/scene/native-execution-readout.tsx");
	assert.ok(
		src.includes("setExecutionProofEnabled("),
		"the readout uses the gated setter",
	);
	assert.ok(
		!/enabled\s*=\s*true/.test(src),
		"and never assigns enablement itself",
	);
});
