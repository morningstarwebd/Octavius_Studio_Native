/**
 * render/adaptive-resolution.ts
 * ─────────────────────────────────────────────────────────────
 * Chunk 2 — Adaptive resolution cap (protective mechanism)
 *
 * Full preview resolution remains the default.  The cap engages
 * only when sustained GPU pressure exceeds the budget, with
 * hysteresis + cooldown to prevent oscillation.
 *
 * Export pipeline is never affected — this only caps the
 * preview canvas in gpu-video-wrapper.
 *
 * Frozen decisions:
 *   - Default tier = full (no cap)
 *   - Reduction only on sustained p95 > threshold
 *   - Increase only on sustained health
 *   - Kill-switchable (localStorage / env)
 *   - Tier change is a scheduled transition, not mid-frame
 */

import { diagnostics } from "./diagnostics";

// ─────────────────────────────────────────────────────────────
// Kill switch — checked at runtime.  Never affects export.
// ─────────────────────────────────────────────────────────────

export function isAdaptiveResolutionEnabled(): boolean {
  try {
    if (typeof window !== "undefined") {
      const flag = window.localStorage?.getItem("ADAPTIVE_RESOLUTION_DISABLED");
      if (flag === "1" || flag === "true") return false;
      // Also allow URL param ?adaptiveRes=off for testing
      const params = new URLSearchParams(window.location.search);
      if (params.get("adaptiveRes") === "off") return false;
    }
  } catch {}
  // Env kill switch (build-time)
  if (typeof process !== "undefined" && (process as any).env?.ADAPTIVE_RESOLUTION_DISABLED === "1") {
    return false;
  }
  return true;
}

// ─────────────────────────────────────────────────────────────
// Tier definition — max long-edge cap (null = full)
// ─────────────────────────────────────────────────────────────

export type ResolutionTier = number | null; // null = full, else max long edge

export const RESOLUTION_TIERS: ResolutionTier[] = [null, 1920, 1280, 960];
const TIER_LABELS: Record<string, string> = {
  null: "full",
  "1920": "1920",
  "1280": "1280",
  "960": "960",
};

function tierIndex(tier: ResolutionTier): number {
  return RESOLUTION_TIERS.indexOf(tier);
}

function tierLabel(tier: ResolutionTier): string {
  return TIER_LABELS[String(tier)];
}

// ─────────────────────────────────────────────────────────────
// Controller — hysteresis + cooldown
// ─────────────────────────────────────────────────────────────

export interface AdaptiveResolutionOptions {
  /** p95 threshold to consider "under pressure" (default 30ms) */
  pressureThresholdMs?: number;
  /** p95 threshold to consider "healthy" (default 16ms) */
  healthyThresholdMs?: number;
  /** Consecutive bad readings before dropping a tier (default 3) */
  badReadingsToDrop?: number;
  /** Consecutive good readings before raising a tier (default 5) */
  goodReadingsToRaise?: number;
  /** Minimum ms between tier changes (default 2000) */
  cooldownMs?: number;
  /** For testing — inject time */
  nowFn?: () => number;
}

export class AdaptiveResolutionController {
  private currentTier: ResolutionTier = null; // start full
  private badCount = 0;
  private goodCount = 0;
  private lastChangeAt = -1e12; // allow immediate first change
  private enabled: boolean;

  private pressureThresholdMs: number;
  private healthyThresholdMs: number;
  private badReadingsToDrop: number;
  private goodReadingsToRaise: number;
  private cooldownMs: number;
  private nowFn: () => number;

  constructor(opts: AdaptiveResolutionOptions = {}) {
    this.pressureThresholdMs = opts.pressureThresholdMs ?? 30;
    this.healthyThresholdMs = opts.healthyThresholdMs ?? 16;
    this.badReadingsToDrop = opts.badReadingsToDrop ?? 3;
    this.goodReadingsToRaise = opts.goodReadingsToRaise ?? 5;
    this.cooldownMs = opts.cooldownMs ?? 2000;
    this.nowFn = opts.nowFn ?? (() => performance.now());
    this.enabled = isAdaptiveResolutionEnabled();
  }

  getTier(): ResolutionTier {
    if (!this.enabled) return null;
    return this.currentTier;
  }

  getTierLabel(): string {
    return tierLabel(this.getTier());
  }

  isEnabled(): boolean {
    return this.enabled;
  }

  setEnabled(enabled: boolean): void {
    this.enabled = enabled;
    if (!enabled) {
      this.currentTier = null;
      this.badCount = 0;
      this.goodCount = 0;
    }
  }

  /**
   * Update with latest frame-time reading.
   * Returns the (possibly unchanged) tier and whether a change occurred.
   * Hysteresis: needs N consecutive readings to change tier.
   * Cooldown: no more than one change per cooldownMs.
   */
  update(reading: { p95: number; p50?: number }): { tier: ResolutionTier; changed: boolean; reason?: string } {
    if (!this.enabled) return { tier: null, changed: false };

    const now = this.nowFn();
    const inCooldown = now - this.lastChangeAt < this.cooldownMs;

    if (reading.p95 > this.pressureThresholdMs) {
      this.badCount += 1;
      this.goodCount = 0;
      if (this.badCount >= this.badReadingsToDrop && !inCooldown) {
        const next = this.getNextLowerTier();
        if (next !== this.currentTier) {
          const prev = this.currentTier;
          this.currentTier = next;
          this.lastChangeAt = now;
          this.badCount = 0;
          diagnostics.emit("adaptive-resolution-tier-change", {
            from: tierLabel(prev),
            to: tierLabel(next),
            reason: "pressure",
            p95: reading.p95,
          });
          return { tier: next, changed: true, reason: "pressure" };
        }
      }
    } else if (reading.p95 < this.healthyThresholdMs) {
      this.goodCount += 1;
      this.badCount = 0;
      if (this.goodCount >= this.goodReadingsToRaise && !inCooldown) {
        const next = this.getNextHigherTier();
        if (next !== this.currentTier) {
          const prev = this.currentTier;
          this.currentTier = next;
          this.lastChangeAt = now;
          this.goodCount = 0;
          diagnostics.emit("adaptive-resolution-tier-change", {
            from: tierLabel(prev),
            to: tierLabel(next),
            reason: "healthy",
            p95: reading.p95,
          });
          return { tier: next, changed: true, reason: "healthy" };
        }
      }
    } else {
      // In-between — reset both counters (prevents drift)
      this.badCount = 0;
      this.goodCount = 0;
    }

    return { tier: this.currentTier, changed: false };
  }

  /**
   * Compute the canvas size for a given video size under current tier.
   * Returns { width, height } capped at tier's long edge, preserving aspect.
   * If tier is null (full), returns video size unchanged.
   * Export path must never call this — preview only.
   */
  getCappedSize(videoWidth: number, videoHeight: number): { width: number; height: number } {
    const tier = this.getTier();
    if (tier === null) return { width: videoWidth, height: videoHeight };
    const longEdge = Math.max(videoWidth, videoHeight);
    if (longEdge <= tier) return { width: videoWidth, height: videoHeight };
    const scale = tier / longEdge;
    return {
      width: Math.round(videoWidth * scale),
      height: Math.round(videoHeight * scale),
    };
  }

  /**
   * Compute resolution scale factor for shader uniform (for blur sigma correction).
   * Returns scale = cappedLongEdge / originalLongEdge (1.0 if no cap).
   * Shader should multiply blur radii by this to preserve visual look.
   */
  getScaleFactor(videoWidth: number, videoHeight: number): number {
    const tier = this.getTier();
    if (tier === null) return 1.0;
    const longEdge = Math.max(videoWidth, videoHeight);
    if (longEdge <= tier) return 1.0;
    return tier / longEdge;
  }

  private getNextLowerTier(): ResolutionTier {
    const idx = tierIndex(this.currentTier);
    if (idx < RESOLUTION_TIERS.length - 1) return RESOLUTION_TIERS[idx + 1]!;
    return this.currentTier;
  }

  private getNextHigherTier(): ResolutionTier {
    const idx = tierIndex(this.currentTier);
    if (idx > 0) return RESOLUTION_TIERS[idx - 1]!;
    return this.currentTier;
  }

  // For testing — force tier
  _setTierForTest(tier: ResolutionTier): void {
    this.currentTier = tier;
  }
}

// ─────────────────────────────────────────────────────────────
// Singleton for preview (shared across wrappers)
// ─────────────────────────────────────────────────────────────

let singleton: AdaptiveResolutionController | null = null;

export function getAdaptiveResolutionController(opts?: AdaptiveResolutionOptions): AdaptiveResolutionController {
  if (!singleton) singleton = new AdaptiveResolutionController(opts);
  return singleton;
}

export function destroyAdaptiveResolutionController(): void {
  singleton = null;
}
