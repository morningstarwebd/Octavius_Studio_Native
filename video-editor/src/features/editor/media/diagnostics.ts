/**
 * media/diagnostics.ts
 *
 * Actionable, human-readable diagnostics. Replaces the old "Unsupported file"
 * dead-end with messages that name the container/codec and suggest a next
 * step. Pure formatting — pipeline produces ImportDiagnostic values, this
 * module renders them.
 */

import type { DiagnosticCode, ImportDiagnostic } from "./types";

interface DiagnosticMeta {
  title: string;
  detail: string;
  suggestion?: string;
}

const DIAGNOSTIC_META: Record<DiagnosticCode, DiagnosticMeta> = {
  OK: { title: "OK", detail: "Media imported successfully." },
  UNSUPPORTED_CONTAINER: {
    title: "Unsupported container",
    detail: "The file container is not supported by the editor.",
    suggestion: "Re-encode the source to MP4 (H.264) and import again.",
  },
  UNSUPPORTED_CODEC: {
    title: "Unsupported codec",
    detail: "The video/audio codec is not supported by the editor.",
    suggestion: "Export the source as H.264 MP4 or ProRes MOV before importing.",
  },
  CORRUPT_MEDIA: {
    title: "Corrupted media",
    detail: "The file appears to be corrupted or truncated.",
    suggestion: "Re-export the file from its source application.",
  },
  MISSING_DECODER: {
    title: "Missing decoder",
    detail: "No decoder is available for this media.",
    suggestion: "Connect the native runtime or use a browser-supported format.",
  },
  MISSING_VIDEO_STREAM: {
    title: "No video stream",
    detail: "The file does not contain a video stream.",
    suggestion: "Import an audio-only or image file instead.",
  },
  MISSING_AUDIO_STREAM: {
    title: "No audio stream",
    detail: "The file does not contain an audio stream.",
  },
  BROWSER_UNSUPPORTED: {
    title: "Browser can't play this",
    detail: "This browser cannot decode the media natively.",
    suggestion: "Try Chrome/Edge, or use the native runtime.",
  },
  FILE_TOO_LARGE: {
    title: "File too large",
    detail: "The file exceeds the import size limit.",
  },
  EMPTY_FILE: {
    title: "Empty file",
    detail: "The file is empty.",
  },
  ENCRYPTED: {
    title: "Encrypted media",
    detail: "The file is encrypted (DRM) and cannot be decoded.",
  },
  INCOMPLETE_FILE: {
    title: "Incomplete file",
    detail: "The file appears incomplete (missing duration metadata).",
    suggestion: "Check that the file was fully transferred.",
  },
  NO_PROBE_RESULT: {
    title: "Unreadable media",
    detail: "No metadata could be extracted from the file.",
    suggestion: "The file may be in an unknown or proprietary format.",
  },
  NOT_MEDIA: {
    title: "Not media",
    detail: "The file is not a recognized media file.",
  },
  LOW_CONFIDENCE_METADATA: {
    title: "Low-confidence metadata",
    detail: "Some metadata could not be read precisely; values are estimates.",
  },
  NATIVE_NOT_AVAILABLE: {
    title: "Native decoder required",
    detail: "This format requires the native decoder, which is not connected.",
    suggestion: "Start the Octavius runtime to import ProRes, DNxHR, MXF, HEVC and cinema formats.",
  },
  TRANSCODE_NOT_AVAILABLE: {
    title: "Transcoding required",
    detail: "This media needs transcoding before it can be edited in the browser.",
    suggestion: "Transcode to H.264 MP4 for editing. Automatic transcoding is planned.",
  },
};

/** Short human title for badges/toasts. */
export function diagnosticTitle(code: DiagnosticCode): string {
  return DIAGNOSTIC_META[code]?.title ?? "Import issue";
}

/** One-line, actionable message. */
export function formatDiagnostic(diagnostic: ImportDiagnostic): string {
  const meta = DIAGNOSTIC_META[diagnostic.code] ?? DIAGNOSTIC_META.OK;
  const codec =
    diagnostic.codec && diagnostic.codec !== "unknown" ? ` (${diagnostic.codec})` : "";
  const container =
    diagnostic.container && diagnostic.container !== "unknown" ? ` [${diagnostic.container}]` : "";
  const detail = diagnostic.message || meta.detail;
  const suggestion = diagnostic.suggestion ?? meta.suggestion;
  const base = `${detail}${container}${codec}`;
  return suggestion ? `${base} — ${suggestion}` : base;
}

export function formatDiagnostics(diagnostics: readonly ImportDiagnostic[]): string[] {
  return diagnostics.map(formatDiagnostic);
}

/** Join diagnostics into a single user-facing string. */
export function summarizeDiagnostics(diagnostics: readonly ImportDiagnostic[]): string | null {
  if (diagnostics.length === 0) return null;
  return formatDiagnostics(diagnostics).join("\n");
}
