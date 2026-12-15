/**
 * TXT-005 — animation preview words + resolved style.
 *
 * Gallery cards must preview the selected clip's actual words styled by
 * the player's resolver, not hardcoded placeholder text in system-ui.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	resolveAnimPreviewWords,
	buildAnimPreviewTextStyle,
	animPreviewFontSizePx,
	ANIM_PREVIEW_MAX_WORDS,
} from "../src/features/editor/panels/utils/animation-preview-style";

test("preview words: actual clip words win, trimmed and capped", () => {
	assert.deepEqual(resolveAnimPreviewWords(["  Hello ", "brave", "", "world"]), [
		"Hello",
		"brave",
		"world",
	]);
	const many = Array.from({ length: 20 }, (_, i) => `w${i}`);
	const capped = resolveAnimPreviewWords(many);
	assert.equal(capped.length, ANIM_PREVIEW_MAX_WORDS);
	assert.equal(capped[0], "w0");
});

test("preview words: placeholder only when the clip has no words", () => {
	assert.deepEqual(resolveAnimPreviewWords([]), ["Your", "text", "here"]);
	assert.deepEqual(resolveAnimPreviewWords(undefined), ["Your", "text", "here"]);
	assert.deepEqual(resolveAnimPreviewWords([" ", ""]), ["Your", "text", "here"]);
});

test("preview font size scales clip sizes into tile range", () => {
	assert.equal(animPreviewFontSizePx(94), 15);
	assert.equal(animPreviewFontSizePx(20), 11);
	assert.equal(animPreviewFontSizePx(400), 20);
	assert.equal(animPreviewFontSizePx(undefined), 15);
	assert.equal(animPreviewFontSizePx("nope"), 15);
});

test("preview style resolves font/weight/transform from clip details", () => {
	const style: any = buildAnimPreviewTextStyle({
		fontFamily: "Bebas Neue",
		fontWeight: 700,
		fontStyle: "italic",
		textTransform: "uppercase",
		fontSize: 100,
		color: "#C8FF00",
	});
	assert.equal(style.fontFamily, "Bebas Neue");
	assert.equal(style.fontWeight, 700);
	assert.equal(style.fontStyle, "italic");
	assert.equal(style.textTransform, "uppercase");
	assert.equal(style.color, "#C8FF00");
	assert.equal(style.fontSize, 16);
});

test("preview style carries gradient fill and effects from the player resolver", () => {
	const style: any = buildAnimPreviewTextStyle({
		fontFamily: "Inter",
		fontSize: 80,
		textGradient: { enabled: true, type: "linear", colorA: "#ffffff", colorB: "#ff0000", angle: 90 },
		effects: {
			glow: { enabled: true, layers: [{ color: "#ff0000", blur: 10, opacity: 1 }] },
			stroke: { enabled: true, layers: [{ color: "#000000", width: 2, opacity: 1 }] },
		},
	});
	assert.equal(style.backgroundClip, "text");
	assert.equal(style.WebkitTextFillColor, "transparent");
	assert.match(String(style.backgroundImage), /linear-gradient/);
	// Gradient fills route the shadow/glow stack through drop-shadow()
	// filters in the player resolver (textShadow is cleared there).
	// TXT-017 (D3): tile radii scale by tileFont/clipFont (13/80), so the
	// clip-space 10px/5px glow passes become 1.63px/0.81px at tile size.
	assert.match(String(style.filter), /drop-shadow\(0px 0px 1\.63px/);
	assert.match(String(style.filter), /drop-shadow\(0px 0px 0\.81px/);
	assert.equal(style.WebkitTextStroke, "2px rgba(0, 0, 0, 1)");
});

test("preview style falls back gracefully with no details", () => {
	const style: any = buildAnimPreviewTextStyle(undefined);
	assert.equal(style.fontSize, 15);
	assert.equal(style.fontFamily, "Inter");
});
