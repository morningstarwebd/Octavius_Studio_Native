/**
 * editor/interchange/index.ts
 *
 * Thin bridge between the editor's ExportSnapshot and the standalone
 * connector package (root/connector/). This folder contains ZERO business
 * logic — all classification / xmeml / manifest / srt logic lives in
 * root/connector (the standalone link interface). This wrapper only
 * adapts the editor snapshot type to the connector type (they are
 * structurally identical) and drives the browser-side download.
 *
 * Invariant: importing this module must never break the existing mp4/json
 * export flow (engine-core:366 exportType). The new flow is additive.
 */

export { runConnectorExport, downloadConnectorPackage, buildConnectorDiagnostics } from "./adapter";
export type { ConnectorExportResult, ConnectorExportOptions } from "./adapter";
