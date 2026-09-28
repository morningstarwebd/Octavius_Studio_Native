import type { MediaResult, MediaType } from "./types";

/**
 * GATE 10: MediaCandidate — one normalized shape for every discovery source
 * (Pexels API today, browser-grounded pages tomorrow).
 *
 * The load-bearing distinction: `downloadable` means "we hold a direct file
 * URL the native importer can fetch", NOT "the page contains a video".
 * Stream/DRM shapes (M3U8/DASH/blob) are present-but-not-downloadable.
 */
export interface MediaCandidate {
	title?: string;
	pageUrl: string;
	mediaUrl?: string;
	thumbnailUrl?: string;
	mediaType: MediaType;
	durationMs?: number;
	width?: number;
	height?: number;
	source: string;
	downloadable: boolean;
	downloadBlockedReason?: string;
}

export interface DownloadVerdict {
	downloadable: boolean;
	reason?: string;
}

/** Streaming/DRM indicators that rule out direct-file download. */
const NON_DOWNLOADABLE_PATTERNS: Array<{ pattern: RegExp; reason: string }> = [
	{ pattern: /^blob:/i, reason: "MEDIA_IS_BLOB_HANDLE" },
	{ pattern: /^data:/i, reason: "MEDIA_IS_DATA_URL" },
	{ pattern: /\.m3u8(\?|#|$)/i, reason: "MEDIA_IS_HLS_STREAM" },
	{ pattern: /\.mpd(\?|#|$)/i, reason: "MEDIA_IS_DASH_STREAM" },
	{ pattern: /\/(dash|hls)\//i, reason: "MEDIA_IS_ADAPTIVE_STREAM" },
	{ pattern: /drm|widevine|fairplay|playready/i, reason: "MEDIA_IS_DRM_PROTECTED" },
];

export function isDirectlyDownloadable(url: string | null | undefined): DownloadVerdict {
	if (!url || !url.trim()) {
		return { downloadable: false, reason: "DOWNLOAD_UNAVAILABLE" };
	}
	const trimmed = url.trim();
	const lower = trimmed.toLowerCase();
	if (!lower.startsWith("https://")) {
		return { downloadable: false, reason: "DOWNLOAD_UNAVAILABLE" };
	}
	for (const { pattern, reason } of NON_DOWNLOADABLE_PATTERNS) {
		if (pattern.test(trimmed)) return { downloadable: false, reason };
	}
	// Signed query URLs (Pexels file links carry tokens) are still direct
	// files — only the shapes above disqualify.
	return { downloadable: true };
}

function mediaTypeOf(result: MediaResult): MediaType {
	const mime = (result.mimeType ?? "").toLowerCase();
	if (mime.startsWith("image/")) return "image";
	if (mime.startsWith("audio/")) return "audio";
	if (mime.startsWith("video/")) return "video";
	return "video";
}

export function toMediaCandidate(result: MediaResult): MediaCandidate {
	const verdict = result.capabilities.download
		? isDirectlyDownloadable(result.downloadUrl)
		: { downloadable: false as const, reason: "DOWNLOAD_UNAVAILABLE" };
	return {
		title: result.title,
		pageUrl: result.sourceUrl ?? result.downloadUrl ?? "",
		mediaUrl: result.downloadUrl ?? undefined,
		thumbnailUrl: result.thumbnailUrl,
		mediaType: mediaTypeOf(result),
		durationMs: result.durationMs,
		width: result.width,
		height: result.height,
		source: result.provider,
		downloadable: verdict.downloadable,
		downloadBlockedReason: verdict.downloadable ? undefined : verdict.reason,
	};
}
