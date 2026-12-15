/**
 * tests/timeline-playback-follow.test.ts
 *
 * TLPB-001 — Timeline playback follow contract (Phase 3, authorized slice
 * isolated from TXT-042–048):
 *  1. No repositioning on the first playback tick; follow engages only on a
 *     genuine threshold crossing by a previously visible playhead.
 *  2. Manual navigation (wheel/scrollbar/hand-pan — all surface as
 *     non-programmatic scrollLeft changes) suspends follow. Resume only on
 *     pause/reset, or when playback progression itself takes the playhead
 *     completely outside the viewport. A user scroll that moves the
 *     playhead off-screen must NOT immediately reactivate follow.
 *  3. Zoom resolves exclusively through selectZoom (rendering path).
 *  4. Once engaged, 75% -> 25% paging is retained.
 *
 * The controller under test is the production follow controller the React
 * hook wires to the store. Web and native clocks both funnel playhead
 * updates into the store (player/live-playhead.ts dispatchStoreThrottled),
 * so both are exercised here as store SET_PLAYHEAD sequences: web ticks at
 * the 100 ms store budget, native anchor-continuous values at the same
 * budget.
 *
 * RUN: node --import tsx --test tests/timeline-playback-follow.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
	EngineStoreClass,
	createEmptyProject,
} from "../src/features/editor/engine/engine-core";
import { setPlayhead, setPlaying, setZoom } from "../src/features/editor/engine/commands";
import { selectZoom } from "../src/features/editor/engine/selectors";
import { zoomToPixelsPerMs } from "../src/features/editor/engine/time-scale";
import { createFollowController } from "../src/features/editor/timeline/timeline-follow";

const HERE = dirname(fileURLToPath(import.meta.url));
const W = 1200; // viewport px

interface FakeEl {
	scrollLeft: number;
	clientWidth: number;
}

/** Wire the controller to a store exactly as timeline-scroll-sync-hook does. */
function wireFollow(store: EngineStoreClass, el: FakeEl) {
	const controller = createFollowController();
	let lastEvalAt: number | null = null;
	const trace: Array<{ playheadMs: number; scrollLeft: number; zoom: number }> = [];
	const unsub = store.subscribe((state) => {
		const now = performance.now();
		const elapsedMs = lastEvalAt === null ? 0 : now - lastEvalAt;
		lastEvalAt = now;
		const ppm = zoomToPixelsPerMs(selectZoom(state));
		const target = controller.evaluate({
			playing: state.ui?.isPlaying ?? false,
			playheadPx: (state.ui?.playheadTime ?? 0) * ppm,
			pixelsPerMs: ppm,
			playbackRate: state.ui?.playbackRate ?? 1,
			elapsedMs,
			viewport: el,
		});
		if (target !== null) {
			el.scrollLeft = target;
			controller.noteProgrammaticWrite(el.scrollLeft);
		}
		trace.push({ playheadMs: state.ui?.playheadTime ?? 0, scrollLeft: el.scrollLeft, zoom: selectZoom(state) });
	});
	return {
		controller,
		trace,
		unsub,
		/** Simulate a user scroll landing on the element (wheel/scrollbar/hand). */
		userScrollTo(px: number) {
			el.scrollLeft = px;
			controller.handleScrollEvent(el.scrollLeft);
		},
	};
}

/** Feed playhead progression at the shared 100 ms store budget. */
async function play(store: EngineStoreClass, fromMs: number, toMs: number, stepMs = 100) {
	for (let t = fromMs; t <= toMs; t += stepMs) {
		store.dispatch(setPlayhead(t), { skipHistory: true });
		await Promise.resolve();
	}
}

test("TLPB-001/1: no scroll write on Play when playhead already past 75%", async () => {
	const store = new EngineStoreClass(createEmptyProject());
	const el: FakeEl = { scrollLeft: 0, clientWidth: W };
	const { trace, unsub } = wireFollow(store, el);
	store.dispatch(setPlayhead(100_000), { skipHistory: true }); // playhead at 1000px (zoom 0.1 -> 10px/s... 0.01px/ms)
	store.dispatch(setPlaying(true));
	await play(store, 100_000, 101_000);
	unsub();
	assert.ok(trace.every((t) => t.scrollLeft === 0), `scroll must stay 0 on the first ticks after Play, got ${JSON.stringify(trace.map((t) => t.scrollLeft))}`);
});

test("TLPB-001/1: no scroll write on pause", async () => {
	const store = new EngineStoreClass(createEmptyProject());
	const el: FakeEl = { scrollLeft: 0, clientWidth: W };
	const { unsub } = wireFollow(store, el);
	store.dispatch(setPlayhead(0), { skipHistory: true });
	store.dispatch(setPlaying(true));
	await play(store, 0, 5_000);
	const before = el.scrollLeft;
	store.dispatch(setPlaying(false));
	await play(store, 5_100, 6_000);
	unsub();
	assert.equal(el.scrollLeft, before, "pause must not move the viewport");
});

test("TLPB-001/4: paging engages on genuine progression crossing (web ticks)", async () => {
	const store = new EngineStoreClass(createEmptyProject());
	const el: FakeEl = { scrollLeft: 0, clientWidth: W };
	const { trace, unsub } = wireFollow(store, el);
	store.dispatch(setPlayhead(0), { skipHistory: true });
	store.dispatch(setPlaying(true));
	// zoom 0.1 -> ppm 0.01; trigger at 900px = 90_000ms. Cross it by progression.
	await play(store, 0, 95_000);
	unsub();
	const paged = trace.filter((t) => t.scrollLeft > 0);
	assert.ok(paged.length > 0, "follow must page after a genuine crossing");
	const first = paged[0];
	// Playhead must land at 25% of the viewport after paging.
	assert.ok(Math.abs(first.playheadMs * 0.01 - first.scrollLeft - W * 0.25) < 50, `playhead should sit near 25% after paging, trace=${JSON.stringify(first)}`);
});

test("TLPB-001/4: paging engages on native-clock store writes (anchor-continuous)", async () => {
	const store = new EngineStoreClass(createEmptyProject());
	const el: FakeEl = { scrollLeft: 0, clientWidth: W };
	const { trace, unsub } = wireFollow(store, el);
	store.dispatch(setPlayhead(80_000), { skipHistory: true });
	store.dispatch(setPlaying(true));
	// Native anchor derives continuous ms; store writes carry non-round values.
	for (let t = 80_000; t <= 95_000; t += 137) {
		store.dispatch(setPlayhead(t), { skipHistory: true });
		await new Promise((r) => setTimeout(r, 2));
	}
	unsub();
	assert.ok(trace.some((t) => t.scrollLeft > 0), "native-clock progression must page on crossing");
});

test("TLPB-001/1: seek while playing writes no scroll", async () => {
	const store = new EngineStoreClass(createEmptyProject());
	const el: FakeEl = { scrollLeft: 0, clientWidth: W };
	const { unsub } = wireFollow(store, el);
	store.dispatch(setPlayhead(0), { skipHistory: true });
	store.dispatch(setPlaying(true));
	await play(store, 0, 10_000);
	const before = el.scrollLeft;
	store.dispatch(setPlayhead(250_000), { skipHistory: true }); // seek far right
	await new Promise((r) => setTimeout(r, 5));
	unsub();
	assert.equal(el.scrollLeft, before, "a seek is not playback progression and must not scroll");
});

test("TLPB-001/2: manual scroll suspends follow; user-scroll-off-screen does not reactivate", async () => {
	const store = new EngineStoreClass(createEmptyProject());
	const el: FakeEl = { scrollLeft: 0, clientWidth: W };
	const { userScrollTo, unsub } = wireFollow(store, el);
	store.dispatch(setPlayhead(50_000), { skipHistory: true }); // 500px, visible
	store.dispatch(setPlaying(true));
	await play(store, 50_000, 52_000);
	userScrollTo(2000); // user scrolls right: playhead now off-screen LEFT via scroll only
	const afterScroll = el.scrollLeft;
	await play(store, 52_100, 60_000); // progression continues; playhead itself barely moves in px
	unsub();
	assert.equal(el.scrollLeft, afterScroll, "follow must stay suspended after manual navigation");
	assert.equal(afterScroll, 2000);
});

test("TLPB-001/2: progression completely out of viewport resumes follow after suspension", async () => {
	const store = new EngineStoreClass(createEmptyProject());
	const el: FakeEl = { scrollLeft: 0, clientWidth: W };
	const { userScrollTo, unsub } = wireFollow(store, el);
	store.dispatch(setPlayhead(80_000), { skipHistory: true }); // 800px visible
	store.dispatch(setPlaying(true));
	await play(store, 80_000, 82_000);
	userScrollTo(100); // suspend; playhead visible again in new viewport [100,1300]
	assert.equal(el.scrollLeft, 100);
	// Progression carries playhead past the right edge (1300px = 130_000ms).
	await play(store, 82_100, 135_000);
	unsub();
	assert.ok(el.scrollLeft > 100, `follow must resume once progression exits the viewport, scrollLeft=${el.scrollLeft}`);
});

test("TLPB-001/2: pause resets suspension", async () => {
	const store = new EngineStoreClass(createEmptyProject());
	const el: FakeEl = { scrollLeft: 0, clientWidth: W };
	const { userScrollTo, unsub } = wireFollow(store, el);
	store.dispatch(setPlayhead(50_000), { skipHistory: true });
	store.dispatch(setPlaying(true));
	await play(store, 50_000, 52_000);
	userScrollTo(2000); // suspended
	store.dispatch(setPlaying(false)); // pause = reset
	store.dispatch(setPlayhead(0), { skipHistory: true });
	el.scrollLeft = 0;
	store.dispatch(setPlaying(true));
	await play(store, 0, 95_000);
	unsub();
	assert.ok(el.scrollLeft > 0, "after pause/reset, a fresh genuine crossing must page again");
});

test("TLPB-001/3: unset-zoom legacy project resolves zoom via selectZoom only", () => {
	const legacy = createEmptyProject();
	// Simulate a hydrated legacy project whose ui.zoom is absent.
	(legacy.ui as unknown as Record<string, unknown>).zoom = undefined;
	const zoom = selectZoom(legacy);
	assert.equal(zoom, 1 / 300, "selectZoom is the single zoom authority");
	// The follow path must use the same value the renderer uses.
	const hook = readFileSync(join(HERE, "../src/features/editor/timeline/timeline-scroll-sync-hook.ts"), "utf8");
	assert.match(hook, /selectZoom\(state\)/, "hook must resolve zoom through selectZoom");
	assert.doesNotMatch(hook, /zoom \?\? 0\.1|z > 0 \? z : 0\.1/, "hook must not keep a private zoom fallback");
});

test("TLPB-001 contract: hook wires controller + manual-scroll detection, no direct 75% paging left", () => {
	const hook = readFileSync(join(HERE, "../src/features/editor/timeline/timeline-scroll-sync-hook.ts"), "utf8");
	assert.match(hook, /createFollowController\(\)/, "hook must use the follow controller");
	assert.match(hook, /handleScrollEvent/, "hook must route scroll events into suspension detection");
	assert.doesNotMatch(hook, /visibleWidth \* 0\.75/, "legacy inline paging predicate must be gone");
});

test("TLPB-001/3: zoom change during playback does not suspend or falsely page", async () => {
	const store = new EngineStoreClass(createEmptyProject());
	const el: FakeEl = { scrollLeft: 0, clientWidth: W };
	const { controller, unsub } = wireFollow(store, el);
	store.dispatch(setPlayhead(40_000), { skipHistory: true });
	store.dispatch(setPlaying(true));
	await play(store, 40_000, 42_000);
	// Zoom-anchor write path: programmatic write must not be read as manual nav.
	el.scrollLeft = 500;
	controller.noteProgrammaticWrite(el.scrollLeft);
	controller.handleScrollEvent(el.scrollLeft);
	store.dispatch(setZoom(0.2));
	await play(store, 42_100, 44_000);
	unsub();
	assert.equal(el.scrollLeft, 500, "programmatic (zoom-anchor) writes must not suspend or repage");
});
