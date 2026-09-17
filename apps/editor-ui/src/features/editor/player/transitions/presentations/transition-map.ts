/**
 * transition-map.ts
 * Maps transition kind strings from the data registry to Remotion presentations.
 */

import { fade } from "@remotion/transitions/fade";
import { slide, type SlideDirection } from "@remotion/transitions/slide";
import { wipe } from "@remotion/transitions/wipe";
import { clockWipe } from "@remotion/transitions/clock-wipe";
import { circle } from "./circle";
import { rectangle } from "./rectangle";
import type { TransitionPresentation, TransitionSeriesTransitionProps } from "../types";
import { linearTiming } from "../timings/linear-timing";
import { getFamily } from "../../../transitions/family-map";

/**
 * Presentations carry their own props type (ClockWipeProps, CustomPresentationProps,
 * …). The consumer only reads `timing`/`presentation`, so the map is typed loosely
 * over the presentation props generic.
 */
type AnyTransitionWithTiming = {
  timing: TransitionSeriesTransitionProps<Record<string, unknown>>["timing"];
  presentation?: TransitionPresentation<any>;
};

/**
 * Explicit failure for kinds the Remotion presentation path cannot render.
 * Previously these silently fell back to fade() — an approximation that broke
 * the "Preview == Native" guarantee. They must instead be rendered through the
 * WebGL family renderer (src/features/editor/transitions).
 */
function fail(kind: string, reason: string): never {
  const family = getFamily(kind);
  throw new Error(
    `Transition '${kind}'${family ? ` (family: ${family})` : ""} ` +
      `cannot use the Remotion presentation path: ${reason}. ` +
      `Render it through the WebGL family renderer instead.`,
  );
}

/**
 * Get a TransitionSeries transition (timing + presentation) for a given kind.
 * Only the handful of kinds with genuine Remotion presentations are mapped
 * here; everything else fails explicitly rather than degrading to fade().
 */
export function getTransitionForKind(
  kind: string,
  durationFrames: number,
  params: Record<string, number> = {}
): AnyTransitionWithTiming {
  const timing = linearTiming({ durationInFrames: Math.max(1, durationFrames) });

  switch (kind) {
    case "cross-dissolve":
    case "fade":
      return { timing, presentation: fade() };

    case "dip-to-black":
      // Approximation via fade() previously; now explicit — render via WebGL.
      fail(kind, "Remotion presentation path cannot fade through black");

    case "dip-to-white":
      // Fade to white uses the same fade presentation (white bg behind)
      fail(kind, "Remotion presentation path cannot fade through white");

    case "wipe":
    case "random-wipe":
      return { timing, presentation: wipe({ direction: "from-left" }) };

    case "slide":
    case "push":
    case "band-slide":
    case "whip":
      return { timing, presentation: slide({ direction: "from-left" }) };

    case "clockWipe":
    case "clock-wipe":
      return { timing, presentation: clockWipe({ width: 1920, height: 1080 }) };

    case "iris-round":
    case "circle":
      return { timing, presentation: circle({ width: 1920, height: 1080 }) };

    case "iris-box":
      return { timing, presentation: rectangle({ width: 1920, height: 1080 }) };

    case "iris-diamond":
    case "iris-cross":
    case "inset":
    case "pinwheel":
    case "radial-wipe":
    case "wedge-wipe":
    case "spiral-boxes":
    case "checkerboard":
    case "random-blocks":
    case "center-split":
    case "cross-zoom":
    case "page-peel":
    case "page-turn":
    case "additive-dissolve":
    case "non-additive-dissolve":
    case "film-dissolve":
      // Previously fell back to fade() (silent approximation). Now fails
      // explicitly so the WebGL family renderer is used instead.
      fail(
        kind,
        "no native Remotion presentation; use the WebGL family renderer",
      );

    default:
      fail(kind, "unknown kind; not mapped to any Remotion presentation");
  }
}
