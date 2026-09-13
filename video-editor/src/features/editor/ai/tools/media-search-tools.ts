import { tool, zodSchema } from "ai";
import { z } from "zod";
import { requiresApproval } from "./approval-policy";
import { useMediaSearchStore, getMediaResultByRef } from "@/features/media-search/state/media-search-store";
import { useMediaSourcesStore } from "@/features/media-search/state/media-sources-store";
import type { MediaSearchEvent, SearchIntent } from "@/lib/media-search/types";
import { handleFileUpload } from "@/store/upload-store";

function normalizeQuery(raw: string): string {
  let q = raw.trim();
  q = q.replace(/^\s*(find|search|get|show)\s+(me\s+)?(some\s+)?/i, "");
  q = q.replace(/\s+/g, " ").trim();
  return q.length >= 2 ? q : raw.trim();
}

async function streamMediaSearch(
  intent: SearchIntent,
  providerKeys: Record<string, string> | undefined,
  signal?: AbortSignal,
): Promise<{ totalResults: number; error?: string }> {
  const store = useMediaSearchStore.getState();
  // Ensure run exists
  if (!store.runs[intent.requestId]) {
    store.applyEvent({ type: "search.started", requestId: intent.requestId, intent });
  }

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
    store.applyEvent({ type: "search.failed", requestId: intent.requestId, code: "PROVIDER_UNAVAILABLE", message: msg });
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
        useMediaSearchStore.getState().applyEvent(JSON.parse(tail) as MediaSearchEvent);
      } catch {}
    }
  } finally {
    try {
      reader.cancel();
    } catch {}
  }

  const run = useMediaSearchStore.getState().runs[intent.requestId];
  return { totalResults: run?.totalResults ?? run?.results.length ?? 0, error: run?.error };
}

export function buildMediaSearchTools() {
  return {
    search_media: tool({
      description:
        "Search for stock media (video) via Pexels using natural language. The UI will visibly show the agent typing the query, skeletons, thumbnails and previews — do NOT narrate per-source activity in text, the MediaSearchPanel shows it. Use when the user asks for stock footage, b-roll, or media discovery.",
      inputSchema: zodSchema(
        z.object({
          query: z.string().min(2).describe("Natural-language media request, e.g. 'horses running by the sea'"),
          mediaType: z.enum(["video", "image", "audio", "other"]).optional().describe("Default video"),
          constraints: z
            .object({
              free: z.boolean().optional(),
              noWatermark: z.boolean().optional(),
              notes: z.string().optional(),
            })
            .optional(),
          pageSize: z.number().min(1).max(30).optional().describe("Results count, default 12, max 30"),
          providerIds: z.array(z.string()).optional().describe("Explicit provider ids, default Pexels"),
        }),
      ),
      execute: async ({ query, mediaType, constraints, pageSize, providerIds }, opts: any) => {
        const raw = query.trim();
        if (!raw) return { ok: false, error: "Query is empty" };
        const normalized = normalizeQuery(raw);
        const requestId: string = (opts as any)?.toolCallId ?? `ms-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
        const intent: SearchIntent = {
          requestId,
          naturalLanguageQuery: raw,
          normalizedQuery: normalized,
          mediaType: (mediaType as any) ?? "video",
          constraints,
          providerIds,
          page: 1,
          pageSize: pageSize ?? 12,
          requestedAt: Date.now(),
        };

        // Session BYOK — read from in-memory store
        const keys = useMediaSourcesStore.getState().keys;
        const providerKeys: Record<string, string> = {};
        for (const [k, v] of Object.entries(keys)) if (v?.trim()) providerKeys[k] = v.trim();

        try {
          const { totalResults } = await streamMediaSearch(intent, Object.keys(providerKeys).length ? providerKeys : undefined, opts?.abortSignal);
          const run = useMediaSearchStore.getState().runs[requestId];
          const results = run?.results ?? [];
          const capped = results.slice(0, Math.min(12, pageSize ?? 12));
          return {
            ok: true,
            requestId,
            query: raw,
            normalizedQuery: normalized,
            totalResults,
            results: capped.map((r, i) => ({
              id: r.id,
              index: i + 1,
              title: r.title,
              provider: r.provider,
              thumbnailUrl: r.thumbnailUrl,
              previewUrl: r.previewUrl,
              sourceUrl: r.sourceUrl,
              domain: "pexels.com",
              capabilities: r.capabilities,
              durationMs: r.durationMs,
              width: r.width,
              height: r.height,
            })),
            note:
              capped.length > 0
                ? `Found ${totalResults} results — showing ${capped.length}. MediaSearchPanel visualizes the search. User can Preview, Open, or Import (e.g. "import the first one").`
                : run?.errorCode === "PROVIDER_NOT_CONFIGURED"
                  ? "Pexels API key not configured — ask the user to add it in Media Sources (session-only). Then retry."
                  : "No matching videos were found.",
          };
        } catch (e) {
          const msg = e instanceof Error ? e.message : String(e);
          return { ok: false, query: raw, requestId, error: msg };
        }
      },
    }),

    get_media_details: tool({
      description: "Get normalized details for a media search result by ref (e.g. '1', '#2', 'first') including capabilities, license, and URLs.",
      inputSchema: zodSchema(z.object({ ref: z.string().min(1).describe("Result ref like '1', '#2', 'first', 'last' or a MediaResult id") })),
      execute: async ({ ref }) => {
        const r = getMediaResultByRef(ref);
        if (!r) return { ok: false, error: `No media result for "${ref}".` };
        return { ok: true, result: r };
      },
    }),

    preview_media: tool({
      description: "Check whether a media result has a playable preview and return its preview URL status.",
      inputSchema: zodSchema(z.object({ ref: z.string().min(1).describe("Result ref like '1', '#2', 'first'") })),
      execute: async ({ ref }) => {
        const r = getMediaResultByRef(ref);
        if (!r) return { ok: false, error: `No media result for "${ref}".` };
        if (!r.capabilities.preview || !r.previewUrl) {
          return { ok: false, resultId: r.id, code: "PREVIEW_UNAVAILABLE", message: "No preview rendition — open the source instead.", previewUrl: null };
        }
        // Optional lightweight HEAD check (best-effort) — don't block on failure
        try {
          const head = await fetch(r.previewUrl, { method: "HEAD", mode: "no-cors" as RequestMode });
          // no-cors opaque — can't read status, assume ok
          void head;
        } catch {}
        return { ok: true, resultId: r.id, previewUrl: r.previewUrl, previewable: true, mimeType: r.mimeType };
      },
    }),

    download_and_import: tool({
      description:
        "Download a media search result by ref and import it into the project. Approval required. Writes to native storage when available (File System Access), otherwise to OPFS + project reference. Use only after explicit user direction like 'import the first one'.",
      inputSchema: zodSchema(
        z.object({
          ref: z.string().min(1).describe("Result ref like '1', '#3', 'first', 'last'"),
          fileName: z.string().optional().describe("Optional override file name"),
        }),
      ),
      needsApproval: requiresApproval("download_and_import"),
      execute: async ({ ref, fileName }) => {
        const r = getMediaResultByRef(ref);
        if (!r) return { ok: false, error: `No media result for "${ref}".` };
        if (!r.capabilities.download || !r.downloadUrl) {
          return { ok: false, error: "No downloadable file for this result — open the source instead.", code: "DOWNLOAD_UNAVAILABLE", resultId: r.id };
        }
        try {
          const res = await fetch("/api/research/download", {
            method: "POST",
            headers: { "content-type": "application/json" },
            body: JSON.stringify({ url: r.downloadUrl, fileName }),
          });
          if (!res.ok) {
            const j = await res.json().catch(() => ({}));
            return { ok: false, error: j.error ?? `Download failed ${res.status}`, resultId: r.id };
          }
          const blob = await res.blob();
          const cd = res.headers.get("content-disposition") || "";
          const m = cd.match(/filename="([^"]+)"/);
          const name = fileName || m?.[1] || r.downloadUrl!.split("/").pop()?.split("?")[0] || `pexels-${r.providerAssetId}.mp4`;
          const file = new File([blob], name, { type: blob.type || r.mimeType || "video/mp4" });

          // Try native save when File System Access is available
          const anyWindow = typeof window !== "undefined" ? (window as unknown as { showSaveFilePicker?: (opts: unknown) => Promise<any> }) : null;
          if (anyWindow?.showSaveFilePicker) {
            try {
              const handle = await anyWindow.showSaveFilePicker({
                suggestedName: name,
                types: [{ description: "Video", accept: { "video/mp4": [".mp4"] } }],
              });
              const writable = await handle.createWritable();
              await writable.write(blob);
              await writable.close();
            } catch (e) {
              if ((e as DOMException)?.name !== "AbortError") console.warn("[media-import] native save failed", e);
            }
          }

          const report = await handleFileUpload([file]);
          if (report.uploaded.length > 0) {
            const u = report.uploaded[0]!;
            return {
              ok: true,
              resultId: r.id,
              fileName: u.fileName,
              id: u.id,
              assetRef: (u as any).assetRef,
              message: `Imported ${u.fileName} to project.`,
            };
          }
          return { ok: false, error: report.failed[0]?.reason ?? "Import failed", resultId: r.id };
        } catch (e) {
          return { ok: false, error: String((e as Error).message), resultId: r.id };
        }
      },
    }),
  };
}
