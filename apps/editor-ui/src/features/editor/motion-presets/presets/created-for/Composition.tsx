import React from 'react';
import {
  useCurrentFrame,
  useVideoConfig,
  AbsoluteFill,
  interpolate,
  spring,
} from 'remotion';
import type { CreatedForProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

const CreatedForInner: React.FC<CreatedForProps & { variant?: Variant }> = ({
  prefix,
  words,
  colorBackground,
  colorText,
  prefixFontSize,
  wordFontSize,
  prefixWeight,
  wordWeight,
  wordGap,
  holdDuration,
  flipDuration,
  blurAmount,
  fontFamily,
  loop,
  variant = 'landscape',
}) => {
  const frame = useCurrentFrame();
  const { fps, width, height, durationInFrames } = useVideoConfig();

  // Auto-size typography so the line reads well in every aspect ratio.
  // We pin the font sizes to a per-canvas scale that respects the original
  // 80/80 ratio but shrinks gracefully on smaller canvases.
  const baseSize = Math.min(width, height);
  const typeScale = baseSize / 1080; // 1080 is the design baseline
  const PREFIX_FONT_SIZE = Math.max(28, Math.round(prefixFontSize * typeScale));
  const WORD_FONT_SIZE = Math.max(28, Math.round(wordFontSize * typeScale));
  const WORD_GAP = Math.max(8, Math.round(wordGap * typeScale));

  const safeSide = Math.round(baseSize * 0.08);

  // Gentle entrance: container fades + lifts into place.
  const entranceProgress = spring({
    fps,
    frame,
    config: { damping: 20, stiffness: 140, mass: 0.9 },
    durationInFrames: 22,
  });
  const containerOpacity = interpolate(entranceProgress, [0, 1], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const containerY = interpolate(entranceProgress, [0, 1], [16, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  // Per-word timing: hold then crossfade-blur to the next.
  const perStep = holdDuration + flipDuration;
  const safeWords = words.length > 0 ? words : [''];
  const totalSteps = safeWords.length;

  // Use modulo only when looping; otherwise stop the cycle on the last word.
  const cycleFrame = loop
    ? frame
    : Math.min(frame, (totalSteps - 1) * perStep + holdDuration);
  const currentStep =
    Math.floor(cycleFrame / perStep) % totalSteps;
  const nextStep = (currentStep + 1) % totalSteps;
  const phase = cycleFrame % perStep;
  const isFlipping = phase >= holdDuration;
  const flipProgress = isFlipping
    ? (phase - holdDuration) / flipDuration
    : 0;

  const outOpacity = interpolate(flipProgress, [0, 1], [1, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const inOpacity = interpolate(flipProgress, [0, 1], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const outBlur = interpolate(flipProgress, [0, 1], [0, blurAmount], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const inBlur = interpolate(flipProgress, [0, 1], [blurAmount, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  // Width-keeper: keeps the layout from twitching as words of different
  // lengths swap in and out.
  const longestWord = safeWords.reduce(
    (a, b) => (a.length >= b.length ? a : b),
    safeWords[0],
  );

  return (
    <AbsoluteFill
      style={{
        backgroundColor: colorBackground,
        fontFamily,
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        padding: `0 ${safeSide}px`,
      }}
    >
      <div
        style={{
          display: 'flex',
          alignItems: 'baseline',
          justifyContent: 'center',
          flexWrap: 'wrap',
          columnGap: WORD_GAP,
          rowGap: Math.round(WORD_GAP * 0.4),
          color: colorText,
          textAlign: 'center',
          opacity: containerOpacity,
          transform: `translateY(${containerY}px)`,
          maxWidth: width - safeSide * 2,
        }}
      >
        <div
          style={{
            fontSize: PREFIX_FONT_SIZE,
            fontWeight: prefixWeight,
            lineHeight: 1.05,
          }}
        >
          {prefix}
        </div>
        <div
          style={{
            position: 'relative',
            fontSize: WORD_FONT_SIZE,
            fontWeight: wordWeight,
            lineHeight: 1.05,
          }}
        >
          {/* Invisible width keeper */}
          <div style={{ visibility: 'hidden' }}>{longestWord}</div>
          {/* Current word (steady) */}
          {!isFlipping && (
            <div style={{ position: 'absolute', left: 0, top: 0 }}>
              {safeWords[currentStep]}
            </div>
          )}
          {/* Crossfade + blur during flip */}
          {isFlipping && (
            <>
              <div
                style={{
                  position: 'absolute',
                  left: 0,
                  top: 0,
                  opacity: outOpacity,
                  filter: `blur(${outBlur}px)`,
                }}
              >
                {safeWords[currentStep]}
              </div>
              <div
                style={{
                  position: 'absolute',
                  left: 0,
                  top: 0,
                  opacity: inOpacity,
                  filter: `blur(${inBlur}px)`,
                }}
              >
                {safeWords[nextStep]}
              </div>
            </>
          )}
        </div>
      </div>
      {void durationInFrames}
    </AbsoluteFill>
  );
};

export const CreatedForSquare: React.FC<CreatedForProps> = (p) => (
  <CreatedForInner {...p} variant="square" />
);
export const CreatedForVertical: React.FC<CreatedForProps> = (p) => (
  <CreatedForInner {...p} variant="vertical" />
);
export const CreatedForLandscape: React.FC<CreatedForProps> = (p) => (
  <CreatedForInner {...p} variant="landscape" />
);
