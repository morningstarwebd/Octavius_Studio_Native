/**
 * bridge/native-audio-analysis-client.ts
 *
 * Typed native audio-analysis surface over `octavius_audio_analyze`
 * (apps/desktop/src-tauri/src/commands/audio.rs).
 *
 * WHAT THIS IS
 * ------------
 * Rust is the authoritative place for audio measurement: sample levels, BS.1770
 * loudness (momentary / short-term / integrated / LRA), true peak, the
 * multiresolution waveform envelope, an FFT spectrum, the stereo field and the
 * clipping/silence regions the timeline consumes. This file is only the typed
 * transport to it — the measurement itself never happens here.
 *
 * The report mirrors `ner_audio::analysis::AnalysisReport` field-for-field
 * (camelCase on the wire, snake_case in Rust). Non-finite numbers (`-inf` dB for
 * digital silence) arrive as `null`, which is why every dB field is nullable.
 *
 * CONVENTIONS (same as every surface in this directory):
 * - command strings are literals directly inside invoke calls (gate-visible);
 * - off-shell (invoke returns null) the leg resolves null and issues nothing;
 * - rejections propagate (I.3) — reporting is the caller's job.
 *
 * NOT CLAIMED HERE: live per-frame metering of the playback output. That is
 * `octavius_audio_session_tap` (see `native-audio-transport.ts`); this client
 * only analyses one stored asset by its native path.
 */

import { invokeNative } from "./native-event-bridge";
import type { NativeInvoke } from "./native-audio-transport";

// Re-exported so tests (and future call sites) can build a recording/failing
// invoke without importing the transport module as well.
export type { NativeInvoke };

/** One waveform column. */
export interface AnalysisPeakBucket {
	min: number;
	max: number;
	peak: number;
	rms: number;
}

/** One resolution of the waveform envelope; index 0 is the finest. */
export interface AnalysisWaveformLevel {
	bucketCount: number;
	framesPerBucket: number;
	frames: number;
	buckets: AnalysisPeakBucket[];
}

export interface AnalysisLevels {
	peakDb: number | null;
	rmsDb: number | null;
	channelPeakDb: Array<number | null>;
	channelRmsDb: Array<number | null>;
}

export interface AnalysisLoudness {
	momentaryLufs: number | null;
	momentaryMaxLufs: number | null;
	shortTermLufs: number | null;
	integratedLufs: number | null;
	loudnessRangeLu: number | null;
	gatedBlocks: number;
	totalBlocks: number;
	shortSource: boolean;
}

export interface AnalysisTruePeak {
	peakDbtp: number | null;
	channelDbtp: Array<number | null>;
	interpolatedSamples: number;
}

export interface AnalysisSpectrum {
	fftSize: number;
	binCount: number;
	binHz: number;
	startSec: number;
	zeroPadded: boolean;
	magnitudeDb: number[];
}

export interface AnalysisStereo {
	correlation: number;
	width: number;
	balance: number;
	midRmsDb: number | null;
	sideRmsDb: number | null;
	midSideRatioDb: number | null;
}

export interface AnalysisRegion {
	startSec: number;
	endSec: number;
	durationSec: number;
	levelDb: number | null;
}

export interface AnalysisDetection {
	clipping: AnalysisRegion[];
	silence: AnalysisRegion[];
	truncated: boolean;
}

export interface AudioAnalysisReport {
	analysisVersion: number;
	sampleRate: number;
	channelCount: number;
	frames: number;
	durationSecs: number;
	levels: AnalysisLevels;
	loudness: AnalysisLoudness | null;
	truePeak: AnalysisTruePeak | null;
	waveform: AnalysisWaveformLevel[];
	spectrum: AnalysisSpectrum | null;
	stereo: AnalysisStereo | null;
	detection: AnalysisDetection | null;
}

/**
 * Which sections to compute. Every section is opt-in on the native side, so a
 * waveform-only request does not pay for K-weighting or true-peak
 * interpolation.
 */
export interface AnalysisOptions {
	waveformBuckets?: number;
	waveformLevels?: number;
	spectrumFftSize?: number;
	spectrumPositionSec?: number | null;
	loudness?: boolean;
	truePeak?: boolean;
	stereo?: boolean;
	detection?: boolean;
	detect?: {
		clipThresholdDb?: number;
		clipMinDurationSec?: number;
		silenceThresholdDb?: number;
		silenceMinDurationMs?: number;
		maxRegions?: number;
	};
}

/** The Analysis Drawer's set: everything it displays, nothing it does not. */
export const DRAWER_ANALYSIS_OPTIONS: AnalysisOptions = {
	waveformBuckets: 0,
	waveformLevels: 1,
	spectrumFftSize: 0,
	loudness: true,
	truePeak: true,
	stereo: false,
	detection: false,
};

export interface NativeAudioAnalysisClient {
	/**
	 * Analyse one stored asset by its native path. Null off-shell.
	 *
	 * `nativePath` must name a file inside the active project's assets dir — the
	 * shell resolves it with the same project-scoped resolver as the timeline
	 * waveform and refuses (typed error) a path that belongs to another project.
	 */
	analyze(
		nativePath: string,
		options?: AnalysisOptions | null,
	): Promise<AudioAnalysisReport | null>;
}

/**
 * Build the client over an injectable `invoke`.
 *
 * Literals stay directly inside the invoke calls: the bridge-wiring gate scans
 * source text for `invoke("<command>")`.
 */
export function createNativeAudioAnalysisClient(
	invoke: NativeInvoke,
): NativeAudioAnalysisClient {
	return {
		analyze: (nativePath: string, options?: AnalysisOptions | null) => {
			const pending = invoke<AudioAnalysisReport>("octavius_audio_analyze", {
				nativePath,
				...(options ? { options } : {}),
			});
			return pending ?? Promise.resolve(null);
		},
	};
}

/** The client bound to the real IPC entry point. */
export const nativeAudioAnalysisClient: NativeAudioAnalysisClient =
	createNativeAudioAnalysisClient(invokeNative);

/**
 * JSON has no infinities: the native side sends `-inf` dB as `null`. This keeps
 * a displayed number honest (null → the caller's "—") instead of printing
 * "-Infinity" into the UI.
 */
export function finiteOrNull(value: number | null | undefined): number | null {
	return typeof value === "number" && Number.isFinite(value) ? value : null;
}
