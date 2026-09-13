export const runtime = "nodejs";
export const dynamic = "force-dynamic";

// Server-side proxy download — avoids CORS and validates content-type/size.
// The client receives the bytes and feeds them into the existing handleFileUpload pipeline.
const MAX_BYTES = 200 * 1024 * 1024; // 200MB
const TIMEOUT_MS = 60_000;

function isAllowedUrl(u: string): boolean {
  try {
    const url = new URL(u);
    if (url.protocol !== "http:" && url.protocol !== "https:") return false;
    // Block private/local addresses
    const h = url.hostname.toLowerCase();
    if (h === "localhost" || h === "127.0.0.1" || h === "::1" || h.endsWith(".local")) return false;
    if (h.startsWith("10.") || h.startsWith("192.168.") || h.startsWith("172.")) return false;
    return true;
  } catch {
    return false;
  }
}

export async function POST(req: Request) {
  let body: any = {};
  try {
    body = await req.json();
  } catch {
    return new Response(JSON.stringify({ error: "Invalid JSON" }), { status: 400, headers: { "content-type": "application/json" } });
  }
  const url = typeof body.url === "string" ? body.url.trim() : "";
  const fileName = typeof body.fileName === "string" ? body.fileName.trim() : undefined;
  if (!url) return new Response(JSON.stringify({ error: "Missing url" }), { status: 400, headers: { "content-type": "application/json" } });
  if (!isAllowedUrl(url)) return new Response(JSON.stringify({ error: "URL not allowed" }), { status: 400, headers: { "content-type": "application/json" } });

  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), TIMEOUT_MS);
  req.signal.addEventListener("abort", () => ctrl.abort(), { once: true });

  try {
    const upstream = await fetch(url, {
      headers: { "user-agent": "Octavius-WebResearch/1.0", accept: "*/*" },
      signal: ctrl.signal,
      redirect: "follow",
    });
    if (!upstream.ok) return new Response(JSON.stringify({ error: `Upstream ${upstream.status}` }), { status: 502, headers: { "content-type": "application/json" } });

    const lenHeader = upstream.headers.get("content-length");
    if (lenHeader) {
      const len = Number(lenHeader);
      if (Number.isFinite(len) && len > MAX_BYTES) return new Response(JSON.stringify({ error: "File too large" }), { status: 413, headers: { "content-type": "application/json" } });
    }

    const ct = upstream.headers.get("content-type") || "application/octet-stream";
    if (/text\/html/i.test(ct)) {
      const text = await upstream.text().catch(() => "");
      const snippet = text.slice(0, 400).replace(/\s+/g, " ").trim();
      return new Response(
        JSON.stringify({
          error:
            "Source returned a web page, not a downloadable file (hotlink blocked or sign-in required). " +
            "Open the result in your browser instead." +
            (snippet ? ` Preview: ${snippet.slice(0, 160)}` : ""),
        }),
        { status: 502, headers: { "content-type": "application/json" } },
      );
    }
    // Pass-through streaming with size cap
    let seen = 0;
    const reader = upstream.body?.getReader();
    if (!reader) return new Response(JSON.stringify({ error: "No body" }), { status: 502, headers: { "content-type": "application/json" } });

    const stream = new ReadableStream<Uint8Array>({
      async pull(controller) {
        const { done, value } = await reader.read();
        if (done) {
          controller.close();
          return;
        }
        if (value) {
          seen += value.byteLength;
          if (seen > MAX_BYTES) {
            controller.error(new Error("File too large"));
            try { await reader.cancel(); } catch {}
            return;
          }
          controller.enqueue(value);
        }
      },
      cancel() {
        try { reader.cancel(); } catch {}
      },
    });

    const dispositionName = fileName || (() => {
      try {
        const p = new URL(url).pathname.split("/").pop() || "download";
        return p.split("?")[0] || "download";
      } catch { return "download"; }
    })();

    return new Response(stream, {
      headers: {
        "content-type": ct,
        "content-disposition": `attachment; filename="${dispositionName.replace(/"/g, "")}"`,
        "cache-control": "no-store",
      },
    });
  } catch (e) {
    const msg = e instanceof Error ? e.message : String(e);
    const aborted = msg.toLowerCase().includes("abort");
    return new Response(JSON.stringify({ error: aborted ? "Download timed out" : msg }), {
      status: aborted ? 504 : 502,
      headers: { "content-type": "application/json" },
    });
  } finally {
    clearTimeout(timer);
  }
}

// GET passthrough for simple <a href="/api/research/download?url=..."> style links (also used by window.open fallback)
export async function GET(req: Request) {
  const url = new URL(req.url).searchParams.get("url");
  const fileName = new URL(req.url).searchParams.get("fileName") ?? undefined;
  if (!url) return new Response(JSON.stringify({ error: "Missing url" }), { status: 400, headers: { "content-type": "application/json" } });
  return POST(new Request(req.url, { method: "POST", body: JSON.stringify({ url, fileName }), headers: { "content-type": "application/json" } }));
}
