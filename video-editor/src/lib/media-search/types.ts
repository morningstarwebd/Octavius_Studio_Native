// Canonical contracts for Agentic Web Media Search — Phase 1 (session-based, local-first).
// Mirrors TRD §4 contracts. Provider abstraction ready for YouTube et al.

export type MediaType = "video" | "image" | "audio" | "other";

export interface SearchIntent {
  requestId: string;
  naturalLanguageQuery: string;
  normalizedQuery: string;
  mediaType: MediaType;
  constraints?: {
    free?: boolean;
    noWatermark?: boolean;
    notes?: string;
  };
  providerIds?: string[];
  page?: number;
  pageSize?: number;
  requestedAt: number;
}

export interface MediaResult {
  id: string;
  provider: string;
  providerAssetId: string;
  title?: string;
  thumbnailUrl?: string;
  previewUrl?: string | null;
  sourceUrl?: string;
  downloadUrl?: string | null;
  durationMs?: number;
  width?: number;
  height?: number;
  mimeType?: string;
  providerMetadata?: Record<string, unknown>;
  capabilities: {
    preview: boolean;
    open: boolean;
    download: boolean;
    import: boolean;
  };
  licenseInfo?: {
    providerName: string;
    licenseLabel: string;
    licenseUrl: string;
    author?: string;
    authorUrl?: string;
  };
  retrievedAt: number;
}

export type MediaSearchErrorCode =
  | "PROVIDER_NOT_CONFIGURED"
  | "PROVIDER_AUTH_FAILED"
  | "PROVIDER_RATE_LIMITED"
  | "PROVIDER_UNAVAILABLE"
  | "NO_RESULTS"
  | "PREVIEW_UNAVAILABLE"
  | "DOWNLOAD_UNAVAILABLE"
  | "NATIVE_STORAGE_PERMISSION"
  | "IMPORT_FAILED"
  | "INVALID_SEARCH_INTENT";

export type MediaSearchEvent =
  | { type: "search.started"; requestId: string; intent: SearchIntent }
  | { type: "search.query_prepared"; requestId: string; normalizedQuery: string }
  | { type: "provider.searching"; requestId: string; providerId: string; providerName: string }
  | { type: "results.skeleton"; requestId: string; providerId: string; count: number }
  | { type: "results.received"; requestId: string; providerId: string; results: MediaResult[] }
  | { type: "results.analyzing"; requestId: string }
  | { type: "preview.loading"; requestId: string; resultId: string }
  | { type: "preview.ready"; requestId: string; resultId: string; previewUrl: string }
  | { type: "download.started"; requestId: string; resultId: string }
  | { type: "download.progress"; requestId: string; resultId: string; bytesLoaded?: number; bytesTotal?: number }
  | { type: "download.completed"; requestId: string; resultId: string; nativePath?: string; projectMediaId?: string }
  | { type: "search.completed"; requestId: string; totalResults: number }
  | { type: "search.failed"; requestId: string; code: MediaSearchErrorCode; message: string; providerId?: string }
  | { type: "provider.rate_limited"; requestId: string; providerId: string; retryAfterSec?: number; message: string }
  | { type: "provider.auth_failed"; requestId: string; providerId: string; message: string };

export type SearchState =
  | "IDLE"
  | "PREPARING"
  | "SEARCHING"
  | "RECEIVING"
  | "ANALYZING"
  | "READY"
  | "IMPORTING"
  | "COMPLETED"
  | "FAILED";

export interface MediaProvider {
  id: string;
  name: string;
  domain: string;
  requiresKey: boolean;
  search(opts: {
    intent: SearchIntent;
    apiKey?: string | null;
    signal?: AbortSignal;
    emitActivity?: (msg: string) => void;
  }): Promise<MediaResult[]>;
}

export interface ProviderTestResult {
  ok: boolean;
  providerId: string;
  message?: string;
  code?: MediaSearchErrorCode;
}
