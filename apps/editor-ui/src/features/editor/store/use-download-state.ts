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

import { useDownloadState as useDownloadStateEngine, engineStore } from "../engine";
import { setExportState as setExportStateCmd } from "../engine/commands";

interface Output {
  url: string;
  type: string;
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
    case "decoding": return "loading-fonts";
    case "rendering": return "rendering-frames";
    case "readback": return "rendering-frames";
    case "encoding": return "rendering-frames";
    case "muxing": return "muxing-mp4";
    case "completed": return "done";
    default: return "preparing";
  }
}

// ─── Native export backend ──────────────────────────────────────────────────

async function runNativeExport(snapshot: any): Promise<void> {
  // Transport selection: Tauri IPC (in-process pipeline) behind the
  // `octavius.exportBackend` flag; legacy WS until the parity gate passes.
  const { resolveExportTransport, tryTauriExport } = await import(
    "../render/tauri-export-adapter"
  );
  const transport = resolveExportTransport();
  const tryExport =
    transport === "tauri-ipc"
      ? tryTauriExport
      : (await import("../render/native-export-adapter")).tryNativeExport;

  console.log(`[Export Native] Starting native export via ${transport}...`);

  const result = await tryExport(snapshot, (progress) => {
    console.log(
      `[Export Native] ${progress.state}: ${progress.percent.toFixed(1)}% — ${progress.message}`,
    );
    engineStore.dispatch(
      setExportStateCmd({
        exportProgress: Math.round(progress.percent),
        exportStage: mapNativeState(progress.state),
        exportDetail: progress.message,
        exportTotalFrames: progress.totalFrames,
        exportCurrentFrame: progress.frameIndex,
      }),
    );
  });

  if (!result) {
    throw new Error("Native export returned no result");
  }

  console.log(
    `[Export Native] Complete: ${result.downloadUrl} (${result.durationMs}ms)`,
  );

  // Use the download URL from the runtime (already points to HTTP file server)
  const url = result.downloadUrl;

  engineStore.dispatch(
    setExportStateCmd({
      exporting: false,
      exportOutput: { url, type: "mp4" },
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
        engineStore.dispatch(setExportStateCmd({ projectId })),
      setExporting: (exporting: boolean) =>
        engineStore.dispatch(setExportStateCmd({ exporting })),
      setExportType: (exportType: "json" | "mp4") =>
        engineStore.dispatch(setExportStateCmd({ exportType })),
      setProgress: (progress: number) =>
        engineStore.dispatch(setExportStateCmd({ exportProgress: progress })),
      setState: (state: Partial<DownloadState>) =>
        engineStore.dispatch(setExportStateCmd(state as any)),
      setOutput: (output: Output) =>
        engineStore.dispatch(setExportStateCmd({ exportOutput: output })),
      setDisplayProgressModal: (displayProgressModal: boolean) =>
        engineStore.dispatch(setExportStateCmd({ displayProgressModal })),

      /**
       * Start export via the native Rust backend.
       * @param options.backend - accepted ("native") for backward compat, ignored.
       */
      startExport: async (options?: { backend?: ExportBackend }) => {
        const backend = "native" as const;

        // Create snapshot from live engine state (fps/dimensions for native)
        const { createExportSnapshot } = await import("../render/export/snapshot");
        const snapshot = createExportSnapshot();

        engineStore.dispatch(
          setExportStateCmd({
            exporting: true,
            displayProgressModal: true,
            exportProgress: 0,
            exportStage: "preparing",
          }),
        );

        try {
          // Gate: an invalid snapshot must abort before reaching native.
          const { validateSnapshot } = await import("../render/shared/snapshot-validator");
          const validation = validateSnapshot(snapshot);
          if (!validation.valid) {
            const errors = validation.structural.map((e) => e.message).join(", ");
            throw new Error(`Invalid snapshot: ${errors}`);
          }
          await runNativeExport(snapshot);
        } catch (error: any) {
          console.error(`[Export ${backend}] Failed:`, error);
          engineStore.dispatch(
            setExportStateCmd({
              exporting: false,
              exportStage: "error",
              exportDetail: String(error?.message || error || "Unknown error"),
            }),
          );
        }
      },
    },
  };
}

export default useDownloadState;
