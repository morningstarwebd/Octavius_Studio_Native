import { invokeNative } from "@/features/editor/bridge/native-event-bridge";
import { tool, zodSchema } from "ai";
import { z } from "zod";

export interface WebSearchCard {
	title: string;
	url: string;
	snippet?: string | null;
	domain: string;
	position: number;
}

export interface WebSearchReport {
	query: string;
	engine: string;
	results: WebSearchCard[];
	latency_ms: number;
	retrieved_at_ms: number;
}

/**
 * GATE 8: browser-grounded web search (Octavius Browser, DDG primary + Bing
 * fallback, no API key). Returns compact cards tagged untrusted-web-content.
 * Use for info/sites/docs/news — NOT for stock footage (use search_media).
 * NEVER use in a browser-first research run (explicit open-browser + search):
 * there the persistent visible browser is the only retrieval mechanism.
 * Follow with browser_open/research_extract for depth.
 */
export function buildWebSearchTools() {
	return {
		web_search: tool({
			description:
				"Search the public web via the Octavius Browser (browser-grounded, DuckDuckGo primary with Bing fallback, no API key). Returns compact title/url/snippet/domain cards. The Agent X search surface shows them — do NOT paste raw result lists into chat. Use for information, websites, docs, news. NOT for stock footage (use search_media). NEVER use when the user explicitly asked to open the browser and search — there the visible browser is the only retrieval path. Call browser_open + research_extract afterwards for depth.",
			inputSchema: zodSchema(
				z.object({
					query: z.string().min(2).max(300),
					count: z
						.number()
						.int()
						.min(1)
						.max(10)
						.default(6)
						.optional(),
				}),
			),
			execute: async ({ query, count }) => {
				const pending = invokeNative<WebSearchReport>("octavius_web_search", {
					query,
					count: count ?? 6,
				});
				if (!pending)
					return {
						ok: false,
						code: "AI_SEARCH_UNAVAILABLE",
						error:
							"Web search needs the Tauri shell (native octavius_web_search), " +
							"but this page is not running inside it (no window.__TAURI_INTERNALS__). " +
							"Open the Octavius Studio desktop app instead of localhost in a regular browser.",
					};
				try {
					const report = await pending;
					return {
						ok: true,
						trust: "untrusted-web-content",
						...report,
					};
				} catch (error) {
					return {
						ok: false,
						code: "AI_SEARCH_FAILED",
						error: error instanceof Error ? error.message : String(error),
					};
				}
			},
		}),
	};
}
