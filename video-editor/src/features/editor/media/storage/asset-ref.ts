/**
 * media/storage/asset-ref.ts
 *
 * Stable, content-addressed asset identity. Assets are identified by
 * "asset://<algorithm>:<hash>" — NEVER by file name. File names are editable
 * metadata only, so renames never change identity. The resolver is
 * scheme-driven so future backends (native, S3, signed URLs, Drive, Dropbox)
 * can plug in without touching callers.
 */

export type AssetRefAlgorithm = "sha256" | "blake3" | "xxhash";

export interface ParsedAssetRef {
  scheme: "asset";
  algorithm: AssetRefAlgorithm;
  hash: string;
}

export function createAssetRef(algorithm: AssetRefAlgorithm, hash: string): string {
  return `asset://${algorithm}:${hash}`;
}

export function parseAssetRef(ref: string): ParsedAssetRef | null {
  if (!ref.startsWith("asset://")) return null;
  const rest = ref.slice("asset://".length);
  const sep = rest.indexOf(":");
  if (sep <= 0) return null;
  const algorithm = rest.slice(0, sep);
  const hash = rest.slice(sep + 1);
  if (!hash) return null;
  if (algorithm !== "sha256" && algorithm !== "blake3" && algorithm !== "xxhash") return null;
  return { scheme: "asset", algorithm, hash };
}

export function isAssetRef(ref: string | undefined | null): ref is string {
  return typeof ref === "string" && ref.startsWith("asset://");
}

/** Whether a reference is local to this device (persisted blob or asset). */
export function isLocalRef(ref: string): boolean {
  return ref.startsWith("asset://") || ref.startsWith("blob://") || ref.startsWith("blob:");
}

/** OPFS file name for a persisted asset ref. */
export function assetRefFileName(ref: string): string | null {
  const parsed = parseAssetRef(ref);
  if (!parsed) return null;
  return `${parsed.algorithm}-${parsed.hash}`;
}
