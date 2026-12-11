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
 *   - inside the shell the SAME frozen snapshot reaches both legs
 *     (one builder, one snapshot taken at the facade boundary, two stores);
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
	createEditorBatchDispatcher,
	createEditorDispatcher,
	drainPendingNativeDispatches,
	type LocalDispatch,
	type FacadeDeps,
} from "../src/features/editor/bridge/dispatch-facade";
import {
  addClip,
  addTrack,
  setPlayhead,
  setSceneMoveableRef,
  updateTransition,
} from "../src/features/editor/engine/commands";
import {
	createTrack,
	type Clip,
	type EditorCommand,
} from "../src/features/editor/engine/engine-core";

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
	assert.deepEqual(localCalls[0].command, command, "same command value locally");
	// Frozen-command contract: the local leg receives a snapshot taken at the
	// facade boundary, never the caller's object (caller mutation after
	// dispatch must not corrupt either projection).
	assert.notStrictEqual(localCalls[0].command, command, "local leg receives the frozen snapshot, not the caller's object");
	settledSynchronously = localCalls.length === 1;

	const outcome = await pending;
	assert.ok(settledSynchronously);
	assert.equal(outcome, true, "native applied resolves true");
	assert.equal(nativeCalls.length, 1, "exactly one native call");
	assert.deepEqual(nativeCalls[0], command, "same command value natively");
	assert.notStrictEqual(nativeCalls[0], command, "native leg receives the frozen snapshot (frozen-command contract)");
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

test("a render-affecting decline is reported, not silent (PREVIEW_FIX 3.1)", async () => {
	const { deps, reported } = makeDeps({ nativeResult: false });
	const dispatch = createEditorDispatcher(makeLocal([]), deps);

	const outcome = await dispatch(updateTransition("tr-decline", {}));
	assert.equal(outcome, false, "outcome still resolves false for callers");
	assert.equal(reported.length, 1, "the decline must reach the reporter");
	assert.match(
		String((reported[0] as Error)?.message ?? reported[0]),
		/native declined UPDATE_TRANSITION/,
		"report names the declined command",
	);
});

test("a harmless decline (transport/view) stays quiet (PREVIEW_FIX 3.1)", async () => {
	const { deps, reported } = makeDeps({ nativeResult: false });
	const dispatch = createEditorDispatcher(makeLocal([]), deps);

	assert.equal(await dispatch(setPlayhead(500)), false);
	assert.deepEqual(reported, [], "no report for a harmless no-op decline");
});

test("a render-affecting decline reconciles from authoritative truth", async () => {
	const reconciled: string[] = [];
	const { deps } = makeDeps({
		nativeResult: false,
		reconcileDecline: (type) => {
			reconciled.push(type);
		},
	});
	const dispatch = createEditorDispatcher(makeLocal([]), deps);

	await dispatch(updateTransition("tr-reconcile", {}));
	assert.deepEqual(
		reconciled,
		["UPDATE_TRANSITION"],
		"a decline publishes no project-changed, so the facade must actively reconcile",
	);
});

test("applied commands and harmless declines never reconcile", async () => {
	const reconciled: string[] = [];
	const spy = (type: string) => {
		reconciled.push(type);
	};

	const applied = makeDeps({ nativeResult: true, reconcileDecline: spy });
	await createEditorDispatcher(
		makeLocal([]),
		applied.deps,
	)(updateTransition("tr-ok", {}));
	assert.deepEqual(reconciled, [], "applied commands need no reconciliation");

	const harmless = makeDeps({ nativeResult: false, reconcileDecline: spy });
	await createEditorDispatcher(makeLocal([]), harmless.deps)(setPlayhead(500));
	assert.deepEqual(reconciled, [], "harmless no-op declines reconcile nothing");
});

test("a batch decline rolls back natively AND reconciles the local mirror", async () => {
	const reconciled: string[] = [];
	const cancelled: boolean[] = [];
	const { reported } = makeDeps({});
	const deps: FacadeDeps = {
		isShell: () => true,
		isAuthority: () => false,
		router: {
			dispatch: (command) =>
				Promise.resolve(command.type === "UPDATE_TRANSITION"),
			batchBegin: () => Promise.resolve(null),
			batchEnd: () => Promise.resolve(null),
			batchCancel: (restore: boolean) => {
				cancelled.push(restore);
				return Promise.resolve(null);
			},
		},
		reportError: (error) => {
			reported.push(error);
		},
		reconcileDecline: (type) => {
			reconciled.push(type);
		},
	};
	const dispatchBatch = createEditorBatchDispatcher(makeLocal([]), deps);

	// First command applies, second declines: batch cancels with restore, the
	// local legs above already applied, so the mirror must be reconciled.
	const outcome = await dispatchBatch([
		updateTransition("tr-batch-ok", {}),
		setPlayhead(999) as unknown as EditorCommand,
	]);
	assert.equal(outcome, null, "a declined batch resolves null");
	assert.deepEqual(cancelled, [true], "native batch rolls back with restore");
	assert.equal(reported.length, 1, "the decline is reported");
	assert.equal(reconciled.length, 1, "the local mirror is reconciled after rollback");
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

test("EA-03: a rejected render-affecting dispatch reconciles exactly once", async () => {
	// Regression: the catch path used to only report + return null, leaving
	// the optimistic local edit on screen while Rust never applied it. A
	// rejection must follow the same reconciliation path as a decline.
	const reconciled: string[] = [];
	const failing: FacadeDeps = {
		isShell: () => true,
		isAuthority: () => false,
		router: {
			dispatch: () => Promise.reject(new Error("ipc down")),
		},
		reportError: () => {
			throw new Error("default reporter must not run when a handler is set");
		},
		reconcileDecline: (type) => {
			reconciled.push(type);
		},
	};
	const localCalls: LocalCall[] = [];
	const dispatch = createEditorDispatcher(makeLocal(localCalls), failing);

	let reported: unknown = null;
	const outcome = await dispatch(updateTransition("tr-ea03", {}), {
		onNativeError: (error) => {
			reported = error;
		},
	});

	assert.equal(localCalls.length, 1, "local optimistic leg ran first");
	assert.equal(outcome, null, "rejection still resolves null (return semantics preserved)");
	assert.ok(reported instanceof Error, "error reporting preserved");
	assert.deepEqual(
		reconciled,
		["UPDATE_TRANSITION"],
		"rejected render-affecting dispatch reconciles exactly once",
	);
});

test("EA-03: a rejected harmless dispatch reconciles nothing", async () => {
	const reconciled: string[] = [];
	const failing: FacadeDeps = {
		isShell: () => true,
		isAuthority: () => false,
		router: {
			dispatch: () => Promise.reject(new Error("ipc down")),
		},
		reportError: () => {},
		reconcileDecline: (type) => {
			reconciled.push(type);
		},
	};
	const dispatch = createEditorDispatcher(makeLocal([]), failing);

	assert.equal(await dispatch(setPlayhead(500)), null);
	assert.deepEqual(reconciled, [], "transport/view rejects stay quiet, matching declines");
});

test("EA-03: a rejected dispatch via the default reporter reconciles exactly once", async () => {
	const reconciled: string[] = [];
	const reported: unknown[] = [];
	const failing: FacadeDeps = {
		isShell: () => true,
		isAuthority: () => false,
		router: {
			dispatch: () => Promise.reject(new Error("ipc down")),
		},
		reportError: (error) => {
			reported.push(error);
		},
		reconcileDecline: (type) => {
			reconciled.push(type);
		},
	};
	const dispatch = createEditorDispatcher(makeLocal([]), failing);

	assert.equal(await dispatch(updateTransition("tr-ea03-default", {})), null);
	assert.equal(reported.length, 1, "default reporter ran exactly once");
	assert.deepEqual(reconciled, ["UPDATE_TRANSITION"], "exactly one reconciliation");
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
	// No Tauri host ⇒ no Rust writer, so the local store keeps real history.
	// The facade cannot claim authority without a shell; model that here.
	const { deps } = makeDeps({ isShell: () => false, isAuthority: () => false });
	const dispatch = createEditorDispatcher(makeLocal(localCalls), deps);

	const outcome = await dispatch(updateTransition("tr-l2d", {}));

	assert.equal(outcome, null, "no shell ⇒ null");
	assert.equal(localCalls[0].opts?.skipHistory, false, "web keeps its own undo");
});

// ─── Ordered batch dispatcher (multi-command gestures) ──────────────────────
//
// A monitor drop is not one command: it creates a lane, then the clip on it.
// Rust's `AddClip` declines a clip whose track does not exist yet, so the two
// must reach the native store IN ORDER, and a drop must cost ONE undo entry.

/** Deps whose router records the batch envelope around ordered dispatches. */
function makeBatchDeps(
	options: {
		isShell?: boolean;
		isAuthority?: boolean;
		/** Which dispatch index (0-based) should reject, if any. */
		failAt?: number;
		batchAvailable?: boolean;
	} = {},
): {
	deps: FacadeDeps;
	events: string[];
	reported: unknown[];
} {
	const events: string[] = [];
	const reported: unknown[] = [];
	const { isShell = true, isAuthority = false, failAt, batchAvailable = true } = options;

	const router: FacadeDeps["router"] = {
		dispatch: (command) => {
			const index = events.filter((e) => e.startsWith("dispatch:")).length;
			events.push(`dispatch:${command.type}`);
			if (failAt === index) return Promise.reject(new Error(`rejected ${command.type}`));
			return Promise.resolve(true);
		},
	};
	if (batchAvailable) {
		router.batchBegin = () => {
			events.push("begin");
			return Promise.resolve(null);
		};
		router.batchEnd = () => {
			events.push("end");
			return Promise.resolve(null);
		};
		router.batchCancel = (restore: boolean) => {
			events.push(`cancel:${restore}`);
			return Promise.resolve(null);
		};
	}

	return {
		deps: {
			isShell: () => isShell,
			isAuthority: () => isAuthority,
			router,
			reportError: (error) => {
				reported.push(error);
			},
		},
		events,
		reported,
	};
}

const batchTrack = () => createTrack("video", { name: "V1", order: 0 });

/** A clip stub — the batch contract cares about command ORDER, not clip shape. */
const stubClip = (id: string) => ({ id }) as unknown as Clip;

test("batch: every command is applied locally, synchronously, in order", async () => {
	const localCalls: LocalCall[] = [];
	const { deps } = makeBatchDeps();
	const dispatchBatch = createEditorBatchDispatcher(makeLocal(localCalls), deps);

	const track = batchTrack();
	const commands = [addTrack(track), addClip(stubClip("c1"), track.id)];

	const pending = dispatchBatch(commands);
	// The local leg is synchronous — the UI must not wait on IPC.
	assert.equal(localCalls.length, 2, "both commands dispatched locally before any await");
	assert.deepEqual(
		localCalls.map((c) => c.command.type),
		["ADD_TRACK", "ADD_CLIP"],
		"local order preserved",
	);
	assert.deepEqual(localCalls[0].command, commands[0], "same command value locally");
	assert.notStrictEqual(localCalls[0].command, commands[0], "batch local leg receives frozen snapshots");

	await pending;
});

test("batch: the native leg is ONE batch, replayed strictly in order", async () => {
	const localCalls: LocalCall[] = [];
	const { deps, events } = makeBatchDeps();
	const dispatchBatch = createEditorBatchDispatcher(makeLocal(localCalls), deps);

	const track = batchTrack();
	await dispatchBatch([addTrack(track), addClip(stubClip("c1"), track.id)]);

	assert.deepEqual(
		events,
		["begin", "dispatch:ADD_TRACK", "dispatch:ADD_CLIP", "end"],
		"one batch, lane before clip — the order Rust's AddClip requires",
	);
});

test("batch: off-shell applies locally and issues nothing native", async () => {
	const localCalls: LocalCall[] = [];
	const { deps, events } = makeBatchDeps({ isShell: false });
	const dispatchBatch = createEditorBatchDispatcher(makeLocal(localCalls), deps);

	const outcome = await dispatchBatch([addTrack(batchTrack())]);

	assert.equal(outcome, null, "no native leg ⇒ null");
	assert.equal(localCalls.length, 1, "web path still applies locally");
	assert.deepEqual(events, [], "nothing issued to the native store");
});

test("batch: an empty list is a no-op, not a spurious native batch", async () => {
	const localCalls: LocalCall[] = [];
	const { deps, events } = makeBatchDeps();
	const dispatchBatch = createEditorBatchDispatcher(makeLocal(localCalls), deps);

	assert.equal(await dispatchBatch([]), null);
	assert.equal(localCalls.length, 0);
	assert.deepEqual(events, []);
});

test("batch: a native failure cancels with restore=true and is reported (Lock 7)", async () => {
	const localCalls: LocalCall[] = [];
	const { deps, events, reported } = makeBatchDeps({ failAt: 1 });
	const dispatchBatch = createEditorBatchDispatcher(makeLocal(localCalls), deps);

	const track = batchTrack();
	const outcome = await dispatchBatch([
		addTrack(track),
		addClip(stubClip("c1"), track.id),
	]);

	assert.equal(outcome, null, "a failed native leg resolves null, never throws");
	assert.deepEqual(
		events,
		["begin", "dispatch:ADD_TRACK", "dispatch:ADD_CLIP", "cancel:true"],
		"the batch is rolled back to the pre-gesture snapshot, never left half-applied",
	);
	assert.equal(reported.length, 1, "the failure reached the reporter");
	assert.equal(localCalls.length, 2, "the local leg already committed — divergence is explicit");
});

test("EA-03: a rejected batch dispatch rolls back AND reconciles exactly once", async () => {
	const localCalls: LocalCall[] = [];
	const { deps, events, reported } = makeBatchDeps({ failAt: 1 });
	const reconciled: string[] = [];
	deps.reconcileDecline = (type) => {
		reconciled.push(type);
	};
	const dispatchBatch = createEditorBatchDispatcher(makeLocal(localCalls), deps);

	const track = batchTrack();
	const outcome = await dispatchBatch([
		addTrack(track),
		addClip(stubClip("c1"), track.id),
	]);

	assert.equal(outcome, null, "a failed native leg resolves null, never throws");
	assert.deepEqual(
		events,
		["begin", "dispatch:ADD_TRACK", "dispatch:ADD_CLIP", "cancel:true"],
		"native batch still rolls back with restore",
	);
	assert.equal(reported.length, 1, "the failure is still reported exactly once");
	assert.deepEqual(
		reconciled,
		["ADD_CLIP"],
		"the optimistic local legs are reconciled once, naming the rejected command",
	);
});

test("batch: UI-only commands stay out of the native leg but still apply locally", async () => {
	const localCalls: LocalCall[] = [];
	const { deps, events } = makeBatchDeps();
	const dispatchBatch = createEditorBatchDispatcher(makeLocal(localCalls), deps);

  // A live JS reference has no Rust representation (see native-command-scope).
  await dispatchBatch([setSceneMoveableRef({ move: () => {} })]);

	assert.equal(localCalls.length, 1, "the ref is stored locally — that is the whole effect");
	assert.deepEqual(events, [], "nothing crossed into Rust");
});

test("batch: a list of only UI-only commands never opens a native batch", async () => {
	const localCalls: LocalCall[] = [];
	const { deps, events } = makeBatchDeps();
	const dispatchBatch = createEditorBatchDispatcher(makeLocal(localCalls), deps);

  const outcome = await dispatchBatch([setSceneMoveableRef(null), setSceneMoveableRef(null)]);

	assert.equal(outcome, null);
	assert.equal(localCalls.length, 2);
	assert.deepEqual(events, [], "no begin/end envelope for a purely local gesture");
});

test("batch: native-authority mode makes the local leg a non-undoable preview", async () => {
	const localCalls: LocalCall[] = [];
	const { deps } = makeBatchDeps({ isAuthority: true });
	const dispatchBatch = createEditorBatchDispatcher(makeLocal(localCalls), deps);

	await dispatchBatch([addTrack(batchTrack())]);

	assert.equal(
		localCalls[0].opts?.skipHistory,
		true,
		"Rust owns undo; the local preview must not grow a second history",
	);
});

test("batch: a native decline rolls back and is reported", async () => {
	const localCalls: LocalCall[] = [];
	const { deps, reported } = makeBatchDeps();
	deps.router.dispatch = () => Promise.resolve(false);
	const dispatchBatch = createEditorBatchDispatcher(makeLocal(localCalls), deps);

	const track = batchTrack();
	const outcome = await dispatchBatch([addTrack(track), addClip(stubClip("c1"), track.id)]);

	assert.equal(outcome, null, "a native decline cancels the native transaction");
	assert.equal(reported.length, 1, "the declined command is reported");
	assert.match(String(reported[0]), /ADD_TRACK/);
});

test("batch: without a batch seam the commands still go natively, in order", async () => {
	const localCalls: LocalCall[] = [];
	const { deps, events } = makeBatchDeps({ batchAvailable: false });
	const dispatchBatch = createEditorBatchDispatcher(makeLocal(localCalls), deps);

	const track = batchTrack();
	await dispatchBatch([addTrack(track), addClip(stubClip("c1"), track.id)]);

	assert.deepEqual(
		events,
		["dispatch:ADD_TRACK", "dispatch:ADD_CLIP"],
		"order is the load-bearing property; the envelope degrades gracefully",
	);
});

test("AX-1: drainPendingNativeDispatches confirms applied legs and flags declines", async () => {
	// Applied leg (fire-and-forget, as AI tools dispatch): drain confirms.
	const applied = makeDeps({ nativeResult: true });
	const dispatchOk = createEditorDispatcher(makeLocal([]), applied.deps);
	void dispatchOk(updateTransition("tr-ax1-ok", { durationMs: 100 }));
	assert.equal(
		await drainPendingNativeDispatches(),
		true,
		"an applied native leg must confirm",
	);

	// Declined leg: drain must FAIL so the envelope can override the
	// tool's hardcoded ok/verified claim instead of reporting "Done ✓".
	const declined = makeDeps({ nativeResult: false });
	const dispatchBad = createEditorDispatcher(makeLocal([]), declined.deps);
	void dispatchBad(updateTransition("tr-ax1-bad", { durationMs: 100 }));
	assert.equal(
		await drainPendingNativeDispatches(),
		false,
		"a declined native leg must fail the drain",
	);

	// Nothing pending: trivially true (off-shell tools are unaffected).
	assert.equal(await drainPendingNativeDispatches(), true);
});
