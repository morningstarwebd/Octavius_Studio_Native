/**
 * bridge/native-recording-client.ts
 *
 * Typed client for the native screen-capture surface
 * (`apps/desktop/src-tauri/src/commands/recording.rs`).
 *
 * ── Contract ──
 *
 * - Command strings stay literal inside `invoke` calls so the bridge-wiring
 *   gate can see every surface (`verify/bridge-wiring-gate.mjs`).
 * - Off-shell (`invokeNative` returns `null`) every leg resolves `null` and
 *   issues nothing — the web build never pretends it can record a screen.
 * - Lifecycle commands answer `Result<T, RecordingError>` on Rust, so a
 *   rejection IS the typed error. `createNativeRecordingClient` converts it
 *   into an outcome value here, once, instead of every caller re-parsing the
 *   rejection shape (which differs between Tauri versions).
 * - The native session is the authority on phase, elapsed time and output
 *   path. The UI projection lives in `recordly/model/recording-session.ts`.
 */

import { invokeNative } from "./native-event-bridge";

/** Injectable IPC entry point, so the client is testable without Tauri. */
export type NativeInvoke = <T>(
	command: string,
	args?: Record<string, unknown>,
) => Promise<T> | null;

/** A camera treatment compiled into Rust (`MotionPresetInfo`). */
export interface NativeMotionPresetInfo {
	id: "subtle" | "balanced" | "bold";
	label: string;
	description: string;
}

/** One generated key (`GeneratedKeyframe`). */
export interface NativeGeneratedKeyframe {
	id: string;
	timeMs: number;
	value: number;
	interpolation: string;
	presetId?: string;
	source: string;
}

/** One canonical transform track (`GeneratedKeyframeTrack`). */
export interface NativeGeneratedKeyframeTrack {
	property: string;
	defaultValue: number;
	keyframes: NativeGeneratedKeyframe[];
}

/** Sparse keyframes computed natively at stop (`GeneratedKeyframes`). */
export interface NativeGeneratedKeyframes {
	tracks: NativeGeneratedKeyframeTrack[];
}

/** What the shell can actually capture (`RecordingCapabilities`). */
export interface NativeRecordingCapabilities {
	platform: string;
	nativeCapture: boolean;
	/** "display", "window" and/or "area", as offered by the picker. */
	sourceKinds: string[];
	pauseResume: boolean;
	cursorTelemetry: boolean;
	microphone: boolean;
	systemAudio: boolean;
	audioDeviceCount: number;
	/** Camera treatments Rust can generate; drives the preset picker. */
	motionPresets: NativeMotionPresetInfo[];
	/** Why capture is unavailable, when it is. */
	reason: string | null;
}

/** One selectable capture source (`RecordingSource`). */
export interface NativeRecordingSource {
	/** Opaque id, re-validated at start ("display:0", "window:0x1a2b"). */
	id: string;
	/** "display" | "window". */
	kind: string;
	title: string;
	/** Process name for window sources, when resolvable. */
	appName: string | null;
	x: number;
	y: number;
	width: number;
	height: number;
	/** OS-reported DPI scale (1.0 = 96 dpi). */
	scaleFactor: number;
	displayId: string | null;
}

/** A capture rectangle in physical screen pixels (`CaptureRect`). */
export interface NativeCaptureRect {
	x: number;
	y: number;
	width: number;
	height: number;
}

/** Start payload (`StartRequest`). */
export interface NativeStartRequest {
	/** Source id from {@link NativeRecordingClient.sources}, or "area". */
	sourceId: string;
	/** Required when `sourceId` is "area". */
	area?: NativeCaptureRect;
	fps?: number;
	/** dshow device name from {@link NativeRecordingClient.audioDevices}. */
	microphone?: string;
	/** Refused with a typed error when unavailable — never dropped. */
	systemAudio?: boolean;
	/** Camera treatment used at stop to generate zoom/pan keyframes. */
	motionPreset?: string;
	/** Output format applied to the project canvas at ingest. */
	aspectRatio?: string;
}

/** One cursor telemetry sample (`CursorSample`). */
export interface NativeCursorSample {
	timeMs: number;
	cx: number;
	cy: number;
	/** "move" | "click" | "double-click" | "right-click" | "middle-click". */
	interaction?: string;
}

/** Lifecycle snapshot (`RecordingStatus`). */
export interface NativeRecordingStatus {
	sessionId: string | null;
	/** "idle" | "requesting" | "capturing" | "paused" | "stopping" | … */
	state: string;
	elapsedMs: number;
	outputPath: string | null;
	error: string | null;
}

/** One paused span of the session clock (`PauseInterval`), wall-clock ms. */
export interface NativePauseInterval {
	startMs: number;
	endMs: number;
}

/** The finished capture (`RecordingResult`). */
export interface NativeRecordingResult {
	sessionId: string;
	/** Temporary file; ingest copies it into project storage, then discards. */
	outputPath: string;
	durationMs: number;
	width: number;
	height: number;
	fps: number;
	sourceKind: string;
	sourceId: string;
	cursor: NativeCursorSample[];
	/** Empty when the take was never paused; the media already excludes them. */
	pauseIntervals: NativePauseInterval[];
	audio: boolean;
	/** Sparse transform keyframes generated natively from this take's clicks. */
	keyframes: NativeGeneratedKeyframes;
	aspectRatio: string | null;
	warnings: string[];
}

/**
 * A session's diagnostics bundle (`RecordingDiagnostics`). The encoder log is
 * copied out of the temporary capture directory before ingest discards it, so
 * a failed take can still be reported afterwards.
 */
export interface NativeRecordingDiagnostics {
	sessionId: string | null;
	state: string;
	error: string | null;
	outputPath: string | null;
	logPath: string | null;
	/** Tail of the preserved encoder log; empty when none was written. */
	log: string;
	warnings: string[];
	platform: string;
}

/** Stable typed failure (`RecordingError`). */
export interface NativeRecordingError {
	/** "unsupported" | "invalid-state" | "invalid-input" | … | "finalize-failed". */
	code: string;
	message: string;
}

/** Data-or-error settlement for commands whose failure is a product outcome. */
export type RecordingOutcome<T> =
	| { ok: true; value: T }
	| { ok: false; error: NativeRecordingError };

const IPC_FAILED = "ipc-failed";

/**
 * Normalise anything a rejected command can throw into `RecordingError`.
 * Tauri rejects with the serialised Rust error, which is already
 * `{ code, message }`; everything else (a dropped callback, a string throw)
 * becomes an `ipc-failed` error rather than escaping untyped.
 */
export function toRecordingError(reason: unknown): NativeRecordingError {
	if (
		typeof reason === "object" &&
		reason !== null &&
		typeof (reason as { code?: unknown }).code === "string" &&
		typeof (reason as { message?: unknown }).message === "string"
	) {
		const { code, message } = reason as NativeRecordingError;
		return { code, message };
	}
	if (reason instanceof Error)
		return { code: IPC_FAILED, message: reason.message };
	return { code: IPC_FAILED, message: String(reason) };
}

/** The capture surface. Every leg resolves `null` when off-shell. */
export interface NativeRecordingClient {
	capabilities(): Promise<NativeRecordingCapabilities | null>;
	sources(): Promise<RecordingOutcome<NativeRecordingSource[]> | null>;
	audioDevices(): Promise<string[] | null>;
	start(
		request: NativeStartRequest,
	): Promise<RecordingOutcome<NativeRecordingStatus> | null>;
	pause(): Promise<RecordingOutcome<NativeRecordingStatus> | null>;
	resume(): Promise<RecordingOutcome<NativeRecordingStatus> | null>;
	/** Finalises and concatenates; resolves the finished capture. */
	stop(): Promise<RecordingOutcome<NativeRecordingResult> | null>;
	cancel(): Promise<RecordingOutcome<NativeRecordingStatus> | null>;
	status(): Promise<NativeRecordingStatus | null>;
	/** Deletes the temporary capture dir; false for unknown/already discarded. */
	discard(sessionId: string): Promise<boolean | null>;
	/** Diagnostics for the live or most recent session; `invalid-state` before any run. */
	diagnostics(): Promise<RecordingOutcome<NativeRecordingDiagnostics> | null>;
	/** Saves the report to a chosen file; `value: null` means cancelled. */
	saveDiagnostics(): Promise<RecordingOutcome<string | null> | null>;
}

/** Turn a nullable pending command into a typed outcome (or `null` off-shell). */
function asOutcome<T>(
	pending: Promise<T> | null,
): Promise<RecordingOutcome<T> | null> {
	if (!pending) return Promise.resolve(null);
	return pending.then(
		(value): RecordingOutcome<T> => ({ ok: true, value }),
		(reason: unknown): RecordingOutcome<T> => ({
			ok: false,
			error: toRecordingError(reason),
		}),
	);
}

/** Resolve-or-null for commands with no typed failure mode. */
function asValue<T>(pending: Promise<T> | null): Promise<T | null> {
	return pending ?? Promise.resolve(null);
}

/**
 * Build the client over an injectable `invoke`.
 *
 * Literals stay directly inside the invoke calls: the bridge-wiring gate
 * scans source text for `invoke("<command>")`.
 */
export function createNativeRecordingClient(
	invoke: NativeInvoke,
): NativeRecordingClient {
	return {
		capabilities: () =>
			asValue(
				invoke<NativeRecordingCapabilities>("octavius_recording_capabilities"),
			),

		sources: () =>
			asOutcome(invoke<NativeRecordingSource[]>("octavius_recording_sources")),

		audioDevices: () =>
			asValue(invoke<string[]>("octavius_recording_audio_devices")),

		// The whole request travels as one camelCase argument (`request`).
		start: (request: NativeStartRequest) =>
			asOutcome(
				invoke<NativeRecordingStatus>("octavius_recording_start", {
					request: request as unknown as Record<string, unknown>,
				}),
			),

		pause: () =>
			asOutcome(invoke<NativeRecordingStatus>("octavius_recording_pause")),

		resume: () =>
			asOutcome(invoke<NativeRecordingStatus>("octavius_recording_resume")),

		stop: () =>
			asOutcome(invoke<NativeRecordingResult>("octavius_recording_stop")),

		cancel: () =>
			asOutcome(invoke<NativeRecordingStatus>("octavius_recording_cancel")),

		status: () =>
			asValue(invoke<NativeRecordingStatus>("octavius_recording_status")),

		// `session_id` on Rust; camelCase from JS.
		discard: (sessionId: string) =>
			asValue(invoke<boolean>("octavius_recording_discard", { sessionId })),

		diagnostics: () =>
			asOutcome(
				invoke<NativeRecordingDiagnostics>("octavius_recording_diagnostics"),
			),

		// A cancelled save dialog resolves `null`; that is success, not a failure.
		saveDiagnostics: () =>
			asOutcome(invoke<string | null>("octavius_recording_save_diagnostics")),
	};
}

/** The client bound to the real IPC entry point. */
export const nativeRecordingClient: NativeRecordingClient =
	createNativeRecordingClient(invokeNative);
