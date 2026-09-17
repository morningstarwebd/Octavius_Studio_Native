/**
 * export-v2/render-target-pool.ts
 *
 * Fixed-size pool of RenderTargets for streaming export.
 * Avoids per-frame allocation while keeping memory bounded.
 *
 * Three targets is enough for single-threaded pipeline:
 *   Target A: being encoded
 *   Target B: just captured
 *   Target C: pre-allocated for next capture
 *
 * If pipelining is added later (render N+1 while encoding N),
 * the pool already supports it without API changes.
 */

import { RenderTarget } from "./render-target";

export class RenderTargetPool {
  private pool: RenderTarget[];
  private available: Set<number>;
  private width: number;
  private height: number;

  constructor(size: number, width: number, height: number) {
    this.width = width;
    this.height = height;
    this.pool = Array.from(
      { length: size },
      () => new RenderTarget(width, height),
    );
    this.available = new Set(this.pool.map((_, i) => i));
  }

  /** Check out an available target. Throws if all targets are in use. */
  checkout(): RenderTarget {
    const index = this.available.values().next().value;
    if (index === undefined) {
      throw new Error(
        "RenderTargetPool exhausted — all targets in use. " +
        "Ensure release() is called after each encode.",
      );
    }
    this.available.delete(index);
    return this.pool[index];
  }

  /** Return a target to the pool after encoding. Resets its pixels. */
  release(target: RenderTarget): void {
    const index = this.pool.indexOf(target);
    if (index === -1) {
      throw new Error("RenderTarget not from this pool");
    }
    target.reset();
    this.available.add(index);
  }

  /** Permanently destroy all targets. Called by session.dispose(). */
  dispose(): void {
    for (const target of this.pool) {
      target.close();
    }
    this.pool = [];
    this.available.clear();
  }

  get size(): number {
    return this.pool.length;
  }

  get availableCount(): number {
    return this.available.size;
  }
}
