/**
 * render/shared/compile-cache.ts — Per-node compile cache
 *
 * Key: nodeHash (clip revision + data)
 * Reuse unchanged nodes, compile only changed ones.
 */

import type { SceneNode } from "./scene-ir";

// ─── Hash computation ─────────────────────────────────────────────────────

/**
 * Compute a fast hash of node-specific data.
 * Changing one clip's opacity only invalidates that node.
 */
export function computeNodeHash(data: unknown): string {
  const str = JSON.stringify(data);
  let hash = 0;
  for (let i = 0; i < str.length; i++) {
    const char = str.charCodeAt(i);
    hash = ((hash << 5) - hash + char) | 0;
  }
  return hash.toString(36);
}

// ─── CompileCache ─────────────────────────────────────────────────────────

export interface CompileCache {
  getNode(hash: string): SceneNode | null;
  setNode(hash: string, node: SceneNode): void;
  invalidateNode(hash: string): void;
  clear(): void;
}

export class DefaultCompileCache implements CompileCache {
  private cache = new Map<string, SceneNode>();

  getNode(hash: string): SceneNode | null {
    return this.cache.get(hash) ?? null;
  }

  setNode(hash: string, node: SceneNode): void {
    this.cache.set(hash, node);
  }

  invalidateNode(hash: string): void {
    this.cache.delete(hash);
  }

  clear(): void {
    this.cache.clear();
  }

  get size(): number {
    return this.cache.size;
  }
}
