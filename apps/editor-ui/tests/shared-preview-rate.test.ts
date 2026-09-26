/**
 * tests/shared-preview-rate.test.ts
 *
 * Phase 0: the shared-preview counters were cumulative for the lifetime of the
 * page (`sharedReceived: 120 / sharedPresented: 117`), and `presented` is
 * incremented in the same statement as `uploaded` — so it restates upload
 * success rather than proving paint, and neither number can express a frame
 * RATE. `getSharedPreviewRate()` is the replacement: arrivals/sec (is the
 * native renderer keeping up?), uploads/sec, and the gap distribution between
 * successful uploads (is the WebView presenting on a stable cadence?).
 *
 * `native-preview-shared-contract.test.ts` already pins the descriptor and the
 * coalescing rules at the stats level. This file goes one level deeper: it
 * drives the real arrival → coalesce → UPLOAD path against a stub WebGL2
 * context and a manual rAF, so the rate is measured from the same code that
 * runs during playback, and pins the properties only a real upload can prove:
 *   - a frame is uploaded on the next rAF, not on arrival;
 *   - steady state re-uses the texture instead of reallocating it;
 *   - present gaps are a distribution, and the rate is per-second rather than a
 *     running total;
 *   - a reset clears the window.
 *
 * RUN: node --import tsx --test tests/shared-preview-rate.test.ts
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import {
	SHARED_PREVIEW_METADATA_KIND,
	__resetSharedPreviewForTests,
	getSharedPreviewActive,
	getSharedPreviewRate,
	getSharedPreviewStats,
	installSharedPreviewBridge,
	registerSharedPreviewCanvas,
	uninstallSharedPreviewBridge,
} from "../src/features/editor/player/native-preview-shared";

const W = 4;
const H = 2;

// ── Harness ─────────────────────────────────────────────────────────────────

interface FakeWebview {
	listener:
		| ((event: { getBuffer(): ArrayBuffer; additionalData: unknown }) => void)
		| null;
	released: ArrayBuffer[];
}

/** rAF callbacks are queued and flushed explicitly, so the test is deterministic. */
const rafQueue: (() => void)[] = [];

function installBrowser(): void {
	(globalThis as unknown as { requestAnimationFrame?: unknown }).requestAnimationFrame = (
		cb: () => void,
	) => rafQueue.push(cb);
}

function installFakeWebview(): FakeWebview {
	const fake: FakeWebview = { listener: null, released: [] };
	(globalThis as unknown as { window: unknown }).window = {
		chrome: {
			webview: {
				addEventListener: (_type: string, listener: FakeWebview["listener"]) => {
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

/** Every GL entry point the bridge touches; each is a recording no-op. */
function fakeGl() {
	const calls: Record<string, number> = {};
	const bump = (name: string) => {
		calls[name] = (calls[name] ?? 0) + 1;
	};
	return {
		calls,
		VERTEX_SHADER: 1,
		FRAGMENT_SHADER: 2,
		COMPILE_STATUS: 3,
		LINK_STATUS: 4,
		ARRAY_BUFFER: 5,
		STATIC_DRAW: 6,
		TEXTURE_2D: 7,
		TEXTURE_MIN_FILTER: 8,
		TEXTURE_MAG_FILTER: 9,
		LINEAR: 10,
		TEXTURE_WRAP_S: 11,
		TEXTURE_WRAP_T: 12,
		CLAMP_TO_EDGE: 13,
		RGBA: 14,
		UNSIGNED_BYTE: 15,
		UNPACK_FLIP_Y_WEBGL: 16,
		UNPACK_ROW_LENGTH: 17,
		TRIANGLES: 18,
		createShader: () => ({ kind: "shader" }),
		shaderSource: () => bump("shaderSource"),
		compileShader: () => bump("compileShader"),
		getShaderParameter: () => true,
		deleteShader: () => {},
		createProgram: () => ({ kind: "program" }),
		attachShader: () => {},
		linkProgram: () => bump("linkProgram"),
		deleteProgram: () => {},
		getProgramParameter: () => true,
		useProgram: () => {},
		createBuffer: () => ({}),
		bindBuffer: () => {},
		bufferData: () => {},
		getAttribLocation: () => 0,
		enableVertexAttribArray: () => {},
		vertexAttribPointer: () => {},
		createTexture: () => ({}),
		bindTexture: () => {},
		texParameteri: () => {},
		getUniformLocation: () => ({}),
		uniform1i: () => {},
		isContextLost: () => false,
		viewport: () => {},
		pixelStorei: () => {},
		texImage2D: () => bump("texImage2D"),
		texSubImage2D: () => bump("texSubImage2D"),
		drawArrays: () => bump("drawArrays"),
	};
}

interface Harness {
	gl: ReturnType<typeof fakeGl>;
	fake: FakeWebview;
	deliver(overrides?: Record<string, unknown>): ArrayBuffer;
	flushRaf(): void;
}

function setup(): Harness {
	// Fresh module state first, so a prior test's canvas/rate cannot leak in.
	uninstallSharedPreviewBridge();
	__resetSharedPreviewForTests();
	rafQueue.length = 0;
	installBrowser();
	const fake = installFakeWebview();
	const gl = fakeGl();
	const canvas = {
		width: 0,
		height: 0,
		getContext: () => gl,
		addEventListener: () => {},
	};
	registerSharedPreviewCanvas(canvas as unknown as HTMLCanvasElement);
	installSharedPreviewBridge();
	return {
		gl,
		fake,
		deliver(overrides: Record<string, unknown> = {}) {
			const buffer = new ArrayBuffer(W * H * 4);
			fake.listener?.({
				getBuffer: () => buffer,
				additionalData: {
					kind: SHARED_PREVIEW_METADATA_KIND,
					pixelFormat: "rgba8",
					sequence: 1,
					ringSequence: 1,
					frameIndex: 1,
					timestampUs: 0,
					width: W,
					height: H,
					stride: W * 4,
					generation: 0,
					revision: 0,
					...overrides,
				},
			});
			return buffer;
		},
		flushRaf() {
			const queued = rafQueue.splice(0, rafQueue.length);
			for (const cb of queued) cb();
		},
	};
}

function teardown(): void {
	uninstallSharedPreviewBridge();
	__resetSharedPreviewForTests();
	rafQueue.length = 0;
	delete (globalThis as unknown as { window?: unknown }).window;
	delete (globalThis as unknown as { requestAnimationFrame?: unknown })
		.requestAnimationFrame;
}

// ── Tests ───────────────────────────────────────────────────────────────────

test("a fresh bridge reports a zeroed, well-formed rate", () => {
	const h = setup();
	try {
		const rate = getSharedPreviewRate();
		assert.equal(rate.arrivalsPerSec, 0);
		assert.equal(rate.uploadsPerSec, 0);
		assert.equal(rate.coalescedPerSec, 0);
		assert.equal(rate.presentGapSamples, 0);
		assert.equal(rate.presentGapP50, 0);
		assert.equal(rate.presentGapP95, 0);
		assert.equal(rate.presentGapMaxMs, 0);
		assert.ok(rate.windowMs > 0, "the window is reported even when empty");
	} finally {
		teardown();
	}
});

test("a frame is counted on arrival but uploaded on the next animation frame", () => {
	const h = setup();
	try {
		h.deliver();
		assert.equal(getSharedPreviewStats().received, 1);
		assert.equal(
			getSharedPreviewStats().uploaded,
			0,
			"the bridge coalesces; arrival is not upload",
		);
		h.flushRaf();
		assert.equal(getSharedPreviewStats().uploaded, 1);
		assert.equal(getSharedPreviewStats().presented, 1);
		assert.equal(getSharedPreviewActive(), true);
		assert.ok(
			getSharedPreviewRate().uploadsPerSec > 0,
			"a successful upload must show up in the rate",
		);
	} finally {
		teardown();
	}
});

test("steady state re-uses the texture instead of reallocating it", () => {
	const h = setup();
	try {
		h.deliver();
		h.flushRaf();
		h.deliver({ sequence: 2 });
		h.flushRaf();
		assert.equal(h.gl.calls.texImage2D, 1, "the texture is allocated once");
		assert.equal(h.gl.calls.texSubImage2D, 1, "later frames sub-upload");
	} finally {
		teardown();
	}
});

test("a superseded pending frame never reaches the texture", () => {
	const h = setup();
	try {
		const first = h.deliver({ sequence: 1 });
		h.deliver({ sequence: 2 });
		h.deliver({ sequence: 3 });
		assert.equal(getSharedPreviewStats().received, 3);
		assert.equal(getSharedPreviewStats().coalesced, 2);
		assert.ok(
			h.fake.released.includes(first),
			"the shed frame goes back to WebView2, never leaked",
		);
		h.flushRaf();
		assert.equal(
			getSharedPreviewStats().uploaded,
			1,
			"only the newest frame is uploaded",
		);
	} finally {
		teardown();
	}
});

test("a frame older than the last accepted one is coalesced, not uploaded", () => {
	const h = setup();
	try {
		h.deliver({ sequence: 5, ringSequence: 2 });
		h.flushRaf();
		h.deliver({ sequence: 5, ringSequence: 1 });
		assert.equal(getSharedPreviewStats().coalesced, 1);
		assert.equal(getSharedPreviewStats().uploaded, 1);
	} finally {
		teardown();
	}
});

test("an invalid descriptor is an error, never an arrival", () => {
	const h = setup();
	try {
		const buffer = new ArrayBuffer(W * H * 4);
		h.fake.listener?.({
			getBuffer: () => buffer,
			additionalData: { kind: "nope" },
		});
		assert.equal(getSharedPreviewStats().errors, 1);
		assert.equal(getSharedPreviewStats().received, 0);
		assert.ok(h.fake.released.includes(buffer), "the buffer is handed back");
	} finally {
		teardown();
	}
});

test("present gaps are reported as a distribution over successful uploads", () => {
	const h = setup();
	try {
		// Three uploads produce two gaps: the first has no predecessor.
		h.deliver({ sequence: 1 });
		h.flushRaf();
		h.deliver({ sequence: 2 });
		h.flushRaf();
		h.deliver({ sequence: 3 });
		h.flushRaf();
		const rate = getSharedPreviewRate();
		assert.equal(rate.presentGapSamples, 2);
		assert.ok(
			rate.presentGapP95 >= rate.presentGapP50,
			`p95 (${rate.presentGapP95}) below p50 (${rate.presentGapP50})`,
		);
		assert.ok(
			rate.presentGapMaxMs >= rate.presentGapP95,
			`max (${rate.presentGapMaxMs}) below p95 (${rate.presentGapP95})`,
		);
	} finally {
		teardown();
	}
});

test("the rate is a per-second figure, not a running total", () => {
	const h = setup();
	try {
		for (let i = 1; i <= 3; i++) {
			h.deliver({ sequence: i });
			h.flushRaf();
		}
		const rate = getSharedPreviewRate();
		assert.equal(getSharedPreviewStats().received, 3);
		assert.ok(
			rate.arrivalsPerSec >= 3,
			`arrivalsPerSec ${rate.arrivalsPerSec} lost the raw count`,
		);
		assert.ok(
			rate.windowMs < 5000,
			"the test must run inside a single rate window",
		);
	} finally {
		teardown();
	}
});

test("a reset clears the rate window along with the cumulative counters", () => {
	const h = setup();
	try {
		h.deliver();
		h.flushRaf();
		assert.ok(getSharedPreviewStats().received > 0);
		__resetSharedPreviewForTests();
		const rate = getSharedPreviewRate();
		assert.equal(rate.presentGapSamples, 0);
		assert.equal(rate.uploadsPerSec, 0);
		assert.equal(rate.arrivalsPerSec, 0);
	} finally {
		teardown();
	}
});
