/**
 * tests/preview-frame-mailbox.test.ts
 *
 * F-10 regression coverage for the one-frame latest-wins mailbox between
 * Tauri channel receipt and GPU upload in webgpu-preview-canvas.tsx.
 *
 * The mailbox itself is identity-agnostic; the generation fence is the
 * canvas's admission gate (`evaluateFrame`) re-run at delivery. The
 * composed tests below reproduce that exact drain pattern with the real
 * preview-context gate so generation change while pending is covered
 * against production logic, not a stub.
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	type FrameIdentity,
	PreviewContextKind,
	type PreviewStreamBinding,
	clearPreviewAuthority,
	evaluateFrame,
	noteFramePresented,
	setActiveBinding,
} from "../src/features/editor/player/preview-context";
import {
	type LatestFrameMailbox,
	createLatestFrameMailbox,
	rafFrameScheduler,
} from "../src/features/editor/player/preview-frame-mailbox";

/** Manual scheduler: deliveries queue until `flush()` runs them. */
function manualScheduler() {
	let queued: (() => void) | null = null;
	let cancelCount = 0;
	return {
		schedule: (deliver: () => void) => {
			queued = deliver;
			return () => {
				cancelCount += 1;
				if (queued === deliver) queued = null;
			};
		},
		flush: () => {
			const q = queued;
			queued = null;
			q?.();
		},
		get cancelCount() {
			return cancelCount;
		},
		get scheduled() {
			return queued !== null;
		},
	};
}

interface FakeFrame {
	sequence: number;
	w: number;
	h: number;
}

function harness<T>() {
	const sched = manualScheduler();
	const delivered: T[] = [];
	const superseded: T[] = [];
	const mailbox: LatestFrameMailbox<T> = createLatestFrameMailbox<T>({
		schedule: sched.schedule,
		onDeliver: (item) => delivered.push(item),
		onSuperseded: (item) => superseded.push(item),
	});
	return { sched, delivered, superseded, mailbox };
}

test("normal single-frame path: offer then tick delivers exactly once, in order", () => {
	const { sched, delivered, mailbox } = harness<FakeFrame>();
	mailbox.offer({ sequence: 1, w: 1920, h: 1080 });
	assert.equal(mailbox.hasPending(), true);
	assert.equal(delivered.length, 0, "nothing presents before the tick");
	sched.flush();
	assert.deepEqual(
		delivered.map((f) => f.sequence),
		[1],
	);
	assert.equal(mailbox.hasPending(), false);

	// A second frame on the next tick still delivers (no wedged state).
	mailbox.offer({ sequence: 2, w: 1920, h: 1080 });
	sched.flush();
	assert.deepEqual(
		delivered.map((f) => f.sequence),
		[1, 2],
	);
});

test("producer faster than consumer: burst coalesces to the newest frame only", () => {
	const { sched, delivered, superseded, mailbox } = harness<FakeFrame>();
	for (let seq = 1; seq <= 5; seq += 1) {
		mailbox.offer({ sequence: seq, w: 1920, h: 1080 });
	}
	assert.equal(delivered.length, 0);
	sched.flush();
	assert.deepEqual(
		delivered.map((f) => f.sequence),
		[5],
		"only the newest admitted frame is presented",
	);
	assert.deepEqual(
		superseded.map((f) => f.sequence),
		[1, 2, 3, 4],
		"every superseded frame is reported exactly once, in arrival order",
	);
});

test("pending work is bounded at one frame regardless of burst size", () => {
	const { sched, delivered, superseded, mailbox } = harness<FakeFrame>();
	for (let seq = 1; seq <= 100; seq += 1) {
		mailbox.offer({ sequence: seq, w: 640, h: 360 });
		assert.equal(mailbox.hasPending(), true);
	}
	assert.equal(superseded.length, 99, "99 superseded, 1 retained");
	sched.flush();
	assert.equal(delivered.length, 1);
	assert.equal(delivered[0].sequence, 100);
	assert.equal(mailbox.hasPending(), false);
});

test("teardown while pending: clear cancels delivery and returns the dropped frame", () => {
	const { sched, delivered, mailbox } = harness<FakeFrame>();
	mailbox.offer({ sequence: 7, w: 1920, h: 1080 });
	assert.equal(sched.scheduled, true);
	const dropped = mailbox.clear();
	assert.equal(
		dropped?.sequence,
		7,
		"caller receives the dropped frame for accounting",
	);
	assert.equal(sched.cancelCount, 1, "scheduled delivery was cancelled");
	assert.equal(mailbox.hasPending(), false);
	sched.flush();
	assert.equal(delivered.length, 0, "nothing is delivered after teardown");

	// Clearing an empty mailbox is a harmless no-op.
	assert.equal(mailbox.clear(), null);
});

test("resolution change while pending: the newest frame's dimensions win", () => {
	const { sched, delivered, mailbox } = harness<FakeFrame>();
	mailbox.offer({ sequence: 1, w: 640, h: 360 });
	mailbox.offer({ sequence: 2, w: 1920, h: 1080 });
	sched.flush();
	assert.equal(delivered.length, 1);
	assert.equal(delivered[0].w, 1920);
	assert.equal(delivered[0].h, 1080);
});

test("default scheduler without rAF delivers synchronously (test/SSR fallback)", () => {
	// Node has no requestAnimationFrame; the fallback must not defer.
	assert.equal(typeof requestAnimationFrame, "undefined");
	const delivered: number[] = [];
	const mailbox = createLatestFrameMailbox<number>({
		schedule: rafFrameScheduler,
		onDeliver: (item) => delivered.push(item),
	});
	mailbox.offer(42);
	assert.deepEqual(delivered, [42]);
	assert.equal(mailbox.hasPending(), false);
});

// --- Composed with the real admission gate (the canvas drain pattern) ---

function liveBinding(
	overrides: Partial<PreviewStreamBinding> = {},
): PreviewStreamBinding {
	return {
		version: 2,
		context_kind: PreviewContextKind.Live,
		context_id: 1,
		generation: 12,
		revision: 40,
		timebase_num: 30000,
		timebase_den: 1001,
		...overrides,
	};
}

function identity(overrides: Partial<FrameIdentity> = {}): FrameIdentity {
	return {
		kind: PreviewContextKind.Live,
		context_id: 1,
		generation: 12,
		revision: 40,
		sequence: 1,
		timestamp_us: 33_366,
		frame_index: 1,
		...overrides,
	};
}

/** Reproduces the canvas onDeliver gate: re-evaluate, then present. */
function gatedHarness() {
	const sched = manualScheduler();
	const presented: FrameIdentity[] = [];
	const rejected: FrameIdentity[] = [];
	const mailbox = createLatestFrameMailbox<FrameIdentity>({
		schedule: sched.schedule,
		onDeliver: (item) => {
			if (!evaluateFrame(item)) {
				rejected.push(item);
				return;
			}
			presented.push(item);
			noteFramePresented(item);
		},
	});
	return { sched, presented, rejected, mailbox };
}

test("generation change while pending: re-gated at delivery, stale frame never presented", () => {
	setActiveBinding(liveBinding());
	const { sched, presented, rejected, mailbox } = gatedHarness();

	// Frame arrives and is admitted at receipt (gate passes), then sits
	// pending. Authority moves to a new context before the tick.
	const pending = identity({ sequence: 1 });
	assert.equal(evaluateFrame(pending), true, "admitted at receipt");
	mailbox.offer(pending);
	setActiveBinding(liveBinding({ context_id: 2 }));

	sched.flush();
	assert.equal(
		presented.length,
		0,
		"superseded-context frame must not present",
	);
	assert.deepEqual(
		rejected.map((f) => f.sequence),
		[1],
	);
});

test("authority cleared while pending (teardown upstream): delivery presents nothing", () => {
	setActiveBinding(liveBinding());
	const { sched, presented, rejected, mailbox } = gatedHarness();
	mailbox.offer(identity({ sequence: 1 }));
	clearPreviewAuthority();
	sched.flush();
	assert.equal(presented.length, 0);
	assert.equal(rejected.length, 1);
});

test("burst under the real gate: only the newest sequence presents, ordering preserved", () => {
	setActiveBinding(liveBinding());
	const { sched, presented, mailbox } = gatedHarness();
	for (const sequence of [1, 2, 3]) {
		const id = identity({ sequence });
		// Receipt-time gate (as in onFrame): all three pass because
		// last_sequence only advances on presentation.
		assert.equal(evaluateFrame(id), true);
		mailbox.offer(id);
	}
	sched.flush();
	assert.deepEqual(
		presented.map((f) => f.sequence),
		[3],
	);
	// After presenting 3, an older sequence can never present later.
	assert.equal(evaluateFrame(identity({ sequence: 2 })), false);
	clearPreviewAuthority();
});
