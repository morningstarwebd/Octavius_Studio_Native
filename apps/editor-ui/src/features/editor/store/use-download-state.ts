/**
 * useDownloadState - Local export system
 *
 * Native-only export: Rust runtime via Tauri IPC (in-shell) or WebSocket
 * (legacy standalone runtime). The browser export backend (WebCodecs +
 * FFmpeg.wasm) was removed — see render/export/* deletion.
 *
 * Backend selection is made by the caller (navbar.tsx) via useNativeRuntime hook.
 * This module does NOT auto-detect — it executes the native backend.
 */

import { useDownloadState as useDownloadStateEngine } from "../engine";
import { setExportState as setExportStateCmd } from "../engine/commands";
import { dispatchEditorCommand } from "../bridge/dispatch-facade";

interface Output {
  url: string;
  type: string;
  /** Absolute file path when the backend wrote locally (Tauri IPC). */
  path?: string;
  /** Export job id; Rust resolves the save source from it. */
  jobId?: string;
}

interface DownloadState {
  projectId: string;
  exporting: boolean;
  exportType: "json" | "mp4";
  progress: number;
  output?: Output;
  displayProgressModal: boolean;
  exportStage: string;
  exportDetail: string;
  exportElapsedMs: number;
  exportEstimatedMs: number;
  exportTotalFrames: number;
  exportCurrentFrame: number;
}

export type ExportBackend = "native";

// ─── Phase mapping (native runtime → editor stages) ─────────────────────────

function mapNativeState(state: string): string {
  switch (state) {
    case "queued": return "preparing";
    case "preparing": return "preparing";
    case "preflighting": return "loading-fonts";
    case "decoding": return "loading-fonts";
    case "rendering": return "rendering-frames";
    case "readback": return "rendering-frames";
    case "encoding": return "rendering-frames";
    case "muxing": return "muxing-mp4";
    case "validating": return "muxing-mp4";
    case "finalizing": return "muxing-mp4";
    case "completed": return "done";
    default:
      // Unknown native stage: warn loudly (parity bugs hide here) instead of
      // silently presenting it as "preparing" forever.
      console.warn(`[Export Native] Unknown native state "${state}"; progress UI may lag`);
      return "preparing";
  }
}

// ─── Native export backend ──────────────────────────────────────────────────

let activeJobId: string | null = null;
let activeStager: { abort(): Promise<void> } | null = null;
let activeCancelToken: { cancelled: boolean } | null = null;

async function runNativeExport(
  snapshot: any,
  onJobId?: (jobId: string) => void,
): Promise<void> {
  // Transport selection: Tauri IPC (in-process pipeline) behind the
  // `octavius.exportBackend` flag; legacy WS until the parity gate passes.
  const { resolveExportTransport, tryTauriExport } = await import(
    "../render/tauri-export-adapter"
  );
  const transport = resolveExportTransport();

  console.log(`[Export Native] Starting native export via ${transport}...`);

  const onProgress = (progress: any) => {
    console.log(
      `[Export Native] ${progress.state}: ${progress.percent.toFixed(1)}% — ${progress.message}`,
    );
    void dispatchEditorCommand(
      setExportStateCmd({
        exportProgress: Math.round(progress.percent),
        exportStage: mapNativeState(progress.state),
        exportDetail: progress.message,
        exportTotalFrames: progress.totalFrames,
        exportCurrentFrame: progress.frameIndex,
      }),
    );
  };

  const result =
    transport === "tauri-ipc"
      ? await tryTauriExport(snapshot, onProgress, undefined, onJobId)
      : await (await import("../render/native-export-adapter")).tryNativeExport(
          snapshot,
          onProgress,
        );

  if (!result) {
    throw new Error("Native export returned no result");
  }

  console.log(
    `[Export Native] Complete: ${result.downloadUrl} (${result.durationMs}ms)`,
  );

  // Use the download URL from the runtime (already points to HTTP file server)
  const url = result.downloadUrl;

  void dispatchEditorCommand(
    setExportStateCmd({
      exporting: false,
      exportOutput: { url, type: "mp4", path: result.localPath, jobId: result.jobId },
      exportProgress: 100,
      exportStage: "done",
    }),
  );
}

// ─── Hook ───────────────────────────────────────────────────────────────────

export function useDownloadState() {
  const engineState = useDownloadStateEngine();

  return {
    projectId: engineState.projectId,
    exporting: engineState.exporting,
    exportType: engineState.exportType,
    progress: engineState.exportProgress,
    output: engineState.exportOutput ?? undefined,
    displayProgressModal: engineState.displayProgressModal,
    exportStage: engineState.exportStage,
    exportDetail: engineState.exportDetail,
    exportElapsedMs: engineState.exportElapsedMs,
    exportEstimatedMs: engineState.exportEstimatedMs,
    exportTotalFrames: engineState.exportTotalFrames,
    exportCurrentFrame: engineState.exportCurrentFrame,
    actions: {
      setProjectId: (projectId: string) =>
        void dispatchEditorCommand(setExportStateCmd({ projectId })),
      setExporting: (exporting: boolean) =>
        void dispatchEditorCommand(setExportStateCmd({ exporting })),
      setExportType: (exportType: "json" | "mp4") =>
        void dispatchEditorCommand(setExportStateCmd({ exportType })),
      setProgress: (progress: number) =>
        void dispatchEditorCommand(setExportStateCmd({ exportProgress: progress })),
      setState: (state: Partial<DownloadState>) =>
        void dispatchEditorCommand(setExportStateCmd(state as any)),
      setOutput: (output: Output) =>
        void dispatchEditorCommand(setExportStateCmd({ exportOutput: output })),
      setDisplayProgressModal: (displayProgressModal: boolean) =>
        void dispatchEditorCommand(setExportStateCmd({ displayProgressModal })),

      /**
       * Start export via the native Rust backend.
       * @param options.backend - accepted ("native") for backward compat, ignored.
       */
      startExport: async (options?: { backend?: ExportBackend }) => {
        const backend = "native" as const;

        // Create snapshot from live engine state (fps/dimensions for native)
        const { createExportSnapshot } = await import("../render/export/snapshot");
        const snapshot = createExportSnapshot();

        void dispatchEditorCommand(
          setExportStateCmd({
            exporting: true,
            displayProgressModal: true,
            exportProgress: 0,
            exportStage: "preparing",
            // A previous successful export must never be shown as the result
            // of a new run that has not finished (or that fails/cancels).
            exportOutput: null,
            exportDetail: "",
          }),
        );

        // Matte sets live in IndexedDB; the native worker reads files. Stage
        // every frame the export will request before submitting the job.
        const cancelToken = { cancelled: false };
        activeCancelToken = cancelToken;
        const { createMatteStager } = await import(
          "../rotoscope/bridge/matte-stage-client"
        );
        const stager = createMatteStager({ isCancelled: () => cancelToken.cancelled });
        activeStager = stager;

        try {
          // Gate: an invalid snapshot must abort before reaching native.
          const { validateSnapshot } = await import("../render/shared/snapshot-validator");
          const validation = validateSnapshot(snapshot);
          if (!validation.valid) {
            const errors = validation.structural.map((e) => e.message).join(", ");
            throw new Error(`Invalid snapshot: ${errors}`);
          }
          await stager.stage({
            startFrame: snapshot.startFrame,
            totalFrames: snapshot.totalFrames,
            fps: snapshot.fps,
          });
          if (cancelToken.cancelled) throw new Error("Export cancelled");
          await runNativeExport(snapshot, (jobId) => {
            activeJobId = jobId;
          });
        } catch (error: any) {
          await stager.abort();
          // `cancelExport` already reported the cancellation; do not turn it
          // into an error dialog when the aborted stager/worker rejects here.
          if (cancelToken.cancelled) {
            void dispatchEditorCommand(
              setExportStateCmd({
                exporting: false,
                displayProgressModal: false,
                exportProgress: 0,
                exportStage: "cancelled",
                exportDetail: "Export cancelled",
                exportOutput: null,
              }),
            );
          } else {
            console.error(`[Export ${backend}] Failed:`, error);
            void dispatchEditorCommand(
              setExportStateCmd({
                exporting: false,
                exportProgress: 0,
                exportStage: "error",
                exportDetail: String(error?.message || error || "Unknown error"),
                exportOutput: null,
              }),
            );
          }
        } finally {
          if (activeStager === stager) activeStager = null;
          if (activeCancelToken === cancelToken) activeCancelToken = null;
          activeJobId = null;
        }
      },

      /**
       * Cancel the active export: stop a matte transfer in flight, then ask
       * the native worker to stop at the next frame boundary. Partial output
       * and staging temp data are cleaned up by the worker / stager.
       */
      cancelExport: async () => {
        if (activeCancelToken) activeCancelToken.cancelled = true;
        const stager = activeStager;
        if (stager) {
          try {
            await stager.abort();
          } catch (error) {
            console.error("[Export] matte staging abort failed", error);
          }
        }
        const jobId = activeJobId;
        if (jobId) {
          try {
            const { cancelTauriExport } = await import("../render/tauri-export-adapter");
            await cancelTauriExport(jobId);
          } catch (error) {
            console.error("[Export] native cancel failed", error);
          }
        }
        void dispatchEditorCommand(
          setExportStateCmd({
            exporting: false,
            displayProgressModal: false,
            exportProgress: 0,
            exportStage: "cancelled",
            exportDetail: "Export cancelled",
            exportOutput: null,
          }),
        );
      },
    },
  };
}

export default useDownloadState;
