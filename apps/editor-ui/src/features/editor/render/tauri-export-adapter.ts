/**
 * tauri-export-adapter.ts — Native export via Tauri IPC (no WebSocket/HTTP).
 *
 * Same public shapes as `native-export-adapter.ts` (`NativeExportProgress`,
 * `NativeExportResult`) so callers switch transports without changing UI
 * logic. Differences from the WS adapter:
 *
 * - No `hello` handshake, no service discovery, no `ws://127.0.0.1:9876`.
 * - No asset upload: the shell resolves media from disk (asset-protocol URLs,
 *   `file://`, `runtime://sha256:`, plain paths) via
 *   `octavius_media::resolve_media_source`. `blob:` sources still cannot
 *   resolve natively — those jobs fail loudly in Rust instead of rendering
 *   black frames.
 * - No `download_url`: Rust returns a filesystem path; this adapter converts
 *   it to a playable asset-protocol URL via `nativeFileUrl`.
 * - The Tauri worker snapshots the live Store project at claim time, so the
 *   `snapshot` argument is used only for fps/dimensions (the render source of
 *   truth is the native project, which the shell keeps in sync via the native
 *   bridge).
 *
 * Backend selection: `resolveExportTransport()` reads
 * `localStorage["octavius.exportBackend"]` (`"tauri-ipc"` | `"legacy-ws"`).
 * Default is `"legacy-ws"` until the old-vs-new parity gate passes; flip the
 * flag per-machine to dogfood the native path. Outside the shell this module
 * always reports unavailable (null) so the browser export path is untouched.
 */

import type { ExportSnapshot } from "./export/types";
import { invokeNative, isNativeShell, listenNativeEvent } from "../bridge/native-event-bridge";
import { nativeFileUrl } from "../bridge/native-asset-url";
import type {
  NativeExportProgress,
  NativeExportResult,
} from "./native-export-adapter";

export type ExportTransport = "tauri-ipc" | "legacy-ws";

const FLAG_KEY = "octavius.exportBackend";

/** Which native transport to use. Legacy WS until the parity gate passes. */
export function resolveExportTransport(): ExportTransport {
  try {
    if (typeof localStorage !== "undefined") {
      const flag = localStorage.getItem(FLAG_KEY);
      if (flag === "tauri-ipc" || flag === "legacy-ws") return flag;
    }
  } catch {
    // Storage unavailable (SSR/tests) — fall through to the safe default.
  }
  return "legacy-ws";
}

/** Persist the transport choice (devtools / dogfood toggle, not UI). */
export function setExportTransport(transport: ExportTransport): void {
  try {
    localStorage?.setItem(FLAG_KEY, transport);
  } catch {
    // Non-fatal: the next call falls back to the default.
  }
}

interface TauriExportProgressEvent {
  job_id: string;
  name: string;
  progress_0_1: number;
  stage?: string;
  done_frames?: number;
  total_frames?: number;
}

interface TauriExportDoneEvent {
  job_id: string;
  name: string;
  ok: boolean;
  cancelled: boolean;
  output: string;
  error?: string | null;
}

/**
 * Export via the in-process Tauri pipeline. Returns null outside the shell
 * (caller falls back to browser export, same contract as `tryNativeExport`).
 */
export async function tryTauriExport(
  snapshot: ExportSnapshot,
  onProgress?: (progress: NativeExportProgress) => void,
): Promise<NativeExportResult | null> {
  if (!isNativeShell()) return null;

  const startedAt = Date.now();
  const invoke = (cmd: string, args?: Record<string, unknown>) => {
    const pending = invokeNative<string>(cmd, args);
    if (!pending) throw new Error("Native shell unavailable");
    return pending;
  };

  // Queue the export. Empty paths = Rust-owned working output
  // (`%TEMP%/native-export/{job_id}.mp4`); the UI copies to the user
  // destination afterwards via the save dialog.
  const jobId = await invoke("octavius_export_start", {
    outputPath: "",
    assetDir: "",
    fps: Math.max(1, Math.round(snapshot.fps)),
    width: snapshot.width,
    height: snapshot.height,
  });

  return new Promise<NativeExportResult>((resolve, reject) => {
    let settled = false;
    const settle = (fn: () => void) => {
      if (settled) return;
      settled = true;
      unlistenProgress?.();
      unlistenDone?.();
      fn();
    };

    const unlistenProgress = listenNativeEvent<TauriExportProgressEvent>(
      "octavius://export-progress",
      (payload) => {
        if (payload.job_id !== jobId) return;
        onProgress?.({
          state: payload.stage || "rendering",
          percent: Math.round(payload.progress_0_1 * 100),
          frameIndex: payload.done_frames ?? 0,
          totalFrames: payload.total_frames ?? 0,
          message: payload.stage || "",
        });
      },
    );

    const unlistenDone = listenNativeEvent<TauriExportDoneEvent>(
      "octavius://export-done",
      (payload) => {
        if (payload.job_id !== jobId) return;
        if (payload.ok && !payload.cancelled) {
          const durationMs = Date.now() - startedAt;
          console.log(`[Export Tauri] Complete: ${payload.output} (${durationMs}ms)`);
          settle(() =>
            resolve({
              // Filesystem path → playable asset-protocol URL for `<video>`.
              downloadUrl: nativeFileUrl(payload.output),
              durationMs,
            }),
          );
        } else if (payload.cancelled) {
          settle(() => reject(new Error("Export cancelled")));
        } else {
          settle(() => reject(new Error(payload.error || "Tauri export failed")));
        }
      },
    );

    if (!unlistenProgress || !unlistenDone) {
      settle(() => reject(new Error("Native event bridge unavailable")));
    }
  });
}

/** Ask a running Tauri export to stop at the next frame boundary. */
export async function cancelTauriExport(jobId: string): Promise<boolean> {
  const pending = invokeNative<boolean>("octavius_export_cancel", { jobId });
  if (!pending) return false;
  return pending;
}
