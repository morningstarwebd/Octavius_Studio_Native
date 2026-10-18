/**
 * tests/native-preview-shared-contract.test.ts
 *
 * Contract tests for the WebView2 SharedBuffer consumer
 * (`player/native-preview-shared.ts`) — the live half of the native preview.
 *
 * WHAT THESE PROVE
 * ----------------
 *   - the JS descriptor contract matches the Rust `shared_frame_metadata`
 *     field-for-field (a rename on either side fails loudly);
 *   - stride is honored, never assumed: tight, padded, odd, 1x1, and resized
 *     frames all derive a correct upload, and short buffers are rejected;
 *   - newest-wins: a newer arrival sheds the pending frame before upload, and
 *     stale arrivals are released without ever reaching the texture;
 *   - invalid descriptors release their buffer and never activate the surface;
 *   - a fallback PNG deactivates the shared surface so a stale canvas cannot
 *     cover newer pixels;
 *   - the overlay paints the persistent canvas (not an `<img>`) while the
 *     shared surface owns the monitor, and nothing at all outside the shell.
 *
 * RUN: node --import tsx --test tests/native-preview-shared-contract.test.ts
 */

import assert from "node:assert/strict";
import { test } from "node:test";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";

import {
	getNativePreviewImage,
	installNativePreview,
	publishNativePreviewImage,
	setNativePreviewGate,
	uninstallNativePreview,
} from "../src/features/editor/player/native-preview";
import NativePreviewOverlay, {
	NATIVE_PREVIEW_OVERLAY_ATTR,
} from "../src/features/editor/player/native-preview-overlay";
import {
	NATIVE_SHARED_PREVIEW_CANVAS_ATTR,
	SHARED_PREVIEW_METADATA_KIND,
	type SharedPreviewFrameMetadata,
	__resetSharedPreviewForTests,
	getSharedPreviewActive,
	getSharedPreviewEvidence,
	getSharedPreviewStats,
	installSharedPreviewBridge,
	noteSharedPreviewFallback,
	parseSharedPreviewMetadata,
	sharedUploadPlan,
	uninstallSharedPreviewBridge,
} from "../src/features/editor/player/native-preview-shared";

function metadata(
	overrides: Partial<SharedPreviewFrameMetadata> = {},
): SharedPreviewFrameMetadata {
	return {
		sequence: 9,
		ringSequence: 3,
		frameIndex: 182,
		timestampUs: 6_066_667,
		width: 640,
		height: 360,
		stride: 2560,
		generation: 71,
		revision: 12,
		pixelFormat: "rgba8",
		...overrides,
	};
}

function wire(
	metadataValue: SharedPreviewFrameMetadata,
): Record<string, unknown> {
	return {
		kind: SHARED_PREVIEW_METADATA_KIND,
		sequence: metadataValue.sequence,
		ringSequence: metadataValue.ringSequence,
		frameIndex: metadataValue.frameIndex,
		timestampUs: metadataValue.timestampUs,
		width: metadataValue.width,
		height: metadataValue.height,
		stride: metadataValue.stride,
		generation: metadataValue.generation,
		revision: metadataValue.revision,
		pixelFormat: metadataValue.pixelFormat,
	};
}

// ---------------------------------------------------------------------------
// Descriptor contract
// ---------------------------------------------------------------------------

test("parses the exact Rust descriptor shape", () => {
	const parsed = parseSharedPreviewMetadata(wire(metadata()));
	assert.deepEqual(parsed, metadata());
});

test("rejects anything that is not exactly the contract", () => {
	const base = wire(metadata());
	assert.equal(parseSharedPreviewMetadata(null), null);
	assert.equal(parseSharedPreviewMetadata({ ...base, kind: "other" }), null);
	assert.equal(
		parseSharedPreviewMetadata({ ...base, pixelFormat: "bgra8" }),
		null,
	);
	assert.equal(parseSharedPreviewMetadata({ ...base, width: 0 }), null);
	assert.equal(parseSharedPreviewMetadata({ ...base, width: 99999 }), null);
	assert.equal(
		parseSharedPreviewMetadata({ ...base, stride: 640 * 4 - 4 }),
		null,
		"a short row must never upload",
	);
	assert.equal(
		parseSharedPreviewMetadata({ ...base, stride: 640 * 4 + 2 }),
		null,
		"stride must be whole RGBA texels",
	);
	assert.equal(parseSharedPreviewMetadata({ ...base, sequence: 1.5 }), null);
	const { width, ...missing } = base;
	assert.equal(parseSharedPreviewMetadata(missing), null);
	assert.equal(
		parseSharedPreviewMetadata({ ...base, skippedSources: [42] }),
		null,
		"skip lists must be string arrays",
	);
});

test("keeps a valid skip list with the pixels", () => {
	const parsed = parseSharedPreviewMetadata({
		...wire(metadata()),
		skippedSources: ["blob:http://localhost/abc"],
	});
	assert.deepEqual(parsed?.skippedSources, ["blob:http://localhost/abc"]);
});

// ---------------------------------------------------------------------------
// Upload plans — stride is honored, never assumed
// ---------------------------------------------------------------------------

test("tight rows upload with rowLength == width", () => {
	const plan = sharedUploadPlan(
		metadata({ width: 1920, height: 1080, stride: 7680 }),
		7680 * 1080,
	);
	assert.deepEqual(plan, { rowLength: 1920, bytesNeeded: 7680 * 1080 });
});

test("padded rows upload with the padded row length", () => {
	const plan = sharedUploadPlan(
		metadata({ width: 1920, height: 1080, stride: 7808 }),
		7808 * 1080,
	);
	assert.deepEqual(plan, { rowLength: 1952, bytesNeeded: 7808 * 1079 + 7680 });
});

test("odd dimensions and 1x1 frames plan correctly", () => {
	const odd = sharedUploadPlan(
		metadata({ width: 641, height: 359, stride: 641 * 4 }),
		641 * 4 * 359,
	);
	assert.deepEqual(odd, { rowLength: 641, bytesNeeded: 641 * 4 * 359 });
	const tiny = sharedUploadPlan(
		metadata({ width: 1, height: 1, stride: 4 }),
		4,
	);
	assert.deepEqual(tiny, { rowLength: 1, bytesNeeded: 4 });
});

test("short buffers and ragged strides are rejected", () => {
	assert.equal(sharedUploadPlan(metadata(), 2560 * 360 - 1), null);
	assert.equal(sharedUploadPlan(metadata({ stride: 100 }), 100 * 360), null);
	assert.equal(sharedUploadPlan(metadata({ width: 0, stride: 0 }), 0), null);
});

// ---------------------------------------------------------------------------
// Bridge queue — newest wins, stale releases, invalid drops
// ---------------------------------------------------------------------------

interface FakeWebview {
	listener:
		| ((event: { getBuffer(): ArrayBuffer; additionalData: unknown }) => void)
		| null;
	released: ArrayBuffer[];
}

function installFakeWebview(): FakeWebview {
	const fake: FakeWebview = { listener: null, released: [] };
	(globalThis as unknown as { window: unknown }).window = {
		chrome: {
			webview: {
				addEventListener: (
					_type: string,
					listener: FakeWebview["listener"],
				) => {
					fake.listener = listener;
				},
				removeEventListener: () => {
					fake.listener = null;
				},
				releaseBuffer: (buffer: ArrayBuffer) => {
					fake.released.push(buffer);
				},
			},
		},
	};
	return fake;
}

function fire(
	fake: FakeWebview,
	meta: SharedPreviewFrameMetadata,
	size?: number,
): ArrayBuffer {
	const buffer = new ArrayBuffer(size ?? meta.stride * meta.height);
	fake.listener?.({ getBuffer: () => buffer, additionalData: wire(meta) });
	return buffer;
}

function reset(): void {
	uninstallSharedPreviewBridge();
	uninstallNativePreview();
	setNativePreviewGate(false);
	__resetSharedPreviewForTests();
	delete (globalThis as unknown as { window?: unknown }).window;
	delete (globalThis as unknown as { requestAnimationFrame?: unknown })
		.requestAnimationFrame;
}

test("a complete WebView2 host reports the bridge as installed", () => {
	reset();
	const fake = installFakeWebview();
	try {
		installSharedPreviewBridge();
		assert.equal(getSharedPreviewStats().bridge, "installed");
		assert.notEqual(fake.listener, null, "the listener is actually attached");
	} finally {
		reset();
	}
});

test("an incomplete WebView2 host is reported, not silently ignored", () => {
	reset();
	// Present but missing `releaseBuffer` — every other member is valid.
	(globalThis as unknown as { window: unknown }).window = {
		chrome: {
			webview: {
				addEventListener: () => {},
				removeEventListener: () => {},
			},
		},
	};
	try {
		const stop = installSharedPreviewBridge();
		assert.equal(typeof stop, "function", "still inert, never throwing");
		assert.equal(
			getSharedPreviewStats().bridge,
			"host-incomplete",
			"a host that cannot release buffers must be named, so a shell that posts into a void is attributable",
		);
		assert.equal(getSharedPreviewActive(), false);
	} finally {
		reset();
	}
});

test("a newer arrival sheds the pending frame before upload", () => {
	reset();
	const fake = installFakeWebview();
	try {
		installSharedPreviewBridge();
		const first = fire(fake, metadata({ sequence: 9, ringSequence: 3 }));
		const second = fire(fake, metadata({ sequence: 9, ringSequence: 4 }));

		const stats = getSharedPreviewStats();
		assert.equal(stats.received, 2);
		assert.equal(stats.coalesced, 1, "the pending frame is shed, never queued");
		assert.deepEqual(fake.released, [first], "only the shed frame is released");
		assert.equal(stats.released, 1);
		assert.equal(getSharedPreviewActive(), true);
		assert.deepEqual(getSharedPreviewEvidence(), {
			skipped_sources: undefined,
		});
		void second;
	} finally {
		reset();
	}
});

test("a stale arrival never reaches the texture", () => {
	reset();
	const fake = installFakeWebview();
	try {
		installSharedPreviewBridge();
		fire(fake, metadata({ sequence: 9, ringSequence: 5 }));
		const stale = fire(fake, metadata({ sequence: 9, ringSequence: 4 }));

		const stats = getSharedPreviewStats();
		assert.equal(stats.received, 2);
		assert.equal(stats.coalesced, 1);
		assert.deepEqual(fake.released, [stale]);
	} finally {
		reset();
	}
});

test("an invalid descriptor releases its buffer and stays inactive", () => {
	reset();
	const fake = installFakeWebview();
	try {
		installSharedPreviewBridge();
		const buffer = new ArrayBuffer(64);
		fake.listener?.({
			getBuffer: () => buffer,
			additionalData: { kind: "nope" },
		});

		const stats = getSharedPreviewStats();
		assert.equal(stats.errors, 1);
		assert.equal(stats.received, 0, "invalid frames are not arrivals");
		assert.deepEqual(fake.released, [buffer]);
		assert.equal(getSharedPreviewActive(), false);
	} finally {
		reset();
	}
});

test("a fallback frame clears the shared surface", () => {
	reset();
	const fake = installFakeWebview();
	try {
		installSharedPreviewBridge();
		const buffer = fire(fake, metadata());
		assert.equal(
			getSharedPreviewActive(),
			true,
			"precondition: shared owns the monitor",
		);

		noteSharedPreviewFallback();
		assert.equal(getSharedPreviewActive(), false);
		assert.deepEqual(
			fake.released,
			[buffer],
			"the pending frame is released, not leaked",
		);
	} finally {
		reset();
	}
});

test("inert without a WebView2 host, and REPORTS that it is not listening", () => {
	reset();
	assert.equal(typeof (globalThis as { window?: unknown }).window, "undefined");
	const stop = installSharedPreviewBridge();
	assert.equal(typeof stop, "function");
	assert.equal(getSharedPreviewActive(), false);
	assert.deepEqual(getSharedPreviewStats(), {
		received: 0,
		uploaded: 0,
		presented: 0,
		released: 0,
		coalesced: 0,
		errors: 0,
		// The shell counts a successful COM post as a delivery, so a page that
		// never attached the listener must be distinguishable from a page that
		// attached it and received nothing. Before this field, both read as
		// `received: 0` and a missing subscription looked like a presentation
		// fault.
		bridge: "host-missing",
	});
	reset();
});

// ---------------------------------------------------------------------------
// Overlay — persistent canvas while shared owns the monitor
// ---------------------------------------------------------------------------

function render(): string {
	return renderToStaticMarkup(React.createElement(NativePreviewOverlay));
}

test("paints the persistent canvas while the shared surface is active", () => {
	reset();
	const fake = installFakeWebview();
	try {
		installNativePreview();
		setNativePreviewGate(true);
		fire(fake, metadata());

		const markup = render();
		assert.ok(
			markup.startsWith("<canvas"),
			`the live path must paint a canvas, got: ${markup}`,
		);
		assert.ok(
			markup.includes(`${NATIVE_SHARED_PREVIEW_CANVAS_ATTR}=""`),
			"the canvas layer must be selectable in the DOM",
		);
		assert.ok(
			!markup.includes("<img"),
			"no per-frame image while shared owns the monitor",
		);
		assert.ok(
			markup.includes("pointer-events:none"),
			"the canvas must not swallow scrubbing or selection",
		);
	} finally {
		reset();
	}
});

test("activation drops a stale fallback instead of flapping", () => {
	reset();
	const fake = installFakeWebview();
	try {
		installNativePreview();
		setNativePreviewGate(true);
		// A fallback PNG landed while the bridge was down (or predates it).
		publishNativePreviewImage({ width: 640, height: 360, png_base64: "stale" });
		assert.notEqual(getNativePreviewImage(), null, "precondition: fallback stored");

		// The bridge recovers: the stale fallback must go, not kill the
		// fresh activation via the overlay's fallback effect.
		fire(fake, metadata());
		assert.equal(getNativePreviewImage(), null, "stale fallback is dropped on activation");
		const markup = render();
		assert.ok(markup.startsWith("<canvas"), "the canvas owns the monitor now");
	} finally {
		reset();
	}
});

test("falls back to the image path when no shared frame has arrived", () => {
	reset();
	const fake = installFakeWebview();
	try {
		installNativePreview();
		setNativePreviewGate(true);

		const markup = render();
		assert.equal(
			markup,
			"",
			"no pixels yet: neither canvas nor image may paint",
		);
		void fake;
	} finally {
		reset();
	}
});

test("renders nothing at all outside the native shell", () => {
	reset();
	assert.equal(render(), "");
	assert.ok(
		!render().includes(NATIVE_PREVIEW_OVERLAY_ATTR),
		"the frozen web DOM must stay byte-identical",
	);
});
