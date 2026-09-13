/**
 * Fine-grained evaluation cache.
 *
 * Caches EvaluatedClip results keyed by (clipId, clipRevision, timeMs, evaluatorVersion).
 * Clip-level invalidation means unchanged clips skip re-evaluation.
 */

import type { EvaluatedClip } from "./evaluated-scene";

export class EvaluationCache {
  private cache = new Map<string, EvaluatedClip>();
  private hits = 0;
  private misses = 0;

  static key(
    clipId: string,
    clipRevision: number | undefined,
    timeMs: number,
    evalVersion: number,
  ): string {
    return `${clipId}:${clipRevision ?? "none"}:${timeMs}:${evalVersion}`;
  }

  get(key: string): EvaluatedClip | null {
    const result = this.cache.get(key);
    if (result) {
      this.hits++;
      return result;
    }
    this.misses++;
    return null;
  }

  set(key: string, result: EvaluatedClip): void {
    this.cache.set(key, result);
  }

  invalidateClip(clipId: string): void {
    for (const k of this.cache.keys()) {
      if (k.startsWith(clipId + ":")) this.cache.delete(k);
    }
  }

  invalidateAll(): void {
    this.cache.clear();
  }

  stats() {
    const total = this.hits + this.misses;
    return {
      size: this.cache.size,
      hits: this.hits,
      misses: this.misses,
      ratio: total > 0 ? this.hits / total : 0,
    };
  }
}
