// Part 1 of the split module (mechanical; logic unchanged).


// ─── Pure interpolation (Remotion-equivalent, dependency-free) ─────────────

export function clampInterpolate(
  input: number,
  inputRange: readonly [number, number],
  outputRange: readonly [number, number],
  easing?: (t: number) => number
): number {
  const [i0, i1] = inputRange;
  const [o0, o1] = outputRange;
  const span = i1 - i0;
  let t = span === 0 ? 0 : (input - i0) / span;
  if (input <= i0) t = 0;
  else if (input >= i1) t = 1;
  if (easing) t = easing(t);
  return o0 + (o1 - o0) * t;
}

export interface WordAnimationState {
  opacity: number;
  scale: number;
  translateX: number;
  translateY: number;
  filter?: string;
}

export const SETTLED_STATE: Readonly<WordAnimationState> = Object.freeze({
  opacity: 1,
  scale: 1,
  translateX: 0,
  translateY: 0,
});

// ─── Helpers (ported verbatim from caption-word-animations.ts) ─────────────

export const createInterpolationHelpers = (
  currentFrame: number,
  startAtFrame: number,
  endAtFrame: number
) => {
  const safe =
    Number.isFinite(startAtFrame) &&
    Number.isFinite(endAtFrame) &&
    endAtFrame > startAtFrame;

  const interpolateScale = (from: number, to: number) => {
    if (!safe) return to;
    return clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to]);
  };

  const interpolateOpacity = (from: number, to: number) => {
    if (!safe) return to;
    return clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to]);
  };

  const interpolatePulse = () => {
    if (!safe) return 1;
    const midFrame = (startAtFrame + endAtFrame) / 2;
    if (currentFrame <= midFrame) {
      return clampInterpolate(currentFrame, [startAtFrame, midFrame], [1, 1.2]);
    }
    return clampInterpolate(currentFrame, [midFrame, endAtFrame], [1.2, 1]);
  };

  const handleMidFrameAnimation = (
    scaleFrom: number,
    scaleTo: number,
    opacityFrom?: number,
    opacityTo?: number
  ): Partial<WordAnimationState> => {
    if (!safe) return { scale: scaleTo, opacity: opacityTo };
    const midFrame = startAtFrame + (endAtFrame - startAtFrame) / 2;
    const result: Partial<WordAnimationState> = {};
    if (currentFrame <= midFrame) {
      result.scale = clampInterpolate(
        currentFrame,
        [startAtFrame, midFrame],
        [scaleFrom, scaleTo]
      );
      if (opacityFrom !== undefined && opacityTo !== undefined) {
        result.opacity = clampInterpolate(
          currentFrame,
          [startAtFrame, midFrame],
          [opacityFrom, opacityTo]
        );
      }
    } else {
      result.scale = clampInterpolate(
        currentFrame,
        [midFrame, endAtFrame],
        [scaleTo, scaleFrom]
      );
    }
    return result;
  };

  return {
    interpolateScale,
    interpolateOpacity,
    interpolatePulse,
    handleMidFrameAnimation,
  };
};

export const createAnimationFunctions = (
  currentFrame: number,
  startAtFrame: number,
  endAtFrame: number
) => {
  const {
    interpolateScale,
    interpolateOpacity,
    interpolatePulse,
    handleMidFrameAnimation,
  } = createInterpolationHelpers(currentFrame, startAtFrame, endAtFrame);

  const fadeIn = (from = 0, to = 1) => ({
    opacity: interpolateOpacity(from, to),
  });

  const scaleAnim = (from: number, to = 1, easing?: (t: number) => number) => ({
    scale: !Number.isFinite(startAtFrame) ||
      !Number.isFinite(endAtFrame) ||
      !(endAtFrame > startAtFrame)
      ? to
      : clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to], easing),
  });

  const translateXAnim = (from: number, to = 0) => ({
    translateX: interpolateScale(from, to),
  });

  const translateYAnim = (from: number, to: number, easing?: (t: number) => number) => ({
    translateY: !Number.isFinite(startAtFrame) ||
      !Number.isFinite(endAtFrame) ||
      !(endAtFrame > startAtFrame)
      ? to
      : clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to], easing || ((t) => t)),
  });

  const midFrameAnim = (
    scaleFrom: number,
    scaleTo: number,
    opacityFrom?: number,
    opacityTo?: number
  ) => handleMidFrameAnimation(scaleFrom, scaleTo, opacityFrom, opacityTo);

  const pulseAnim = () => ({
    scale: interpolatePulse(),
  });

  return {
    fadeIn,
    scaleAnim,
    translateXAnim,
    translateYAnim,
    midFrameAnim,
    pulseAnim,
    interpolateOpacity,
  };
};

// ─── Animation configuration (moved verbatim; single source of truth) ──────

export const ANIMATION_CONFIGS: Record<
  string,
  (helpers: ReturnType<typeof createAnimationFunctions>) => Partial<WordAnimationState>
> = {
  captionAnimation5: ({ fadeIn }) => fadeIn(0.7),
  captionAnimation7: ({ scaleAnim }) => scaleAnim(0),
  captionAnimation13: ({ scaleAnim }) => scaleAnim(0),
  captionAnimation14: ({ scaleAnim }) => scaleAnim(0.8),
  captionAnimation22: ({ scaleAnim }) => scaleAnim(0.8),
  captionAnimation23: ({ scaleAnim, translateXAnim, translateYAnim }) => ({
    scale: scaleAnim(1.2, 1).scale,
    translateX: translateXAnim(0, 10).translateX,
    translateY: translateYAnim(0, 10, (t) => t * t).translateY,
  }),
  captionAnimation11: () => ({ opacity: 0 }),
  captionAnimation18: ({ fadeIn }) => fadeIn(0.5),
  captionAnimation27: ({ scaleAnim }) => scaleAnim(1.4, 1),

  // Fade-in animations
  letteeTracy: ({ fadeIn }) => fadeIn(),
  captionAnimation15: ({ fadeIn }) => fadeIn(),
  captionAnimation20: ({ fadeIn }) => fadeIn(),
  captionAnimation30: ({ fadeIn }) => fadeIn(),
  captionAnimation33: ({ fadeIn }) => fadeIn(),
  captionAnimation62: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword8: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword10: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword17: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword37: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword41: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword44: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword76: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword79: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword82: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword86: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword93: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword94: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword97: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword99: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword106: ({ fadeIn }) => fadeIn(),

  // Combined animations
  captionAnimationKeyword77: ({ fadeIn, translateXAnim }) => ({
    ...fadeIn(),
    ...translateXAnim(30, 0),
  }),
  captionAnimationKeyword85: ({ fadeIn, translateXAnim }) => ({
    ...fadeIn(),
    ...translateXAnim(30, 0),
  }),
  captionAnimationKeyword24: ({ midFrameAnim }) => midFrameAnim(1, 1.2),
  captionAnimationKeyword30: ({ midFrameAnim }) => midFrameAnim(1, 1.2),
  captionAnimationKeyword34: ({ fadeIn, midFrameAnim }) => ({
    ...fadeIn(),
    ...midFrameAnim(1, 1.2),
  }),
  captionAnimationKeyword38: ({ midFrameAnim }) => midFrameAnim(1, 1.2, 0, 1),
  captionAnimationKeyword95: ({ midFrameAnim }) => midFrameAnim(1, 1.2, 0, 1),
  captionAnimationKeyword89: ({ midFrameAnim }) => midFrameAnim(0, 1.2, 0, 1),
};

export const ANIMATION_FUNCTIONS: Record<
  string,
  (helpers: ReturnType<typeof createAnimationFunctions>) => Partial<WordAnimationState>
> = {
  none: () => ({}),
  "fade-in-full": ({ fadeIn }) => fadeIn(),
  "fade-in-partial-05": ({ fadeIn }) => fadeIn(0.5),
  "fade-in-partial-07": ({ fadeIn }) => fadeIn(0.7),
  "scale-up-0": ({ scaleAnim }) => scaleAnim(0),
  "scale-up-08": ({ scaleAnim }) => scaleAnim(0.8),
  "scale-down-12": ({ scaleAnim }) => scaleAnim(1.2),
  "scale-down-14": ({ scaleAnim }) => scaleAnim(1.4),
  "translate-x": ({ translateXAnim }) => translateXAnim(30, 0),
  "translate-y": ({ translateYAnim }) => translateYAnim(0, 10, (t) => t * t),
  jump: ({ scaleAnim, translateXAnim }) => ({
    ...scaleAnim(0.8),
    ...translateXAnim(30, 0),
  }),
  pulse: ({ pulseAnim }) => pulseAnim(),

  // Power Word Detection animation types (frame-based equivalents)
  fadeIn: ({ fadeIn }) => fadeIn(0, 1),

  slideUp: ({ fadeIn, translateYAnim }) => ({
    ...fadeIn(0, 1),
    ...translateYAnim(30, 0),
  }),

  scalePop: ({ fadeIn, scaleAnim }) => ({
    ...fadeIn(0, 1),
    ...scaleAnim(0.6, 1, (t: number) => {
      const c1 = 1.70158;
      const c3 = c1 + 1;
      return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
    }),
  }),

  slideUpImpact: ({ fadeIn, translateYAnim, scaleAnim }) => ({
    ...fadeIn(0, 1),
    ...translateYAnim(30, 0, (t: number) => {
      const c1 = 1.70158;
      const c3 = c1 + 1;
      return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
    }),
    ...scaleAnim(0.85, 1, (t: number) => {
      const c1 = 1.70158;
      const c3 = c1 + 1;
      return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
    }),
  }),

  bounce: ({ fadeIn, translateYAnim }) => ({
    ...fadeIn(0, 1),
    ...translateYAnim(-40, 0, (t: number) => {
      const c4 = (2 * Math.PI) / 3;
      return t === 0 ? 0 : t === 1 ? 1 : Math.pow(2, -10 * t) * Math.sin((t * 10 - 0.75) * c4) + 1;
    }),
  }),

  pulseGlow: ({ fadeIn, pulseAnim }) => ({
    ...fadeIn(0, 1),
    ...pulseAnim(),
  }),

  wordReveal: ({ interpolateOpacity }) => ({
    opacity: interpolateOpacity(0, 1),
    filter: `blur(${interpolateOpacity(8, 0)}px)`,
  }),

  karaoke: ({ fadeIn, scaleAnim }) => ({
    ...fadeIn(0.3, 1),
    ...scaleAnim(0.9, 1),
  }),

  typeIn: ({ fadeIn }) => fadeIn(0, 1),

  staggeredLineReveal: ({ fadeIn, translateXAnim }) => ({
    ...fadeIn(0, 1),
    ...translateXAnim(-20, 0),
  }),
};
