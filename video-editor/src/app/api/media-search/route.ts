export const runtime = "nodejs";
export const dynamic = "force-dynamic";

import { runMediaSearch } from "@/lib/media-search/run-media-search";
import type { MediaSearchEvent, SearchIntent } from "@/lib/media-search/types";

function newRequestId(): string {
  return `ms-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
}

export async function POST(req: Request) {
  let body: any = {};
  try {
    body = await req.json();
  } catch {
    return new Response(JSON.stringify({ error: "Invalid JSON" }), { status: 400, headers: { "content-type": "application/json" } });
  }

  const naturalLanguageQuery = typeof body.naturalLanguageQuery === "string" ? body.naturalLanguageQuery.trim() : typeof body.query === "string" ? body.query.trim() : "";
  const normalizedQuery = typeof body.normalizedQuery === "string" ? body.normalizedQuery.trim() : naturalLanguageQuery;
  if (!normalizedQuery) {
    return new Response(JSON.stringify({ error: "Missing query", code: "INVALID_SEARCH_INTENT" }), {
      status: 400,
      headers: { "content-type": "application/json" },
    });
  }

  const requestId = typeof body.requestId === "string" && body.requestId.trim() ? body.requestId.trim() : newRequestId();
  const mediaType = body.mediaType === "image" || body.mediaType === "audio" || body.mediaType === "other" ? body.mediaType : "video";
  const page = typeof body.page === "number" ? Math.max(1, body.page) : 1;
  const pageSize = typeof body.pageSize === "number" ? Math.min(Math.max(body.pageSize, 1), 30) : 12;
  const providerIds: string[] | undefined = Array.isArray(body.providerIds) ? body.providerIds : Array.isArray(body.providers) ? body.providers : undefined;
  const constraints = body.constraints && typeof body.constraints === "object" ? body.constraints : undefined;

  // Session BYOK — keys travel per-request, never persisted server-side
  const providerKeys: Record<string, string> | undefined =
    body.providerKeys && typeof body.providerKeys === "object" ? body.providerKeys : body.apiKey ? { pexels: String(body.apiKey) } : undefined;

  // Also accept Authorization-style header for single-provider convenience (redacted from logs)
  const headerKey = req.headers.get("x-pexels-key")?.trim();
  const mergedKeys = { ...(providerKeys ?? {}) };
  if (headerKey && !mergedKeys.pexels) mergedKeys.pexels = headerKey;

  const intent: SearchIntent = {
    requestId,
    naturalLanguageQuery,
    normalizedQuery,
    mediaType,
    constraints,
    providerIds,
    page,
    pageSize,
    requestedAt: Date.now(),
  };

  const stream = new ReadableStream<Uint8Array>({
    async start(controller) {
      const enc = new TextEncoder();
      const send = (ev: MediaSearchEvent) => {
        controller.enqueue(enc.encode(JSON.stringify(ev) + "\n"));
      };
      const abort = new AbortController();
      const timeout = setTimeout(() => abort.abort(), 45_000);
      req.signal.addEventListener("abort", () => abort.abort(), { once: true });
      try {
        for await (const ev of runMediaSearch({ intent, providerKeys: mergedKeys, signal: abort.signal })) {
          send(ev);
        }
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        if (msg.includes("aborted") || msg.includes("Abort")) {
          send({ type: "search.failed", requestId, code: "PROVIDER_UNAVAILABLE", message: "Search cancelled" });
        } else {
          send({ type: "search.failed", requestId, code: "PROVIDER_UNAVAILABLE", message: msg });
        }
      } finally {
        clearTimeout(timeout);
        controller.close();
      }
    },
  });

  return new Response(stream, {
    headers: {
      "content-type": "application/x-ndjson; charset=utf-8",
      "cache-control": "no-store",
      "x-content-type-options": "nosniff",
    },
  });
}
