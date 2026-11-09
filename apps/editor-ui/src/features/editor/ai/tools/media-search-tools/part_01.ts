// Part 1 of the split module (mechanical; logic unchanged).
import { invokeNative } from "@/features/editor/bridge/native-event-bridge";
import {
	useMediaSearchStore,
	getMediaResultByRef,
} from "@/features/media-search/state/media-search-store";
import type {
	MediaResult,
	MediaSearchEvent,
	SearchIntent,
} from "@/lib/media-search/types";
export function normalizeQuery(raw: string): string {
	let q = raw.trim();
	q = q.replace(/^\s*(find|search|get|show)\s+(me\s+)?(some\s+)?/i, "");
	q = q.replace(/\s+/g, " ").trim();
	return q.length >= 2 ? q : raw.trim();
}
/**
 * GATE 10: feed a native (non-streaming) provider response into the media
 * search store through the SAME event sequence the streaming route produces,
 * so panels, refs, and details work identically on both transports.
 */
export function feedNativeMediaResults(
	requestId: string,
	intent: SearchIntent,
	response: { results: MediaResult[]; total_results: number; provider: string },
): number {
	const store = useMediaSearchStore.getState();
	if (!store.runs[requestId]) {
		store.applyEvent({ type: "search.started", requestId, intent });
	}
	store.applyEvent({
		type: "provider.searching",
		requestId,
		providerId: response.provider,
		providerName: response.provider,
	});
	if (response.results.length === 0) {
		store.applyEvent({ type: "search.completed", requestId, totalResults: 0 });
		return 0;
	}
	store.applyEvent({
		type: "results.received",
		requestId,
		providerId: response.provider,
		results: response.results,
	});
	store.applyEvent({
		type: "search.completed",
		requestId,
		totalResults: response.total_results,
	});
	return response.results.length;
}
export async function streamMediaSearch(
	intent: SearchIntent,
	providerKeys: Record<string, string> | undefined,
	signal?: AbortSignal,
): Promise<{ totalResults: number; error?: string }> {
	const store = useMediaSearchStore.getState();
	// Ensure run exists
	if (!store.runs[intent.requestId]) {
		store.applyEvent({
			type: "search.started",
			requestId: intent.requestId,
			intent,
		});
	}
	// NATIVE FIRST (GATE 10): the packaged Tauri app serves no Next `/api/*`
	// routes, so media search goes through the Rust Pexels adapter there.
	const nativeIds = intent.providerIds ?? ["pexels"];
	const nativeSearch = invokeNative<{
		results: MediaResult[];
		total_results: number;
		provider: string;
	}>("octavius_media_search", {
		query: intent.normalizedQuery || intent.naturalLanguageQuery,
		// Tauri v2 takes command arguments in camelCase and maps them onto the
		// snake_case Rust params. Sending `page_size`/`api_key` made every call
		// fail with "missing required key apiKey" BEFORE the search could run, so
		// stock footage never worked at all. `query` and `page` are single-word and
		// were unaffected, which is why only these two broke.
		pageSize: intent.pageSize ?? 12,
		page: intent.page ?? 1,
		apiKey: providerKeys?.pexels ?? "",
	});
	if (nativeSearch) {
		if (!nativeIds.includes("pexels")) {
			const msg = `Native media search currently serves Pexels only (requested: ${nativeIds.join(", ")}).`;
			store.applyEvent({
				type: "search.failed",
				requestId: intent.requestId,
				code: "PROVIDER_NOT_CONFIGURED",
				message: msg,
			});
			throw new Error(msg);
		}
		try {
			const res = await nativeSearch;
			const total = feedNativeMediaResults(intent.requestId, intent, res);
			return { totalResults: total };
		} catch (e) {
			const msg = e instanceof Error ? e.message : String(e);
			if (msg.startsWith("AI_MEDIA_KEY_REQUIRED")) {
				store.applyEvent({
					type: "search.failed",
					requestId: intent.requestId,
					code: "PROVIDER_NOT_CONFIGURED",
					message: msg,
				});
			} else if (msg.startsWith("AI_MEDIA_PROVIDER_AUTH")) {
				store.applyEvent({
					type: "provider.auth_failed",
					requestId: intent.requestId,
					providerId: "pexels",
					message: msg,
				});
			} else if (msg.startsWith("AI_MEDIA_PROVIDER_RATELIMIT")) {
				const retryAfterSec = /retry after (\d+)s/i.exec(msg)?.[1];
				store.applyEvent({
					type: "provider.rate_limited",
					requestId: intent.requestId,
					providerId: "pexels",
					retryAfterSec: retryAfterSec ? Number(retryAfterSec) : undefined,
					message: msg,
				});
			} else {
				store.applyEvent({
					type: "search.failed",
					requestId: intent.requestId,
					code: "PROVIDER_UNAVAILABLE",
					message: msg,
				});
			}
			throw new Error(msg);
		}
	}
	// WEB DEV FALLBACK: the Next route exists only outside the packaged app.
	const res = await fetch("/api/media-search", {
		method: "POST",
		headers: { "content-type": "application/json" },
		body: JSON.stringify({
			requestId: intent.requestId,
			naturalLanguageQuery: intent.naturalLanguageQuery,
			normalizedQuery: intent.normalizedQuery,
			mediaType: intent.mediaType,
			constraints: intent.constraints,
			providerIds: intent.providerIds,
			page: intent.page,
			pageSize: intent.pageSize,
			providerKeys,
		}),
		signal,
	});
	if (!res.ok) {
		const text = await res.text().catch(() => "");
		let msg = `Media search failed ${res.status}`;
		try {
			const j = JSON.parse(text);
			if (j.error) msg = j.error;
		} catch {
			if (text) msg = text.slice(0, 300);
		}
		store.applyEvent({
			type: "search.failed",
			requestId: intent.requestId,
			code: "PROVIDER_UNAVAILABLE",
			message: msg,
		});
		throw new Error(msg);
	}
	if (!res.body) throw new Error("No response body");
	const reader = res.body.getReader();
	const decoder = new TextDecoder();
	let buf = "";
	try {
		while (true) {
			const { done, value } = await reader.read();
			if (done) break;
			buf += decoder.decode(value, { stream: true });
			let nl: number;
			while ((nl = buf.indexOf("\n")) !== -1) {
				const line = buf.slice(0, nl).trim();
				buf = buf.slice(nl + 1);
				if (!line) continue;
				try {
					const ev = JSON.parse(line) as MediaSearchEvent;
					useMediaSearchStore.getState().applyEvent(ev);
				} catch {}
			}
		}
		const tail = buf.trim();
		if (tail) {
			try {
				useMediaSearchStore
					.getState()
					.applyEvent(JSON.parse(tail) as MediaSearchEvent);
			} catch {}
		}
	} finally {
		try {
			reader.cancel();
		} catch {}
	}
	const run = useMediaSearchStore.getState().runs[intent.requestId];
	return {
		totalResults: run?.totalResults ?? run?.results.length ?? 0,
		error: run?.error,
	};
}
