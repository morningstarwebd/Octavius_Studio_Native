/**
 * preview-cache/preview-tiers.ts
 *
 * Quality tier configuration for the preview cache system.
 *
 * Each tier defines resolution, bitrate, segment sizing, and storage
 * backend.  Tiers enable scaling from 9s TikTok clips to 1.5hr
 * podcasts by trading quality for storage/performance.
 *
 * Auto-tiering selects the optimal tier based on timeline duration
 * and clip density.
 */

export type PreviewTier = "proxy" | "low" | "medium" | "high" | "export";

export interface TierConfig {
  /** Render width in pixels */
  width: number;
  /** Render height in pixels */
  height: number;
  /** Target bitrate in bits per second */
  bitrate: number;
  /** Default segment duration in milliseconds */
  segmentMs: number;
  /** Maximum number of segments before oldest are pruned */
  maxSegments: number;
  /** Storage backend for render files */
  storage: "OPFS" | "IndexedDB";
}

export const TIER_CONFIG: Record<PreviewTier, TierConfig> = {
  proxy: {
    width: 480,
    height: 270,
    bitrate: 0.8_000_000,     // 800 Kbps
    segmentMs: 120_000,        // 2 minutes
    maxSegments: 100,          // 200 minutes total
    storage: "OPFS",
  },
  low: {
    width: 854,
    height: 480,
    bitrate: 2_000_000,       // 2 Mbps
    segmentMs: 60_000,         // 1 minute
    maxSegments: 150,          // 150 minutes total
    storage: "OPFS",
  },
  medium: {
    width: 1280,
    height: 720,
    bitrate: 5_000_000,       // 5 Mbps
    segmentMs: 30_000,         // 30 seconds
    maxSegments: 200,          // 100 minutes total
    storage: "OPFS",
  },
  high: {
    width: 1920,
    height: 1080,
    bitrate: 120_000_000,     // 120 Mbps (near-lossless)
    segmentMs: 15_000,         // 15 seconds
    maxSegments: 100,          // 25 minutes total
    storage: "OPFS",
  },
  export: {
    width: 1920,
    height: 1080,
    bitrate: 50_000_000,      // 50 Mbps
    segmentMs: 0,              // Not used (full timeline)
    maxSegments: 0,            // Not used
    storage: "OPFS",
  },
};

/**
 * Auto-tier logic: selects the optimal preview tier based on
 * timeline duration and clip density.
 *
 * Rules:
 *   - >30min  → proxy  (minimize storage, enable scrubbing)
 *   - >10min  → low    (balance quality vs storage)
 *   - >50 clips → low  (many clips = smaller segments needed)
 *   - default → medium (good quality for short/medium content)
 */
export function autoTier(
  timelineDurationMs: number,
  clipCount: number,
): PreviewTier {
  if (timelineDurationMs > 30 * 60_000) return "proxy";
  if (timelineDurationMs > 10 * 60_000) return "low";
  if (clipCount > 50) return "low";
  return "medium";
}

/**
 * Calculate adaptive segment size based on timeline density and tier.
 *
 * More clips per minute → smaller segments (better granularity).
 * Longer timelines → larger segments (fewer total segments).
 * Capped by tier's maxSegments to prevent storage overflow.
 *
 * @param durationMs - Total timeline duration in milliseconds
 * @param clipCount - Number of clips in the timeline
 * @param tier - Current preview tier
 * @returns Segment size in milliseconds
 */
export function calculateSegmentSize(
  durationMs: number,
  clipCount: number,
  tier: PreviewTier,
): number {
  const config = TIER_CONFIG[tier];
  const base = config.segmentMs;

  // Clips per minute — more dense timelines need smaller segments
  const density = clipCount / (durationMs / 60_000);
  const densityFactor = Math.max(0.5, Math.min(1.5, 30 / density));

  // Cap factor: if base segment size × maxSegments would exceed
  // the total duration, scale up to avoid too many tiny segments
  const maxSegments = config.maxSegments;
  const capFactor = Math.max(
    1,
    (durationMs / 1000) / ((base / 1000) * maxSegments),
  );

  const result = Math.round(base * densityFactor * capFactor);

  // Enforce MIN/MAX bounds
  const MIN_SEGMENT_MS = 5_000;
  const MAX_SEGMENT_MS = 60_000;
  return Math.max(MIN_SEGMENT_MS, Math.min(MAX_SEGMENT_MS, result));
}

/**
 * Get the effective canvas size for a given tier.
 * Returns null if the tier should use the project's native resolution.
 */
export function getTierCanvasSize(
  tier: PreviewTier,
  projectWidth: number,
  projectHeight: number,
): { width: number; height: number } | null {
  const config = TIER_CONFIG[tier];

  // Export tier uses native resolution
  if (tier === "export") return null;

  // If tier resolution is smaller than project, downscale
  // maintaining aspect ratio
  const projectAspect = projectWidth / projectHeight;
  const tierAspect = config.width / config.height;

  if (projectAspect > tierAspect) {
    // Project is wider — constrain by width
    return {
      width: config.width,
      height: Math.round(config.width / projectAspect),
    };
  } else {
    // Project is taller — constrain by height
    return {
      width: Math.round(config.height * projectAspect),
      height: config.height,
    };
  }
}
