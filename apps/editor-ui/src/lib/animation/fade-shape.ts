/**
 * Shared fade geometry.
 *
 * One quadratic ease shape serves both SVG (fade-curve) and canvas
 * (interactive-waveform). Previously the SVG drew a curve and the canvas
 * drew a straight line for the same fade value — a visible disagreement.
 */

export interface FadeSegment {
  x0: number;
  y0: number;
  cx: number;
  cy: number;
  x1: number;
  y1: number;
}

/** Fade-in: ease-out ramp from bottom-left to top-right (0.6 control point). */
export function fadeInShape(
  x0: number,
  yBottom: number,
  x1: number,
  yTop: number,
): FadeSegment {
  return {
    x0,
    y0: yBottom,
    cx: x0 + (x1 - x0) * 0.6,
    cy: yBottom,
    x1,
    y1: yTop,
  };
}

/** Fade-out: ease-in ramp from top-left to bottom-right (0.4 control point). */
export function fadeOutShape(
  x0: number,
  yTop: number,
  x1: number,
  yBottom: number,
): FadeSegment {
  return {
    x0,
    y0: yTop,
    cx: x0 + (x1 - x0) * 0.4,
    cy: yTop,
    x1,
    y1: yBottom,
  };
}

/** SVG path for a fade segment. */
export function fadeShapePath(s: FadeSegment): string {
  return `M${s.x0},${s.y0} Q${s.cx},${s.cy} ${s.x1},${s.y1}`;
}

/** SVG filled area under a fade segment, closed along the baseline. */
export function fadeShapeFillPath(s: FadeSegment, baselineY: number): string {
  return `${fadeShapePath(s)} L${s.x1},${baselineY} L${s.x0},${baselineY} Z`;
}
