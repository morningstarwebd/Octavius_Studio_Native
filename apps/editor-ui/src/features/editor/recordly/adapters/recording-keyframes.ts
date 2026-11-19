/**
 * Wire translation for natively generated motion keyframes.
 *
 * Rust emits the editor's keyframe shape already; the only differences are
 * wire names (`timeMs` → `time`, `presetId` → `presetRef`). Keeping this in its
 * own module keeps the ingest adapter small and the mapping independently
 * testable.
 */

import type {
	NativeGeneratedKeyframe,
	NativeGeneratedKeyframes,
} from "../../bridge/native-recording-client";
import type { KeyframeTrack } from "../../engine/keyframe-engine";

export function toKeyframeTracks(
	generated: NativeGeneratedKeyframes,
): Record<string, KeyframeTrack> {
	const tracks: Record<string, KeyframeTrack> = {};
	for (const track of generated.tracks) {
		if (!track.keyframes.length) continue;
		tracks[track.property] = {
			property: track.property,
			defaultValue: track.defaultValue,
			keyframes: track.keyframes.map((key: NativeGeneratedKeyframe) => ({
				id: key.id,
				time: key.timeMs,
				value: key.value,
				interpolation: key.interpolation as KeyframeTrack["keyframes"][number]["interpolation"],
				...(key.presetId ? { presetRef: { id: key.presetId } } : {}),
				source: "tracking" as const,
			})),
		};
	}
	return tracks;
}
