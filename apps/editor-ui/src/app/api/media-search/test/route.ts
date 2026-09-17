export const runtime = "nodejs";
export const dynamic = "force-dynamic";

import { pexelsProvider } from "@/lib/media-search/providers/pexels";

export async function POST(req: Request) {
  let body: any = {};
  try {
    body = await req.json();
  } catch {
    return new Response(JSON.stringify({ ok: false, error: "Invalid JSON", code: "INVALID_SEARCH_INTENT" }), {
      status: 400,
      headers: { "content-type": "application/json" },
    });
  }

  const providerId = typeof body.providerId === "string" ? body.providerId : "pexels";
  const apiKey = typeof body.apiKey === "string" ? body.apiKey.trim() : "";

  if (providerId !== "pexels") {
    return new Response(JSON.stringify({ ok: false, error: `Unknown provider ${providerId}`, code: "PROVIDER_NOT_CONFIGURED" }), {
      status: 400,
      headers: { "content-type": "application/json" },
    });
  }

  if (!apiKey) {
    return new Response(JSON.stringify({ ok: false, error: "API key required", code: "PROVIDER_NOT_CONFIGURED" }), {
      status: 400,
      headers: { "content-type": "application/json" },
    });
  }

  try {
    // Minimal probe — 1 result
    const results = await pexelsProvider.search({
      intent: {
        requestId: `test-${Date.now()}`,
        naturalLanguageQuery: "nature",
        normalizedQuery: "nature",
        mediaType: "video",
        page: 1,
        pageSize: 1,
        requestedAt: Date.now(),
      },
      apiKey,
    });
    return new Response(JSON.stringify({ ok: true, providerId, message: `Connected — found ${results.length} preview result(s).` }), {
      headers: { "content-type": "application/json" },
    });
  } catch (e: any) {
    const code = e?.code ?? "PROVIDER_UNAVAILABLE";
    const msg = e instanceof Error ? e.message : String(e);
    const status = code === "PROVIDER_AUTH_FAILED" ? 401 : code === "PROVIDER_RATE_LIMITED" ? 429 : 502;
    return new Response(JSON.stringify({ ok: false, error: msg, code }), {
      status,
      headers: { "content-type": "application/json" },
    });
  }
}
