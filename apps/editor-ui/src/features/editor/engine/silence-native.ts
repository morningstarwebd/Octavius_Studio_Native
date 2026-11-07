/**
 * engine/silence-native.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Native measurement adapter for Auto Cut Silence.
 *
 * The speech-island decision logic is pure TypeScript (silence-detection.ts),
 * but the ENERGY it consumes must come from the Rust analysis engine — the
 * same decoder playback and export use. This module:
 *
 *   1. resolves a clip's stored asset path (nativePath / filesystem src),
 *   2. asks `octavius_audio_analyze` for the finest waveform envelope,
 *   3. folds the envelope into ≈30ms RMS windows.
 *
 * There is deliberately NO browser decode fallback. Off-shell (or a clip with
 * no native-stored asset) raises a typed `NativeAudioUnsupportedError`; the UI
 * must surface that instead of silently measuring different samples.
 */

import {
	nativeAudioAnalysisClient,
	type AnalysisOptions,
	type AudioAnalysisReport,
} from "../bridge/native-audio-analysis-client";
import { NativeAudioUnsupportedError } from "../bridge/native-audio-errors";
import { engineStore } from "./engine-core";
import {
	ANALYSIS_WINDOW_MS,
	energyWindowsFromAnalysis,
	peakEnvelopeFromAnalysis,
	type SpeechEnergyWindows,
} from "./silence-detection";

/** Minimal clip shape needed to locate its native asset. */
export interface NativeAssetClipLike {
	assetId?: string;
	details?: Record<string, unknown>;
}

/** A filesystem path, as opposed to a browser/asset URL. */
function isFilesystemPath(value: string): boolean {
	return (
		value.startsWith("/") ||
		/^[A-Za-z]:[\\/]/.test(value) ||
		value.startsWith("\\\\")
	);
}

/**
 * The clip's native-stored asset path, or null when none is available.
 *
 * Priority: an explicit `details.nativePath`, a filesystem `details.src`
 * (native resolution rewrites `src` to the real file), then the linked
 * upload's `nativePath`.
 */
export function resolveClipNativePath(clip: NativeAssetClipLike): string | null {
	const details = clip.details ?? {};
	const nativePath = details.nativePath;
	if (typeof nativePath === "string" && nativePath.trim()) {
		return nativePath.trim();
	}
	const src = details.src;
	if (typeof src === "string" && isFilesystemPath(src)) {
		return src;
	}
	if (clip.assetId) {
		try {
			const uploads = engineStore.getState().uploads as
				| Array<{ id?: string; nativePath?: string }>
				| undefined;
			const upload = uploads?.find((u) => u.id === clip.assetId);
			if (upload?.nativePath && upload.nativePath.trim()) {
				return upload.nativePath.trim();
			}
		} catch {
			/* store unavailable — fall through */
		}
	}
	return null;
}

/**
 * Ask the native engine for enough waveform resolution to build ≈30ms energy
 * windows across `estimatedDurationMs`. The Rust side clamps the request.
 */
export function silenceAnalysisOptions(estimatedDurationMs: number): AnalysisOptions {
	const buckets = Math.max(
		64,
		Math.min(65536, Math.ceil(Math.max(0, estimatedDurationMs) / ANALYSIS_WINDOW_MS) + 1),
	);
	return {
		waveformBuckets: buckets,
		waveformLevels: 1,
		spectrumFftSize: 0,
		spectrumPositionSec: null,
		loudness: false,
		truePeak: false,
		stereo: false,
		detection: false,
	};
}

export interface NativeSpeechMeasurement {
	report: AudioAnalysisReport;
	windows: SpeechEnergyWindows;
	/** Amplitude envelope (0..1 per native bucket) for waveform drawing. */
	peaks: Float32Array;
}

/**
 * Measure a clip's speech-energy windows natively. Throws
 * `NativeAudioUnsupportedError` when the native engine cannot supply them.
 */
export async function measureClipSpeechWindows(
	clip: NativeAssetClipLike,
	estimatedDurationMs: number,
): Promise<NativeSpeechMeasurement> {
	const nativePath = resolveClipNativePath(clip);
	if (!nativePath) {
		throw new NativeAudioUnsupportedError(
			"no-session",
			"silence analysis requires a native-stored asset; this clip has no resumable native path",
		);
	}
	const report = await nativeAudioAnalysisClient.analyze(
		nativePath,
		silenceAnalysisOptions(estimatedDurationMs),
	);
	if (!report) {
		throw new NativeAudioUnsupportedError(
			"no-session",
			"silence analysis requires the native audio engine; no native analysis is available in this build",
		);
	}
	return {
		report,
		windows: energyWindowsFromAnalysis(report),
		peaks: peakEnvelopeFromAnalysis(report),
	};
}