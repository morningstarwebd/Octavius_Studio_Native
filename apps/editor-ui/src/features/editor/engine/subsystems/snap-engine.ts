/**
 * engine/subsystems/snap-engine.ts
 *
 * Premiere-style tactile snap system:
 *   1. Hard collision boundaries (clips can't overlap on same track)
 *   2. Magnetic zone (smooth pull toward boundary)
 *   3. Hard lock (within 2px → position = boundary)
 *   4. Resistance / rubber-band feel (movement slows near edge)
 *   5. Hysteresis (lock at 2px, unlock at 6px — prevents oscillation)
 *   6. Visual guideline data (caller renders the line)
 */

import { engineStore, type Clip } from "../engine-core";

// ─── Constants ──────────────────────────────────────────────────────────────

/** Magnetic pull starts at this pixel distance from a boundary */
export const MAGNETIC_THRESHOLD_PX = 20;

/** Within this distance, position hard-locks to the boundary */
export const LOCK_THRESHOLD_PX = 2;

/** While locked, must pull beyond this distance to unlock (hysteresis) */
export const UNLOCK_THRESHOLD_PX = 6;

/** Default snap threshold for non-magnetic snapping (legacy) */
export const SNAP_THRESHOLD_PX = 8;

// ─── Types ──────────────────────────────────────────────────────────────────

export interface SnapPoint {
  position: number; // in ms
  type: "clip-start" | "clip-end" | "playhead" | "grid";
  clipId?: string;
}

export interface SnapResult {
  position: number;
  snapped: boolean;
  snapType?: SnapPoint["type"];
}

export interface MagneticSnapResult {
  /** Final position (ms) after magnetic pull + collision clamping */
  position: number;
  /** True if within magnetic zone (pull is active) */
  inMagneticZone: boolean;
  /** True if hard-locked to a boundary */
  locked: boolean;
  /** The boundary position (ms) being snapped to, if any */
  snapEdge: number | null;
  /** Which clip edge we're snapping to (for visual feedback) */
  snapEdgeType: "start" | "end" | null;
  /** The clip ID whose edge we're snapping to */
  boundaryClipId: string | null;
}

// ─── SnapEngine ─────────────────────────────────────────────────────────────

class SnapEngine {
  private enabled: boolean = true;
  // Backing fields: prefixed with _ because we expose snapToGrid,
  // snapToPlayhead, snapToClips as getter-only properties below.
  private _snapToGrid: boolean = true;
  private _snapToPlayhead: boolean = true;
  private _snapToClips: boolean = true;

  // Hysteresis state — tracks which edge is currently locked
  private lockedEdge: number | null = null;
  private lockedClipId: string | null = null;
  private lockedEdgeType: "start" | "end" | null = null;

  setEnabled(enabled: boolean): void {
    this.enabled = enabled;
    if (!enabled) {
      this.clearLock();
    }
  }

  setSnapToGrid(enabled: boolean): void {
    this._snapToGrid = enabled;
  }

  setSnapToPlayhead(enabled: boolean): void {
    this._snapToPlayhead = enabled;
  }

  setSnapToClips(enabled: boolean): void {
    this._snapToClips = enabled;
  }

  clearLock(): void {
    this.lockedEdge = null;
    this.lockedClipId = null;
    this.lockedEdgeType = null;
  }

  get isEnabled(): boolean {
    return this.enabled;
  }

  get snapToGrid(): boolean {
    return this._snapToGrid;
  }

  get snapToPlayhead(): boolean {
    return this._snapToPlayhead;
  }

  get snapToClips(): boolean {
    return this._snapToClips;
  }

  getSnapPoints(excludeClipId?: string): SnapPoint[] {
    const state = engineStore.getState();
    const points: SnapPoint[] = [];

    if (this.snapToPlayhead) {
      points.push({
        position: state.ui.playheadTime,
        type: "playhead",
      });
    }

    if (this.snapToClips) {
      for (const clip of Object.values(state.clips)) {
        if (clip.id === excludeClipId) continue;
        points.push({
          position: clip.display.from,
          type: "clip-start",
          clipId: clip.id,
        });
        points.push({
          position: clip.display.to,
          type: "clip-end",
          clipId: clip.id,
        });
      }
    }

    return points;
  }

  // ─── Collision constraint ───────────────────────────────────────────────

  /**
   * Clamp desired position so the clip doesn't overlap same-track neighbors.
   * Returns { position, clampedStart, clampedEnd } — clamped flags indicate
   * which side hit a wall.
   */
  clampToCollision(
    desiredMs: number,
    clipDurationMs: number,
    trackId: string,
    excludeClipId: string
  ): { position: number; clampedStart: boolean; clampedEnd: boolean } {
    const state = engineStore.getState();
    const sameTrack = Object.values(state.clips).filter(
      (c) => c.trackId === trackId && c.id !== excludeClipId
    ) as Clip[];

    let pos = desiredMs;
    let clampedStart = false;
    let clampedEnd = false;

    // Check every neighbor for overlap and push to the nearest non-overlapping position
    for (const c of sameTrack) {
      const wouldOverlap = pos < c.display.to && pos + clipDurationMs > c.display.from;
      if (!wouldOverlap) continue;

      // Two options: push right (start after this clip) or push left (end before this clip)
      const pushRight = c.display.to;
      const pushLeft = c.display.from - clipDurationMs;

      const distRight = Math.abs(pos - pushRight);
      const distLeft = Math.abs(pos - pushLeft);

      if (distRight <= distLeft) {
        pos = Math.max(pos, pushRight);
        clampedStart = true;
      } else {
        pos = Math.min(pos, pushLeft);
        clampedEnd = true;
      }
    }

    return { position: Math.max(0, pos), clampedStart, clampedEnd };
  }

  // ─── Magnetic snap with hysteresis ──────────────────────────────────────

  /**
   * Premiere-style magnetic snap:
   *  1. Collision clamp (hard wall)
   *  2. Find nearest boundary within magnetic zone
   *  3. Apply magnetic pull (smooth attraction)
   *  4. Hard lock when close enough
   *  5. Hysteresis to prevent oscillation
   */
  magneticSnap(
    desiredMs: number,
    clipDurationMs: number,
    pixelsPerMs: number,
    excludeClipId: string,
    trackId: string,
    options?: { allowOverlap?: boolean }
  ): MagneticSnapResult {
    // An overlap is only legal until the pointer is released: the drop resolves
    // it (overwrite), so the live drag must not be clamped back to the last
    // free slot — on a full track that slot is the origin, which reads as a
    // dead drag. Snap/lock still apply; only the collision wall is skipped.
    const resolvePosition = (position: number): number =>
      options?.allowOverlap
        ? Math.max(0, position)
        : this.clampToCollision(position, clipDurationMs, trackId, excludeClipId).position;
    // Default: no snap
    const noSnap: MagneticSnapResult = {
      position: desiredMs,
      inMagneticZone: false,
      locked: false,
      snapEdge: null,
      snapEdgeType: null,
      boundaryClipId: null,
    };

    if (!this.enabled) {
      this.clearLock();
      return noSnap;
    }

    // Step 1: Find nearest boundary on same track (use raw desired position)
    const state = engineStore.getState();
    const sameTrack = Object.values(state.clips).filter(
      (c) => c.trackId === trackId && c.id !== excludeClipId
    ) as Clip[];

    const magneticThresholdMs = MAGNETIC_THRESHOLD_PX / pixelsPerMs;
    const lockThresholdMs = LOCK_THRESHOLD_PX / pixelsPerMs;
    const unlockThresholdMs = UNLOCK_THRESHOLD_PX / pixelsPerMs;

    // Check all 4 edges of the moving clip against all boundaries
    const myEdges = [
      { pos: desiredMs, type: "start" as const },                    // clip start
      { pos: desiredMs + clipDurationMs, type: "end" as const },     // clip end
    ];

    let nearestBoundary: number | null = null;
    let nearestDist = Infinity;
    let nearestType: "start" | "end" | null = null;
    let nearestClipId: string | null = null;

    for (const clip of sameTrack) {
      // Two boundaries per neighbor clip
      const boundaries = [
        { pos: clip.display.from, type: "start" as const, clipId: clip.id },
        { pos: clip.display.to, type: "end" as const, clipId: clip.id },
      ];

      for (const edge of myEdges) {
        for (const boundary of boundaries) {
          const dist = Math.abs(edge.pos - boundary.pos);
          if (dist < nearestDist) {
            nearestDist = dist;
            nearestBoundary = boundary.pos;
            nearestType = edge.type;
            nearestClipId = boundary.clipId;
          }
        }
      }
    }

    // Also check playhead
    if (this.snapToPlayhead) {
      const playheadMs = state.ui.playheadTime;
      for (const edge of myEdges) {
        const dist = Math.abs(edge.pos - playheadMs);
        if (dist < nearestDist) {
          nearestDist = dist;
          nearestBoundary = playheadMs;
          nearestType = edge.type;
          nearestClipId = null; // playhead isn't a clip
        }
      }
    }

    // No boundary found within range
    if (nearestBoundary === null || nearestDist > magneticThresholdMs) {
      // Check if we should maintain existing lock (hysteresis)
      if (this.lockedEdge !== null) {
        const myEdge = this.lockedEdgeType === "start" ? desiredMs : desiredMs + clipDurationMs;
        const distToLockedEdge = Math.abs(myEdge - this.lockedEdge);
        if (distToLockedEdge <= unlockThresholdMs) {
          // Still within hysteresis zone — maintain lock
          const lockedPos = this.lockedEdgeType === "start"
            ? this.lockedEdge
            : this.lockedEdge - clipDurationMs;
          return {
            position: resolvePosition(lockedPos),
            inMagneticZone: true,
            locked: true,
            snapEdge: this.lockedEdge,
            snapEdgeType: this.lockedEdgeType,
            boundaryClipId: this.lockedClipId,
          };
        }
        // Exceeded unlock threshold — release lock
        this.clearLock();
      }
      // No snap — just apply collision clamp (unless the drag resolves
      // overlaps on drop)
      return {
        position: resolvePosition(desiredMs),
        inMagneticZone: false,
        locked: false,
        snapEdge: null,
        snapEdgeType: null,
        boundaryClipId: null,
      };
    }

    // Step 2: Hysteresis check — if currently locked, maintain lock until pulled far enough
    if (this.lockedEdge !== null) {
      const myEdge = this.lockedEdgeType === "start" ? desiredMs : desiredMs + clipDurationMs;
      const distToLocked = Math.abs(myEdge - this.lockedEdge);
      if (distToLocked > unlockThresholdMs) {
        this.clearLock();
      } else {
        // Maintain lock — position hard-locked to boundary
        const lockedPos = this.lockedEdgeType === "start"
          ? this.lockedEdge
          : this.lockedEdge - clipDurationMs;
        return {
          position: resolvePosition(lockedPos),
          inMagneticZone: true,
          locked: true,
          snapEdge: this.lockedEdge,
          snapEdgeType: this.lockedEdgeType,
          boundaryClipId: this.lockedClipId,
        };
      }
    }

    // Step 3: Hard lock check
    if (nearestDist <= lockThresholdMs) {
      this.lockedEdge = nearestBoundary;
      this.lockedClipId = nearestClipId;
      this.lockedEdgeType = nearestType;

      const lockedPos = nearestType === "start"
        ? nearestBoundary
        : nearestBoundary - clipDurationMs;

      return {
        position: resolvePosition(lockedPos),
        inMagneticZone: true,
        locked: true,
        snapEdge: nearestBoundary,
        snapEdgeType: nearestType,
        boundaryClipId: nearestClipId,
      };
    }

    // Step 4: Apply magnetic pull (quadratic curve — accelerates near boundary)
    const t = nearestDist / magneticThresholdMs; // 0 = at boundary, 1 = at threshold edge
    const force = (1 - t) * (1 - t); // quadratic: weak far away, strong near boundary
    const movingEdge = nearestType === "start" ? desiredMs : desiredMs + clipDurationMs;
    const pulledEdge = movingEdge + (nearestBoundary - movingEdge) * force;

    let pulledPosition = nearestType === "start"
      ? pulledEdge
      : pulledEdge - clipDurationMs;

    // Step 5: Collision clamp as FINAL step — position can never cross a
    // boundary, except while a drag is still in flight (drop resolves it).
    return {
      position: resolvePosition(pulledPosition),
      inMagneticZone: true,
      locked: false,
      snapEdge: nearestBoundary,
      snapEdgeType: nearestType,
      boundaryClipId: nearestClipId,
    };
  }

  // ─── Legacy snap (kept for backward compat) ────────────────────────────

  snap(position: number, pixelsPerMs: number, excludeClipId?: string): SnapResult {
    if (!this.enabled) {
      return { position, snapped: false };
    }

    const thresholdMs = SNAP_THRESHOLD_PX / pixelsPerMs;
    const snapPoints = this.getSnapPoints(excludeClipId);

    for (const point of snapPoints) {
      if (Math.abs(position - point.position) <= thresholdMs) {
        return {
          position: point.position,
          snapped: true,
          snapType: point.type,
        };
      }
    }

    if (this.snapToGrid) {
      const state = engineStore.getState();
      const fps = state.sequences[state.rootSequenceId]?.fps ?? 30;
      const frameMs = 1000 / fps;
      const gridMs = frameMs * 5;
      const snappedPosition = Math.round(position / gridMs) * gridMs;

      if (Math.abs(position - snappedPosition) <= thresholdMs) {
        return {
          position: snappedPosition,
          snapped: true,
          snapType: "grid",
        };
      }
    }

    return { position, snapped: false };
  }

  snapRange(from: number, to: number, pixelsPerMs: number, excludeClipId?: string): SnapResult {
    if (!this.enabled) {
      return { position: from, snapped: false };
    }

    const thresholdMs = SNAP_THRESHOLD_PX / pixelsPerMs;
    const snapPoints = this.getSnapPoints(excludeClipId);

    for (const point of snapPoints) {
      if (Math.abs(from - point.position) <= thresholdMs) {
        return { position: point.position, snapped: true, snapType: point.type };
      }
      if (Math.abs(to - point.position) <= thresholdMs) {
        return { position: point.position - (to - from), snapped: true, snapType: point.type };
      }
    }

    return { position: from, snapped: false };
  }
}

export const snapEngine = new SnapEngine();
