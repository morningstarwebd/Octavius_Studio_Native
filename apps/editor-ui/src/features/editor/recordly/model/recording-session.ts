/**
 * model/recording-session.ts
 *
 * A UI projection of the capture lifecycle. The native session in
 * `apps/desktop/src-tauri/src/recording/session/mod.rs` is the authority: it
 * owns the ffmpeg process, the clock and the transition table, and every command
 * returns the status it reached. This module only answers two questions the
 * dialog needs — "which buttons are legal right now?" and "what does the
 * elapsed clock read?" — from a phase the native side already reported, plus a
 * pure mirror helper so a status event and a command reply cannot disagree.
 *
 * No capture logic lives here, and the phase list is copied verbatim from the
 * Rust enum (`Phase`) so a string can travel both ways without a mapping table.
 */

export const RECORDING_PHASES = [
	"idle",
	"requesting",
	"capturing",
	"paused",
	"stopping",
	"completed",
	"cancelled",
	"failed",
] as const;

export type RecordingPhase = (typeof RECORDING_PHASES)[number];

/** The replayable part of a `RecordingStatus` wire payload. */
export interface RecordingSessionState {
	phase: RecordingPhase;
	sessionId: string | null;
	/** Media-clock elapsed, paused spans excluded. */
	elapsedMs: number;
	error: string | null;
}

export const INITIAL_RECORDING_SESSION: RecordingSessionState = {
	phase: "idle",
	sessionId: null,
	elapsedMs: 0,
	error: null,
};

/** Which lifecycle action a phase accepts. Mirrors the Rust command guards. */
export interface RecordingActionAvailability {
	start: boolean;
	pause: boolean;
	resume: boolean;
	stop: boolean;
	cancel: boolean;
}

export function recordingActions(
	phase: RecordingPhase,
): RecordingActionAvailability {
	switch (phase) {
		case "idle":
		case "completed":
		case "cancelled":
		case "failed":
			return {
				start: true,
				pause: false,
				resume: false,
				stop: false,
				cancel: phase !== "idle",
			};
		case "requesting":
			return {
				start: false,
				pause: false,
				resume: false,
				stop: false,
				cancel: true,
			};
		case "capturing":
			return {
				start: false,
				pause: true,
				resume: false,
				stop: true,
				cancel: true,
			};
		case "paused":
			return {
				start: false,
				pause: false,
				resume: true,
				stop: true,
				cancel: true,
			};
		case "stopping":
			return {
				start: false,
				pause: false,
				resume: false,
				stop: false,
				cancel: false,
			};
	}
}

/** True once the take is over and the dialog may show its outcome. */
export function isTerminalPhase(phase: RecordingPhase): boolean {
	return phase === "completed" || phase === "cancelled" || phase === "failed";
}

/** A status payload from `native-recording-client`; `state` is validated here. */
export interface NativeRecordingStatusLike {
	sessionId: string | null;
	state: string;
	elapsedMs: number;
	error: string | null;
	outputPath: string | null;
}

function isRecordingPhase(value: string): value is RecordingPhase {
	return (RECORDING_PHASES as readonly string[]).includes(value);
}

/**
 * Adopt a native status as the next UI state. The native side is never
 * second-guessed: an unknown-looking phase would be a wire-contract break and
 * is refused rather than swallowed.
 */
export function applyNativeStatus(
	status: NativeRecordingStatusLike,
): RecordingSessionState {
	if (!isRecordingPhase(status.state)) {
		throw new Error(
			`native recording reported an unknown phase: ${String(status.state)}`,
		);
	}
	return {
		phase: status.state,
		sessionId: status.sessionId,
		elapsedMs: Number.isFinite(status.elapsedMs)
			? Math.max(0, status.elapsedMs)
			: 0,
		error: status.error,
	};
}

/** `mm:ss` (or `h:mm:ss` past an hour) for the recording HUD. */
export function formatElapsed(elapsedMs: number): string {
	const totalSeconds = Math.max(0, Math.floor(elapsedMs / 1000));
	const seconds = totalSeconds % 60;
	const minutes = Math.floor(totalSeconds / 60) % 60;
	const hours = Math.floor(totalSeconds / 3600);
	const pad = (value: number) => String(value).padStart(2, "0");
	return hours > 0
		? `${hours}:${pad(minutes)}:${pad(seconds)}`
		: `${pad(minutes)}:${pad(seconds)}`;
}
