/**
 * audio-preview.ts — Splice audio for preview without modifying the timeline
 *
 * Takes an AudioBuffer and keep regions, produces a new AudioBuffer
 * containing only the kept segments concatenated together.
 * Supports fade in/out at cut edges.
 */

import type { FadeConfig, PreviewRegion } from "./silence-types";

/**
 * Apply linear fade in/out to an AudioBuffer in-place.
 */
function applyFades(
	buffer: AudioBuffer,
	fadeInSamples: number,
	fadeOutSamples: number,
): void {
	const length = buffer.length;
	const channels = buffer.numberOfChannels;

	for (let ch = 0; ch < channels; ch++) {
		const data = buffer.getChannelData(ch);

		// Fade in: ramp from 0 to 1
		for (let i = 0; i < fadeInSamples && i < length; i++) {
			data[i] *= i / fadeInSamples;
		}

		// Fade out: ramp from 1 to 0
		for (let i = 0; i < fadeOutSamples && i < length; i++) {
			const idx = length - 1 - i;
			if (idx >= 0) {
				data[idx] *= i / fadeOutSamples;
			}
		}
	}
}

/**
 * Create a preview AudioBuffer from keep regions.
 * Concatenates only the "keep" (non-excluded) regions from the source buffer.
 * Applies fade in/out at each segment boundary if configured.
 */
export function createPreviewBuffer(
	sourceBuffer: AudioBuffer,
	regions: PreviewRegion[],
	fade?: FadeConfig,
): AudioBuffer | null {
	const keepRegions = regions
		.filter((r) => r.action === "keep" || r.excluded)
		.sort((a, b) => a.startMs - b.startMs);

	if (keepRegions.length === 0) return null;

	const sampleRate = sourceBuffer.sampleRate;
	const channels = sourceBuffer.numberOfChannels;
	const fadeInSamples = Math.floor(((fade?.fadeInMs ?? 0) / 1000) * sampleRate);
	const fadeOutSamples = Math.floor(
		((fade?.fadeOutMs ?? 0) / 1000) * sampleRate,
	);

	// Calculate total output samples
	let totalOutputSamples = 0;
	const regionSamples: { startSample: number; length: number }[] = [];

	for (const region of keepRegions) {
		const startSample = Math.floor((region.startMs / 1000) * sampleRate);
		const endSample = Math.floor((region.endMs / 1000) * sampleRate);
		const length = Math.min(
			endSample - startSample,
			sourceBuffer.length - startSample,
		);
		if (length > 0) {
			regionSamples.push({ startSample, length });
			totalOutputSamples += length;
		}
	}

	if (totalOutputSamples === 0) return null;

	// Create output buffer
	const outputBuffer = new AudioBuffer({
		length: totalOutputSamples,
		numberOfChannels: channels,
		sampleRate,
	});

	// Copy samples from each keep region
	let writeOffset = 0;
	for (const { startSample, length } of regionSamples) {
		for (let ch = 0; ch < channels; ch++) {
			const sourceData = sourceBuffer.getChannelData(ch);
			const outputData = outputBuffer.getChannelData(ch);
			outputData.set(
				sourceData.subarray(startSample, startSample + length),
				writeOffset,
			);
		}
		writeOffset += length;
	}

	// Apply fades only at junction points between segments for smooth transitions.
	// At each junction: fade out end of segment N, fade in start of segment N+1.
	// First segment gets fade-in only, last segment gets fade-out only.
	if ((fadeInSamples > 0 || fadeOutSamples > 0) && regionSamples.length > 1) {
		for (let ch = 0; ch < channels; ch++) {
			const data = outputBuffer.getChannelData(ch);
			let offset = 0;
			for (let seg = 0; seg < regionSamples.length; seg++) {
				const { length } = regionSamples[seg];
				const isLast = seg === regionSamples.length - 1;

				// Fade in at segment start (all segments except first, or first if single junction)
				if (seg > 0 && fadeInSamples > 0) {
					for (let i = 0; i < fadeInSamples && i < length; i++) {
						data[offset + i] *= i / fadeInSamples;
					}
				}

				// Fade out at segment end (all segments except last)
				if (!isLast && fadeOutSamples > 0) {
					for (let i = 0; i < fadeOutSamples && i < length; i++) {
						const idx = offset + length - 1 - i;
						if (idx >= offset) {
							data[idx] *= i / fadeOutSamples;
						}
					}
				}

				offset += length;
			}
		}
	}

	return outputBuffer;
}

/**
 * Play an AudioBuffer through the Web Audio API.
 * Returns a stop function and the estimated duration.
 * onTimeUpdate fires each frame with the current playback position in ms.
 */
export function playAudioBuffer(
	buffer: AudioBuffer,
	onEnd?: () => void,
	onTimeUpdate?: (currentMs: number) => void,
): { stop: () => void; durationMs: number } {
	const ctx = new (window.AudioContext || (window as any).webkitAudioContext)();
	const source = ctx.createBufferSource();
	source.buffer = buffer;
	source.connect(ctx.destination);

	const durationMs = buffer.duration * 1000;
	let animFrame = 0;
	let startTime = 0;
	let stopped = false;

	const tick = () => {
		if (stopped) return;
		const elapsed = performance.now() - startTime;
		onTimeUpdate?.(Math.min(elapsed, durationMs));
		if (elapsed < durationMs) {
			animFrame = requestAnimationFrame(tick);
		}
	};

	source.onended = () => {
		stopped = true;
		cancelAnimationFrame(animFrame);
		ctx.close();
		onEnd?.();
	};

	startTime = performance.now();
	source.start(0);

	if (onTimeUpdate) {
		animFrame = requestAnimationFrame(tick);
	}

	return {
		stop: () => {
			stopped = true;
			cancelAnimationFrame(animFrame);
			try {
				source.stop();
				ctx.close();
			} catch {
				// already stopped
			}
		},
		durationMs,
	};
}
