/**
 * Remembered capture choices: frame rate, microphone, system audio and the
 * pre-roll countdown.
 *
 * These are app-level preferences, not project data — they survive closing the
 * dialog and opening a different project, and they never travel inside a clip.
 * Storage is injected so the parser is testable without a browser, and every
 * read repairs rather than rejects: a corrupt entry must not stop recording.
 */

export const NO_MIC = "none";

export type RecordingFps = "30" | "60";
export type CountdownSeconds = 0 | 3 | 5 | 10;
export type MotionPresetId = "subtle" | "balanced" | "bold";
export type RecordingAspect = "native" | "16:9" | "9:16" | "1:1";

export interface RecordingPreferences {
	fps: RecordingFps;
	/** DirectShow device name, or {@link NO_MIC}. */
	microphone: string;
	systemAudio: boolean;
	countdown: CountdownSeconds;
	/** Place zooms over the take's clicks as soon as it is ingested. */
	autoApplyZooms: boolean;
	/** Native camera treatment; Rust owns the motion for each id. */
	motionPreset: MotionPresetId;
	/** Output format applied to the project canvas. */
	aspectRatio: RecordingAspect;
}

export const DEFAULT_RECORDING_PREFERENCES: RecordingPreferences = {
	fps: "60",
	microphone: NO_MIC,
	systemAudio: false,
	countdown: 3,
	autoApplyZooms: true,
	motionPreset: "balanced",
	aspectRatio: "native",
};

export const COUNTDOWN_CHOICES: readonly CountdownSeconds[] = [0, 3, 5, 10];

const STORAGE_KEY = "octavius-recording-preferences";

/** The slice of `localStorage` this module needs. */
export interface PreferenceStorage {
	getItem(key: string): string | null;
	setItem(key: string, value: string): void;
}

function browserStorage(): PreferenceStorage | null {
	try {
		return typeof window === "undefined" ? null : window.localStorage;
	} catch {
		return null;
	}
}

export function asFps(value: unknown): RecordingFps {
	return value === "60" ? "60" : "30";
}

export function asCountdown(value: unknown): CountdownSeconds {
	return COUNTDOWN_CHOICES.includes(value as CountdownSeconds)
		? (value as CountdownSeconds)
		: 0;
}

export function asMotionPreset(value: unknown): MotionPresetId {
	return value === "subtle" || value === "bold" ? value : "balanced";
}

export function asRecordingAspect(value: unknown): RecordingAspect {
	return value === "16:9" || value === "9:16" || value === "1:1"
		? value
		: "native";
}

/** Repair an untrusted value (stored JSON, a patch) into usable preferences. */
export function parseRecordingPreferences(value: unknown): RecordingPreferences {
	if (typeof value !== "object" || value === null) {
		return { ...DEFAULT_RECORDING_PREFERENCES };
	}
	const record = value as Record<string, unknown>;
	return {
		fps: asFps(record.fps),
		microphone:
			typeof record.microphone === "string" && record.microphone.length > 0
				? record.microphone
				: NO_MIC,
		systemAudio: record.systemAudio === true,
		countdown: asCountdown(record.countdown),
		// Default on: an older entry without the key keeps the current default.
		autoApplyZooms: record.autoApplyZooms !== false,
		motionPreset: asMotionPreset(record.motionPreset),
		aspectRatio: asRecordingAspect(record.aspectRatio),
	};
}

export function readRecordingPreferences(
	storage: PreferenceStorage | null = browserStorage(),
): RecordingPreferences {
	if (!storage) return { ...DEFAULT_RECORDING_PREFERENCES };
	try {
		const raw = storage.getItem(STORAGE_KEY);
		return raw
			? parseRecordingPreferences(JSON.parse(raw))
			: { ...DEFAULT_RECORDING_PREFERENCES };
	} catch {
		return { ...DEFAULT_RECORDING_PREFERENCES };
	}
}

export function writeRecordingPreferences(
	preferences: RecordingPreferences,
	storage: PreferenceStorage | null = browserStorage(),
): void {
	if (!storage) return;
	try {
		storage.setItem(STORAGE_KEY, JSON.stringify(preferences));
	} catch {
		// A full or blocked storage must not break the recording dialog.
	}
}
