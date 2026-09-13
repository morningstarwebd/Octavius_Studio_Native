/**
 * protocol.ts — TypeScript protocol constants mirroring Rust protocol
 *
 * This file contains all protocol-related constants and types that match
 * the Rust protocol crate. These should be updated together when the
 * protocol changes.
 */

// ─── Protocol Version ────────────────────────────────────────────────────────

export const PROTOCOL_VERSION = "1.0";
export const SCHEMA_VERSION = 1;
export const SUPPORTED_SCHEMAS = [1];

// ─── Runtime Status ──────────────────────────────────────────────────────────

export type RuntimeStatus =
  | "ready"
  | "warming_up"
  | "busy"
  | { state: "degraded"; reason: string }
  | { state: "unavailable"; reason: string };

// ─── Capabilities ────────────────────────────────────────────────────────────

export type Capability =
  | "export.submit"
  | "export.cancel"
  | "cpu.render";

// ─── Hello Handshake ─────────────────────────────────────────────────────────

export interface Hello {
  type: "hello";
}

export interface HelloOk {
  type: "hello_ok";
  session_id: string;
  instance_id: string;
  runtime_version: string;
  protocol_version: string;
  capabilities: Capability[];
  supported_schemas: number[];
  status: RuntimeStatus;
}

export interface HelloFailed {
  type: "hello_failed";
  reason: string;
  message: string;
  required_update: boolean;
}

// ─── Export Messages ─────────────────────────────────────────────────────────

export interface ExportSubmit {
  type: "export_submit";
  job_id: string;
  schema_version: number;
  project_snapshot: unknown;
  export_settings: ExportSettings;
  output_path: string;
  diagnostic?: boolean;
}

export type ColorRange = "full" | "limited";

export interface ExportSettings {
  width: number;
  height: number;
  fps: number;
  codec: string;
  container: string;
  quality: string;
  color_range: ColorRange;
}

export interface ExportCancel {
  type: "export_cancel";
  job_id: string;
}

// ─── Server Messages ─────────────────────────────────────────────────────────

export type ClientMessage = Hello | ExportSubmit | ExportCancel;

export interface ExportAccepted {
  type: "export_accepted";
  job_id: string;
  status: string;
}

export interface ExportRejected {
  type: "export_rejected";
  job_id: string;
  reason: string;
  message: string;
  recoverable: boolean;
}

export interface ExportProgress {
  type: "export_progress";
  job_id: string;
  state: JobState;
  percent: number;
  frame_index: number;
  total_frames: number;
  message: string;
}

export interface ExportCompleted {
  type: "export_completed";
  job_id: string;
  output_path: string;
  download_url: string;
  duration_ms: number;
}

export interface ExportFailed {
  type: "export_failed";
  job_id: string;
  error_code: string;
  message: string;
  recoverable: boolean;
}

export interface ExportLog {
  type: "export_log";
  job_id: string;
  timestamp: string;
  frame: number | null;
  stage: string;
  level: LogLevel;
  message: string;
}

export type ServerMessage =
  | HelloOk
  | HelloFailed
  | ExportAccepted
  | ExportRejected
  | ExportProgress
  | ExportCompleted
  | ExportFailed
  | ExportLog;

// ─── Job States ──────────────────────────────────────────────────────────────

export type JobState =
  | "queued"
  | "preparing"
  | "decoding"
  | "rendering"
  | "readback"
  | "encoding"
  | "muxing"
  | "completed"
  | "failed";

// ─── Log Levels ──────────────────────────────────────────────────────────────

export type LogLevel = "debug" | "info" | "warning" | "error";

// ─── Runtime Configuration ───────────────────────────────────────────────────

export const DEFAULT_PORT = 9876;
export const CONNECT_TIMEOUT_MS = 2000;
export const HANDSHAKE_TIMEOUT_MS = 5000;

/**
 * Get the WebSocket URL for the runtime.
 */
export function getRuntimeWsUrl(port: number = DEFAULT_PORT): string {
  return `ws://127.0.0.1:${port}`;
}

/**
 * Get the HTTP URL for the runtime (file server).
 */
export function getRuntimeHttpUrl(port: number = DEFAULT_PORT): string {
  return `http://127.0.0.1:${port + 1}`;
}

/**
 * Check if a capability is present in the list.
 */
export function hasCapability(
  capabilities: Capability[],
  capability: Capability,
): boolean {
  return capabilities.includes(capability);
}

/**
 * Check if the runtime can accept export jobs based on its status.
 */
export function canExport(status: RuntimeStatus): boolean {
  return status === "ready" || (typeof status === "object" && "state" in status);
}

/**
 * Get human-readable status text.
 */
export function getStatusText(status: RuntimeStatus): string {
  if (status === "ready") return "GPU Exporter Ready";
  if (status === "warming_up") return "GPU Exporter Warming Up";
  if (status === "busy") return "GPU Exporter Busy";
  if (typeof status === "object" && "state" in status) {
    return `GPU Exporter ${status.state === "degraded" ? "Degraded" : "Unavailable"}: ${status.reason}`;
  }
  return "Unknown Status";
}
