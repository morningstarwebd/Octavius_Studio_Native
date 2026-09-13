/**
 * interchange/runtime-client.ts — package job via native runtime (M2)
 * Stages blobs → hashes, sends connector_package_submit, awaits zip url.
 */

import {
  getRuntimeWsUrl,
  isNativeRuntimeAvailable,
  uploadAllAssets,
} from "../render/native-export-adapter";

type ConnectorPackageSubmitMsg = {
  type: "connector_package_submit";
  job_id: string;
  schema_version: number;
  manifest: unknown;
  xmeml: string;
  srt: string;
  asset_ids: string[];
  package_name: string;
};

type ServerMsg = {
  type: string;
  job_id?: string;
  download_url?: string;
  output_path?: string;
  file_count?: number;
  message?: string;
  reason?: string;
};

const CONNECT_TIMEOUT_MS = 3000;
const HANDSHAKE_TIMEOUT_MS = 3000;
const PACKAGE_TIMEOUT_MS = 120_000;

function getWsUrl(): string {
  try {
    return getRuntimeWsUrl();
  } catch {
    return "ws://127.0.0.1:9876";
  }
}

export async function isPackageRuntimeAvailable(): Promise<boolean> {
  return isNativeRuntimeAvailable();
}

export interface StageResult {
  enrichedSnapshot: unknown;
  assetIds: string[];
  mapping: Map<string, string>;
}

/**
 * Stage blob assets via the runtime's /import path (reusing the same
 * SHA-256 pipeline as native export) and rewrite the snapshot so
 * `details.src` blob: → runtime://sha256:.
 */
export async function stageConnectorAssets(
  snapshot: unknown,
  onProgress?: (msg: string) => void,
): Promise<StageResult> {
  // Cast to the shape uploadAllAssets expects (ExportSnapshot with clips[])
  const mapping = await uploadAllAssets(
    snapshot as unknown as import("../render/export/types").ExportSnapshot,
    onProgress,
  );
  const assetIds = [...mapping.values()];
  let enrichedSnapshot: unknown = snapshot;
  if (mapping.size > 0) {
    const { replaceBlobUrls } = await import("../render/native-export-adapter");
    // replaceBlobUrls is not exported originally; if not available, do manual replace
    try {
      // @ts-ignore — dynamic import may not have it if not exported
      const fn = (await import("../render/native-export-adapter") as Record<string, unknown>)["replaceBlobUrls"] as
        | ((s: unknown, m: Map<string, string>) => unknown)
        | undefined;
      if (typeof fn === "function") {
        enrichedSnapshot = fn(snapshot, mapping);
      } else {
        enrichedSnapshot = manualReplace(snapshot, mapping);
      }
    } catch {
      enrichedSnapshot = manualReplace(snapshot, mapping);
    }
  }
  return { enrichedSnapshot, assetIds, mapping };
}

function manualReplace(snapshot: unknown, mapping: Map<string, string>): unknown {
  const copy = JSON.parse(JSON.stringify(snapshot)) as Record<string, unknown>;
  const clips = copy["clips"] as Record<string, unknown>[] | undefined;
  if (!clips) return copy;
  for (const clip of clips) {
    const details = clip["details"] as Record<string, unknown> | undefined;
    if (!details) continue;
    const src = details["src"];
    if (typeof src === "string" && mapping.has(src)) {
      details["src"] = mapping.get(src)!;
      // Also enrich assetRef so buildMediaMap finds the hash directly
      if (!details["assetRef"]) details["assetRef"] = mapping.get(src)!;
    }
    const merged = clip["mergedClipData"] as Record<string, unknown>[] | undefined;
    if (Array.isArray(merged)) {
      for (const child of merged) {
        const d = child["details"] as Record<string, unknown> | undefined;
        const s = d?.["src"];
        if (typeof s === "string" && mapping.has(s)) {
          d!["src"] = mapping.get(s)!;
          if (!d!["assetRef"]) d!["assetRef"] = mapping.get(s)!;
        }
      }
    }
  }
  return copy;
}

export type ConnectorBakeSubmitMsg = {
  type: "connector_bake_submit";
  job_id: string;
  schema_version: number;
  snapshot: unknown;
  bake_settings: {
    bake_id: string;
    width: number;
    height: number;
    fps: number;
    window_ms: [number, number];
    handles: number;
    alpha: boolean;
    codec?: string;
  };
};

export async function submitBakeJob(
  submit: ConnectorBakeSubmitMsg,
  onProgress?: (msg: string) => void,
): Promise<{ downloadUrl: string; outputPath: string; bakeId: string }> {
  const available = await isNativeRuntimeAvailable();
  if (!available) throw new Error("Native runtime not available");
  const ws = new WebSocket(getWsUrl());
  await new Promise<void>((resolve, reject) => {
    const t = setTimeout(() => {
      ws.close();
      reject(new Error("WebSocket connect timeout"));
    }, CONNECT_TIMEOUT_MS);
    ws.onopen = () => {
      clearTimeout(t);
      resolve();
    };
    ws.onerror = () => {
      clearTimeout(t);
      reject(new Error("WebSocket connect failed"));
    };
  });
  await new Promise<Record<string, unknown>>((resolve, reject) => {
    const t = setTimeout(() => {
      ws.close();
      reject(new Error("Handshake timeout"));
    }, HANDSHAKE_TIMEOUT_MS);
    const h = (ev: MessageEvent) => {
      const msg = JSON.parse(ev.data as string) as ServerMsg;
      if (msg.type === "hello_ok") {
        clearTimeout(t);
        ws.removeEventListener("message", h);
        resolve(msg as unknown as Record<string, unknown>);
      } else if (msg.type === "hello_failed") {
        clearTimeout(t);
        ws.removeEventListener("message", h);
        reject(new Error((msg as Record<string, unknown>)["message"] as string));
      }
    };
    ws.addEventListener("message", h);
    ws.send(JSON.stringify({ type: "hello" }));
  });
  onProgress?.(`Submitting bake ${submit.bake_settings.bake_id}...`);
  ws.send(JSON.stringify(submit));
  return new Promise((resolve, reject) => {
    let settled = false;
    const settle = (fn: () => void) => {
      if (settled) return;
      settled = true;
      fn();
    };
    const timer = setTimeout(() => {
      settle(() => {
        ws.close();
        reject(new Error("Bake job timeout"));
      });
    }, 120_000);
    const handler = (ev: MessageEvent) => {
      const msg = JSON.parse(ev.data as string) as ServerMsg & { bake_id?: string };
      switch (msg.type) {
        case "connector_bake_accepted":
          onProgress?.(`Bake ${submit.bake_settings.bake_id} accepted — rendering...`);
          break;
        case "connector_bake_completed":
          settle(() => {
            clearTimeout(timer);
            ws.removeEventListener("message", handler);
            ws.close();
            resolve({ downloadUrl: msg.download_url!, outputPath: msg.output_path!, bakeId: (msg as Record<string, unknown>)["bake_id"] as string ?? submit.bake_settings.bake_id });
          });
          break;
        case "export_failed":
        case "export_rejected":
          settle(() => {
            clearTimeout(timer);
            ws.removeEventListener("message", handler);
            ws.close();
            reject(new Error(msg.message ?? msg.reason ?? "Bake failed"));
          });
          break;
        default:
          break;
      }
    };
    ws.addEventListener("message", handler);
    ws.onclose = () => settle(() => reject(new Error("WebSocket closed before bake completed")));
    ws.onerror = () => settle(() => reject(new Error("WebSocket error during bake")));
  });
}

export async function submitPackageJob(
  submit: ConnectorPackageSubmitMsg,
  onProgress?: (msg: string) => void,
): Promise<{ downloadUrl: string; outputPath: string; fileCount: number }> {
  const available = await isNativeRuntimeAvailable();
  if (!available) throw new Error("Native runtime not available");

  const ws = new WebSocket(getWsUrl());
  await new Promise<void>((resolve, reject) => {
    const t = setTimeout(() => {
      ws.close();
      reject(new Error("WebSocket connect timeout"));
    }, CONNECT_TIMEOUT_MS);
    ws.onopen = () => {
      clearTimeout(t);
      resolve();
    };
    ws.onerror = () => {
      clearTimeout(t);
      reject(new Error("WebSocket connect failed"));
    };
  });

  // Hello
  const helloOk = await new Promise<Record<string, unknown>>((resolve, reject) => {
    const t = setTimeout(() => {
      ws.close();
      reject(new Error("Handshake timeout"));
    }, HANDSHAKE_TIMEOUT_MS);
    const h = (ev: MessageEvent) => {
      const msg = JSON.parse(ev.data as string) as ServerMsg & { capabilities?: string[] };
      if (msg.type === "hello_ok") {
        clearTimeout(t);
        ws.removeEventListener("message", h);
        resolve(msg as unknown as Record<string, unknown>);
      } else if (msg.type === "hello_failed") {
        clearTimeout(t);
        ws.removeEventListener("message", h);
        reject(new Error((msg as Record<string, unknown>)["message"] as string));
      }
    };
    ws.addEventListener("message", h);
    ws.send(JSON.stringify({ type: "hello" }));
  });

  // Verify package capability present (optional)
  const caps = (helloOk["capabilities"] as string[] | undefined) ?? [];
  if (caps.length > 0 && !caps.includes("connector.package.submit")) {
    console.warn("[connector] runtime lacks connector.package.submit — attempting anyway", caps);
  }

  onProgress?.("Submitting package job...");

  ws.send(JSON.stringify(submit));

  return new Promise((resolve, reject) => {
    let settled = false;
    const settle = (fn: () => void) => {
      if (settled) return;
      settled = true;
      fn();
    };
    const timer = setTimeout(() => {
      settle(() => {
        ws.close();
        reject(new Error("Package job timeout"));
      });
    }, PACKAGE_TIMEOUT_MS);

    const handler = (ev: MessageEvent) => {
      const msg = JSON.parse(ev.data as string) as ServerMsg & { file_count?: number };
      switch (msg.type) {
        case "connector_package_accepted":
          onProgress?.("Package accepted — assembling...");
          break;
        case "connector_package_completed":
          settle(() => {
            clearTimeout(timer);
            ws.removeEventListener("message", handler);
            ws.close();
            resolve({
              downloadUrl: msg.download_url!,
              outputPath: msg.output_path!,
              fileCount: (msg.file_count as number) ?? 0,
            });
          });
          break;
        case "export_failed":
        case "export_rejected":
          settle(() => {
            clearTimeout(timer);
            ws.removeEventListener("message", handler);
            ws.close();
            reject(new Error(msg.message ?? msg.reason ?? "Package failed"));
          });
          break;
        default:
          // ignore progress/log for now
          break;
      }
    };
    ws.addEventListener("message", handler);
    ws.onclose = () => {
      settle(() => reject(new Error("WebSocket closed before package completed")));
    };
    ws.onerror = () => {
      settle(() => reject(new Error("WebSocket error during package job")));
    };
  });
}
