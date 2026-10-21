/**
 * player/native-preview-shared.ts
 *
 * The WebView2 SharedBuffer consumer — the live half of the native preview.
 *
 * WHERE THIS SITS
 * ---------------
 * The Rust delivery worker posts validated RGBA through a WebView2 shared
 * buffer with a small JSON descriptor (`additionalData`). This module is the
 * only place that data enters the page: it validates the descriptor, keeps
 * the newest pending frame, uploads it into one persistent WebGL2 texture,
 * and draws it on one persistent canvas. No React state is written per
 * frame — the canvas is updated imperatively, so video frames never cause
 * component re-renders.
 *
 * The PNG `<img>` path stays as the compatibility/debug fallback for
 * non-Windows shells, bridge failures, and frames that arrive before the
 * bridge attaches. A fallback frame deactivates the shared surface so a
 * stale canvas can never cover newer pixels.
 *
 * Outside the native shell every entry point is inert: no `window.chrome`
 * means no listener, no canvas registration, and no stats.
 */

import { markSpan, publishPerfSection } from "../render/perf-probe";

/** Descriptor marker posted by the Rust sink — the JS contract. */
export const SHARED_PREVIEW_METADATA_KIND =
	"octavius-preview-shared-frame" as const;

/** The only pixel layout the shared bridge accepts today. */
export const SHARED_PREVIEW_PIXEL_FORMAT = "rgba8" as const;
/** Marks the persistent canvas layer in the DOM. */
export const NATIVE_SHARED_PREVIEW_CANVAS_ATTR =
	"data-native-shared-preview" as const;

/** Largest accepted preview edge — mirrors the Rust `PreviewConfig` bound. */
const MAX_PREVIEW_EDGE = 3840;

/**
 * Descriptor posted with each shared buffer. Field-for-field mirror of the
 * Rust `shared_frame_metadata` JSON — a rename on either side fails the
 * contract test rather than silently mis-uploading pixels.
 */
export interface SharedPreviewFrameMetadata {
	sequence: number;
	ringSequence: number;
	frameIndex: number;
	timestampUs: number;
	width: number;
	height: number;
	stride: number;
	generation: number;
	revision: number;
	pixelFormat: "rgba8";
	skippedSources?: string[];
}

/** Read a finite non-negative integer, or `null`. */
function readUint(value: unknown): number | null {
	return typeof value === "number" &&
		Number.isFinite(value) &&
		Number.isInteger(value) &&
		value >= 0
		? value
		: null;
}

/**
 * Validate an untrusted descriptor. Returns `null` for anything that is not
 * exactly the Rust contract — the caller must release the buffer, never
 * upload it.
 */
export function parseSharedPreviewMetadata(
	value: unknown,
): SharedPreviewFrameMetadata | null {
	if (typeof value !== "object" || value === null) return null;
	const v = value as Record<string, unknown>;
	if (v.kind !== SHARED_PREVIEW_METADATA_KIND) return null;
	if (v.pixelFormat !== SHARED_PREVIEW_PIXEL_FORMAT) return null;
	const sequence = readUint(v.sequence);
	const ringSequence = readUint(v.ringSequence);
	const frameIndex = readUint(v.frameIndex);
	const timestampUs = readUint(v.timestampUs);
	const width = readUint(v.width);
	const height = readUint(v.height);
	const stride = readUint(v.stride);
	const generation = readUint(v.generation);
	const revision = readUint(v.revision);
	if (
		sequence === null ||
		ringSequence === null ||
		frameIndex === null ||
		timestampUs === null ||
		width === null ||
		height === null ||
		stride === null ||
		generation === null ||
		revision === null
	) {
		return null;
	}
	if (
		width < 1 ||
		width > MAX_PREVIEW_EDGE ||
		height < 1 ||
		height > MAX_PREVIEW_EDGE
	) {
		return null;
	}
	// Stride is bytes per row: at least a tight row, and a whole number of
	// RGBA texels. Native allocators pad rows for alignment, so padded
	// strides are normal and must upload — never assume `stride == width*4`.
	if (stride < width * 4 || stride % 4 !== 0) return null;
	const rawSkipped = v.skippedSources;
	let skippedSources: string[] | undefined;
	if (rawSkipped !== undefined) {
		if (
			!Array.isArray(rawSkipped) ||
			!rawSkipped.every((s) => typeof s === "string")
		) {
			return null;
		}
		skippedSources = [...rawSkipped];
	}
	return {
		sequence,
		ringSequence,
		frameIndex,
		timestampUs,
		width,
		height,
		stride,
		generation,
		revision,
		pixelFormat: SHARED_PREVIEW_PIXEL_FORMAT,
		...(skippedSources !== undefined ? { skippedSources } : {}),
	};
}

/** How to view the shared bytes as an RGBA texture upload. */
export interface SharedUploadPlan {
	/** Texels per row for `UNPACK_ROW_LENGTH` (equals width when tight). */
	rowLength: number;
	/** Bytes the upload reads: full rows plus the final tight row. */
	bytesNeeded: number;
}

/**
 * Derive the texture upload from descriptor + buffer size. Pure, so stride
 * edge cases (tight, padded, odd, 1x1, resized) are unit-testable without a
 * WebView.
 */
export function sharedUploadPlan(
	metadata: SharedPreviewFrameMetadata,
	byteLength: number,
): SharedUploadPlan | null {
	const { width, height, stride } = metadata;
	if (
		!Number.isInteger(width) ||
		width < 1 ||
		!Number.isInteger(height) ||
		height < 1 ||
		!Number.isInteger(stride) ||
		stride < width * 4 ||
		stride % 4 !== 0
	) {
		return null;
	}
	const rowLength = stride / 4;
	const bytesNeeded = stride * (height - 1) + width * 4;
	if (!Number.isSafeInteger(bytesNeeded) || byteLength < bytesNeeded)
		return null;
	return { rowLength, bytesNeeded };
}

/** Bridge telemetry: what arrived, what reached the screen, what was shed. */
export interface SharedPreviewStats {
	/** Shared buffers received from the shell, including coalesced ones. */
	received: number;
	/** Buffers uploaded into the WebGL texture. */
	uploaded: number;
	/** Uploads drawn to the canvas (== uploaded; kept separate so a future
	 * readback can distinguish "uploaded" from "presented"). */
	presented: number;
	/** Buffers released back to WebView2 after upload or rejection. */
	released: number;
	/** Arrivals subsumed by a newer frame before upload. */
	coalesced: number;
	/** Invalid descriptors, upload failures, context loss. */
	errors: number;
	/**
	 * Whether the `sharedbufferreceived` listener is actually attached.
	 *
	 * This exists because `installSharedPreviewBridge` used to fail OPEN and
	 * silent: a missing/incomplete WebView2 host returned a no-op disposer, so
	 * "the shell posted N frames and the page received 0" was indistinguishable
	 * from "the page was never listening". The shell treats a successful COM
	 * post as delivered, so the two states are NOT equivalent and must not be
	 * reported as one.
	 */
	bridge: SharedPreviewBridgeState;
}

/** Why the shared bridge is (not) listening. */
export type SharedPreviewBridgeState =
	/** Listener attached to a complete WebView2 host. */
	| "installed"
	/** Listener was attached and has since been detached. */
	| "uninstalled"
	/** `window.chrome.webview` is absent — running outside the Tauri shell. */
	| "host-missing"
	/** The host exists but does not satisfy the required surface. */
	| "host-incomplete";

let receivedCount = 0;
let uploadedCount = 0;
let presentedCount = 0;
let releasedCount = 0;
let coalescedCount = 0;
let errorCount = 0;
/** Install outcome; see {@link SharedPreviewBridgeState}. */
let bridgeState: SharedPreviewBridgeState = "uninstalled";
/** One-shot guard so a missing host cannot spam the console per frame. */
let bridgeWarned = false;

// ── Frame RATE (Phase 0) ────────────────────────────────────────────────────
//
// The counters above are cumulative for the lifetime of the page, so
// `sharedReceived: 120 / sharedPresented: 117` says nothing about frame RATE —
// and `presented` is incremented in the same statement as `uploaded`, so it is
// a restatement of upload success rather than independent evidence of paint.
//
// Playback smoothness needs three rate-shaped numbers the cumulative counters
// cannot express:
//   - how fast the SHELL is producing frames (`arrivalsPerSec`) — i.e. can the
//     native renderer sustain the cadence at all;
//   - how fast the PAGE is uploading them (`uploadsPerSec`);
//   - how far apart the uploads land (`presentGapP50/P95/MaxMs`) — i.e. is the
//     WebView actually presenting them on a stable cadence.
// The gap ring is fixed-size and preallocated: no per-frame allocation.
const RATE_WINDOW_MS = 1000;
const PRESENT_GAP_RING = 120;

const presentGaps: number[] = new Array(PRESENT_GAP_RING).fill(0);
let presentGapCursor = 0;
let presentGapSamples = 0;
let lastPresentAtMs = 0;

let rateWindowStartMs = performance.now();
let windowArrivals = 0;
let windowCoalesced = 0;
let windowUploads = 0;

/** Preview frame cadence, measured over a rolling window. */
export interface SharedPreviewRate {
	/** Length of the window the rates were computed over. */
	windowMs: number;
	/** Shared buffers accepted from the shell, per second. */
	arrivalsPerSec: number;
	/** Buffers uploaded into the WebGL texture, per second. */
	uploadsPerSec: number;
	/** Arrivals shed as stale before upload, per second. */
	coalescedPerSec: number;
	/** Median gap between consecutive successful uploads. */
	presentGapP50: number;
	/** 95th-percentile gap between consecutive successful uploads. */
	presentGapP95: number;
	/** Worst gap between consecutive successful uploads. */
	presentGapMaxMs: number;
	/** Gaps currently in the ring (saturates at the ring size). */
	presentGapSamples: number;
}

/** The `q` quantile of an ascending-sorted array, by linear index. */
function percentileOfSorted(sorted: number[], q: number): number {
	if (sorted.length === 0) return 0;
	const index = Math.min(
		sorted.length - 1,
		Math.max(0, Math.floor(sorted.length * q)),
	);
	return sorted[index] ?? 0;
}

/**
 * The honest playback-rate view of the shared surface.
 *
 * `arrivalsPerSec` is the native renderer's delivered cadence; the gap
 * percentiles are the WebView's presentation cadence. A large gap with a
 * healthy arrival rate means the page is the bottleneck; a low arrival rate
 * means the renderer is.
 */
export function getSharedPreviewRate(): SharedPreviewRate {
	const now = performance.now();
	const windowMs = Math.max(1, now - rateWindowStartMs);
	const scale = 1000 / windowMs;
	const rate: SharedPreviewRate = {
		windowMs: Math.round(windowMs),
		arrivalsPerSec: Math.round(windowArrivals * scale * 100) / 100,
		uploadsPerSec: Math.round(windowUploads * scale * 100) / 100,
		coalescedPerSec: Math.round(windowCoalesced * scale * 100) / 100,
		presentGapP50: 0,
		presentGapP95: 0,
		presentGapMaxMs: 0,
		presentGapSamples: presentGapSamples,
	};
	if (presentGapSamples > 0) {
		const sorted = presentGaps
			.slice(0, presentGapSamples)
			.sort((a, b) => a - b);
		rate.presentGapP50 =
			Math.round(percentileOfSorted(sorted, 0.5) * 100) / 100;
		rate.presentGapP95 =
			Math.round(percentileOfSorted(sorted, 0.95) * 100) / 100;
		rate.presentGapMaxMs =
			Math.round((sorted[sorted.length - 1] ?? 0) * 100) / 100;
	}
	// One publish per call, and the caller calls once a second — so the probe
	// always holds the freshest complete window rather than a running total.
	publishPerfSection("shared-preview", { ...rate });
	if (windowMs >= RATE_WINDOW_MS) rollRateWindow();
	return rate;
}

/** Reset the rate window + gap ring. Called by the 1-second summary and tests. */
function rollRateWindow(): void {
	rateWindowStartMs = performance.now();
	windowArrivals = 0;
	windowCoalesced = 0;
	windowUploads = 0;
}

/** Record one successful upload and the gap that preceded it. */
function notePresent(): void {
	const now = performance.now();
	if (lastPresentAtMs > 0) {
		presentGaps[presentGapCursor] = now - lastPresentAtMs;
		presentGapCursor = (presentGapCursor + 1) % PRESENT_GAP_RING;
		if (presentGapSamples < PRESENT_GAP_RING) presentGapSamples++;
	}
	lastPresentAtMs = now;
	windowUploads += 1;
}

function resetRateState(): void {
	presentGapCursor = 0;
	presentGapSamples = 0;
	lastPresentAtMs = 0;
	presentGaps.fill(0);
	rateWindowStartMs = performance.now();
	windowArrivals = 0;
	windowCoalesced = 0;
	windowUploads = 0;
}

export function getSharedPreviewStats(): SharedPreviewStats {
	return {
		received: receivedCount,
		uploaded: uploadedCount,
		presented: presentedCount,
		released: releasedCount,
		coalesced: coalescedCount,
		errors: errorCount,
		bridge: bridgeState,
	};
}

/** Test-only reset for module counters and bridge state. */
export function __resetSharedPreviewForTests(): void {
	receivedCount = 0;
	uploadedCount = 0;
	presentedCount = 0;
	releasedCount = 0;
	coalescedCount = 0;
	errorCount = 0;
	pending = null;
	lastKey = null;
	lastMetadata = null;
	active = false;
	uploadScheduled = false;
	canvases.clear();
	changeListeners.clear();
	bridgeState = "uninstalled";
	bridgeWarned = false;
	resetRateState();
}

// The time (ms since epoch) when the current pending frame was received,
// so the scheduler can choose between immediate upload (thread busy) and
// RAF coalescing (thread free).
let pendingReceiveTime: number = 0;

/** The subset of `window.chrome.webview` this bridge uses. */
export interface WebView2SharedBufferEvent {
	getBuffer(): ArrayBuffer;
	additionalData: unknown;
}

export interface WebView2Host {
	addEventListener(
		type: "sharedbufferreceived",
		listener: (event: WebView2SharedBufferEvent) => void,
	): void;
	removeEventListener(
		type: "sharedbufferreceived",
		listener: (event: WebView2SharedBufferEvent) => void,
	): void;
	releaseBuffer(buffer: ArrayBuffer): void;
}

/**
 * Resolve the WebView2 shared-buffer host, recording WHY it was rejected.
 *
 * The distinction matters: a shell whose COM post succeeds is counting a
 * delivery that a page without a listener can never observe, so the install
 * outcome has to be reportable rather than an anonymous no-op.
 */
function getWebView2Host(): WebView2Host | null {
	if (typeof window === "undefined") {
		bridgeState = "host-missing";
		return null;
	}
	const webview = (
		window as unknown as { chrome?: { webview?: Partial<WebView2Host> } }
	).chrome?.webview;
	if (!webview) {
		bridgeState = "host-missing";
		return null;
	}
	if (
		typeof webview.addEventListener !== "function" ||
		typeof webview.removeEventListener !== "function" ||
		typeof webview.releaseBuffer !== "function"
	) {
		bridgeState = "host-incomplete";
		return null;
	}
	return webview as WebView2Host;
}

/** Newest frame waiting for upload, or `null` when the bridge is idle. */
let pending: {
	buffer: ArrayBuffer;
	metadata: SharedPreviewFrameMetadata;
} | null = null;
/** `(sequence, ringSequence)` of the newest accepted frame. */
let lastKey: { sequence: number; ringSequence: number } | null = null;
/** Descriptor of the newest accepted frame (evidence for the readout). */
let lastMetadata: SharedPreviewFrameMetadata | null = null;
/** True once a shared frame has arrived and no fallback/error cleared it. */
let active = false;
/**
 * The registered persistent canvases.
 *
 * There is normally exactly ONE program monitor, but a compare view mounts
 * two surfaces (the original half and the graded half) and BOTH must show
 * the frame. A single slot would let the second registration steal the
 * frames from the first — the un-upgraded half would go black — so the
 * registry is a set and every registered canvas receives every frame.
 */
const canvases = new Set<HTMLCanvasElement>();
let uploadScheduled = false;
let installed = false;
let hostListener: ((event: WebView2SharedBufferEvent) => void) | null = null;

const changeListeners = new Set<() => void>();

function notifyChanged(): void {
	for (const listener of [...changeListeners]) listener();
}

/** Observe shared-surface activation (and skip-list changes — never per-frame arrivals). */
export function subscribeSharedPreviewChange(listener: () => void): () => void {
	changeListeners.add(listener);
	return () => {
		changeListeners.delete(listener);
	};
}

/** True while the shared surface owns the program monitor. */
export function getSharedPreviewActive(): boolean {
	return active;
}

/** Skip list of the newest shared frame, for the execution readout. */
export function getSharedPreviewEvidence(): {
	skipped_sources?: string[];
} | null {
	return lastMetadata ? { skipped_sources: lastMetadata.skippedSources } : null;
}

function setActive(next: boolean): void {
	if (active === next) return;
	active = next;
	notifyChanged();
}

function releaseBuffer(buffer: ArrayBuffer): void {
	try {
		getWebView2Host()?.releaseBuffer(buffer);
		releasedCount += 1;
	} catch {
		errorCount += 1;
	}
}

/** Newer iff its `(sequence, ringSequence)` orders after the last accepted. */
function isNewerThanLast(metadata: SharedPreviewFrameMetadata): boolean {
	if (!lastKey) return true;
	return (
		metadata.sequence > lastKey.sequence ||
		(metadata.sequence === lastKey.sequence &&
			metadata.ringSequence > lastKey.ringSequence)
	);
}

function scheduleUpload(): void {
	// Immediate upload if the pending frame has been waiting for > 1 frame period
	// (33 ms at 30 fps). This prevents frames from piling up when the RAF loop
	// is blocked, while still using RAF coalescing when the thread is free.
	if (uploadScheduled || !pending || canvases.size === 0) return;
	if (performance.now() - pendingReceiveTime > 33) {
		flushPending();
		return;
	}
	if (typeof requestAnimationFrame !== "function") return;
	uploadScheduled = true;
	requestAnimationFrame(() => {
		uploadScheduled = false;
		flushPending();
	});
}

/** Upload the newest pending frame; older arrivals were already released. */
function flushPending(): void {
	const job = pending;
	pending = null;
	if (!job || canvases.size === 0) {
		pending = job;
		return;
	}
	// Probe-gated bracket: the upload (texSubImage2D + drawArrays) is a GPU/JS
	// call on the main thread, so it is a candidate for a long task and must be
	// attributable. Off by default, in which case this is one boolean read.
	markSpan("preview.shared.upload", () => {
		// Every registered surface gets the frame: a compare view mounts two
		// monitors (original + graded) and both must show the same frame.
		let delivered = 0;
		for (const target of [...canvases]) {
			if (
				uploadSharedPreviewFrame(target, job.buffer, job.metadata)
			) {
				delivered += 1;
			} else {
				errorCount += 1;
			}
		}
		if (delivered > 0) {
			uploadedCount += 1;
			presentedCount += 1;
			notePresent();
			setActive(true);
		} else {
			setActive(false);
		}
	});
	releaseBuffer(job.buffer);
}

function onSharedBuffer(event: WebView2SharedBufferEvent): void {
	let buffer: ArrayBuffer | null = null;
	try {
		buffer = event.getBuffer();
	} catch {
		errorCount += 1;
		return;
	}
	if (!(buffer instanceof ArrayBuffer)) {
		errorCount += 1;
		return;
	}
	const metadata = parseSharedPreviewMetadata(event.additionalData);
	if (!metadata) {
		errorCount += 1;
		releaseBuffer(buffer);
		return;
	}
	receivedCount += 1;
	windowArrivals += 1;
	if (!isNewerThanLast(metadata)) {
		coalescedCount += 1;
		windowCoalesced += 1;
		releaseBuffer(buffer);
		return;
	}
	// Newest wins: the pending frame (if any) is shed before upload, so the
	// bridge holds at most one frame and a slow page lowers the frame rate
	// instead of queueing latency.
	if (pending) {
		coalescedCount += 1;
		windowCoalesced += 1;
		releaseBuffer(pending.buffer);
	}
	pending = { buffer, metadata };
	pendingReceiveTime = performance.now();
	lastKey = {
		sequence: metadata.sequence,
		ringSequence: metadata.ringSequence,
	};
	// The skip list is a project/media fact, not a frame: it changes when a
	// clip resolves (or is removed), rarely — and it is exactly what a black
	// monitor needs attributed to. Notifying on that CHANGE (never per
	// arrival) keeps a consumer badge honest without reopening the per-frame
	// path this bridge deliberately avoids.
	const skipsChanged =
		(lastMetadata?.skippedSources ?? []).join("\u0001") !==
		(metadata.skippedSources ?? []).join("\u0001");
	lastMetadata = metadata;
	setActive(true);
	if (skipsChanged) notifyChanged();
	scheduleUpload();
}

/**
 * Attach the `sharedbufferreceived` listener. Idempotent; a no-op without a
 * WebView2 host. The `onChange` callback fires on activation changes so the
 * mirror can wake its subscribers once per surface flip — never per frame.
 */
export function installSharedPreviewBridge(onChange?: () => void): () => void {
	if (installed) return uninstallSharedPreviewBridge;
	const host = getWebView2Host();
	if (!host) {
		if (!bridgeWarned) {
			bridgeWarned = true;
			console.warn(
				`[octavius] shared preview bridge NOT installed (${bridgeState}); ` +
					"the shell will post shared buffers this page cannot observe",
			);
		}
		return () => {};
	}
	installed = true;
	bridgeState = "installed";
	const notify = onChange ? () => onChange() : () => {};
	const stop = subscribeSharedPreviewChange(notify);
	hostListener = (event) => onSharedBuffer(event);
	host.addEventListener("sharedbufferreceived", hostListener);
	return () => {
		stop();
		uninstallSharedPreviewBridge();
	};
}

/** Detach the listener, drop the pending frame, and clear the surface. */
export function uninstallSharedPreviewBridge(): void {
	if (hostListener) {
		try {
			getWebView2Host()?.removeEventListener(
				"sharedbufferreceived",
				hostListener,
			);
		} catch {
			// Best effort: the webview may already be gone.
		}
		hostListener = null;
	}
	if (pending) {
		releaseBuffer(pending.buffer);
		pending = null;
	}
	lastKey = null;
	lastMetadata = null;
	installed = false;
	bridgeState = "uninstalled";
	setActive(false);
}

/**
 * A PNG fallback frame arrived: the shared surface is stale, so clear it
 * and let the fallback paint. Called at most once per fallback frame, and
 * fallback frames are rare by design.
 */
export function noteSharedPreviewFallback(): void {
	if (!active && !pending) return;
	if (pending) {
		releaseBuffer(pending.buffer);
		pending = null;
	}
	for (const target of [...canvases]) clearSharedPreviewCanvas(target);
	setActive(false);
}

/** Deactivate without touching fallback state (gate close / teardown). */
export function deactivateSharedPreview(): void {
	if (pending) {
		releaseBuffer(pending.buffer);
		pending = null;
	}
	setActive(false);
}

/**
 * Register the persistent program-monitor canvas. The ref callback form
 * (`ref={registerSharedPreviewCanvas}`) registers on mount; a pending frame
 * uploads as soon as a canvas exists.
 *
 * More than one canvas may be registered at a time (a compare view mounts
 * an original surface and a graded surface); every registered canvas
 * receives every frame. Unmounting a canvas must go through
 * `unregisterSharedPreviewCanvas` with the element itself — React's ref
 * callback only hands back `null` on unmount, which says nothing about
 * WHICH canvas went away.
 */
export function registerSharedPreviewCanvas(
	next: HTMLCanvasElement | null,
): void {
	if (!next) return;
	if (canvases.has(next)) return;
	canvases.add(next);
	next.addEventListener("webglcontextlost", onContextLost);
	scheduleUpload();
}

/**
 * Drop a canvas from the registry. The canvas keeps its last frame; the
 * next frame simply stops arriving.
 */
export function unregisterSharedPreviewCanvas(
	target: HTMLCanvasElement,
): void {
	if (!canvases.delete(target)) return;
	target.removeEventListener("webglcontextlost", onContextLost);
}

function onContextLost(event: Event): void {
	event.preventDefault();
	errorCount += 1;
	canvasStates.delete(event.target as HTMLCanvasElement);
	setActive(false);
}

// ---------------------------------------------------------------------------
// Persistent WebGL2 presentation — one context, one texture, updated in place
// ---------------------------------------------------------------------------

interface SharedCanvasState {
	gl: WebGL2RenderingContext;
	texture: WebGLTexture;
	/** True once the texture has been allocated at the canvas's size. */
	allocated: boolean;
}

const canvasStates = new WeakMap<object, SharedCanvasState>();

const SHARED_VERT =
	"attribute vec2 aPos;varying vec2 vUV;" +
	"void main(){vUV=vec2((aPos.x+1.0)*0.5,(aPos.y+1.0)*0.5);gl_Position=vec4(aPos,0.0,1.0);}";
const SHARED_FRAG =
	"precision mediump float;varying vec2 vUV;uniform sampler2D uTex;" +
	"void main(){gl_FragColor=texture2D(uTex,vUV);}";

function compileShader(
	gl: WebGL2RenderingContext,
	type: number,
	source: string,
): WebGLShader | null {
	const shader = gl.createShader(type);
	if (!shader) return null;
	gl.shaderSource(shader, source);
	gl.compileShader(shader);
	if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
		gl.deleteShader(shader);
		return null;
	}
	return shader;
}

function createCanvasState(
	canvas: HTMLCanvasElement,
): SharedCanvasState | null {
	const gl = canvas.getContext("webgl2", {
		alpha: true,
		antialias: false,
		depth: false,
		stencil: false,
		preserveDrawingBuffer: false,
	}) as WebGL2RenderingContext | null;
	if (!gl) return null;
	const vert = compileShader(gl, gl.VERTEX_SHADER, SHARED_VERT);
	const frag = compileShader(gl, gl.FRAGMENT_SHADER, SHARED_FRAG);
	if (!vert || !frag) return null;
	const program = gl.createProgram();
	if (!program) return null;
	gl.attachShader(program, vert);
	gl.attachShader(program, frag);
	gl.linkProgram(program);
	// The program owns the compiled shader objects once they are attached and
	// linked; releasing them here frees the shader slots without touching the
	// linked program.
	gl.deleteShader(vert);
	gl.deleteShader(frag);
	if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
		gl.deleteProgram(program);
		return null;
	}
	gl.useProgram(program);
	const positions = new Float32Array([-1, -1, 3, -1, -1, 3]);
	const positionBuffer = gl.createBuffer();
	gl.bindBuffer(gl.ARRAY_BUFFER, positionBuffer);
	gl.bufferData(gl.ARRAY_BUFFER, positions, gl.STATIC_DRAW);
	const location = gl.getAttribLocation(program, "aPos");
	gl.enableVertexAttribArray(location);
	gl.vertexAttribPointer(location, 2, gl.FLOAT, false, 0, 0);
	const texture = gl.createTexture();
	if (!texture) return null;
	gl.bindTexture(gl.TEXTURE_2D, texture);
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
	gl.uniform1i(gl.getUniformLocation(program, "uTex"), 0);
	return { gl, texture, allocated: false };
}

/**
 * Upload one shared frame into the canvas's persistent texture and draw it.
 * Returns `false` when the frame must be dropped (bad plan, lost context).
 * The caller releases the buffer after this returns: `texImage2D` copies
 * synchronously, so release-after-upload cannot tear.
 */
export function uploadSharedPreviewFrame(
	canvas: HTMLCanvasElement,
	buffer: ArrayBuffer,
	metadata: SharedPreviewFrameMetadata,
): boolean {
	const plan = sharedUploadPlan(metadata, buffer.byteLength);
	if (!plan) return false;
	let state = canvasStates.get(canvas);
	if (!state) {
		const created = createCanvasState(canvas);
		if (!created) return false;
		canvasStates.set(canvas, created);
		state = created;
	}
	const { gl, texture } = state;
	if (gl.isContextLost()) return false;
	let view: Uint8Array;
	try {
		view = new Uint8Array(buffer, 0, plan.bytesNeeded);
	} catch {
		return false;
	}
	try {
		// A resize reallocates the texture; steady-state frames sub-upload
		// into the persistent allocation — no per-frame allocation.
		const resized =
			canvas.width !== metadata.width || canvas.height !== metadata.height;
		if (resized) {
			canvas.width = metadata.width;
			canvas.height = metadata.height;
			state.allocated = false;
		}
		gl.viewport(0, 0, metadata.width, metadata.height);
		gl.bindTexture(gl.TEXTURE_2D, texture);
		gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 1);
		gl.pixelStorei(gl.UNPACK_ROW_LENGTH, plan.rowLength);
		if (state.allocated) {
			gl.texSubImage2D(
				gl.TEXTURE_2D,
				0,
				0,
				0,
				metadata.width,
				metadata.height,
				gl.RGBA,
				gl.UNSIGNED_BYTE,
				view,
			);
		} else {
			gl.texImage2D(
				gl.TEXTURE_2D,
				0,
				gl.RGBA,
				metadata.width,
				metadata.height,
				0,
				gl.RGBA,
				gl.UNSIGNED_BYTE,
				view,
			);
			state.allocated = true;
		}
		gl.drawArrays(gl.TRIANGLES, 0, 3);
		return true;
	} catch {
		return false;
	} finally {
		try {
			gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 0);
			gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 0);
		} catch {
			// A lost context throws on pixel-store reset; the upload already
			// reported its outcome above.
		}
	}
}

/** Clear the canvas to transparent without touching GL state lifetime. */
export function clearSharedPreviewCanvas(canvas: HTMLCanvasElement): void {
	const state = canvasStates.get(canvas);
	if (!state || state.gl.isContextLost()) return;
	state.gl.clearColor(0, 0, 0, 0);
	state.gl.clear(state.gl.COLOR_BUFFER_BIT);
}
