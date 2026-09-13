/**
 * media/storage/asset-resolver.ts
 *
 * Scheme-driven asset resolution. Never assumes an asset is local — the
 * scheme decides the backend (opfs now; native, s3, signed-url, gdrive,
 * dropbox reserved). Consumers ask "resolve this reference" and get a URL or
 * a clear missing/unsupported status.
 */

import { importEventBus } from "../events";
import type { ImportDiagnostic, ResolvedAsset } from "../types";
import { assetRefFileName, parseAssetRef } from "./asset-ref";
import { opfsMediaStore } from "./opfs-media-store";

export interface ResolverBackend {
  /** Scheme this backend serves (lowercase, no colon). */
  readonly scheme: string;
  resolve(ref: string): Promise<ResolvedAsset>;
}

const NOT_CONFIGURED: Record<string, string> = {
  native: "Native runtime storage is not connected.",
  s3: "S3 storage is not configured.",
  "signed-url": "Signed-URL storage is not configured.",
  gdrive: "Google Drive is not configured.",
  dropbox: "Dropbox is not configured.",
};

export class AssetResolver {
  private backends = new Map<string, ResolverBackend>();
  private objectUrlCache = new Map<string, string>();

  registerBackend(backend: ResolverBackend): void {
    this.backends.set(backend.scheme.toLowerCase(), backend);
  }

  async resolve(ref: string): Promise<ResolvedAsset> {
    const scheme = schemeOf(ref);

    if (scheme === "blob") {
      return { status: "ready", objectUrl: ref };
    }

    if (scheme === "http" || scheme === "https") {
      return { status: "ready", objectUrl: ref };
    }

    const backend = this.backends.get(scheme);
    if (backend) {
      const resolved = await backend.resolve(ref);
      this.emitResolved(ref, resolved.status);
      return resolved;
    }

    const reserved = NOT_CONFIGURED[scheme];
    const diagnostic: ImportDiagnostic | undefined = reserved
      ? {
          code: "MISSING_DECODER",
          severity: "error",
          message: reserved,
          suggestion: "Connect the corresponding storage backend.",
        }
      : {
          code: "NO_PROBE_RESULT",
          severity: "error",
          message: `Unrecognized asset reference: ${ref}`,
        };
    const result: ResolvedAsset = { status: "unsupported", diagnostic };
    this.emitResolved(ref, result.status);
    return result;
  }

  /** Resolve to a cached object URL, or null when the asset is unavailable. */
  async createObjectUrl(ref: string): Promise<string | null> {
    const cached = this.objectUrlCache.get(ref);
    if (cached) return cached;
    const resolved = await this.resolve(ref);
    if (resolved.status !== "ready" || !resolved.objectUrl) return null;
    this.objectUrlCache.set(ref, resolved.objectUrl);
    return resolved.objectUrl;
  }

  revoke(ref: string): void {
    const cached = this.objectUrlCache.get(ref);
    if (cached) {
      try {
        URL.revokeObjectURL(cached);
      } catch {
        // Ignore
      }
      this.objectUrlCache.delete(ref);
    }
  }

  clearCache(): void {
    for (const ref of this.objectUrlCache.keys()) this.revoke(ref);
  }

  private emitResolved(ref: string, status: ResolvedAsset["status"]): void {
    importEventBus.emit("import:resolved", { assetRef: ref, status });
  }
}

function schemeOf(ref: string): string {
  const idx = ref.indexOf(":");
  if (idx <= 0) return "unknown";
  return ref.slice(0, idx).toLowerCase();
}

/** OPFS-backed backend for "asset://" references. */
export const opfsBackend: ResolverBackend = {
  scheme: "asset",
  async resolve(ref: string): Promise<ResolvedAsset> {
    const parsed = parseAssetRef(ref);
    if (!parsed) {
      return { status: "unsupported", diagnostic: { code: "NO_PROBE_RESULT", severity: "error", message: `Invalid asset ref: ${ref}` } };
    }
    const fileName = assetRefFileName(ref);
    if (!fileName) {
      return { status: "unsupported", diagnostic: { code: "NO_PROBE_RESULT", severity: "error", message: `Invalid asset ref: ${ref}` } };
    }
    if (!(await opfsMediaStore.checkSupport())) {
      return { status: "unsupported", diagnostic: { code: "MISSING_DECODER", severity: "error", message: "OPFS storage is not available in this browser." } };
    }
    const blob = await opfsMediaStore.get(fileName);
    if (!blob) {
      return { status: "missing", diagnostic: { code: "INCOMPLETE_FILE", severity: "warning", message: "This asset was persisted, but its media file could not be found.", suggestion: "Re-import the file or relink it." } };
    }
    return { status: "ready", objectUrl: URL.createObjectURL(blob) };
  },
};

/** Singleton resolver pre-wired with the local + remote backends. */
export const assetResolver = new AssetResolver();

assetResolver.registerBackend(opfsBackend);
