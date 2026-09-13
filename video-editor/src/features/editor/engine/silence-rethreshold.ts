/**
 * silence-rethreshold.ts — Live re-thresholding using cached energy data
 *
 * Re-runs the post-energy-computation steps (classification → islands → gaps)
 * with a new threshold, without re-decoding audio or recomputing energy.
 *
 * This enables the sensitivity slider to update preview in real time.
 */

import {
	applyMinKeepSegment,
	buildGapRegions,
	medianFilter,
	mergeIntoSpeechIslands,
	mergeNearbyGaps,
	padSpeechIslands,
	refineSpeechBoundaries,
} from "./silence-detection";
import type {
	CutPlan,
	GapRegion,
	ModeConfig,
	PreviewRegion,
	SilenceAnalysisResult,
	SpeechIsland,
} from "./silence-types";

export interface RethresholdInput {
	/** Original analysis result (contains cached energy data + metadata). */
	original: SilenceAnalysisResult;
	/** New speech threshold in dB. */
	newThresholdDb: number;
	/** Mode config to use for all other parameters. */
	config: ModeConfig;
	/** Total audio duration in ms. */
	totalMs: number;
}

export interface RethresholdResult {
	speechIslands: SpeechIsland[];
	gapRegions: GapRegion[];
	removableDurationMs: number;
	removablePercentage: number;
}

/**
 * Re-derive speech islands and gap regions from cached energy data
 * with a new threshold. This is the hot path for the sensitivity slider.
 */
export function rethreshold(input: RethresholdInput): RethresholdResult {
	const { original, newThresholdDb, config, totalMs } = input;
	const energyDb = original.energyDb;
	const windowTimeMs = original.windowTimeMs;

	if (!energyDb || !windowTimeMs || energyDb.length === 0) {
		return {
			speechIslands: original.speechIslands,
			gapRegions: original.gapRegions,
			removableDurationMs: original.removableDurationMs,
			removablePercentage: original.removablePercentage,
		};
	}

	const windowMs = 30;

	// Step 4: Mark each window as speech or non-speech with new threshold
	const isSpeechWindow = energyDb.map((db) => db >= newThresholdDb);

	// Step 5: Median filter
	const smoothed = medianFilter(
		isSpeechWindow.map((s) => (s ? 1 : 0)),
		3,
	);
	const smoothedSpeech = smoothed.map((v) => v >= 0.5);

	// Step 6: Merge into speech islands
	const rawIslands = mergeIntoSpeechIslands(
		smoothedSpeech,
		windowTimeMs,
		energyDb,
		config,
		windowMs,
	);

	// Step 7: Refine boundaries
	const refinedIslands = refineSpeechBoundaries(
		rawIslands,
		energyDb,
		windowTimeMs,
		windowMs,
		totalMs,
	);

	// Step 8: Pad islands
	const speechIslands = padSpeechIslands(
		refinedIslands,
		config.paddingMs,
		totalMs,
		config.speechStartPadMs,
		config.speechEndPadMs,
	);

	// Step 9: Build gaps
	const gaps = buildGapRegions(
		speechIslands,
		totalMs,
		energyDb,
		windowTimeMs,
		config,
	);

	// Step 10: Merge nearby gaps
	const mergedGaps = mergeNearbyGaps(
		gaps,
		config.mergeGapThresholdMs,
		speechIslands,
	);

	// Step 11: Min keep segment
	const finalSpeech = applyMinKeepSegment(
		speechIslands,
		mergedGaps,
		config.minKeepSegmentMs,
	);

	const removableDuration = mergedGaps
		.filter((g) => g.type !== "natural_pause")
		.reduce((sum, g) => sum + g.durationMs, 0);

	return {
		speechIslands: finalSpeech,
		gapRegions: mergedGaps,
		removableDurationMs: removableDuration,
		removablePercentage: totalMs > 0 ? (removableDuration / totalMs) * 100 : 0,
	};
}

/**
 * Interpolate between two mode configs based on a 0-1 slider value.
 * Used when the slider crosses between preset ranges.
 */
export function interpolateConfig(
	base: ModeConfig,
	target: ModeConfig,
	t: number,
): ModeConfig {
	const lerp = (a: number, b: number) => a + (b - a) * t;
	return {
		speechThresholdDb: lerp(base.speechThresholdDb, target.speechThresholdDb),
		minSpeechDurationMs: lerp(
			base.minSpeechDurationMs,
			target.minSpeechDurationMs,
		),
		minKeepSegmentMs: lerp(base.minKeepSegmentMs, target.minKeepSegmentMs),
		mergeGapThresholdMs: lerp(
			base.mergeGapThresholdMs,
			target.mergeGapThresholdMs,
		),
		paddingMs: lerp(base.paddingMs, target.paddingMs),
		naturalPauseMaxMs: lerp(base.naturalPauseMaxMs, target.naturalPauseMaxMs),
		transitionalMaxMs: lerp(base.transitionalMaxMs, target.transitionalMaxMs),
		speechStartPadMs: lerp(base.speechStartPadMs, target.speechStartPadMs),
		speechEndPadMs: lerp(base.speechEndPadMs, target.speechEndPadMs),
	};
}
