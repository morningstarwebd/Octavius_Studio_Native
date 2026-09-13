/**
 * render/shared/debug-config.ts — Export debug configuration
 *
 * Controls the passive export tracer. Never modifies export behavior.
 * Enable via: window.__EXPORT_DEBUG__ = true
 */

export interface DebugConfig {
  enabled: boolean;
  /** Which clip IDs to trace (empty = all) */
  clipFilter: string[];
  /** Which feature categories to trace */
  featureFilter: string[];
  /** Stop at first evaluation divergence (Preview vs Export) */
  stopOnDivergence: boolean;
  /** Log level: "minimal" | "detailed" | "verbose" */
  logLevel: "minimal" | "detailed" | "verbose";
}

const DEFAULT_CONFIG: DebugConfig = {
  enabled: false,
  clipFilter: [],
  featureFilter: [],
  stopOnDivergence: false,
  logLevel: "detailed",
};

declare global {
  interface Window {
    __EXPORT_DEBUG__?: boolean;
    __EXPORT_DEBUG_CONFIG__?: Partial<DebugConfig>;
  }
}

export function getDebugConfig(): DebugConfig {
  if (typeof window === "undefined" || !window.__EXPORT_DEBUG__) {
    return { ...DEFAULT_CONFIG, enabled: false };
  }
  return {
    ...DEFAULT_CONFIG,
    ...window.__EXPORT_DEBUG_CONFIG__,
    enabled: true,
  };
}

export function isDebugEnabled(): boolean {
  return typeof window !== "undefined" && window.__EXPORT_DEBUG__ === true;
}
