/**
 * use-native-runtime.ts — Detects the native export runtime
 *
 * Uses the merged hello protocol:
 *   hello → hello.ok { session_id, instance_id, status, ... } | hello.failed { ... }
 *
 * Event-driven detection (no polling):
 *   - Check on mount
 *   - Check on visibilitychange (tab regains focus)
 *   - Check on Export click / Detect button (manual)
 *
 * Single-flight: at most one check() in flight at a time.
 * All callers await the same promise.
 */

import { useCallback, useEffect, useRef, useState } from "react";
import type { RuntimeStatus, Capability } from "../render/shared/protocol";
import type { ExportBackend } from "../store/use-download-state";
import { nativeExportConfig } from "../native-export/config";
import { canExport, getStatusText } from "../render/shared/protocol";
import { isNativeShell } from "../bridge/native-event-bridge";

// ─── Types ──────────────────────────────────────────────────────────────────

export interface RuntimeState {
  connection: "idle" | "connecting" | "connected" | "disconnected";
  compatibility: "unknown" | "compatible" | "incompatible";
  runtimeVersion?: string;
  protocolVersion?: string;
  instanceId?: string;
  status?: RuntimeStatus;
  capabilities?: Capability[];
}

// ─── Constants ──────────────────────────────────────────────────────────────

function getRuntimePort(): number {
  const params = new URLSearchParams(window.location.search);
  const port = params.get("runtime_port");
  if (port) {
    const parsed = parseInt(port, 10);
    if (!isNaN(parsed) && parsed > 0 && parsed <= 65535) return parsed;
  }
  return 9876;
}

function getRuntimeWsUrl(): string {
  return `ws://127.0.0.1:${getRuntimePort()}`;
}

const CONNECT_TIMEOUT_MS = 2000;
const HANDSHAKE_TIMEOUT_MS = 5000;

// ─── Detection logic ────────────────────────────────────────────────────────

export async function detectRuntime(): Promise<RuntimeState> {
  // 1. Try WebSocket connection
  let ws: WebSocket;
  try {
    ws = await connectWebSocket(getRuntimeWsUrl(), CONNECT_TIMEOUT_MS);
  } catch {
    return { connection: "disconnected", compatibility: "unknown" };
  }

  // 2. Send hello (no token needed for v1 LocalTrusted mode)
  try {
    const response = await sendHello(ws, HANDSHAKE_TIMEOUT_MS);
    ws.close();

    if (response.type === "hello_ok") {
      // Check protocol compatibility
      const isCompatible = response.protocol_version === "1.0";

      return {
        connection: "connected",
        compatibility: isCompatible ? "compatible" : "incompatible",
        runtimeVersion: response.runtime_version,
        protocolVersion: response.protocol_version,
        instanceId: response.instance_id,
        status: response.status,
        capabilities: response.capabilities,
      };
    }

    // hello_failed
    return {
      connection: "connected",
      compatibility: "incompatible",
      runtimeVersion: undefined,
      protocolVersion: undefined,
    };
  } catch {
    ws.close();
    return { connection: "disconnected", compatibility: "unknown" };
  }
}

function connectWebSocket(url: string, timeoutMs: number): Promise<WebSocket> {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    const timer = setTimeout(() => {
      ws.close();
      reject(new Error("Connection timeout"));
    }, timeoutMs);

    ws.onopen = () => {
      clearTimeout(timer);
      resolve(ws);
    };
    ws.onerror = () => {
      clearTimeout(timer);
      reject(new Error("Connection failed"));
    };
  });
}

interface HelloOkResponse {
  type: "hello_ok";
  session_id: string;
  instance_id: string;
  runtime_version: string;
  protocol_version: string;
  capabilities: Capability[];
  supported_schemas: number[];
  status: RuntimeStatus;
}

interface HelloFailedResponse {
  type: "hello_failed";
  reason: string;
  message: string;
  required_update: boolean;
}

type HelloResponse = HelloOkResponse | HelloFailedResponse;

function sendHello(ws: WebSocket, timeoutMs: number): Promise<HelloResponse> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      ws.removeEventListener("message", handler);
      reject(new Error("Handshake timeout"));
    }, timeoutMs);

    const handler = (event: MessageEvent) => {
      try {
        const msg = JSON.parse(event.data);
        if (msg.type === "hello_ok" || msg.type === "hello_failed") {
          clearTimeout(timer);
          ws.removeEventListener("message", handler);
          resolve(msg);
        }
      } catch {
        // ignore parse errors
      }
    };

    ws.addEventListener("message", handler);

    // Send hello without token (v1 LocalTrusted mode)
    ws.send(JSON.stringify({ type: "hello" }));
  });
}

// ─── Shared export router ───────────────────────────────────────────────────
// Used by both Navbar (File > Export) and DownloadPopover

export async function routeExport(
  startExport: (opts: { backend: ExportBackend }) => Promise<void>,
  onShowSetupModal?: () => void,
): Promise<void> {
  // In the Tauri shell the in-process Rust pipeline is always available —
  // no WebSocket probe needed.
  if (isNativeShell()) {
    await startExport({ backend: "native" });
    return;
  }

  const state = await detectRuntime();

  if (state.connection === "connected" && state.compatibility === "compatible") {
    await startExport({ backend: "native" });
  } else if (nativeExportConfig.installersAvailable || onShowSetupModal) {
    onShowSetupModal?.();
  } else {
    throw new Error(
      "Native export runtime is not available. Start the runtime and try again.",
    );
  }
}

// ─── Hook ───────────────────────────────────────────────────────────────────

export function useNativeRuntime(): {
  state: RuntimeState;
  check: () => Promise<RuntimeState>;
} {
  const [state, setState] = useState<RuntimeState>({
    connection: "idle",
    compatibility: "unknown",
  });

  // Single-flight mutex: track in-flight check promise
  const inFlightRef = useRef<Promise<RuntimeState> | null>(null);

  const check = useCallback(async (): Promise<RuntimeState> => {
    // If a check is already in flight, return that same promise
    if (inFlightRef.current) {
      return inFlightRef.current;
    }

    const promise = (async () => {
      setState((prev) => ({ ...prev, connection: "connecting" }));
      const result = await detectRuntime();
      setState(result);
      inFlightRef.current = null;
      return result;
    })();

    inFlightRef.current = promise;
    return promise;
  }, []);

  // Check on mount
  useEffect(() => {
    check();
  }, [check]);

  // Check when tab regains focus
  useEffect(() => {
    const handleVisibilityChange = () => {
      if (document.visibilityState === "visible") {
        check();
      }
    };

    document.addEventListener("visibilitychange", handleVisibilityChange);
    return () => {
      document.removeEventListener("visibilitychange", handleVisibilityChange);
    };
  }, [check]);

  return { state, check };
}
