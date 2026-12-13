/**
 * tests/transport-entrypoint-parity-contract.test.ts
 *
 * Every playback entry point must drive BOTH native legs.
 *
 * THE DEFECT THIS PINS
 * --------------------
 * A user gesture (Play, Pause, seek, step a frame) has exactly one meaning, but
 * it is wired at several entry points: the timeline header's buttons, the
 * keyboard handler, the preview transport's own controls, and the timeline
 * playhead drag (a scrub is a seek like any other). Each of those must
 * drive BOTH the native clock (`driveNativeTransport`) and the native audio sink
 * (`driveNativeAudio`). Neither implies the other: `installNativeAudioDriver`
 * merely arms a flag, and nothing subscribes to the transport.
 *
 * Four real divergences were found and fixed here:
 *   - the header's Play/Pause/step-forward drove only the CLOCK, so pressing
 *     Play there ran native video with silent audio (Space worked);
 *   - the header's step-BACK drove neither leg, so it moved only the web player;
 *   - the preview transport's Play button drove only the SINK, so it started
 *     native audio while the native clock never engaged — the mirror image.
 *   - the timeline playhead drag drove NEITHER leg, so scrubbing left
 *     `timeline.transport` unreached, the native clock kept stale truth, and
 *     with Native Preview ON the monitor froze on the pre-drag frame.
 * Two step-frame paths also stepped the clock without re-seeking the sink, so
 * audio drifted one frame per step.
 *
 * HOW THIS IS PROVEN
 * ------------------
 * The handlers are React callbacks on components that cannot be mounted in this
 * repo's test environment (node --test, no jsdom) and they read `engineStore`
 * directly. So the invariant is about the SHAPE of the call sites, which is
 * exactly what a source scan can prove and what nothing else does.
 *
 * Two layers:
 *   1. a COUNT-PARITY invariant per file — the number of `driveNativeTransport`
 *      calls must equal the number of `driveNativeAudio` calls, except in files
 *      listed as deliberately one-legged. This is structural: adding a new
 *      transport call without its audio twin fails immediately, with no list to
 *      maintain.
 *   2. per-handler assertions naming the entry points, so a failure says WHICH
 *      control is broken rather than only that a count is off.
 *
 * RUN: node --import tsx --test tests/transport-entrypoint-parity-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "..", "src");
/**
 * Read a path relative to the PACKAGE ROOT (`src/...`), which is the one
 * convention every list below uses — the walker emits `src/`-prefixed paths so
 * that the same string works for `read()` and for `join(SRC, …)`. Mixing the two
 * conventions silently disables an exclusion (the file simply never matches).
 */
const read = (rel: string) => readFileSync(join(HERE, "..", rel), "utf8");

/** The driver modules themselves define the functions — they are not call sites. */
const DRIVER_MODULES = [
	"src/features/editor/player/native-transport-driver.ts",
	"src/features/editor/player/native-audio-driver.ts",
];

/**
 * Files allowed to drive ONE leg only, with the reason. Keep this list short and
 * justified — it is the only way to opt out of the parity invariant.
 */
const ONE_LEGGED_BY_DESIGN: Array<{ file: string; why: string }> = [
	{
		file: "src/features/editor/ai/tools/sequence-tools.ts",
		why:
			"playback `rate` has no audio counterpart: non-1x native audio needs " +
			"time-stretching (WSOLA), which is a PARKED scope (plan V2 E2).",
	},
];

function sourceFiles(): string[] {
	const out: string[] = [];
	const walk = (dir: string): void => {
		for (const entry of readdirSync(dir, { withFileTypes: true })) {
			const full = join(dir, entry.name);
			if (entry.isDirectory()) {
				walk(full);
				continue;
			}
			if (!/\.tsx?$/.test(entry.name)) continue;
			const rel = `src/${relative(SRC, full).replace(/\\/g, "/")}`;
			if (DRIVER_MODULES.includes(rel)) continue;
			out.push(rel);
		}
	};
	walk(SRC);
	return out;
}

const count = (src: string, needle: string) => src.split(needle).length - 1;

/**
 * Transport calls the audio sink cannot express.
 *
 * `NativeAudioIntent` is `play | pause | seek | stop` — there is no `loop`
 * variant, because the native clock owns looping (see the `loop` tool in
 * `control-tools.ts`). So a `driveNativeTransport({ type: "loop" ... })` has no
 * twin to call, and counting it as an unpaired leg reports a defect that does
 * not exist.
 *
 * Excluding them here rather than exempting a whole file keeps the invariant
 * meaningful: `control-tools.ts` still has to pair every one of its play, pause,
 * and seek calls. The companion test below fails if `NativeAudioIntent` ever
 * grows a `loop` variant, so this exclusion cannot quietly become a blanket
 * bypass for the file it applies to.
 */
const TRANSPORT_ONLY_INTENT_CALL =
	/driveNativeTransport\(\s*\{[^{}]*type:\s*"loop"[^{}]*\}\s*\)/g;

const countTransportLegs = (src: string) =>
	count(src.replace(TRANSPORT_ONLY_INTENT_CALL, ""), "driveNativeTransport(");

test("the audio sink still cannot express loop, which is what the exclusion rests on", () => {
	const driver = readFileSync(
		join(SRC, "features", "editor", "player", "native-audio-driver.ts"),
		"utf8",
	);
	const start = driver.indexOf("export type NativeAudioIntent");
	assert.ok(start > 0, "NativeAudioIntent moved; update the loop exclusion");
	const block = driver.slice(start, driver.indexOf(";", start));
	assert.ok(
		!block.includes('"loop"'),
		"NativeAudioIntent now has a loop variant — drive audio for loop calls and " +
			"delete TRANSPORT_ONLY_INTENT_CALL instead of excluding them",
	);
});

/**
 * Extract the body of the construct starting at `marker`, using brace matching
 * from the first `{` after the marker. Returns `null` when the marker is absent,
 * so a renamed handler fails loudly instead of passing vacuously.
 */
export function blockAfter(src: string, marker: string): string | null {
	const start = src.indexOf(marker);
	if (start === -1) return null;

	const open = src.indexOf("{", start + marker.length);
	if (open === -1) return null;

	let depth = 0;
	for (let i = open; i < src.length; i++) {
		const ch = src[i];
		if (ch === "{") depth++;
		else if (ch === "}") {
			depth--;
			if (depth === 0) return src.slice(open, i + 1);
		}
	}
	return null;
}

/**
 * Extract the body of an arrow function whose marker ENDS at `=>`.
 *
 * `blockAfter` searches for the first `{` after the marker, so on a function
 * whose first statement passes an object literal (`driveNativeTransport({
 * type: "seek" })`) it latches onto that literal and reports a false failure
 * for a handler that actually drives the leg. Anchoring the search at the
 * arrow's own `=>` and skipping whitespace fixes that without weakening the
 * brace matching.
 */
export /**
 * Like `arrowBody`, but the marker is the DECLARATION HEAD only
 * (`const fn = (`), not the whole signature: the body is found at the first
 * `=> {` after it. Signature changes (a new `origin` parameter, a renamed
 * type) must not silently blink this gate — a gate that reports "renamed?"
 * for a one-word signature edit is a gate people learn to ignore.
 */
function arrowBodyAfterSignature(src: string, marker: string): string | null {
	const start = src.indexOf(marker);
	if (start === -1) return null;
	const rest = src.slice(start + marker.length);
	const arrow = rest.search(/=>\s*\{/);
	if (arrow === -1) return null;
	const open = start + marker.length + arrow + rest.slice(arrow).indexOf("{");
	let depth = 0;
	for (let i = open; i < src.length; i++) {
		const ch = src[i];
		if (ch === "{") depth++;
		else if (ch === "}") {
			depth--;
			if (depth === 0) return src.slice(open, i + 1);
		}
	}
	return null;
}

function arrowBody(src: string, marker: string): string | null {
	const start = src.indexOf(marker);
	if (start === -1) return null;
	const after = start + marker.length;
	const rest = src.slice(after);
	const trimmed = rest.replace(/^\s*/, "");
	if (!trimmed.startsWith("{")) return null;
	const open = after + (rest.length - trimmed.length);
	let depth = 0;
	for (let i = open; i < src.length; i++) {
		const ch = src[i];
		if (ch === "{") depth++;
		else if (ch === "}") {
			depth--;
			if (depth === 0) return src.slice(open, i + 1);
		}
	}
	return null;
}

/**
 * Extract a `case "X":` arm. A case label has NO braces, so `blockAfter` would
 * latch onto the first object-literal argument and stop there, reporting a
 * false failure for a handler that is actually complete. A case arm ends at the
 * next case label, so bound it that way instead.
 */
export function caseBody(src: string, marker: string): string | null {
	const start = src.indexOf(marker);
	if (start === -1) return null;

	const rest = src.slice(start + marker.length);
	const nextCase = rest.search(/\n\s*(?:case\s+"|default\s*:)/);
	return nextCase === -1 ? rest : rest.slice(0, nextCase);
}

/** A named entry point that must drive both native legs. */
interface EntryPoint {
	file: string;
	marker: string;
	kind: "block" | "case" | "arrow" | "arrowSignature";
	label: string;
}

const BOTH_LEGS: EntryPoint[] = [
	// ── Timeline header buttons ──────────────────────────────────────────────
	{
		file: "src/features/editor/timeline/header.tsx",
		marker: "const handlePlay = ()",
		kind: "block",
		label: "timeline header Play",
	},
	{
		file: "src/features/editor/timeline/header.tsx",
		marker: "const handlePause = ()",
		kind: "block",
		label: "timeline header Pause",
	},
	{
		file: "src/features/editor/timeline/header.tsx",
		marker: "const handleFrameBack = ()",
		kind: "block",
		label: "timeline header step-back",
	},
	{
		file: "src/features/editor/timeline/header.tsx",
		marker: "const handleFrameForward = ()",
		kind: "block",
		label: "timeline header step-forward",
	},
	// ── Preview transport controls ───────────────────────────────────────────
	{
		file: "src/features/editor/scene/preview-transport.tsx",
		marker: "const stepFrame = useCallback(",
		kind: "block",
		label: "preview transport step",
	},
	// ── Timeline playhead drag (P3: scrub is a seek) ──────────────────────────
	// NOTE: the marker must NOT include the arrow body's opening brace —
	// blockAfter latches onto the first `{` after the marker, which would be
	// the `{ type: "seek" }` object literal rather than the handler body.
	{
		file: "src/features/editor/timeline/playhead.tsx",
		marker: "const throttledSeek = useRafThrottle((newTimeMs: number) =>",
		kind: "block",
		label: "timeline playhead drag",
	},
	{
		file: "src/features/editor/timeline/ruler.tsx",
		// Anchor on the function that actually performs the seek. The
		// rAF-throttled wrapper only forwards into it, so anchoring there
		// would assert nothing about the native legs. `arrowSignature`: the
		// body opens with an object-literal argument (plain brace matching
		// would latch onto it), and the signature itself carries `origin`,
		// so the marker stops at the declaration head.
		marker: "const performRulerSeek = (",
		kind: "arrowSignature",
		label: "timeline ruler scrub",
	},
	// ── Keyboard transport ───────────────────────────────────────────────────
	{
		file: "src/features/editor/hooks/use-timeline-events.ts",
		marker: 'case "SEEK":',
		kind: "case",
		label: "keyboard seek",
	},
	{
		file: "src/features/editor/hooks/use-timeline-events.ts",
		marker: 'case "PLAY":',
		kind: "case",
		label: "keyboard play",
	},
	{
		file: "src/features/editor/hooks/use-timeline-events.ts",
		marker: 'case "PAUSE":',
		kind: "case",
		label: "keyboard pause",
	},
	{
		file: "src/features/editor/hooks/use-timeline-events.ts",
		marker: 'case "TOGGLE_PLAY":',
		kind: "case",
		label: "keyboard toggle",
	},
	{
		file: "src/features/editor/hooks/use-timeline-events.ts",
		marker: 'case "SEEK_BY_FRAMES":',
		kind: "case",
		label: "keyboard step-frames",
	},
];

// ── Layer 1: structural count parity ────────────────────────────────────────

test("no file drives one native leg more often than the other", () => {
	const exempt = new Set(ONE_LEGGED_BY_DESIGN.map((e) => e.file));
	const offenders: string[] = [];

	for (const rel of sourceFiles()) {
		const src = read(rel)
			.replace(/\/\*[\s\S]*?\*\//g, "")
			.replace(/\/\/.*$/gm, "");
		const transport = countTransportLegs(src);
		const audio = count(src, "driveNativeAudio(");
		if (transport === 0 && audio === 0) continue;
		if (exempt.has(rel)) continue;
		if (transport !== audio) {
			offenders.push(
				`${rel}: ${transport} driveNativeTransport vs ${audio} driveNativeAudio`,
			);
		}
	}

	assert.deepEqual(
		offenders,
		[],
		"every transport call needs its audio twin (and vice versa); a new entry " +
			"point that forgets a leg fails here — add it to BOTH_LEGS if it is a " +
			"named control, or to ONE_LEGGED_BY_DESIGN with a reason",
	);
});

test("the one-legged exemption list stays justified", () => {
	// A stale exemption would silently disable the invariant for a whole file.
	for (const { file, why } of ONE_LEGGED_BY_DESIGN) {
		assert.ok(why.trim().length > 20, `${file} exemption needs a real reason`);
		const src = read(file);
		assert.ok(
			count(src, "driveNativeTransport(") > 0,
			`${file} is exempted but drives no transport leg — drop the exemption`,
		);
		assert.equal(
			count(src, "driveNativeAudio("),
			0,
			`${file} is exempted as one-legged but DOES drive audio — drop the exemption`,
		);
	}
});

// ── Layer 2: named entry points ─────────────────────────────────────────────

test("every named transport entry point drives the clock AND the sink", () => {
	for (const { file, marker, kind, label } of BOTH_LEGS) {
		const src = read(file);
		const body =
			kind === "case"
				? caseBody(src, marker)
				: kind === "arrow"
					? arrowBody(src, marker)
					: kind === "arrowSignature"
						? arrowBodyAfterSignature(src, marker)
						: blockAfter(src, marker);
		assert.ok(body, `${label} (${file}) — marker "${marker}" not found; renamed?`);

		assert.ok(
			body.includes("driveNativeTransport("),
			`${label} must drive the native clock (driveNativeTransport)`,
		);
		assert.ok(
			body.includes("driveNativeAudio("),
			`${label} must drive the native sink (driveNativeAudio) — otherwise one ` +
				`native leg runs while the other stays behind`,
		);
	}
});

test("the preview transport's play/pause control drives the clock too", () => {
	// Inline JSX handler, so it is not a `const … = ()` block. This control drove
	// only the SINK: pressing Play here started native audio while the native
	// clock never engaged — the mirror image of the header bug. Anchor on the
	// clock call (the leg that was missing) so a regression reports the real
	// cause instead of "anchor not found".
	const src = read("src/features/editor/scene/preview-transport.tsx");
	// Phase 1 (Issue #1): the toggle now branches on effectivePlaying
	// (isPlaying || pending) so a press inside the preroll window cancels
	// the pending start on BOTH legs instead of re-issuing Play.
	const marker =
		'driveNativeTransport({ type: "toggle", currentlyPlaying: effectivePlaying })';
	const at = src.indexOf(marker);
	assert.ok(
		at !== -1,
		"the preview transport's play/pause control must drive the native clock " +
			"(driveNativeTransport) — it used to drive only the sink",
	);

	// Look back to the start of the enclosing onClick handler, then brace-match
	// its body. Slicing "up to the marker" would be wrong here: the clock call
	// comes BEFORE the sink call, so the sink would fall outside the slice.
	const handlerStart = src.lastIndexOf("onClick={() => {", at);
	assert.ok(handlerStart !== -1, "could not locate the enclosing onClick handler");
	const handler = blockAfter(src.slice(handlerStart), "onClick={() =>");
	assert.ok(handler, "could not extract the onClick handler body");

	assert.ok(
		handler.includes("driveNativeTransport("),
		"the preview transport's play/pause control must drive the native clock",
	);
	assert.ok(
		handler.includes("driveNativeAudio("),
		"the preview transport's play/pause control must drive the sink as well",
	);
	assert.ok(
		handler.includes("isPlaying || playPending"),
		"both legs must branch on the pending latch, not store isPlaying alone",
	);
});

// ── Self-checks: the extractors are pure functions, so prove they can fail ───

test("blockAfter returns null for an absent marker (no vacuous pass)", () => {
	assert.equal(blockAfter("const a = () => { b(); };", "const zzz = ()"), null);
});

test("blockAfter stops at the handler's own closing brace", () => {
	const src = [
		"const handlePlay = () => {",
		"  driveNativeTransport({ type: 'play' });",
		"};",
		"const handlePause = () => {",
		"  driveNativeAudio({ type: 'pause' });",
		"};",
	].join("\n");

	const play = blockAfter(src, "const handlePlay = ()");
	assert.ok(play);
	assert.ok(play.includes("driveNativeTransport"));
	assert.ok(
		!play.includes("driveNativeAudio"),
		"the matcher must not bleed into the NEXT handler — otherwise a missing " +
			"leg in one handler is masked by its neighbour's",
	);
});

test("caseBody bounds a case arm at the next label, not at an object literal", () => {
	const src = [
		'switch (event.type) {',
		'  case "PLAY":',
		'    driveNativeTransport({ type: "play" });',
		'    driveNativeAudio({ type: "play" });',
		'    break;',
		'  case "PAUSE":',
		'    driveNativeTransport({ type: "pause" });',
		'    break;',
		'}',
	].join("\n");

	const play = caseBody(src, 'case "PLAY":');
	assert.ok(play);
	assert.ok(play.includes("driveNativeAudio"), "the audio leg must be inside the arm");
	assert.ok(
		!play.includes('case "PAUSE"'),
		"the arm must end at the next case label",
	);
});
