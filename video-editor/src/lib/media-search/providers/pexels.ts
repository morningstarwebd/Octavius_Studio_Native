import type { MediaProvider, MediaResult, SearchIntent } from "../types";

function pickPreviewFile(videoFiles: any[]): { url: string; mimeType?: string } | null {
  if (!videoFiles?.length) return null;
  // Prefer SD mp4 for preview (lightweight), fallback to smallest HD, fallback to first mp4, fallback to first file
  const mp4s = videoFiles.filter((f: any) => f.file_type === "video/mp4");
  if (mp4s.length) {
    const sd = mp4s.find((f: any) => f.quality === "sd");
    if (sd) return { url: sd.link, mimeType: sd.file_type };
    // smallest hd
    const hds = mp4s.filter((f: any) => f.quality === "hd").sort((a: any, b: any) => (a.width ?? 9999) - (b.width ?? 9999));
    if (hds.length) return { url: hds[0].link, mimeType: hds[0].file_type };
    return { url: mp4s[0].link, mimeType: mp4s[0].file_type };
  }
  return { url: videoFiles[0].link, mimeType: videoFiles[0].file_type };
}

function pickDownloadFile(videoFiles: any[]): { url: string; mimeType?: string; quality?: string } | null {
  if (!videoFiles?.length) return null;
  const mp4s = videoFiles.filter((f: any) => f.file_type === "video/mp4");
  if (mp4s.length) {
    const hd = mp4s.find((f: any) => f.quality === "hd");
    if (hd) return { url: hd.link, mimeType: hd.file_type, quality: hd.quality };
    // best available
    const sorted = [...mp4s].sort((a: any, b: any) => (b.width ?? 0) - (a.width ?? 0));
    return { url: sorted[0].link, mimeType: sorted[0].file_type, quality: sorted[0].quality };
  }
  return { url: videoFiles[0].link, mimeType: videoFiles[0].file_type };
}

function cleanQuery(raw: string): string {
  let q = raw.trim();
  // Strip leading "find me" boilerplate
  q = q.replace(/^\s*(find|search|get|show)\s+(me\s+)?(some\s+)?/i, "");
  q = q.replace(/^\s*a\s+video\s*(where|of|about)?\s*/i, "");
  q = q.replace(/^\s*video\s*(of|where)?\s*/i, "");
  q = q.replace(/^\s*stock\s*(footage\s*)?/i, "");
  q = q.trim();
  // Remove watermark/free boilerplate from query — these are constraints, not search terms
  q = q.replace(/,?\s*(completely\s+)?free\s+stock\s+footage\s*,?/i, " ");
  q = q.replace(/,?\s*without\s+watermark\s*,?/i, " ");
  q = q.replace(/,?\s*no\s+watermark\s*,?/i, " ");
  q = q.replace(/\s+/g, " ").trim();
  return q.length >= 2 ? q : raw.trim();
}

export function getPexelsLicenseInfo(author?: string, authorUrl?: string) {
  return {
    providerName: "Pexels",
    licenseLabel: "Pexels License — free to use",
    licenseUrl: "https://www.pexels.com/license/",
    author,
    authorUrl,
  };
}

export const pexelsProvider: MediaProvider = {
  id: "pexels",
  name: "Pexels",
  domain: "pexels.com",
  requiresKey: true,

  async search({ intent, apiKey, signal, emitActivity }) {
    const key = apiKey || process.env.PEXELS_API_KEY || "";
    if (!key) {
      const err: any = new Error("Pexels API key not configured — add it in Media Sources settings.");
      err.code = "PROVIDER_NOT_CONFIGURED";
      err.providerId = "pexels";
      throw err;
    }

    const page = Math.max(1, intent.page ?? 1);
    const pageSize = Math.min(Math.max(intent.pageSize ?? 12, 1), 30);
    const normalizedQuery = intent.normalizedQuery?.trim() || intent.naturalLanguageQuery.trim();
    const cleaned = cleanQuery(normalizedQuery);

    emitActivity?.("Searching Pexels");

    const candidates = cleaned !== normalizedQuery && cleaned.length >= 3 ? [cleaned, normalizedQuery] : [cleaned];

    for (let attempt = 0; attempt < candidates.length; attempt++) {
      const term = candidates[attempt]!;
      if (attempt > 0) emitActivity?.("Trying broader search");

      const url = `https://api.pexels.com/videos/search?query=${encodeURIComponent(term)}&per_page=${pageSize}&page=${page}`;
      let res: Response;
      try {
        res = await fetch(url, {
          headers: { Authorization: key, "user-agent": "Octavius-MediaSearch/1.0" },
          signal,
        });
      } catch (e) {
        if ((e as Error).name === "AbortError") throw e;
        const err: any = new Error(`Network error reaching Pexels: ${(e as Error).message}`);
        err.code = "PROVIDER_UNAVAILABLE";
        err.providerId = "pexels";
        throw err;
      }

      if (res.status === 401 || res.status === 403) {
        const err: any = new Error("Pexels API key rejected — check your key in Media Sources settings.");
        err.code = "PROVIDER_AUTH_FAILED";
        err.providerId = "pexels";
        err.status = res.status;
        throw err;
      }

      if (res.status === 429) {
        const retryAfter = res.headers.get("retry-after");
        const err: any = new Error("Pexels rate limit reached — wait a moment and retry.");
        err.code = "PROVIDER_RATE_LIMITED";
        err.providerId = "pexels";
        err.retryAfterSec = retryAfter ? parseInt(retryAfter, 10) : undefined;
        throw err;
      }

      if (!res.ok) {
        const text = await res.text().catch(() => "");
        if (attempt + 1 < candidates.length) continue;
        const err: any = new Error(`Pexels ${res.status} ${text.slice(0, 200)}`);
        err.code = "PROVIDER_UNAVAILABLE";
        err.providerId = "pexels";
        throw err;
      }

      const data = (await res.json()) as any;
      const videos: any[] = data.videos ?? [];
      if (videos.length === 0 && attempt + 1 < candidates.length) {
        emitActivity?.("No matches — trying alternative query");
        continue;
      }

      emitActivity?.("Reviewing results");

      return videos.slice(0, pageSize).map((v: any): MediaResult => {
        const preview = pickPreviewFile(v.video_files);
        const download = pickDownloadFile(v.video_files);
        const thumb = v.image as string | undefined;
        const sourceUrl = v.url as string | undefined;
        const title = v.url ? `Pexels ${v.id} — ${cleaned}` : `Pexels ${v.id}`;
        return {
          id: `pexels-${v.id}`,
          provider: "pexels",
          providerAssetId: String(v.id),
          title,
          thumbnailUrl: thumb,
          previewUrl: preview?.url ?? null,
          sourceUrl: sourceUrl ?? `https://www.pexels.com/video/${v.id}/`,
          downloadUrl: download?.url ?? null,
          durationMs: typeof v.duration === "number" ? Math.round(v.duration * 1000) : undefined,
          width: v.width,
          height: v.height,
          mimeType: download?.mimeType ?? preview?.mimeType ?? "video/mp4",
          providerMetadata: {
            fps: v.video_files?.[0]?.fps,
            video_files: v.video_files,
            video_pictures: v.video_pictures,
            pexelsUrl: v.url,
          },
          capabilities: {
            preview: Boolean(preview?.url),
            open: Boolean(sourceUrl),
            download: Boolean(download?.url),
            import: Boolean(download?.url),
          },
          licenseInfo: getPexelsLicenseInfo(v.user?.name, v.user?.url),
          retrievedAt: Date.now(),
        };
      });
    }

    return [];
  },
};
