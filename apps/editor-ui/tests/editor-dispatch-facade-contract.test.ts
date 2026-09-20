/**
 * tests/editor-dispatch-facade-contract.test.ts
 *
 * Contract tests for the ONE dispatch boundary
 * (src/features/editor/bridge/dispatch-facade.ts, plan V2 Lock 1).
 *
 * WHAT THESE PROVE
 * ----------------
 *   - the UI builds ONE frozen command and the facade — not each factory —
 *     owns the platform branch;
 *   - the local TS dispatch ALWAYS runs first and synchronously, so a broken
 *     shell can never break the web editor;
 *   - outside the shell nothing native is issued (web product untouched);
 *   - inside the shell the SAME object identity reaches the native router
 *     (D1: one builder, one object, two stores);
 *   - a native-leg failure is reported (via handler or reporter) and resolves
 *     null — never thrown into the UI, never silent (Lock 7);
 *   - a native `false` (reducer declined) propagates as `false`, distinct from
 *     `null` (no shell / failed).
 *
 * RUN: node --import tsx --test tests/editor-dispatch-facade-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createEditorDispatcher,
	type LocalDispatch,
	type FacadeDeps,
} from "../src/features/editor/bridge/dispatch-facade";
import { updateTransition } from "../src/features/editor/engine/commands";
import type { EditorCommand } from "../src/features/editor/engine/engine-core";

/** Recorded local dispatches. */
interface LocalCall {
	command: EditorCommand;
	opts: { skipHistory?: boolean } | undefined;
}

function makeLocal(calls: LocalCall[]): LocalDispatch {
	return (command, opts) => {
		calls.push({ command, opts });
	};
}

function makeDeps(
	overrides: Partial<FacadeDeps> & { nativeResult?: boolean | null } = {},
): { deps: FacadeDeps; nativeCalls: EditorCommand[]; reported: unknown[] } {
	const nativeCalls: EditorCommand[] = [];
	const reported: unknown[] = [];
	const result = overrides.nativeResult ?? true;
	const deps: FacadeDeps = {
		isShell: () => true,
		// Default to migration mode; the Lock 2 tests override this explicitly.
		isAuthority: () => false,
		router: {
			dispatch: (command) => {
				nativeCalls.push(command);
				if (result === null) return Promise.resolve(null);
				return Promise.resolve(result);
			},
		},
		reportError: (error) => {
			reported.push(error);
		},
		...overrides,
	};
	return { deps, nativeCalls, reported };
}

test("local dispatch runs first and synchronously, native follows in shell", async () => {
	const localCalls: LocalCall[] = [];
	const { deps, nativeCalls } = makeDeps();
	const dispatch = createEditorDispatcher(makeLocal(localCalls), deps);

	const command = updateTransition("tr-1", { durationMs: 900 });
	let settledSynchronously = false;
	const pending = dispatch(command);
	// The local leg is synchronous: it must already have run before any await.
	assert.equal(localCalls.length, 1, "local dispatch ran synchronously");
	assert.equal(localCalls[0].command, command, "same object identity locally");
	settledSynchronously = localCalls.length === 1;

	const outcome = await pending;
	assert.ok(settledSynchronously);
	assert.equal(outcome, true, "native applied resolves true");
	assert.equal(nativeCalls.length, 1, "exactly one native call");
	assert.equal(nativeCalls[0], command, "same object identity natively (D1)");
});

test("outside the shell only the local dispatch runs", async () => {
	const localCalls: LocalCall[] = [];
	const { deps, nativeCalls } = makeDeps({ isShell: () => false });
	const dispatch = createEditorDispatcher(makeLocal(localCalls), deps);

	const outcome = await dispatch(updateTransition("tr-2", { durationMs: 500 }));

	assert.equal(localCalls.length, 1, "web path still dispatches locally");
	assert.equal(nativeCalls.length, 0, "no native call outside the shell");
	assert.equal(outcome, null, "outcome null = web-only dispatch");
});

test("skipHistory flows to the local dispatch untouched", async () => {
	const localCalls: LocalCall[] = [];
	const { deps } = makeDeps({ isShell: () => false });
	const dispatch = createEditorDispatcher(makeLocal(localCalls), deps);

	await dispatch(updateTransition("tr-3", {}), { skipHistory: true });

	assert.deepEqual(
		localCalls[0].opts,
		{ skipHistory: true },
		"facade must not swallow dispatch options",
	);
});

test("native false (declined) is distinct from null", async () => {
	const { deps } = makeDeps({ nativeResult: false });
	const dispatch = createEditorDispatcher(makeLocal([]), deps);

	assert.equal(
		await dispatch(updateTransition("missing", {})),
		false,
		"declined-by-reducer resolves false, not null",
	);
});

test("native failure resolves null and reaches the per-call handler", async () => {
	const failing: FacadeDeps = {
		isShell: () => true,
		isAuthority: () => false,
		router: {
			dispatch: () => Promise.reject(new Error("ipc down")),
		},
		reportError: () => {
			throw new Error("default reporter must not run when a handler is set");
		},
	};
	const localCalls: LocalCall[] = [];
	const dispatch = createEditorDispatcher(makeLocal(localCalls), failing);

	let reported: unknown = null;
	const outcome = await dispatch(updateTransition("tr-9", {}), {
		onNativeError: (error) => {
			reported = error;
		},
	});

	assert.equal(localCalls.length, 1, "local already applied before the failure");
	assert.equal(outcome, null, "failure resolves null, never throws");
	assert.ok(reported instanceof Error, "per-call handler received the failure");
});

test("native failure without a handler reaches the default reporter", async () => {
	const failing: FacadeDeps = {
		isShell: () => true,
		isAuthority: () => false,
		router: {
			dispatch: () => Promise.reject(new Error("ipc down")),
		},
		reportError: (error) => {
			reported.push(error);
		},
	};
	const reported: unknown[] = [];
	const dispatch = createEditorDispatcher(makeLocal([]), failing);

	assert.equal(await dispatch(updateTransition("tr-10", {})), null);
	assert.equal(reported.length, 1, "default reporter ran exactly once (never silent)");
});

test("the facade adds no new invoke literal (gate stays sighted)", async () => {
	// The wiring gate scans for invoke("<command>") literals. Lock 1 forbids a
	// second literal: all native traffic reuses the content router's literal.
	const { readFileSync } = await import("node:fs");
	const { dirname, join } = await import("node:path");
	const { fileURLToPath } = await import("node:url");
	const raw = readFileSync(
		join(
			dirname(fileURLToPath(import.meta.url)),
			"../src/features/editor/bridge/dispatch-facade.ts",
		),
		"utf8",
	);
	// Doc comments name the command for humans; the gate cares about code.
	const src = raw
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/\/\/.*$/gm, "");
	assert.ok(
		!/invoke\s*\(\s*["']octavius_/.test(src),
		"facade must not invoke Tauri commands directly — it routes via the content router",
	);
	assert.ok(
		src.includes("native-content-driver"),
		"facade must reuse the content router (single literal site)",
	);
});

// ── Lock 2 — Rust is the sole writer under native authority ─────────────────

test("mirror mode: the local leg contributes real history (co-writer)", async () => {
	// Migration mode is the pre-existing behaviour and must not change: the
	// local reducer result is a committed edit, so the TS stacks grow.
	const localCalls: LocalCall[] = [];
	const { deps } = makeDeps({ isAuthority: () => false });
	const dispatch = createEditorDispatcher(makeLocal(localCalls), deps);

	await dispatch(updateTransition("tr-l2a", {}));

	assert.equal(localCalls.length, 1);
	assert.equal(
		localCalls[0].opts?.skipHistory,
		false,
		"mirror mode must NOT force skipHistory — the TS store is still a writer",
	);
});

test("native-authority mode: the local leg is a non-undoable preview (Lock 2)", async () => {
	// Final state: Rust owns undo/redo, so the local projection must not grow
	// the TS history in parallel. The local dispatch still runs (UI stays
	// responsive) — it is simply marked non-undoable.
	const localCalls: LocalCall[] = [];
	const { deps, nativeCalls } = makeDeps({ isAuthority: () => true });
	const dispatch = createEditorDispatcher(makeLocal(localCalls), deps);

	await dispatch(updateTransition("tr-l2b", {}));

	assert.equal(localCalls.length, 1, "local leg still runs for immediate paint");
	assert.equal(
		localCalls[0].opts?.skipHistory,
		true,
		"under native authority the local leg must skip history (Rust owns undo)",
	);
	assert.equal(nativeCalls.length, 1, "the native leg is the writer of record");
});

test("native-authority mode: an explicit skipHistory:false is overridden to preview", async () => {
	// A caller passing `skipHistory: false` explicitly is not a request for a
	// second undo authority — under native authority the force wins, because
	// Lock 2 admits exactly one writer. This keeps the invariant total rather
	// than dependent on every call site's option.
	const localCalls: LocalCall[] = [];
	const { deps } = makeDeps({ isAuthority: () => true });
	const dispatch = createEditorDispatcher(makeLocal(localCalls), deps);

	await dispatch(updateTransition("tr-l2c", {}), { skipHistory: false });

	assert.equal(localCalls[0].opts?.skipHistory, true);
});

test("native-authority mode: outside the shell the web build keeps real history", async () => {
	// The web build must never lose its undo stack: it has no Rust writer, so
	// the authority mode is irrelevant there and the local leg stays committed.
	const localCalls: LocalCall[] = [];
	// isShell false ⇒ getAuthorityMode() returns "mirror" in production. The
	// facade cannot force authority without a shell, so model that here.
	const { deps } = makeDeps({ isShell: () => false, isAuthority: () => false });
	const dispatch = createEditorDispatcher(makeLocal(localCalls), deps);

	const outcome = await dispatch(updateTransition("tr-l2d", {}));

	assert.equal(outcome, null, "no shell ⇒ null");
	assert.equal(localCalls[0].opts?.skipHistory, false, "web keeps its own undo");
});
