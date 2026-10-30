import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	computeRecordingFrame,
	resolveBackgroundBlur,
	resolveFrameShadow,
	resolveWallpaperBackground,
} from "../src/features/editor/recordly/frame";
import type { CropRegion } from "../src/features/editor/recordly/types";

const FULL_CROP: CropRegion = { x: 0, y: 0, width: 1, height: 1 };

const STAGE = { stageWidth: 1920, stageHeight: 1080 };

function geometry(x: number, y: number, width: number, height: number) {
	return { maskX: x, maskY: y, maskWidth: width, maskHeight: height };
}

describe("computeRecordingFrame", () => {
	it("is the identity when nothing is padded or cropped", () => {
		const frame = computeRecordingFrame({
			geometry: geometry(0, 0, 1920, 1080),
			crop: FULL_CROP,
			...STAGE,
			borderRadius: 0,
		});
		assert.equal(frame.isIdentity, true);
		assert.equal(frame.content.scale, 1);
		assert.equal(frame.content.translateX, 0);
		assert.equal(frame.content.translateY, 0);
		assert.deepEqual(frame.frame, {
			x: 0,
			y: 0,
			width: 1920,
			height: 1080,
			radiusPx: 0,
		});
	});

	it("shrinks the footage to the padded rect and offsets it by the padding", () => {
		// 20% linked padding leaves a centred 80% box.
		const frame = computeRecordingFrame({
			geometry: geometry(192, 108, 1536, 864),
			crop: FULL_CROP,
			...STAGE,
			borderRadius: 0,
		});
		assert.equal(frame.isIdentity, false);
		assert.ok(Math.abs(frame.content.scale - 0.8) < 1e-9);
		assert.ok(Math.abs(frame.content.translateX - 192) < 1e-9);
		assert.ok(Math.abs(frame.content.translateY - 108) < 1e-9);
	});

	it("maps the crop origin onto the frame and keeps the crop centred", () => {
		const frame = computeRecordingFrame({
			geometry: geometry(0, 0, 1920, 1080),
			crop: { x: 0.25, y: 0.25, width: 0.5, height: 0.5 },
			...STAGE,
			borderRadius: 0,
		});
		// The crop box is 960x540 (same 16:9 as the frame), so it fills it.
		assert.ok(Math.abs(frame.content.scale - 2) < 1e-9);
		const project = (x: number, y: number) => ({
			x: frame.content.translateX + frame.content.scale * x,
			y: frame.content.translateY + frame.content.scale * y,
		});
		const origin = project(0.25 * 1920, 0.25 * 1080);
		assert.ok(Math.abs(origin.x - 0) < 1e-9);
		assert.ok(Math.abs(origin.y - 0) < 1e-9);
		const centre = project(0.5 * 1920, 0.5 * 1080);
		assert.ok(Math.abs(centre.x - 960) < 1e-9);
		assert.ok(Math.abs(centre.y - 540) < 1e-9);
	});

	it("never lets the frame exceed the stage and stays finite on degenerate input", () => {
		const clamped = computeRecordingFrame({
			geometry: geometry(0, 0, 4000, 4000),
			crop: FULL_CROP,
			...STAGE,
			borderRadius: 50,
		});
		assert.equal(clamped.frame.width, 1920);
		assert.equal(clamped.frame.height, 1080);

		for (const bad of [
			geometry(0, 0, 0, 0),
			geometry(Number.NaN, 0, 100, 100),
			geometry(0, 0, -50, 100),
		]) {
			const frame = computeRecordingFrame({
				geometry: bad,
				crop: FULL_CROP,
				...STAGE,
				borderRadius: 20,
			});
			for (const value of Object.values(frame.content)) {
				assert.ok(Number.isFinite(value), `content ${value}`);
			}
			for (const value of Object.values(frame.frame)) {
				assert.ok(Number.isFinite(value), `frame ${value}`);
			}
		}
	});

	it("clamps an out-of-range crop instead of producing a negative box", () => {
		const frame = computeRecordingFrame({
			geometry: geometry(0, 0, 1920, 1080),
			crop: { x: 0.9, y: 0, width: 0.5, height: 0.5 },
			...STAGE,
			borderRadius: 0,
		});
		assert.ok(frame.content.scale > 0);
		assert.ok(Number.isFinite(frame.content.translateX));
	});

	it("scales the border radius with the short side of the frame", () => {
		const half = computeRecordingFrame({
			geometry: geometry(0, 0, 1920, 1080),
			crop: FULL_CROP,
			...STAGE,
			borderRadius: 50,
		});
		const none = computeRecordingFrame({
			geometry: geometry(0, 0, 1920, 1080),
			crop: FULL_CROP,
			...STAGE,
			borderRadius: 0,
		});
		assert.equal(none.frame.radiusPx, 0);
		// 50% of the short side, per `scalePreviewBorderRadius`.
		assert.ok(Math.abs(half.frame.radiusPx - 540) < 1e-9);
	});
});

describe("resolveWallpaperBackground", () => {
	it("passes gradients, colours and image sources through", () => {
		assert.equal(
			resolveWallpaperBackground("linear-gradient(45deg, #000, #fff)"),
			"linear-gradient(45deg, #000, #fff)",
		);
		assert.equal(resolveWallpaperBackground("#0f0f0f"), "#0f0f0f");
		assert.equal(resolveWallpaperBackground("rgb(1, 2, 3)"), "rgb(1, 2, 3)");
		assert.equal(
			resolveWallpaperBackground("https://cdn.example/wall.png"),
			'url("https://cdn.example/wall.png")',
		);
	});

	it("refuses values that could not be a background", () => {
		for (const value of ["", "   ", "not a colour", "javascript:alert(1)"]) {
			assert.equal(resolveWallpaperBackground(value), null);
		}
	});
});

describe("resolveBackgroundBlur", () => {
	it("scales the authored reference-width amount to the stage", () => {
		// 1920 / 640 = 3, so 8 reference px becomes 24 stage px.
		assert.deepEqual(resolveBackgroundBlur(8, 1920), {
			blurPx: 24,
			overscanPx: 48,
		});
		assert.deepEqual(resolveBackgroundBlur(8, 640), {
			blurPx: 8,
			overscanPx: 16,
		});
	});

	it("is inert at zero and never negative", () => {
		assert.deepEqual(resolveBackgroundBlur(0, 1920), {
			blurPx: 0,
			overscanPx: 0,
		});
		assert.deepEqual(resolveBackgroundBlur(-12, 1920), {
			blurPx: 0,
			overscanPx: 0,
		});
		assert.deepEqual(resolveBackgroundBlur(Number.NaN, 1920), {
			blurPx: 0,
			overscanPx: 0,
		});
	});

	it("scales down for a smaller stage and stays finite for a degenerate one", () => {
		assert.deepEqual(resolveBackgroundBlur(8, 320), {
			blurPx: 4,
			overscanPx: 8,
		});
		const degenerate = resolveBackgroundBlur(8, 0);
		assert.ok(Number.isFinite(degenerate.blurPx));
		assert.ok(degenerate.blurPx >= 0);
	});
});

describe("resolveFrameShadow", () => {
	it("returns nothing at zero intensity", () => {
		assert.equal(
			resolveFrameShadow({ intensity: 0, frameWidth: 1000, frameHeight: 600 }),
			null,
		);
	});

	it("scales the offsets with the short side and clamps the alpha", () => {
		const shadow = resolveFrameShadow({
			intensity: 0.67,
			frameWidth: 1536,
			frameHeight: 864,
		});
		assert.equal(shadow, "0 17px 69px rgba(0, 0, 0, 0.67)");
		const clamped = resolveFrameShadow({
			intensity: 4,
			frameWidth: 1536,
			frameHeight: 864,
		});
		assert.equal(clamped, "0 17px 69px rgba(0, 0, 0, 1)");
	});
});
