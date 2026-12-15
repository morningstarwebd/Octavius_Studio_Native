/**
 * Text and caption inspector edits must cross the native dispatch boundary.
 * A direct EngineStore write makes the React mirror look edited while Rust's
 * project (and therefore the native monitor) remains stale.
 */

import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const editor = join(HERE, "../src/features/editor");

function source(path: string): string {
	// Tolerate split modules: fall back to joining the split module directory.
	try {
		return readFileSync(join(editor, path), "utf8");
	} catch {
		const dir = path.replace(/\.tsx$|\.ts$/, "");
		const children = readdirSync(join(editor, dir), { withFileTypes: true });
		return children
			.filter((d) => d.isFile() && /\.(ts|tsx)$/.test(d.name))
			.sort()
			.map((d) => readFileSync(join(editor, dir, d.name), "utf8"))
			.join("\n");
	}
}

test("text inspector and style pickers use the native dispatch facade", () => {
	for (const path of [
		"control-item/common/text.tsx",
		"control-item/common/animation-duration.tsx",
		"control-item/common/caption-colors.tsx",
		"control-item/common/flip.tsx",
		"control-item/common/playback-rate.tsx",
		"control-item/floating-controls/animation-picker.tsx",
		"control-item/common/animation-duration.tsx",
		"control-item/common/caption-colors.tsx",
		"control-item/common/flip.tsx",
		"control-item/common/playback-rate.tsx",
		"control-item/floating-controls/animation-picker.tsx",
		"control-item/floating-controls/text-preset-picker.tsx",
		"control-item/floating-controls/font-family-picker.tsx",
	]) {
		const code = source(path);
		assert.match(
			code,
			/dispatch-facade/,
			`${path} imports the dispatch facade`,
		);
		assert.doesNotMatch(
			code,
			/engineStore\.dispatch\(/,
			`${path} must not bypass Rust`,
		);
	}
});

test("caption animation applies a details patch for every grouped caption in one batch", () => {
	const code = source("control-item/floating-controls/animation-caption.tsx");
	assert.match(code, /dispatchEditorCommands\(/);
	assert.match(code, /updateDetails\(id,\s*\{\s*animations:/);
	assert.doesNotMatch(code, /engineStore\.dispatch\(/);
});

test("legacy EDIT_OBJECT event writes are routed through the facade", () => {
	const code = source("utils/events.ts");
	assert.match(code, /dispatchEditorCommand/);
	assert.match(code, /dispatchEditorCommands/);
	assert.doesNotMatch(code, /engineStore\.dispatch\(/);
});

test("grading and caption animation controls route render-affecting edits to Rust", () => {
	for (const path of [
		"panels/animation-gallery-panel.tsx",
		"panels/color-workspace/grading-bridge.ts",
		"panels/color-workspace/layer-grade-stack.tsx",
	]) {
		const code = source(path);
		assert.match(code, /dispatch-facade/, `${path} imports the native-aware facade`);
		assert.doesNotMatch(code, /engineStore\.dispatch\(/, `${path} must not bypass Rust`);
	}
	assert.doesNotMatch(
		source("panels/color-workspace.tsx"),
		/engineStore\.dispatch\(/,
		"panels/color-workspace.tsx must not bypass Rust",
	);

	const gallery = source("panels/animation-gallery-panel.tsx");
	assert.match(gallery, /dispatchEditorCommands\(/, "caption animation changes are one ordered native batch");
});

test("text creation dispatches each native mutation once and orders clip insertion", () => {
	const code = source("menu-item/texts.tsx");
	assert.match(code, /dispatchEditorCommand\(addTrack\(track\)\)/);
	assert.match(code, /dispatchEditorCommand\(insertTrackAbove\(/);
	assert.match(code, /dispatchEditorCommands\(\[addClip\(clip, track\.id\), selectClip\(clipId\)\]\)/);
	assert.doesNotMatch(code, /engineStore\.dispatch\(/, "local writes must not be repeated before facade dispatch");
});

test("media toolbar no longer mounts snapshot, volume, waveform, or keyframe-strip controls", () => {
	const code = readFileSync(join(HERE, "../src/features/editor/media-toolbar.tsx"), "utf8");
	assert.doesNotMatch(code, /label="Snapshot"/);
	assert.doesNotMatch(code, /label="Volume/);
	assert.doesNotMatch(code, /label="Waveform"/);
	assert.doesNotMatch(code, /label="Keyframes"/);
	assert.doesNotMatch(code, /VolumeSlider|timeline-waveform-toggle/);
	const areas = readFileSync(join(HERE, "../src/features/editor/layout/editor-areas.tsx"), "utf8");
	assert.doesNotMatch(areas, /VerticalTimelineMeter/);
});

test("staged curve tracks reach the native preview within a matching undo batch", () => {
	const code = readFileSync(join(HERE, "../src/features/editor/curves/use-curve-staging.ts"), "utf8");
	assert.match(code, /nativeContentRouter\.batchBegin\(\)/);
	// The staged track crosses the boundary through the shared facade, which
	// mirrors the SAME command into the native store (and therefore into the
	// open native batch) — the contract is "the staged track reaches Rust",
	// not "which function issues the IPC".
	assert.match(code, /dispatchEditorCommand\(setKeyframeTrack/);
	assert.match(code, /nativeContentRouter\.batchEnd\(\)/);
	assert.match(code, /nativeContentRouter\.batchCancel\(true\)/);
});

test("sequence canvas resizing dispatches through the native authority", () => {
	const code = readFileSync(join(HERE, "../src/features/editor/navbar.tsx"), "utf8");
	assert.match(code, /dispatchEditorCommand\(setCanvas\(/);
	assert.doesNotMatch(code, /engineStore\.dispatch\(setCanvas/);
});
