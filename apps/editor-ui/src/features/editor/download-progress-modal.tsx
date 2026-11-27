import { Dialog, DialogContent } from "@/components/ui/dialog";
import { useDownloadState } from "./store/use-download-state";
import { Button } from "@/components/ui/button";
import { ProgressBar } from "@/components/ui/progress-bar";
import { CircleCheckIcon, XIcon } from "lucide-react";
import { DialogDescription, DialogTitle } from "@radix-ui/react-dialog";
import { download } from "@/utils/download";
import { formatTime, formatFrame } from "./render/export/progress";
import { getRuntimeBuildLabel } from "./render/native-export-adapter";
import { invokeNative } from "./bridge/native-event-bridge";
import { useState } from "react";

const STAGE_LABELS: Record<string, string> = {
  preparing: "Preparing export...",
  "loading-fonts": "Loading fonts...",
  "rendering-frames": "Rendering frames...",
  "rendering-audio": "Processing audio...",
  "muxing-mp4": "Finalizing video...",
  done: "Export complete",
  cancelled: "Export cancelled",
  error: "Export failed",
};

const DownloadProgressModal = () => {
  const {
    progress,
    displayProgressModal,
    output,
    actions,
    exportStage,
    exportDetail,
    exportElapsedMs,
    exportEstimatedMs,
    exportTotalFrames,
    exportCurrentFrame,
  } = useDownloadState();
  // Completion is a PHASE, not a number: prefer the typed stage over
  // inferring from `progress === 100` (progress can reach 100 with stage
  // still "rendering-frames" mid-encode, and 10-frame exports land at
  // progress 100 with no output ready).
  const isCompleted = exportStage === "done" && !!output?.url;
  const [saveStatus, setSaveStatus] = useState<{ error?: string; path?: string } | null>(null);

  const handleDownload = async () => {
    if (!output) {
      console.error("[Download] No export output available — export may still be finalizing");
      return;
    }
    // The native pipeline writes to Rust-owned storage, which the webview's
    // asset protocol refuses to load. The renderer supplies only the job id;
    // Rust resolves the artifact and copies it to a dialog-chosen destination.
    if (output.jobId) {
      const pending = invokeNative<string | null>(
        "octavius_export_save",
        { jobId: output.jobId, suggestedName: "exported-video.mp4" },
        // The dialog waits on the user; the invoke timeout must not.
        { timeoutMs: 0 },
      );
      setSaveStatus(null);
      if (pending) {
        try {
          const saved = await pending;
          if (saved) {
            setSaveStatus({ path: saved });
            console.log(`[Download] Saved to ${saved}`);
          } else {
            setSaveStatus({ error: "Save cancelled." });
          }
          return;
        } catch (error) {
          const message = error instanceof Error ? error.message : String(error);
          setSaveStatus({ error: `Could not save the file: ${message}` });
          console.error("[Download] Native save failed:", error);
          // Do not silently fall back to the asset URL: a custom output
          // directory is outside the webview asset scope and would 403.
          return;
        }
      }
    }
    if (output.url) {
      console.log("[Download] Starting download:", output.url);
      await download(output.url, "exported-video.mp4");
    }
  };

  return (
    <Dialog
      open={displayProgressModal}
      onOpenChange={actions.setDisplayProgressModal}
    >
      <DialogContent showCloseButton={false} className="flex h-[627px] flex-col gap-0 bg-background p-0 sm:max-w-[844px]">
        <DialogTitle className="hidden" />
        <DialogDescription className="hidden" />
        <XIcon
          onClick={() => actions.setDisplayProgressModal(false)}
          className="absolute right-4 top-5 h-5 w-5 text-zinc-400 hover:cursor-pointer hover:text-zinc-500"
        />
        <div className="flex h-16 items-center border-b px-4 font-medium">
          Export
        </div>
        {isCompleted ? (
          <div className="flex flex-1 flex-col items-center justify-center gap-2 space-y-4">
            <div className="flex flex-col items-center space-y-1 text-center">
              <div className="font-semibold">
                <CircleCheckIcon />
              </div>
              <div className="font-bold">Exported</div>
              <div className="text-muted-foreground">
                You can download the video to your device.
              </div>
            </div>
            <Button onClick={handleDownload}>Download</Button>
            {saveStatus?.error && (
              <div role="alert" className="text-xs text-red-400">{saveStatus.error}</div>
            )}
            {saveStatus?.path && (
              <div className="text-xs text-emerald-400">Saved to {saveStatus.path}</div>
            )}
          </div>
        ) : (
          <div className="flex flex-1 flex-col items-center justify-center gap-4">
            <div className="text-5xl font-semibold">
              {Math.floor(progress)}%
            </div>
            <div className="font-bold">
              {STAGE_LABELS[exportStage] || "Exporting..."}
            </div>
            {exportStage === "rendering-frames" && exportTotalFrames > 0 && (
              <div className="text-sm text-zinc-400">
                {formatFrame(exportCurrentFrame, exportTotalFrames)}
              </div>
            )}
            {exportDetail && (
              <div className="text-sm text-zinc-500">{exportDetail}</div>
            )}
            {exportElapsedMs > 0 && (
              <div className="flex gap-4 text-sm text-zinc-400">
                <span>Elapsed: {formatTime(exportElapsedMs)}</span>
                {exportEstimatedMs > 0 && (
                  <span>Remaining: ~{formatTime(exportEstimatedMs)}</span>
                )}
              </div>
            )}
            {/* Build identity of the native runtime serving this export â€”
                makes a stale manually-started binary instantly visible. */}
            {getRuntimeBuildLabel() && (
              <div className="text-[10px] text-zinc-600">{getRuntimeBuildLabel()}</div>
            )}
            <ProgressBar value={progress} />
            <Button variant={"outline"} onClick={() => void actions.cancelExport()}>
              Cancel
            </Button>
          </div>
        )}
      </DialogContent>
    </Dialog>
  );
};

export default DownloadProgressModal;
