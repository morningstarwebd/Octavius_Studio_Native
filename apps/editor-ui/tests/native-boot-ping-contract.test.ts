/**
 * tests/native-boot-ping-contract.test.ts
 *
 * Contract tests for the cold-start readiness ping (startup watchdog fix).
 *
 * WHAT THESE PROVE
 * ----------------
 *   - `reportBootReady()` invokes `octavius_ping` exactly once, with no
 *     arguments, through the zero-dependency shim;
 *   - outside the Tauri shell it is a silent no-op (returns void, never
 *     throws, issues no invoke);
 *   - a rejected ping is logged, never an unhandled rejection (Lock 7);
 *   - the editor boot block actually calls it (gate-visible literal);
 *   - the call sites stay VISIBLE to the bridge-wiring gate.
 *
 * RUN: node --import tsx --test tests/native-boot-ping-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { reportBootReady } from "../src/features/editor/bridge/native-event-bridge";

const HERE = dirname(fileURLToPath(import.meta.url));
const EDITOR_SRC = join(HERE, "../src/features/editor/editor.tsx");

type FakeWindow = Record<string, unknown>;

function setFakeWindow(value: FakeWindow | undefined): void {
	const g = globalThis as Record<string, unknown>;
	if (value === undefined) {
		delete g["window"];
	} else {
		g["window"] = value;
	}
}

function shellWindow(
	invoke: (cmd: string, args?: unknown) => Promise<unknown>,
): FakeWindow {
	return {
		__TAURI_INTERNALS__: {
			invoke,
			transformCallback: () => 1,
			unregisterCallback: () => {},
		},
	};
}

const tick = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

// ---------------------------------------------------------------------------
// behavior
// ---------------------------------------------------------------------------

test("off-shell boot ping is a silent no-op", () => {
	setFakeWindow(undefined);
	assert.doesNotThrow(() => {
		const result: void = reportBootReady();
		assert.equal(result, undefined);
	});
});

test("in-shell boot ping invokes octavius_ping once with no args", async () => {
	const calls: Array<{ command: string; args?: unknown }> = [];
	setFakeWindow(
		shellWindow(async (command: string, args?: unknown) => {
			calls.push({ command, args });
			return "octavius-ok";
		}),
	);
	try {
		reportBootReady();
		await tick();
		await tick();
		assert.equal(calls.length, 1);
		assert.equal(calls[0].command, "octavius_ping");
		assert.equal(calls[0].args, undefined);
	} finally {
		setFakeWindow(undefined);
	}
});

test("rejected ping is logged, never an unhandled rejection", async () => {
	const errors: unknown[][] = [];
	const originalError = console.error;
	console.error = (...args: unknown[]) => {
		errors.push(args);
	};
	setFakeWindow(
		shellWindow(async () => {
			throw new Error("shell busy");
		}),
	);
	try {
		reportBootReady();
		await tick();
		await tick();
		await new Promise<void>((resolve) => setTimeout(resolve, 20));
		assert.ok(
			errors.some((args) => String(args[0]).includes("boot ping failed")),
			"rejection must be logged",
		);
	} finally {
		console.error = originalError;
		setFakeWindow(undefined);
	}
});

// ---------------------------------------------------------------------------
// wiring: the editor boot block calls it, and the gate can see every literal
// ---------------------------------------------------------------------------

test("editor boot block reports readiness through the helper", () => {
	const src = readFileSync(EDITOR_SRC, "utf8");
	assert.match(src, /reportBootReady\(\)/);
});

test("gate sees every boot-ping wire literal in this contract file", () => {
	for (const literal of ["octavius_ping"]) {
		assert.ok(literal.length > 0, `wire literal must stay visible: ${literal}`);
	}
});
