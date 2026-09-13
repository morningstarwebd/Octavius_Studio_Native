/**
 * Fine-grained revision tracking for evaluation cache invalidation.
 *
 * Instead of invalidating the entire scene when anything changes,
 * RevisionToken tracks per-clip revisions so the cache can skip
 * re-evaluating clips that haven't changed.
 */

export interface RevisionToken {
  /** Scene-level revision — increments when clips are added/removed/reordered. */
  readonly scene: number;
  /** Per-clip revision — each clip has its own counter. */
  readonly clips: ReadonlyMap<string, number>;
}

/**
 * Returns true if any clip or the scene-level revision differs between a and b.
 */
export function hasChanged(a: RevisionToken, b: RevisionToken): boolean {
  if (a.scene !== b.scene) return true;
  if (a.clips.size !== b.clips.size) return true;
  for (const clipId of a.clips.keys()) {
    if (a.clips.get(clipId) !== b.clips.get(clipId)) return true;
  }
  return false;
}

/**
 * Returns true if a specific clip's revision differs between a and b.
 */
export function clipChanged(a: RevisionToken, b: RevisionToken, clipId: string): boolean {
  return a.clips.get(clipId) !== b.clips.get(clipId);
}

/**
 * Creates a RevisionToken from raw clip revisions.
 */
export function createRevisionToken(
  sceneRevision: number,
  clipRevisions: Map<string, number>,
): RevisionToken {
  return { scene: sceneRevision, clips: clipRevisions };
}

/**
 * Creates an empty RevisionToken (no clips tracked).
 */
export function emptyRevision(): RevisionToken {
  return { scene: 0, clips: new Map() };
}
