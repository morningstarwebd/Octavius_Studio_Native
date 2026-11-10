/**
 * tests/playback-tick-cost-contract.test.ts
 *
 * Phase 2 structural contracts for the playback-time work that was removed.
 *
 * These are SOURCE-level assertions on purpose. The changes below are
 * performance changes: they are invisible to functional tests (the pixels and
 * the store values are identical), and the failure mode of every one of them is
 * a silent regression — a re-introduced per-tick React subscription, a selector
 * that rebuilds per call, an unmemoized discovery walk. A functional suite will
 * stay green through all of them, so the invariants are pinned here where a
 * re-introduction fails loudly.
 *
 * WHAT EACH CONTRACT BUYS
 *   - the playhead head writes `left` imperatively and holds NO React
 *     subscription: the per-tick commit it used to cause is the thing being
 *     removed, and `left` in a style object is how the imperative write gets
 *     silently undone;
 *   - keyframe discovery is memoized on (clip, keyframe version): an
 *     unmemoized call returns a fresh array, which also invalidates the two
 *     memos downstream of it;
 *   - the store's playhead-cascade comment no longer claims a rate that the
 *     native clock does not use, because the next engineer will size work
 *     against whatever that comment says.
 *
 * RUN: node --import tsx --test tests/playback-tick-cost-contract.test.ts
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const ROOT = join(process.cwd(), "src", "features", "editor");

function read(...parts: string[]): string {
	return readFileSync(join(ROOT, ...parts), "utf8");
}

/** Source with comment lines removed, for "is this actually used?" checks. */
function readCode(...parts: string[]): string {
	return read(...parts)
		.split("\n")
		.filter((line) => !line.trimStart().startsWith("//") && !line.trimStart().startsWith("*"))
		.join("\n");
}

const playhead = read("timeline", "playhead.tsx");
const playheadCode = readCode("timeline", "playhead.tsx");
const keyframePanel = read("panels", "keyframe-panel.tsx");
const engineCore = read("engine", "engine-core.ts");
const livePlayhead = read("player", "live-playhead.ts");
const selectors = [
	readFileSync(join(ROOT, "engine", "selectors", "index.ts"), "utf8"),
	readFileSync(join(ROOT, "engine", "selectors", "part_01.ts"), "utf8"),
	readFileSync(join(ROOT, "engine", "selectors", "part_02.ts"), "utf8"),
].join("\n");

test("the playhead head holds no React playhead subscription", () => {
	// Match real use (an import or a call), not a mention in a comment — the
	// comment explaining why the hook is absent has to name it.
	assert.equal(
		/useEnginePlayhead/.test(playheadCode),
		false,
		"playhead.tsx must not use useEnginePlayhead: its only per-tick output " +
			"is a `left` value, applied imperatively instead",
	);
	assert.equal(
		/skipPlayhead:\s*false/.test(playhead),
		true,
		"the direct store subscription must stay playhead-aware, or the head stops moving",
	);
});

test("the playhead head writes `left` itself and React never declares it", () => {
	assert.equal(
		/el\.style\.left/.test(playhead),
		true,
		"the store writer must apply `left` imperatively",
	);
	// A `left:` key in either style object would make React re-assert a stale
	// value on the next unrelated render and win the tug-of-war.
	assert.equal(
		/left:\s*`\$\{/.test(playhead),
		false,
		"`left` must not be a React style value: React and the imperative writer " +
			"would fight, and the per-tick render this change removes would return",
	);
});

test("the imperative playhead writer is named, so it appears in attribution", () => {
	assert.equal(
		/name:\s*"Playhead\.position"/.test(playhead),
		true,
		"a named subscription is what makes this listener's cost visible in the " +
			"perf probe; an anonymous one is unattributable",
	);
});

test("a drag hands `left` back to the store instead of both writing it", () => {
	// Threshold crossing takes ownership; release gives it back. Without both,
	// either the head fights the pointer or the head snaps back mid-drag.
	assert.equal(
		/reactOwnsLeftRef\.current = true/.test(playhead),
		true,
		"crossing the drag threshold must claim `left` for React",
	);
	assert.equal(
		/reactOwnsLeftRef\.current = false/.test(playhead),
		true,
		"the release must hand `left` back to the store writer",
	);
});

test("keyframe discovery is memoized on the clip and the keyframe version", () => {
	assert.equal(
		/useMemo\(\s*\(\)\s*=>\s*\(activeClipId\s*\?\s*getAnimatedPropertiesForClip/.test(
			keyframePanel,
		),
		true,
		"getAnimatedPropertiesForClip must be inside a useMemo: an unmemoized " +
			"call returns a new array per render, which also invalidates `grouped` " +
			"and `animatedPaths` on every playhead tick",
	);
	assert.equal(
		/\[activeClipId,\s*keyframesVersion\]/.test(keyframePanel),
		true,
		"the memo must key on the keyframe-data version, or a keyframe edit " +
			"would stop updating the lanes",
	);
	assert.equal(
		/getKeyframesVersion\(\)/.test(keyframePanel),
		true,
		"the panel must read the version it depends on",
	);
});

test("the playhead store cascade uses the shared 100 ms store budget", () => {
	// The store mirror of the native playhead is throttled by the shared
	// STORE_INTERVAL_MS budget in live-playhead.ts; comments claiming a
	// 10 Hz or ~30 Hz store cadence send the next engineer chasing the wrong
	// rate. The throttle must be the 100 ms budget, and the retired
	// NATIVE_CLOCK_STORE_INTERVAL_MS const must not come back.
	assert.equal(
		/STORE_INTERVAL_MS\s*=\s*100\b/.test(livePlayhead),
		true,
		"the shared store-throttle budget is 100 ms",
	);
	assert.equal(
		/NATIVE_CLOCK_STORE_INTERVAL_MS/.test(livePlayhead),
		false,
		"the retired NATIVE_CLOCK_STORE_INTERVAL_MS const must not come back",
	);
	assert.equal(
		/~10Hz|~30Hz|NATIVE_CLOCK_STORE_INTERVAL_MS/.test(engineCore),
		false,
		"engine-core must not claim a 10 Hz or ~30 Hz playhead cascade",
	);
	assert.equal(
		/at ~10Hz\. The store write/.test(livePlayhead),
		false,
		"live-playhead must not claim a ~10 Hz store write",
	);
});

test("the per-call selectors are memoized on the clips map identity", () => {
	assert.equal(
		/let allClipsSource: Record<string, Clip> \| null = null/.test(selectors),
		true,
		"selectAllClips must memoize on the clips map identity, or every store " +
			"notification rebuilds a sorted array for the ~100 subscribers that " +
			"never read it",
	);
	assert.equal(
		/let clipAtPlayheadIndexClips: Record<string, Clip> \| null = null/.test(selectors),
		true,
		"selectClipAtPlayhead must key its answer on the clips identity",
	);
	assert.equal(
		/const clipAtPlayheadIndex = clipAtPlayheadIndex\(clips\)/.test(selectors) ||
			/clipAtPlayheadIndex\(clips\)/.test(selectors),
		true,
		"the playhead lookup must use the prebuilt sorted index",
	);
});

test("no second whole-state playhead hook can reappear", () => {
	const engineHooks = read("engine", "engine-hooks.ts");
	const engineProvider = read("engine", "engine-provider.tsx");
	const barrel = read("engine", "index.ts");
	// `useEngineState()` subscribes to the ENTIRE project, so a playhead hook
	// built on it re-runs on every notification. The barrel exports the filtered
	// hook from engine-provider; a second definition is only reachable by deep
	// import, which makes it a silent performance trap.
	assert.equal(
		/export function useEnginePlayhead/.test(readCode("engine", "engine-hooks.ts")),
		false,
		"engine-hooks must not define a whole-state useEnginePlayhead; " +
			"engine-provider owns the single playhead hook",
	);
	assert.equal(
		/export function useEnginePlayhead/.test(readCode("engine", "engine-provider.tsx")),
		true,
		"engine-provider must own the playhead hook",
	);
	assert.equal(
		/useEngineSelector\(selectPlayheadTime,\s*\{\s*skipPlayhead:\s*false\s*\}\)/.test(
			engineProvider,
		),
		true,
		"the owning hook must stay playhead-aware (a default-true skip would " +
			"silently freeze every timecode)",
	);
	// The barrel's React-hooks block re-exports from engine-provider, which is
	// the whole point: a deep import must not be the only way to get the cheap
	// hook, and there must be no second definition to reach for.
	assert.equal(
		/useEnginePlayhead,/.test(barrel),
		true,
		"the barrel must still re-export the playhead hook",
	);
	assert.equal(
		/export function useEnginePlayhead/.test(barrel),
		false,
		"the barrel must re-export, not redefine",
	);
});
