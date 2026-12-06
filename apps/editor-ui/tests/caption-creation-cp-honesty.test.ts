/**
 * caption-creation-cp-honesty.test.ts — CP-1…CP-5 regression contracts.
 *
 * CP-1: every live generation path builds captions through the
 *       layer-preserving `buildCaptionClips` (no flatten + regroup).
 * CP-2: success is gated on the awaited native dispatch result and on a
 *       non-empty generation; the `Math.min(...[])` empty-span hazard is gone.
 * CP-4: placement goes through the parent clip's trim/speed mapping.
 * CP-5: Recordly captions are reported unsupported (no overlay renderer),
 *       and the layout paging is half-open with a real timing aggregate.
 *
 * RUN: node --import tsx --test tests/caption-creation-cp-honesty.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
	buildActiveCaptionLayout,
	getVisibleCaptionPageIndex,
} from "../src/features/editor/recordly/caption-layout";
import { DEFAULT_AUTO_CAPTION_SETTINGS } from "../src/features/editor/recordly/defaults";
import { RECORDLY_CAPTION_OVERLAY_RENDERED } from "../src/features/editor/recordly/caption-to-clip";

const read = (rel: string) => readFileSync(rel, "utf8");
const transcribe = read("src/features/editor/ai/utils/transcribe.ts");
const autoCaption = read("src/features/editor/hooks/use-auto-caption.ts");
const header = read("src/features/editor/timeline/header.tsx");
const legacyUtils = read("src/features/editor/utils/captions.ts");
const legacyPanel = read("src/features/editor/menu-item/captions.tsx");
const captionSection = read("src/features/editor/recordly/ui/caption-section.tsx");

test("CP-1: live callers use the layer-preserving builder, never the flattening path", () => {
	for (const [name, src] of [
		["transcribe.ts", transcribe],
		["use-auto-caption.ts", autoCaption],
		["timeline/header.tsx", header],
	] as const) {
		assert.match(src, /buildCaptionClips\(/, `${name} must build via buildCaptionClips`);
		assert.ok(
			!src.includes("from \"@/features/editor/utils/captions\"")
				&& !src.includes("from \"../utils/captions\""),
			`${name} must not import the flattening generateCaptions path`,
		);
	}
	// The auto-caption hook honours its wordsPerLine option (was hardcoded 1).
	assert.ok(!autoCaption.includes("linesPerCaption: 1"), "hook must not hardcode linesPerCaption: 1");
	assert.match(autoCaption, /wordsPerLine,\s*\n\s*timelineOffsetMs/);
});

test("CP-2: dispatch results gate success in the shell; empty generation fails", () => {
	for (const [name, src] of [
		["transcribe.ts", transcribe],
		["use-auto-caption.ts", autoCaption],
	] as const) {
		assert.match(src, /await dispatchEditorCommands\(/, `${name} must await the batch dispatch`);
		assert.match(src, /applied !== true && isNativeShell\(\)/, `${name} must gate success on native acceptance`);
		assert.ok(!src.includes("void dispatchEditorCommands"), `${name} must not fire-and-forget dispatch`);
	}
	// Empty-span hazard: generation emptiness is checked before any
	// Math.min/Math.max over caption windows.
	const emptyIdx = transcribe.indexOf("captions.length === 0");
	const minIdx = transcribe.indexOf("Math.min(...captions");
	assert.ok(emptyIdx > -1 && minIdx > emptyIdx, "transcribe must reject empty captions before computing the span");
	assert.match(transcribe, /ok: false, error: CAPTION_COPY\.noSpeech/);
	assert.match(autoCaption, /captions\.length === 0\) throw/);
});

test("CP-4: placement maps through parent trim/speed on every live path", () => {
	for (const [name, src] of [
		["transcribe.ts", transcribe],
		["use-auto-caption.ts", autoCaption],
		["timeline/header.tsx", header],
	] as const) {
		assert.match(src, /captionPlacementFromClip\(/, `${name} must derive placement from the parent clip`);
		assert.match(src, /sourceMapping: placement\??\.sourceMapping/, `${name} must pass the source mapping to the builder`);
	}
	assert.match(legacyUtils, /mapSourceMsToTimelineMs\(/, "legacy path must map via the shared placement helper");
	assert.ok(!legacyUtils.includes("options.displayFrom + captionLine.start"), "legacy path must not use offset-only placement");
	assert.match(legacyPanel, /speedFactorFromDetails\(/, "legacy panel must pass parent speed");
});

test("CP-5: Recordly captions are honestly unsupported, not silently invisible", () => {
	assert.equal(RECORDLY_CAPTION_OVERLAY_RENDERED, false);
	assert.match(captionSection, /aren.t rendered in preview or export yet/);
	assert.match(captionSection, /role="status"/);
});

test("CP-5: caption paging is half-open (boundary belongs to the next page)", () => {
	const pages = [
		{ lines: [], startMs: 0, endMs: 1000 },
		{ lines: [], startMs: 1000, endMs: 2000 },
	];
	assert.equal(getVisibleCaptionPageIndex(pages, 999), 0);
	assert.equal(getVisibleCaptionPageIndex(pages, 1000), 1, "boundary instant belongs to the next page");
	assert.equal(getVisibleCaptionPageIndex(pages, 2000), 1, "last page end stays inclusive");
	assert.equal(getVisibleCaptionPageIndex(pages, 2001), -1);
});

test("CP-5: untimed cues report hasWordTimings=false (proportional branch is live)", () => {
	const layout = buildActiveCaptionLayout({
		cues: [{ id: "cue-1", startMs: 0, endMs: 4000, text: "hello there world" }],
		timeMs: 1000,
		settings: { ...DEFAULT_AUTO_CAPTION_SETTINGS, maxRows: 2 },
		maxWidthPx: 400,
		measureText: (text) => text.length * 10,
	});
	assert.ok(layout, "layout must resolve inside the cue");
	assert.equal(layout.hasWordTimings, false);
});
