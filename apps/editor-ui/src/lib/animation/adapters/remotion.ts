/**
 * Remotion (React Native) Easing names → canonical EaseSpec.
 *
 * A3 ADAPTER ONLY: no call sites are migrated. Unsupported names fail closed —
 * a wrong curve here would change rendered clip motion.
 */

import type { EaseSpec } from "../core/easing";

export class UnsupportedRemotionEasingError extends Error {
  readonly easingName: string;
  constructor(easingName: string) {
    super(`Unsupported Remotion easing: ${easingName}`);
    this.name = "UnsupportedRemotionEasingError";
    this.easingName = easingName;
  }
}

/**
 * Verified against remotion/dist/cjs/easing.js:
 *   ease  = bezier(0.42, 0, 1, 1)
 *   quad  = t², cubic = t³, sin = 1 - cos(πt/2)
 */
const REMOTION_TO_EASE: Readonly<Record<string, EaseSpec>> = {
  linear: { kind: "linear" },
  ease: { kind: "bezier", points: [0.42, 0, 1, 1] },
  quad: { kind: "preset", id: "quadIn" },
  cubic: { kind: "preset", id: "cubicIn" },
  sin: { kind: "preset", id: "sineIn" },
  exp: { kind: "preset", id: "expoIn" },
  bounce: { kind: "preset", id: "bounceOut" },
  back: { kind: "preset", id: "backIn", params: { amount: 1.70158 } },
  elastic: {
    kind: "preset",
    id: "elastic",
    params: { amplitude: 1, frequency: 2.5, damping: 2 },
  },
};

export function remotionEasingToSpec(name: string): EaseSpec {
  const spec = REMOTION_TO_EASE[name];
  if (!spec) throw new UnsupportedRemotionEasingError(name);
  return spec;
}

export function isSupportedRemotionEasing(name: string): boolean {
  return name in REMOTION_TO_EASE;
}
