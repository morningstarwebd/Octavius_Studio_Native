/**
 * silence-types.ts — Type definitions for Smart Auto Cut Silence
 *
 * Speech-island detection approach: we detect speech regions first,
 * then classify the gaps between them for removal.
 */

// ─── Speech Island Detection Types ─────────────────────────────────────────

export interface SpeechIsland {
	id: string;
	startMs: number;
	endMs: number;
	durationMs: number;
	meanEnergyDb: number;
	peakEnergyDb: number;
}

export interface GapRegion {
	id: string;
	startMs: number;
	endMs: number;
	durationMs: number;
	type: "natural_pause" | "transitional" | "dead_air";
	confidence: number;
	meanEnergyDb: number;
}

export type AnalysisMode = "conservative" | "balanced" | "aggressive";

export interface ModeConfig {
	speechThresholdDb: number;
	minSpeechDurationMs: number;
	minKeepSegmentMs: number;
	mergeGapThresholdMs: number;
	paddingMs: number;
	naturalPauseMaxMs: number;
	transitionalMaxMs: number;
	speechStartPadMs: number;
	speechEndPadMs: number;
}

export interface SilenceAnalysisResult {
	clipId: string;
	speechIslands: SpeechIsland[];
	gapRegions: GapRegion[];
	totalDurationMs: number;
	removableDurationMs: number;
	removablePercentage: number;
	noiseFloorDb: number;
	avgSpeechEnergyDb: number;
	peakSpeechEnergyDb: number;
	derivedThresholdDb: number;
	/** Cached energy samples for live re-thresholding (not serialized). */
	energyDb?: number[];
	/** Cached window timestamps for live re-thresholding (not serialized). */
	windowTimeMs?: number[];
}

export interface PreviewRegion {
	id: string;
	startMs: number;
	endMs: number;
	action: "keep" | "remove";
	type: "speech" | "natural_pause" | "transitional" | "dead_air";
	excluded: boolean;
}

export interface CutPlan {
	regions: PreviewRegion[];
	originalDurationMs: number;
	finalDurationMs: number;
	reductionPercentage: number;
	cutCount: number;
	largestCutMs: number;
	smallestCutMs: number;
}

export interface AutoCutSilenceInput {
	clipIds: string[];
	mode: AnalysisMode;
	excludedRegionIds: string[];
}

// ─── Fade & Trim Types ─────────────────────────────────────────────────────

export interface FadeConfig {
	/** Fade in duration in ms (0 = no fade). Applied at junction start (segment after gap). */
	fadeInMs: number;
	/** Fade out duration in ms (0 = no fade). Applied at junction end (segment before gap). */
	fadeOutMs: number;
}

export interface TrimPosition {
	/** Start position in ms (relative to clip audio start). 0 = no trim from start. */
	startMs: number;
	/** End position in ms (relative to clip audio start). 0 = no trim from end (use full duration). */
	endMs: number;
}
