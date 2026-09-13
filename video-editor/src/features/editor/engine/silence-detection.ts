/**
 * silence-detection.ts — Speech-island detection with adaptive thresholding
 *
 * Instead of detecting silence (unreliable due to room tone, breaths, etc.),
 * we detect SPEECH ISLANDS — stable regions of actual vocal energy.
 * Everything between speech islands becomes a candidate for removal.
 *
 * The algorithm:
 * 1. Decode audio via Web Audio API
 * 2. Compute RMS energy per 30ms analysis window
 * 3. Adaptively derive threshold from noise floor + speech energy
 * 4. Mark windows as speech or non-speech
 * 5. Merge adjacent speech windows into SpeechIslands
 * 6. Classify gaps by duration (natural_pause / transitional / dead_air)
 * 7. Apply merge rules (nearby gaps, minimum keep segment)
 */

import type {
	AnalysisMode,
	CutPlan,
	GapRegion,
	ModeConfig,
	PreviewRegion,
	SilenceAnalysisResult,
	SpeechIsland,
} from "./silence-types";

// ─── Mode Configurations ────────────────────────────────────────────────────

export const MODE_CONFIGS: Record<AnalysisMode, ModeConfig> = {
	conservative: {
		speechThresholdDb: -42,
		minSpeechDurationMs: 150,
		minKeepSegmentMs: 600,
		mergeGapThresholdMs: 350,
		paddingMs: 200,
		naturalPauseMaxMs: 700,
		transitionalMaxMs: 1800,
		speechStartPadMs: 66.67,
		speechEndPadMs: 66.67,
	},
	balanced: {
		speechThresholdDb: -38,
		minSpeechDurationMs: 120,
		minKeepSegmentMs: 450,
		mergeGapThresholdMs: 250,
		paddingMs: 150,
		naturalPauseMaxMs: 500,
		transitionalMaxMs: 1200,
		speechStartPadMs: 66.67,
		speechEndPadMs: 66.67,
	},
	aggressive: {
		speechThresholdDb: -34,
		minSpeechDurationMs: 80,
		minKeepSegmentMs: 300,
		mergeGapThresholdMs: 180,
		paddingMs: 100,
		naturalPauseMaxMs: 350,
		transitionalMaxMs: 800,
		speechStartPadMs: 33.33,
		speechEndPadMs: 33.33,
	},
};

// ─── Adaptive Threshold Computation ─────────────────────────────────────────

function computeAdaptiveThresholds(energySamples: number[]): {
	noiseFloorDb: number;
	avgSpeechDb: number;
	peakDb: number;
	derivedThreshold: number;
	usedHistogram: boolean;
} {
	const sorted = [...energySamples].sort((a, b) => a - b);

	// Baseline values from percentiles (used for metadata + fallback)
	const noiseFloorDb = sorted[Math.floor(sorted.length * 0.1)] ?? -60;
	const peakDb = sorted[Math.floor(sorted.length * 0.95)] ?? -20;
	const avgSpeechDb =
		sorted.length > 0
			? sorted
					.slice(Math.floor(sorted.length * 0.7))
					.reduce((a, b) => a + b, 0) /
				Math.max(1, sorted.length - Math.floor(sorted.length * 0.7))
			: -30;

	// Try histogram valley detection first — works for any speech/silence ratio
	const valley = findHistogramValley(energySamples);
	if (valley !== null) {
		return {
			noiseFloorDb,
			avgSpeechDb,
			peakDb,
			derivedThreshold: valley,
			usedHistogram: true,
		};
	}

	// Fallback: percentile-based (for unimodal distributions)
	const derivedThreshold = noiseFloorDb + (avgSpeechDb - noiseFloorDb) * 0.35;
	return {
		noiseFloorDb,
		avgSpeechDb,
		peakDb,
		derivedThreshold,
		usedHistogram: false,
	};
}

/**
 * Build a smoothed energy histogram and find the valley between the two
 * tallest peaks. This is the natural silence/speech boundary regardless
 * of how much silence vs speech the audio contains.
 */
function findHistogramValley(samples: number[]): number | null {
	if (samples.length < 20) return null;

	const sorted = [...samples].sort((a, b) => a - b);
	const min = sorted[0];
	const max = sorted[sorted.length - 1];
	if (max - min < 3) return null; // range too narrow to be meaningful

	const NUM_BINS = 50;
	const binWidth = (max - min) / NUM_BINS;

	// Build histogram
	const bins = new Array(NUM_BINS).fill(0);
	for (const val of samples) {
		const idx = Math.min(Math.floor((val - min) / binWidth), NUM_BINS - 1);
		bins[idx]++;
	}

	// Normalize to density
	const density = bins.map((b) => b / samples.length);

	// Smooth (moving average, window=3)
	const half = 1;
	const smoothed = new Array(NUM_BINS);
	for (let i = 0; i < NUM_BINS; i++) {
		let sum = 0;
		let count = 0;
		for (
			let j = Math.max(0, i - half);
			j <= Math.min(NUM_BINS - 1, i + half);
			j++
		) {
			sum += density[j];
			count++;
		}
		smoothed[i] = sum / count;
	}

	// Find local maxima (peaks)
	const peaks: { idx: number; height: number }[] = [];
	for (let i = 1; i < NUM_BINS - 1; i++) {
		if (smoothed[i] > smoothed[i - 1] && smoothed[i] > smoothed[i + 1]) {
			peaks.push({ idx: i, height: smoothed[i] });
		}
	}

	// Need at least 2 peaks for a valley to exist between them
	if (peaks.length < 2) return null;

	// Sort by height descending, take top 2
	peaks.sort((a, b) => b.height - a.height);
	const left = Math.min(peaks[0].idx, peaks[1].idx);
	const right = Math.max(peaks[0].idx, peaks[1].idx);

	// Find the minimum (valley) between the two peaks
	let valleyIdx = left;
	let valleyHeight = smoothed[left];
	for (let i = left; i <= right; i++) {
		if (smoothed[i] < valleyHeight) {
			valleyHeight = smoothed[i];
			valleyIdx = i;
		}
	}

	// The valley must be meaningfully lower than both peaks (at least 30%)
	const peak1Height = peaks[0].height;
	const peak2Height = peaks[1].height;
	const avgPeakHeight = (peak1Height + peak2Height) / 2;
	if (valleyHeight > avgPeakHeight * 0.7) return null; // valley too shallow

	// Convert bin index back to dB
	return min + (valleyIdx + 0.5) * binWidth;
}

// ─── Core Analysis Function ─────────────────────────────────────────────────

export async function analyzeClipSpeechIslands(
	clipId: string,
	sourceUrl: string,
	mode: AnalysisMode,
	onProgress?: (progress: number, status: string) => void,
): Promise<SilenceAnalysisResult> {
	const config = { ...MODE_CONFIGS[mode] };

	onProgress?.(0, "Decoding audio...");

	// ── Step 1: Decode audio via Web Audio API ──────────────────────────────
	const audioContext = new (
		window.AudioContext || (window as any).webkitAudioContext
	)();
	let audioBuffer: AudioBuffer;
	try {
		const response = await fetch(sourceUrl);
		if (!response.ok) {
			throw new Error(
				`Failed to fetch audio: ${response.status} ${response.statusText}`,
			);
		}
		const arrayBuffer = await response.arrayBuffer();
		audioBuffer = await audioContext.decodeAudioData(arrayBuffer);
	} catch (err) {
		audioContext.close();
		throw new Error(
			`Could not decode audio from this clip. ${
				err instanceof Error
					? err.message
					: "The file format may not be supported."
			}`,
		);
	}

	onProgress?.(20, "Analyzing audio energy...");

	// ── Step 2: Convert to mono and compute energy ──────────────────────────
	const monoData = convertToMono(audioBuffer);
	const sampleRate = audioBuffer.sampleRate;

	// Analysis window: 30ms for good granularity
	const windowMs = 30;
	const windowSamples = Math.floor((sampleRate * windowMs) / 1000);
	const hopSamples = Math.floor(windowSamples / 2); // 50% overlap
	const totalMs = audioBuffer.duration * 1000;

	// Compute RMS energy per window in dB
	const energyDb: number[] = [];
	const windowTimeMs: number[] = [];

	for (let i = 0; i + windowSamples <= monoData.length; i += hopSamples) {
		const rms = computeRms(monoData, i, windowSamples);
		const db = rms > 0 ? 20 * Math.log10(rms) : -100;
		energyDb.push(db);
		windowTimeMs.push((i / sampleRate) * 1000);
	}

	onProgress?.(40, "Computing adaptive thresholds...");

	// ── Step 3: Adaptive thresholding ───────────────────────────────────────
	const adaptive = computeAdaptiveThresholds(energyDb);

	// The histogram valley is the primary threshold when available.
	// Never go below the mode default — that would classify room tone as
	// speech, bloating speech islands and shrinking gaps to nothing.
	// Allow up to +6 dB above the default for loud environments.
	if (adaptive.usedHistogram) {
		const modeDefault = MODE_CONFIGS[mode].speechThresholdDb;
		const clamped = Math.max(
			modeDefault,
			Math.min(modeDefault + 6, adaptive.derivedThreshold),
		);
		config.speechThresholdDb = clamped;
	} else {
		// Percentile fallback: blend mode default with adaptive to be safe
		const thresholdGap = adaptive.derivedThreshold - config.speechThresholdDb;
		if (thresholdGap > 0 && thresholdGap < 4) {
			config.speechThresholdDb += thresholdGap * 0.5;
		}
	}

	onProgress?.(55, "Detecting speech islands...");

	// ── Step 4: Mark each window as speech or non-speech ────────────────────
	const isSpeechWindow = energyDb.map((db) => db >= config.speechThresholdDb);

	// Apply median filter (window=3) to smooth noisy decisions
	const smoothed = medianFilter(
		isSpeechWindow.map((s) => (s ? 1 : 0)),
		3,
	);
	const smoothedSpeech = smoothed.map((v) => v >= 0.5);

	onProgress?.(65, "Building speech islands...");

	// ── Step 5: Merge adjacent speech windows into SpeechIslands ────────────
	const rawIslands = mergeIntoSpeechIslands(
		smoothedSpeech,
		windowTimeMs,
		energyDb,
		config,
		windowMs,
	);

	// ── Step 5b: Refine boundaries via energy slope ────────────────────────
	const refinedIslands = refineSpeechBoundaries(
		rawIslands,
		energyDb,
		windowTimeMs,
		windowMs,
		totalMs,
	);

	// ── Step 5c: Pad speech islands with safety buffer ──────────────────────
	// This prevents cutting into the onset/offset of real speech.
	const speechIslands = padSpeechIslands(
		refinedIslands,
		config.paddingMs,
		totalMs,
		config.speechStartPadMs,
		config.speechEndPadMs,
	);

	onProgress?.(75, "Classifying gaps...");

	// ── Step 6: Build GapRegions from the spaces between speech islands ─────
	const gaps = buildGapRegions(
		speechIslands,
		totalMs,
		energyDb,
		windowTimeMs,
		config,
	);

	onProgress?.(85, "Applying merge rules...");

	// ── Step 7: Merge nearby gaps (below mergeGapThreshold) ─────────────────
	const mergedGaps = mergeNearbyGaps(
		gaps,
		config.mergeGapThresholdMs,
		speechIslands,
	);

	// ── Step 8: Apply minimum keep segment rule ─────────────────────────────
	const finalSpeech = applyMinKeepSegment(
		speechIslands,
		mergedGaps,
		config.minKeepSegmentMs,
	);

	onProgress?.(95, "Computing statistics...");

	// ── Step 9: Compute final statistics ────────────────────────────────────
	const removableDuration = mergedGaps
		.filter((g) => g.type !== "natural_pause")
		.reduce((sum, g) => sum + g.durationMs, 0);

	// Diagnostic logging
	console.log("[SilenceAnalysis]", {
		mode,
		totalWindows: energyDb.length,
		totalDurationMs: Math.round(totalMs),
		threshold: config.speechThresholdDb,
		usedHistogram: adaptive.usedHistogram,
		rawIslands: rawIslands.length,
		refinedIslands: refinedIslands.length,
		finalIslands: finalSpeech.length,
		totalGaps: gaps.length,
		mergedGaps: mergedGaps.length,
		removableGaps: mergedGaps.filter((g) => g.type !== "natural_pause").length,
		removableDurationMs: Math.round(removableDuration),
		gapTypes: mergedGaps.reduce(
			(acc, g) => {
				acc[g.type] = (acc[g.type] || 0) + 1;
				return acc;
			},
			{} as Record<string, number>,
		),
	});

	audioContext.close();

	return {
		clipId,
		speechIslands: finalSpeech,
		gapRegions: mergedGaps,
		totalDurationMs: totalMs,
		removableDurationMs: removableDuration,
		removablePercentage: totalMs > 0 ? (removableDuration / totalMs) * 100 : 0,
		noiseFloorDb: adaptive.noiseFloorDb,
		avgSpeechEnergyDb: adaptive.avgSpeechDb,
		peakSpeechEnergyDb: adaptive.peakDb,
		derivedThresholdDb: config.speechThresholdDb,
		energyDb,
		windowTimeMs,
	};
}

// ─── Helper Functions ───────────────────────────────────────────────────────

function convertToMono(buffer: AudioBuffer): Float32Array {
	if (buffer.numberOfChannels === 1) return buffer.getChannelData(0);
	const left = buffer.getChannelData(0);
	const right = buffer.getChannelData(1);
	const mono = new Float32Array(left.length);
	for (let i = 0; i < left.length; i++) {
		mono[i] = (left[i] + right[i]) / 2;
	}
	return mono;
}

function computeRms(data: Float32Array, start: number, length: number): number {
	let sum = 0;
	const end = Math.min(start + length, data.length);
	for (let i = start; i < end; i++) {
		sum += data[i] * data[i];
	}
	return Math.sqrt(sum / (end - start));
}

export function medianFilter(values: number[], windowSize: number): number[] {
	const half = Math.floor(windowSize / 2);
	const result = new Array(values.length);
	for (let i = 0; i < values.length; i++) {
		const window: number[] = [];
		for (
			let j = Math.max(0, i - half);
			j <= Math.min(values.length - 1, i + half);
			j++
		) {
			window.push(values[j]);
		}
		window.sort((a, b) => a - b);
		result[i] = window[Math.floor(window.length / 2)];
	}
	return result;
}

export function mean(arr: number[]): number {
	if (arr.length === 0) return 0;
	return arr.reduce((a, b) => a + b, 0) / arr.length;
}

export function mergeIntoSpeechIslands(
	isSpeech: boolean[],
	timeMs: number[],
	energyDb: number[],
	config: ModeConfig,
	windowMs: number,
): SpeechIsland[] {
	const islands: SpeechIsland[] = [];
	let startIdx = -1;

	for (let i = 0; i < isSpeech.length; i++) {
		if (isSpeech[i] && startIdx === -1) {
			startIdx = i;
		} else if (!isSpeech[i] && startIdx !== -1) {
			const endIdx = i - 1;
			const startMs = timeMs[startIdx];
			const endMs = timeMs[endIdx] + windowMs;
			const durationMs = endMs - startMs;

			if (durationMs >= config.minSpeechDurationMs) {
				const segmentEnergies = energyDb.slice(startIdx, endIdx + 1);
				islands.push({
					id: `speech_${islands.length}`,
					startMs,
					endMs,
					durationMs,
					meanEnergyDb: mean(segmentEnergies),
					peakEnergyDb: Math.max(...segmentEnergies),
				});
			}
			startIdx = -1;
		}
	}

	// Handle trailing speech
	if (startIdx !== -1) {
		const endIdx = isSpeech.length - 1;
		const startMs = timeMs[startIdx];
		const endMs = timeMs[endIdx] + windowMs;
		const durationMs = endMs - startMs;
		if (durationMs >= config.minSpeechDurationMs) {
			const segmentEnergies = energyDb.slice(startIdx, endIdx + 1);
			islands.push({
				id: `speech_${islands.length}`,
				startMs,
				endMs,
				durationMs,
				meanEnergyDb: mean(segmentEnergies),
				peakEnergyDb: Math.max(...segmentEnergies),
			});
		}
	}

	return islands;
}

export function padSpeechIslands(
	islands: SpeechIsland[],
	paddingMs: number,
	totalMs: number,
	startPadMs?: number,
	endPadMs?: number,
): SpeechIsland[] {
	if (islands.length === 0) return islands;

	const startPad = startPadMs ?? paddingMs;
	const endPad = endPadMs ?? paddingMs;
	if (startPad <= 0 && endPad <= 0) return islands;

	// Extend each island asymmetrically: start backward, end forward
	const padded = islands.map((island) => {
		const startMs = Math.max(0, island.startMs - startPad);
		const endMs = Math.min(totalMs, island.endMs + endPad);
		return {
			...island,
			startMs,
			endMs,
			durationMs: endMs - startMs,
		};
	});

	// Re-merge overlapping islands (padding can cause neighbors to overlap)
	const merged: SpeechIsland[] = [padded[0]];
	for (let i = 1; i < padded.length; i++) {
		const prev = merged[merged.length - 1];
		const curr = padded[i];
		if (curr.startMs <= prev.endMs) {
			// Overlap — merge into prev
			prev.endMs = Math.max(prev.endMs, curr.endMs);
			prev.durationMs = prev.endMs - prev.startMs;
			prev.peakEnergyDb = Math.max(prev.peakEnergyDb, curr.peakEnergyDb);
		} else {
			merged.push(curr);
		}
	}

	// Re-assign IDs after merging
	return merged.map((island, idx) => ({
		...island,
		id: `speech_${idx}`,
	}));
}

/**
 * Refine speech island boundaries by checking energy slope.
 *
 * At each boundary, we look at the energy windows just outside the island.
 * If energy is rising (onset) or falling (offset), we extend the island to
 * capture the quiet tail of real speech that the hard threshold missed.
 */
export function refineSpeechBoundaries(
	islands: SpeechIsland[],
	energyDb: number[],
	windowTimeMs: number[],
	windowMs: number,
	totalMs: number,
): SpeechIsland[] {
	if (islands.length === 0 || energyDb.length === 0) return islands;

	return islands.map((island) => {
		let startMs = island.startMs;
		let endMs = island.endMs;

		// ── Start boundary: check if energy is rising INTO the island ──────
		const preWindows: { idx: number; db: number }[] = [];
		for (let i = 0; i < energyDb.length; i++) {
			if (windowTimeMs[i] + windowMs <= island.startMs + 1) {
				preWindows.push({ idx: i, db: energyDb[i] });
			}
		}
		if (preWindows.length >= 2) {
			const last3 = preWindows.slice(-3);
			const slope =
				(last3[last3.length - 1].db - last3[0].db) / (last3.length - 1);
			if (slope > 1.5) {
				const extendByMs = Math.min(2 * windowMs, island.startMs);
				startMs = Math.max(0, island.startMs - extendByMs);
			}
		}

		// ── End boundary: check if energy is falling OUT OF the island ─────
		const postWindows: { idx: number; db: number }[] = [];
		for (let i = 0; i < energyDb.length; i++) {
			if (windowTimeMs[i] >= island.endMs - 1) {
				postWindows.push({ idx: i, db: energyDb[i] });
				if (postWindows.length >= 3) break;
			}
		}
		if (postWindows.length >= 2) {
			const slope =
				(postWindows[postWindows.length - 1].db - postWindows[0].db) /
				(postWindows.length - 1);
			if (slope < -1.5) {
				const extendByMs = Math.min(2 * windowMs, totalMs - island.endMs);
				endMs = Math.min(totalMs, island.endMs + extendByMs);
			}
		}

		if (startMs === island.startMs && endMs === island.endMs) return island;

		return {
			...island,
			startMs,
			endMs,
			durationMs: endMs - startMs,
		};
	});
}

export function buildGapRegions(
	speechIslands: SpeechIsland[],
	totalMs: number,
	energyDb: number[],
	windowTimeMs: number[],
	config: ModeConfig,
): GapRegion[] {
	const gaps: GapRegion[] = [];

	for (let i = 0; i <= speechIslands.length; i++) {
		const gapStart = i === 0 ? 0 : speechIslands[i - 1].endMs;
		const gapEnd =
			i === speechIslands.length ? totalMs : speechIslands[i].startMs;
		const durationMs = gapEnd - gapStart;

		if (durationMs <= 0) continue;

		// Classify the gap
		let type: GapRegion["type"];
		if (durationMs <= config.naturalPauseMaxMs) {
			type = "natural_pause";
		} else if (durationMs <= config.transitionalMaxMs) {
			type = "transitional";
		} else {
			type = "dead_air";
		}

		// Compute mean energy in this gap
		const gapEnergies = energyDb.filter((_, idx) => {
			const t = windowTimeMs[idx];
			return t >= gapStart && t < gapEnd;
		});
		const meanEnergy =
			gapEnergies.length > 0
				? mean(gapEnergies)
				: config.speechThresholdDb - 20;

		// Confidence: higher energy = more likely room tone = less removable
		const energyDiff = config.speechThresholdDb - meanEnergy;
		const confidence = Math.max(0, Math.min(1, energyDiff / 20));

		gaps.push({
			id: `gap_${i}`,
			startMs: gapStart,
			endMs: gapEnd,
			durationMs,
			type,
			confidence,
			meanEnergyDb: meanEnergy,
		});
	}

	return gaps;
}

export function mergeNearbyGaps(
	gaps: GapRegion[],
	mergeThresholdMs: number,
	_speechIslands: SpeechIsland[],
): GapRegion[] {
	if (gaps.length <= 1) return gaps;

	const merged: GapRegion[] = [];
	let current = { ...gaps[0] };

	for (let i = 1; i < gaps.length; i++) {
		const next = gaps[i];

		// If the gap between two gaps is shorter than threshold, and both are removable
		if (
			next.startMs - current.endMs <= mergeThresholdMs &&
			current.type !== "natural_pause" &&
			next.type !== "natural_pause"
		) {
			// Merge: extend current to cover next
			current = {
				...current,
				endMs: next.endMs,
				durationMs: next.endMs - current.startMs,
				type: current.durationMs > next.durationMs ? current.type : next.type,
				confidence: Math.min(current.confidence, next.confidence),
			};
		} else {
			merged.push(current);
			current = { ...next };
		}
	}
	merged.push(current);

	return merged;
}

export function applyMinKeepSegment(
	speechIslands: SpeechIsland[],
	_gaps: GapRegion[],
	minKeepMs: number,
): SpeechIsland[] {
	// Hard floor: never drop islands shorter than 120ms — these are real
	// short words ("a", "I", "no") that the minSpeechDuration filter already
	// validated at detection time. Only apply minKeepMs to longer segments.
	const HARD_FLOOR_MS = 120;
	return speechIslands.filter(
		(island) =>
			island.durationMs >= HARD_FLOOR_MS || island.durationMs >= minKeepMs,
	);
}

// ─── Preview Region Builder ─────────────────────────────────────────────────

export function buildPreviewRegions(
	result: SilenceAnalysisResult,
	clipDisplayFrom?: number,
	clipDisplayTo?: number,
): PreviewRegion[] {
	const regions: PreviewRegion[] = [];

	// Clamp helper: restrict region to clip's visible range
	const clamp = (startMs: number, endMs: number): [number, number] | null => {
		const from = clipDisplayFrom ?? 0;
		const to = clipDisplayTo ?? result.totalDurationMs;
		const s = Math.max(startMs, from);
		const e = Math.min(endMs, to);
		return e > s ? [s, e] : null;
	};

	// Add speech islands as "keep"
	for (const island of result.speechIslands) {
		const clamped = clamp(island.startMs, island.endMs);
		if (clamped) {
			regions.push({
				id: island.id,
				startMs: clamped[0],
				endMs: clamped[1],
				action: "keep",
				type: "speech",
				excluded: false,
			});
		}
	}

	// Add gaps as "remove" (unless natural pause)
	for (const gap of result.gapRegions) {
		const clamped = clamp(gap.startMs, gap.endMs);
		if (clamped) {
			regions.push({
				id: gap.id,
				startMs: clamped[0],
				endMs: clamped[1],
				action: gap.type === "natural_pause" ? "keep" : "remove",
				type: gap.type,
				excluded: false,
			});
		}
	}

	// Sort by start time
	regions.sort((a, b) => a.startMs - b.startMs);

	return regions;
}

// ─── Cut Plan Builder ───────────────────────────────────────────────────────

export function buildCutPlan(
	previewRegions: PreviewRegion[],
	totalDurationMs: number,
): CutPlan {
	const cutRegions = previewRegions.filter(
		(r) => r.action === "remove" && !r.excluded,
	);
	const finalDuration =
		totalDurationMs - cutRegions.reduce((s, r) => s + (r.endMs - r.startMs), 0);
	const durations = cutRegions.map((r) => r.endMs - r.startMs);

	return {
		regions: previewRegions,
		originalDurationMs: totalDurationMs,
		finalDurationMs: finalDuration,
		reductionPercentage:
			totalDurationMs > 0
				? ((totalDurationMs - finalDuration) / totalDurationMs) * 100
				: 0,
		cutCount: cutRegions.length,
		largestCutMs: durations.length > 0 ? Math.max(...durations) : 0,
		smallestCutMs: durations.length > 0 ? Math.min(...durations) : 0,
	};
}
