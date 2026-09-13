/**
 * connector/src/package/media-naming.ts
 *
 * Deterministic package path helpers for original & baked media.
 */

export function sanitizeFilename(name: string): string {
  return name.replace(/[^a-zA-Z0-9._-]/g, "_").slice(0, 120) || "media";
}

export function hashPrefix(mediaId: string): string {
  const raw = mediaId.replace(/^sha256:/, "").replace(/^runtime:\/\/sha256:/, "");
  const hex = raw.replace(/[^0-9a-fA-F]/g, "");
  if (hex.length >= 8) return hex.slice(0, 8).toLowerCase();
  let h = 0;
  for (let i = 0; i < mediaId.length; i++) h = (h * 31 + mediaId.charCodeAt(i)) >>> 0;
  return h.toString(16).padStart(8, "0").slice(0, 8);
}

export function mediaPackagePath(filename: string, mediaId: string): string {
  // Always hash-prefixed — canonical identity is SHA-256.
  return `media/${hashPrefix(mediaId)}_${sanitizeFilename(filename)}`;
}

export function bakedPackagePath(bakeId: string): string {
  return `baked/${bakeId}.mov`;
}

export function packageRootName(projectName: string, sequenceId: string): string {
  const date = new Date().toISOString().slice(0, 10);
  const time = new Date().toISOString().slice(11, 16).replace(":", "");
  const safe = sanitizeFilename(projectName).slice(0, 40) || "project";
  return `${safe}_${sequenceId.slice(0, 6)}_${date}-${time}`;
}
