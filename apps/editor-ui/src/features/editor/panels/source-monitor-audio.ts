/**
 * source-monitor-audio.ts
 *
 * Lazily builds Source Monitor waveform peaks from the source media.
 * Browser-only: decoding is delegated to the WebAudio API; no project state
 * is touched and no decoder capability is claimed beyond what the browser has.
 */

import { extractAudioOnly } from "../utils/media-extraction";
import { buildWaveformPeaks, type SourceMediaType, type WaveformPeak } from "./source-monitor-model";

const PEAK_BUCKETS = 256;

type AudioContextCtor = typeof AudioContext;

function audioContextCtor(): AudioContextCtor | null {
	if (typeof window === "undefined") return null;
	const candidate = (window as unknown as { AudioContext?: AudioContextCtor; webkitAudioContext?: AudioContextCtor })
		.AudioContext ?? (window as unknown as { webkitAudioContext?: AudioContextCtor }).webkitAudioContext;
	return candidate ?? null;
}

async function decodeChannel(url: string): Promise<Float32Array | null> {
	const Ctor = audioContextCtor();
	if (!Ctor) return null;
	const response = await fetch(url);
	if (!response.ok) throw new Error(`Waveform source fetch failed (${response.status})`);
	const bytes = await response.arrayBuffer();
	const context = new Ctor();
	try {
		const buffer = await context.decodeAudioData(bytes);
		return buffer.length > 0 ? buffer.getChannelData(0) : null;
	} finally {
		void context.close().catch(() => undefined);
	}
}

/**
 * Peaks for the Source waveform. Video sources go through the same audio
 * extraction path the panel's "Extract audio only" button uses, bounded to
 * the current In/Out range so a long clip cannot decode its whole soundtrack.
 * Returns null when the browser cannot decode the source (no crash, no lie).
 */
export async function loadSourceWaveformPeaks(
	src: string,
	mediaType: SourceMediaType | null,
	inSec: number,
	outSec: number,
): Promise<WaveformPeak[] | null> {
	if (!src || (mediaType !== "audio" && mediaType !== "video")) return null;
	if (!Number.isFinite(inSec) || !Number.isFinite(outSec) || outSec <= inSec) return null;

	let decodedUrl = src;
	let temporaryUrl: string | null = null;
	try {
		if (mediaType === "video") {
			const extracted = await extractAudioOnly(src, inSec, outSec);
			decodedUrl = extracted.url;
			temporaryUrl = extracted.url;
		}
		const channel = await decodeChannel(decodedUrl);
		return channel ? buildWaveformPeaks(channel, PEAK_BUCKETS) : null;
	} catch {
		return null;
	} finally {
		if (temporaryUrl && typeof URL !== "undefined") URL.revokeObjectURL(temporaryUrl);
	}
}
