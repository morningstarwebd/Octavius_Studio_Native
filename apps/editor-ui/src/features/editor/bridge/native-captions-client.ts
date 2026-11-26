/**
 * Typed bridge to the native, offline caption engine.
 *
 * No Python service, no port 8000, no browser-side model download. The Rust
 * shell owns model install/verification and inference; this client only sends
 * explicit user actions and renders the typed result. `invokeNative` returns
 * null off-shell so the web build degrades instead of hanging.
 */

import { listenNativeEvent } from "./native-event-bridge";
import { invokeNative } from "./native-invoke";

export type CaptionProfileId = "quality" | "lite";

export interface CaptionModelInfo {
	role: string;
	state: string;
	filename: string;
	bytes: number;
	sha256: string;
}

export interface CaptionProfileInfo {
	id: CaptionProfileId;
	displayName: string;
	minRamGb: number;
	approxDownloadBytes: number;
	models: CaptionModelInfo[];
}

export interface CaptionCapabilities {
	totalRamGb: number;
	availableRamGb: number;
	availableDiskGb: number;
	recommendedProfile: CaptionProfileId;
}

export interface CaptionProbe {
	capabilities: CaptionCapabilities;
	profiles: CaptionProfileInfo[];
}

export interface CaptionModelEvent {
	profile: CaptionProfileId;
	role: string;
	state: string;
	downloaded: number;
	total: number;
	percent: number;
	message: string;
}

export interface CaptionProgressEvent {
	stage: string;
	percent: number;
	phase: string;
}

export interface CaptionLayerDto {
	text: string;
	startMs: number;
	endMs: number;
	words: Array<{
		text: string;
		startMs: number;
		endMs: number;
		score: number;
		bold: boolean;
	}>;
}

export interface NativeCaptionResult {
	layers: CaptionLayerDto[];
	audioDurationS: number;
	totalChunks: number;
	accepted: number;
	rejected: number;
	avgScore: number;
}

/** Read host capability facts and the two explicit model tiers. */
export function probeCaptions(): Promise<CaptionProbe | null> {
	return invokeNative<CaptionProbe>("octavius_captions_probe") ?? Promise.resolve(null);
}

export function captionModels(profile: CaptionProfileId): Promise<CaptionModelInfo[] | null> {
	return invokeNative<CaptionModelInfo[]>("octavius_captions_status", { profile })
		?? Promise.resolve(null);
}

/** One-time explicit download; progress arrives on `octavius://captions-model-event`. */
export function downloadCaptionModels(profile: CaptionProfileId): Promise<CaptionModelInfo[] | null> {
	return invokeNative<CaptionModelInfo[]>("octavius_captions_download", { profile })
		?? Promise.resolve(null);
}

export function cancelCaptionDownload(): Promise<void | null> {
	return invokeNative<void>("octavius_captions_cancel_download") ?? Promise.resolve(null);
}

export function importCaptionModel(
	profile: CaptionProfileId,
	role: string,
	path: string,
): Promise<CaptionModelInfo[] | null> {
	return invokeNative<CaptionModelInfo[]>("octavius_captions_import", { profile, role, path })
		?? Promise.resolve(null);
}

export function generateCaptionsNative(args: {
	sourcePath: string;
	language: string;
	intensity: string;
	profile: CaptionProfileId;
	wordsPerLine: number;
}): Promise<NativeCaptionResult | null> {
	return invokeNative<NativeCaptionResult>("octavius_captions_generate", {
		sourcePath: args.sourcePath,
		language: args.language,
		intensity: args.intensity,
		profile: args.profile,
		wordsPerLine: args.wordsPerLine,
	}, { timeoutMs: 0 }) ?? Promise.resolve(null);
}

export function cancelCaptionGeneration(): Promise<void | null> {
	return invokeNative<void>("octavius_captions_cancel_generate") ?? Promise.resolve(null);
}

export function listenCaptionModelEvents(
	handler: (event: CaptionModelEvent) => void,
): (() => void) | null {
	return listenNativeEvent<CaptionModelEvent>("octavius://captions-model-event", handler);
}

export function listenCaptionProgress(
	handler: (event: CaptionProgressEvent) => void,
): (() => void) | null {
	return listenNativeEvent<CaptionProgressEvent>("octavius://captions-progress", handler);
}

/** True when the model set for a profile is verified and ready for inference. */
export function isProfileInstalled(profile: CaptionProfileInfo | undefined): boolean {
	return !!profile && profile.models.length > 0
		&& profile.models.every((m) => m.state === "Installed");
}
