import type { MediaSearchEvent, SearchIntent, MediaResult } from "./types";
import { allMediaProviders, selectMediaProviders } from "./providers";

export interface RunMediaSearchOpts {
  intent: SearchIntent;
  // Session keys keyed by provider id — memory-only, never persisted
  providerKeys?: Record<string, string>;
  signal?: AbortSignal;
}

function errorCodeOf(e: any): string | undefined {
  return e?.code as string | undefined;
}

export async function* runMediaSearch(opts: RunMediaSearchOpts): AsyncGenerator<MediaSearchEvent, void, unknown> {
  const intent = opts.intent;
  const q = intent.normalizedQuery?.trim() || intent.naturalLanguageQuery?.trim() || "";
  if (!q || q.length < 2) {
    yield { type: "search.failed", requestId: intent.requestId, code: "INVALID_SEARCH_INTENT", message: "Search query is empty — provide a search phrase." };
    return;
  }

  yield { type: "search.started", requestId: intent.requestId, intent };
  yield { type: "search.query_prepared", requestId: intent.requestId, normalizedQuery: q };

  const providers = selectMediaProviders(intent.providerIds, allMediaProviders);
  if (providers.length === 0) {
    yield { type: "search.failed", requestId: intent.requestId, code: "PROVIDER_NOT_CONFIGURED", message: "No providers available." };
    return;
  }

  // Announce providers and skeletons immediately — UI shows them before network
  const pageSize = intent.pageSize ?? 12;
  for (const p of providers) {
    yield { type: "provider.searching", requestId: intent.requestId, providerId: p.id, providerName: p.name };
    yield { type: "results.skeleton", requestId: intent.requestId, providerId: p.id, count: Math.min(pageSize, 8) };
  }

  const allResults: MediaResult[] = [];
  const seenAssetIds = new Set<string>();

  // Bounded concurrency 2 — interleaves activity but avoids hammering
  const CONCURRENCY = 2;
  const queue = [...providers];
  let idx = 0;
  const running: Promise<void>[] = [];
  const pendingEvents: MediaSearchEvent[] = [];

  async function runOne(provider: (typeof providers)[number]): Promise<void> {
    const apiKey = opts.providerKeys?.[provider.id] ?? undefined;
    try {
      const results = await provider.search({
        intent,
        apiKey,
        signal: opts.signal,
      });
      // Deduplicate by provider+assetId
      const deduped: MediaResult[] = [];
      for (const r of results) {
        const key = `${r.provider}:${r.providerAssetId}`;
        if (seenAssetIds.has(key)) continue;
        seenAssetIds.add(key);
        deduped.push(r);
        allResults.push(r);
      }
      for (const r of deduped) {
        pendingEvents.push({ type: "results.received", requestId: intent.requestId, providerId: provider.id, results: [r] });
      }
      // Emit as single batch per provider for now (results.received with batch)
      // Also push each individually above for progressive feel — keep one emission path
      // For now we emit individually; UI aggregates
    } catch (e: any) {
      const code = errorCodeOf(e);
      const msg = e instanceof Error ? e.message : String(e);
      if (code === "PROVIDER_NOT_CONFIGURED") {
        pendingEvents.push({ type: "search.failed", requestId: intent.requestId, code: "PROVIDER_NOT_CONFIGURED", message: msg, providerId: provider.id });
      } else if (code === "PROVIDER_AUTH_FAILED") {
        pendingEvents.push({ type: "provider.auth_failed", requestId: intent.requestId, providerId: provider.id, message: msg });
      } else if (code === "PROVIDER_RATE_LIMITED") {
        pendingEvents.push({
          type: "provider.rate_limited",
          requestId: intent.requestId,
          providerId: provider.id,
          retryAfterSec: e.retryAfterSec,
          message: msg,
        });
      } else if ((e as Error).name === "AbortError") {
        pendingEvents.push({ type: "search.failed", requestId: intent.requestId, code: "PROVIDER_UNAVAILABLE", message: "Search cancelled" });
      } else {
        pendingEvents.push({ type: "search.failed", requestId: intent.requestId, code: "PROVIDER_UNAVAILABLE", message: msg, providerId: provider.id });
      }
    }
  }

  while (idx < queue.length || running.length > 0) {
    while (running.length < CONCURRENCY && idx < queue.length) {
      const p = queue[idx++]!;
      const promise = runOne(p).finally(() => {
        const at = running.indexOf(promise);
        if (at >= 0) running.splice(at, 1);
      });
      running.push(promise);
    }

    if (pendingEvents.length > 0) {
      yield pendingEvents.shift()!;
      continue;
    }
    if (running.length > 0) {
      await Promise.race(running);
      continue;
    }
    break;
  }

  while (pendingEvents.length > 0) yield pendingEvents.shift()!;

  if (allResults.length === 0) {
    // Check if we already emitted a provider-specific failure; if so, don't double-emit NO_RESULTS as generic failure
    const hasSpecificFailure = false; // failures already emitted per-provider
    if (!hasSpecificFailure) {
      // Emit only if no provider-specific error was already sent — check by whether we have any failure events
      // For now, emit search.completed with 0; UI shows "No results" state distinct from error
      yield { type: "search.completed", requestId: intent.requestId, totalResults: 0 };
      return;
    }
  }

  // Optional analyzing phase (ranking/dedup already done inline)
  if (allResults.length > 1) {
    yield { type: "results.analyzing", requestId: intent.requestId };
  }

  yield { type: "search.completed", requestId: intent.requestId, totalResults: allResults.length };
}
