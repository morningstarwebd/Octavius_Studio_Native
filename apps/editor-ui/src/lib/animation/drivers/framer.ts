/**
 * Framer driver — capability declarations + shared spring tokens only.
 *
 * Framer's spring physics, gestures, AnimatePresence lifecycle and layout
 * animation are NOT flattened into a CSS-style MotionSpec. Components keep
 * their framer JSX; they read these tokens for the numeric values.
 */

import {
  checkCapabilities,
  type MotionDriver,
  type MotionSpec,
} from "./types";

export const FRAMER_CAPABILITIES = [
  "opacity", "transform", "filter", "color",
  "springPhysics", "gesture", "presence", "layout",
] as const;

const base: MotionDriver = {
  id: "framer",
  capabilities: FRAMER_CAPABILITIES,
  check: (spec: MotionSpec) => checkCapabilities(base, spec),
};

/** Framer's default spring (no numeric overrides) — preserves default behavior. */
export const FRAMER_DEFAULT_SPRING = { type: "spring" as const } as const;

/** Shared drawer spring — currently used by control-item-horizontal. */
export const FRAMER_SPRING = { damping: 25, stiffness: 300 } as const;

/** Shared drawer phase durations (seconds, as framer expects). */
export const FRAMER_DRAWER = {
  visibleDuration: 0.3,
  exitDuration: 0.2,
  dismissOffsetPx: 50,
  dismissVelocity: 500,
} as const;

export const framerDriver: MotionDriver = base;
