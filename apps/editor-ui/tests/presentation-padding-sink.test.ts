/**
 * Presentation padding-timing sink (PRA-12 restoration).
 *
 * The sink must fire exactly once per `uploadRgba` writeTexture enqueue
 * while registered, never fire while null, and keep zero-cost behavior
 * when unregistered (the hot path checks one null). Measurements are
 * wall-clock microseconds of the enqueue segment — asserted only for
 * finiteness/non-negativity here (resolution is timer-dependent); the
 * runtime trace check (padding_us present on committed samples) is the
 * end-to-end evidence.
 */
import assert from "node:assert/strict";
import { test } from "node:test";

import {
	setPaddingTimingSink,
	uploadRgba,
} from "../src/features/editor/player/preview-blit-renderers";

function fakeDevice() {
	const calls: unknown[][] = [];
	const device = {
		queue: {
			writeTexture: (...args: unknown[]) => {
				calls.push(args);
			},
		},
	} as unknown as GPUDevice;
	return { device, calls };
}

test("sink fires once per upload with a finite non-negative duration", () => {
	const { device, calls } = fakeDevice();
	const texture = {} as GPUTexture;
	const seen: number[] = [];
	setPaddingTimingSink((us) => {
		seen.push(us);
	});
	try {
		uploadRgba(device, texture, 4, 2, new Uint8Array(4 * 2 * 4));
	} finally {
		setPaddingTimingSink(null);
	}
	assert.equal(calls.length, 1, "writeTexture enqueued once");
	assert.equal(seen.length, 1, "sink fired exactly once");
	assert.ok(Number.isFinite(seen[0]) && seen[0] >= 0, `duration sane: ${seen[0]}`);
});

test("no sink: upload still works and reports nothing", () => {
	const { device, calls } = fakeDevice();
	const texture = {} as GPUTexture;
	setPaddingTimingSink(null);
	uploadRgba(device, texture, 4, 2, new Uint8Array(4 * 2 * 4));
	assert.equal(calls.length, 1);
});

test("repeated uploads keep firing without unbounded state", () => {
	const { device } = fakeDevice();
	const texture = {} as GPUTexture;
	let count = 0;
	let lastUs = -1;
	setPaddingTimingSink((us) => {
		count += 1;
		lastUs = us;
	});
	try {
		for (let i = 0; i < 1000; i += 1) {
			uploadRgba(device, texture, 2, 2, new Uint8Array(16));
		}
	} finally {
		setPaddingTimingSink(null);
	}
	assert.equal(count, 1000, "every upload reported exactly once");
	assert.ok(Number.isFinite(lastUs) && lastUs >= 0);
});
