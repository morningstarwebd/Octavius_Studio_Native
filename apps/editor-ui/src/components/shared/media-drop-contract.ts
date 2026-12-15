export const MEDIA_DRAG_MIME = "application/x-octavius-media";
export const MEDIA_DRAG_TEXT_MIME = "text/plain";

export interface MediaDragPayload {
  kind: "media";
  mediaType?: unknown;
  type?: unknown;
  fileType?: unknown;
  id?: unknown;
  name?: unknown;
  src?: unknown;
  nativePath?: unknown;
  duration?: unknown;
  durationMs?: unknown;
  sourceInMs?: unknown;
  sourceOutMs?: unknown;
  details?: {
    src?: unknown;
    nativePath?: unknown;
  };
  metadata?: {
    duration?: unknown;
    previewUrl?: unknown;
    width?: unknown;
    height?: unknown;
    fps?: unknown;
  };
  width?: unknown;
  height?: unknown;
  fps?: unknown;
  /** Source Monitor stream selection (Phase 3): "video" | "audio" restricts placement to that stream. */
  streamKind?: unknown;
}

interface MediaDragTransferLike {
  getData?: (format: string) => string;
  files?: { length?: unknown } | null;
  types?: unknown;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function parseJsonRecord(raw: unknown): Record<string, unknown> | null {
  if (typeof raw !== "string" || raw.length === 0) {
    return null;
  }
  try {
    const parsed: unknown = JSON.parse(raw);
    return isRecord(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

export function parseMediaDragPayload(value: unknown): MediaDragPayload | null {
  if (typeof value === "string") {
    const parsed = parseJsonRecord(value);
    return parsed && parsed.kind === "media" ? (parsed as unknown as MediaDragPayload) : null;
  }
  return isRecord(value) && value.kind === "media" ? (value as unknown as MediaDragPayload) : null;
}

function transferData(transfer: MediaDragTransferLike | null | undefined, mime: string): string | null {
  try {
    const raw = transfer?.getData?.(mime);
    return typeof raw === "string" && raw.length > 0 ? raw : null;
  } catch {
    return null;
  }
}

export function hasFileDrag(transfer: unknown): boolean {
  const candidate = transfer as MediaDragTransferLike | null | undefined;
  if (typeof candidate?.files?.length === "number" && (candidate.files?.length ?? 0) > 0) {
    return true;
  }
  const types = candidate?.types;
  if (Array.isArray(types)) {
    return types.includes("Files");
  }
  if (isRecord(types) && typeof types.contains === "function") {
    return (types.contains as (type: string) => boolean).call(types, "Files");
  }
  return false;
}

export function readMediaDragPayload(transfer: unknown, shared: unknown): MediaDragPayload | null {
  const candidate = transfer as MediaDragTransferLike | null | undefined;
  return (
    parseMediaDragPayload(transferData(candidate, MEDIA_DRAG_MIME)) ??
    parseMediaDragPayload(transferData(candidate, MEDIA_DRAG_TEXT_MIME)) ??
    parseMediaDragPayload(shared)
  );
}

export function applyMediaDropEffect(
  event: { preventDefault: () => void; dataTransfer: { dropEffect: string } },
  allowed: boolean,
): void {
  event.preventDefault();
  event.dataTransfer.dropEffect = allowed ? "copy" : "none";
}
