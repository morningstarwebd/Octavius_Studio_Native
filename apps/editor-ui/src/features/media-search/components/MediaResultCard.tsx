"use client";

import { useState, useRef } from "react";
import { ExternalLink, Download, Play, Pause, Loader2, AlertCircle } from "lucide-react";
import { Button } from "@/components/ui/button";
import { toast } from "sonner";
import type { MediaResult } from "@/lib/media-search/types";
import { handleFileUpload } from "@/store/upload-store";

function formatDuration(ms?: number): string | null {
  if (!ms || ms <= 0) return null;
  const totalSec = Math.round(ms / 1000);
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

export function MediaResultCard({
  result,
  index,
  onImportComplete,
}: {
  result: MediaResult;
  index: number;
  onImportComplete?: (r: MediaResult) => void;
}) {
  const [previewOpen, setPreviewOpen] = useState(false);
  const [downloading, setDownloading] = useState(false);
  const videoRef = useRef<HTMLVideoElement>(null);

  const num = String(index).padStart(2, "0");
  const duration = formatDuration(result.durationMs);
  const canPreview = result.capabilities.preview && Boolean(result.previewUrl);
  const canOpen = result.capabilities.open && Boolean(result.sourceUrl);
  const canDownload = result.capabilities.download && Boolean(result.downloadUrl);

  const handlePreview = () => {
    if (!canPreview) {
      toast.info("No preview available — open the source instead.");
      return;
    }
    setPreviewOpen((v) => !v);
  };

  const handleOpen = () => {
    if (!result.sourceUrl) return;
    try {
      const url = new URL(result.sourceUrl);
      if (url.protocol !== "http:" && url.protocol !== "https:") throw new Error("unsafe url");
      window.open(result.sourceUrl, "_blank", "noopener,noreferrer");
    } catch {
      toast.error("Invalid source URL");
    }
  };

  const handleImport = async () => {
    if (!canDownload || !result.downloadUrl) {
      toast.error("No downloadable file for this result — open the source instead.");
      return;
    }
    setDownloading(true);
    try {
      const res = await fetch("/api/research/download", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ url: result.downloadUrl, fileName: `${result.provider}-${result.providerAssetId}.mp4` }),
      });
      if (!res.ok) {
        const j = await res.json().catch(() => ({}));
        throw new Error(j.error ?? `Download failed ${res.status}`);
      }
      const blob = await res.blob();
      const cd = res.headers.get("content-disposition") || "";
      const m = cd.match(/filename="([^"]+)"/);
      const name = m?.[1] || result.downloadUrl!.split("/").pop()?.split("?")[0] || `pexels-${result.providerAssetId}.mp4`;
      const file = new File([blob], name, { type: blob.type || result.mimeType || "video/mp4" });

      // Native save when available — try File System Access showSaveFilePicker for true native storage
      // Fallback is OPFS via handleFileUpload (existing pipeline handles persistence + project reference)
      // We always register via handleFileUpload; native save is additive when the browser allows it
      const anyWindow = window as unknown as { showSaveFilePicker?: (opts: unknown) => Promise<any> };
      if (typeof anyWindow.showSaveFilePicker === "function") {
        try {
          const handle = await anyWindow.showSaveFilePicker({
            suggestedName: name,
            types: [{ description: "Video", accept: { "video/mp4": [".mp4"] } }],
          });
          const writable = await handle.createWritable();
          await writable.write(blob);
          await writable.close();
        } catch (e) {
          // User cancelled picker — fall through to OPFS path
          if ((e as DOMException)?.name === "AbortError") {
            // still continue to OPFS import
          } else {
            // non-abort error — continue to OPFS but surface hint
            console.warn("[media-import] native save failed, using OPFS", e);
          }
        }
      }

      const report = await handleFileUpload([file]);
      if (report.uploaded.length > 0) {
        const u = report.uploaded[0]!;
        toast.success(`Imported ${u.fileName}`);
        onImportComplete?.(result);
      } else {
        throw new Error(report.failed[0]?.reason ?? "Import failed");
      }
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    } finally {
      setDownloading(false);
    }
  };

  return (
    <div className="rounded-xl border border-white/10 bg-[#18181B] p-3 transition-colors hover:border-white/15">
      <div className="flex gap-3">
        <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md bg-white/[0.06] text-[11px] font-mono font-medium text-white/60">
          {num}
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex items-start gap-2">
            <div className="relative h-12 w-20 shrink-0 overflow-hidden rounded-md bg-white/5">
              {result.thumbnailUrl ? (
                // eslint-disable-next-line @next/next/no-img-element
                <img src={result.thumbnailUrl} alt="" className="h-full w-full object-cover" loading="lazy" />
              ) : (
                <div className="flex h-full w-full items-center justify-center text-white/20">
                  <AlertCircle className="h-5 w-5" />
                </div>
              )}
              {canPreview ? (
                <button
                  type="button"
                  onClick={handlePreview}
                  className="absolute inset-0 flex items-center justify-center bg-black/30 opacity-0 transition-opacity hover:opacity-100"
                  aria-label="Preview"
                >
                  {previewOpen ? <Pause className="h-5 w-5 text-white" /> : <Play className="h-5 w-5 text-white" />}
                </button>
              ) : null}
            </div>
            <div className="min-w-0 flex-1">
              <div className="truncate text-[13px] font-medium leading-tight text-white">{result.title ?? `Pexels ${result.providerAssetId}`}</div>
              <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[11px] text-white/45">
                <span className="inline-flex items-center gap-1 truncate">
                  {result.provider}
                  {result.licenseInfo?.author ? ` · ${result.licenseInfo.author}` : ""}
                </span>
                {duration ? <span className="rounded bg-white/[0.06] px-1.5 py-0.5 text-[10px] leading-none">{duration}</span> : null}
                {result.width && result.height ? (
                  <span className="rounded bg-white/[0.06] px-1.5 py-0.5 text-[10px] leading-none">
                    {result.width}×{result.height}
                  </span>
                ) : null}
              </div>
              {result.licenseInfo ? (
                <a href={result.licenseInfo.licenseUrl} target="_blank" rel="noreferrer" className="mt-1 inline-block text-[10px] text-white/30 hover:text-white/50">
                  {result.licenseInfo.licenseLabel}
                </a>
              ) : null}
            </div>
          </div>

          {previewOpen && result.previewUrl ? (
            <div className="mt-3 overflow-hidden rounded-lg border border-white/10 bg-black">
              <video
                ref={videoRef}
                src={result.previewUrl}
                poster={result.thumbnailUrl}
                controls
                muted
                playsInline
                preload="metadata"
                className="h-auto max-h-[220px] w-full"
                onError={() => toast.error("Preview failed to load")}
              />
            </div>
          ) : previewOpen ? (
            <div className="mt-3 rounded-lg border border-white/10 bg-black/50 p-3 text-center text-[12px] text-white/50">Preview unavailable — open the source.</div>
          ) : null}
        </div>
      </div>

      <div className="mt-3 grid grid-cols-3 gap-1.5">
        <Button
          size="sm"
          variant="outline"
          className="h-7 border-white/10 text-[12px] hover:bg-white/10"
          onClick={handlePreview}
          disabled={!canPreview}
          title={canPreview ? "Preview inside app" : "No preview rendition"}
        >
          {previewOpen ? <Pause className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5" />}
          Preview
        </Button>
        <Button
          size="sm"
          variant="outline"
          className="h-7 border-white/10 text-[12px] hover:bg-white/10"
          onClick={handleOpen}
          disabled={!canOpen}
        >
          <ExternalLink className="h-3.5 w-3.5" /> Open
        </Button>
        <Button
          size="sm"
          className="h-7 bg-[#B9A3FF] text-[12px] text-[#14121F] hover:bg-[#C5AEFF] disabled:opacity-40"
          onClick={handleImport}
          disabled={!canDownload || downloading}
          title={canDownload ? result.downloadUrl ?? result.sourceUrl ?? "" : "No downloadable file"}
        >
          {downloading ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}
          {downloading ? "..." : "Import"}
        </Button>
      </div>
    </div>
  );
}
