import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
/**
 * media-capability-contract.test.ts — GATE 10: browser-first media.
 *
 * MediaCandidate normalizes any discovery source (Pexels API today,
 * browser-grounded pages tomorrow) into one shape with an HONEST
 * `downloadable` flag: "page contains a video" is not "directly
 * downloadable" (M3U8/DASH/blob/DRM have no direct file URL).
 */
import { test } from "node:test";
import type { MediaResult } from "../src/lib/media-search/types";
import {
	isDirectlyDownloadable,
	toMediaCandidate,
} from "../src/lib/media-search/media-candidates";
import { feedNativeMediaResults } from "../src/features/editor/ai/tools/media-search-tools";
import { useMediaSearchStore } from "../src/features/media-search/state/media-search-store";

function pexelsResult(): MediaResult {
	return {
		id: "pexels-123",
		provider: "pexels",
		providerAssetId: "123",
		title: "Pexels 123 — horses",
		thumbnailUrl: "https://images.pexels.com/thumb.jpg",
		previewUrl: "https://videos.pexels.com/sd.mp4",
		sourceUrl: "https://www.pexels.com/video/123/",
		downloadUrl:
			"https://videos.pexels.com/video-files/123/hd.mp4?auto=compress&cs=tinysrgb",
		durationMs: 8000,
		width: 1920,
		height: 1080,
		mimeType: "video/mp4",
		capabilities: { preview: true, open: true, download: true, import: true },
		retrievedAt: Date.now(),
	};
}

test("GATE10: Pexels results normalize to downloadable candidates", () => {
	const candidate = toMediaCandidate(pexelsResult());
	assert.equal(candidate.pageUrl, "https://www.pexels.com/video/123/");
	assert.ok(candidate.mediaUrl?.includes("hd.mp4"));
	assert.equal(candidate.thumbnailUrl, "https://images.pexels.com/thumb.jpg");
	assert.equal(candidate.mediaType, "video");
	assert.equal(candidate.source, "pexels");
	assert.equal(candidate.downloadable, true);
	assert.equal(candidate.downloadBlockedReason, undefined);
});

test("GATE10: downloadable distinguishes direct files from streams", () => {
	// Direct files (even signed query URLs) are downloadable.
	assert.deepEqual(isDirectlyDownloadable("https://cdn.example/v.mp4"), {
		downloadable: true,
	});
	assert.deepEqual(
		isDirectlyDownloadable("https://cdn.example/v.mp4?token=abc&exp=123"),
		{ downloadable: true },
	);
	// Stream/DRM shapes are NOT directly downloadable.
	for (const url of [
		"https://cdn.example/stream.m3u8",
		"https://cdn.example/video.mpd",
		"https://cdn.example/dash/seg.m4s",
		"https://cdn.example/hls/playlist.m3u8?token=x",
		"blob:https://example.com/uuid",
		"data:video/mp4;base64,AAA",
		"",
	]) {
		const verdict = isDirectlyDownloadable(url);
		assert.equal(
			verdict.downloadable,
			false,
			`${url} must not be directly downloadable`,
		);
		assert.ok(verdict.reason, "a reason is required");
	}
	// Missing URL on a page result: present but not downloadable.
	const candidate = toMediaCandidate({
		...pexelsResult(),
		downloadUrl: null,
		capabilities: { preview: true, open: true, download: false, import: false },
	});
	assert.equal(candidate.downloadable, false);
	assert.ok(candidate.downloadBlockedReason);
});

test("GATE10: packaged app prefers native media paths (dev keeps /api)", () => {
	const tools = readToolsSource();
	const nativeSearch = tools.indexOf("octavius_media_search");
	const apiSearch = tools.indexOf("/api/media-search");
	const nativeFetch = tools.indexOf("octavius_media_fetch");
	const apiDownload = tools.indexOf("/api/research/download");
	assert.ok(nativeSearch !== -1, "native media search command must be used");
	assert.ok(nativeFetch !== -1, "native media fetch command must be used");
	// Dev fallbacks stay for the web build…
	assert.ok(apiSearch !== -1 && apiDownload !== -1);
	// …but native-first: the native branch precedes the /api fallback.
	assert.ok(
		nativeSearch < apiSearch,
		"native search must precede the /api fallback",
	);
	assert.ok(
		nativeFetch < apiDownload,
		"native fetch must precede the /api fallback",
	);
});

function readToolsSource(): string {
	/** If split into a module directory, join the parts instead. */
	try {
		return readFileSync(
			"src/features/editor/ai/tools/media-search-tools.ts",
			"utf8",
		);
	} catch {
		const dir = "src/features/editor/ai/tools/media-search-tools";
		return readdirSync(dir)
			.filter((f) => /\.(ts|tsx)$/.test(f))
			.sort()
			.map((f) => readFileSync(`${dir}/${f}`, "utf8"))
			.join("\n");
	}
}

test("GATE10: native provider responses feed the store like streaming events", () => {
	const requestId = "ms-native-feed-test";
	useMediaSearchStore.getState().resetRun(requestId);
	const intent = {
		requestId,
		naturalLanguageQuery: "horses",
		normalizedQuery: "horses",
		mediaType: "video",
		page: 1,
		pageSize: 12,
		requestedAt: Date.now(),
	} as const;
	const fed = feedNativeMediaResults(requestId, { ...intent }, {
		results: [pexelsResult()],
		total_results: 1,
		provider: "pexels",
	});
	assert.equal(fed, 1);
	const run = useMediaSearchStore.getState().runs[requestId];
	assert.ok(run, "run must exist");
	assert.equal(run.results.length, 1);
	assert.equal(run.totalResults, 1);
	useMediaSearchStore.getState().resetRun(requestId);
});
