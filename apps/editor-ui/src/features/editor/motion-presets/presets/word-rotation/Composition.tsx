import React from 'react';
import {
  useCurrentFrame,
  useVideoConfig,
  AbsoluteFill,
  interpolate,
} from 'remotion';
import type { WordRotationProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

const WordRotationInner: React.FC<
  WordRotationProps & { variant?: Variant }
> = ({
  words,
  colorBackground,
  colorText,
  fontWeight,
  wordDurationFrames,
  fadeInDurationFrames,
  fadeOutStartFrame,
  startScale,
  endScale,
  blurAmount,
  variant = 'landscape',
}) => {
  const frame = useCurrentFrame();
  const { width, height } = useVideoConfig();

  // Auto-size the text so it reads well in every aspect ratio. We clamp the
  // upper bound so a single long word never blows past the canvas.
  const baseSize = Math.min(width, height);
  const FONT_SIZE = Math.max(
    48,
    Math.min(
      Math.round(
        variant === 'vertical'
          ? baseSize * 0.11
          : variant === 'square'
            ? baseSize * 0.12
            : Math.max(56, Math.round(width * 0.075))
      ),
      Math.round(baseSize * 0.18)
    )
  );

  const safeWords = words.length > 0 ? words : [' '];
  const wordCount = safeWords.length;

  const currentWordIndex = Math.floor(frame / wordDurationFrames) % wordCount;
  const frameInWord = frame % wordDurationFrames;

  // Clamp the fade-in/fade-out window to the current word duration so the
  // curves never run past the end of a word.
  const fadeIn = Math.min(fadeInDurationFrames, Math.max(0, wordDurationFrames - 1));
  const fadeOut = Math.min(
    Math.max(fadeOutStartFrame, fadeIn + 1),
    Math.max(fadeIn + 1, wordDurationFrames - 1)
  );

  const opacity = interpolate(
    frameInWord,
    [0, fadeIn, fadeOut, wordDurationFrames],
    [0, 1, 1, 0],
    { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' }
  );

  const scale = interpolate(
    frameInWord,
    [0, fadeIn, fadeOut, wordDurationFrames],
    [startScale, 1, 1, endScale],
    { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' }
  );

  const blur = interpolate(
    frameInWord,
    [0, fadeIn, fadeOut, wordDurationFrames],
    [blurAmount, 0, 0, blurAmount],
    { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' }
  );

  const sidePadding = Math.round(baseSize * 0.06);

  return (
    <AbsoluteFill
      style={{
        backgroundColor: colorBackground,
        fontFamily: 'Inter, system-ui, sans-serif',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        padding: `0 ${sidePadding}px`,
      }}
    >
      <h1
        style={{
          margin: 0,
          textAlign: 'center',
          color: colorText,
          fontSize: FONT_SIZE,
          fontWeight: fontWeight,
          lineHeight: 1.1,
          opacity,
          transform: `scale(${scale})`,
          filter: `blur(${blur}px)`,
        }}
      >
        {safeWords[currentWordIndex]}
      </h1>
    </AbsoluteFill>
  );
};

export const WordRotationSquare: React.FC<WordRotationProps> = (p) => (
  <WordRotationInner {...p} variant="square" />
);
export const WordRotationVertical: React.FC<WordRotationProps> = (p) => (
  <WordRotationInner {...p} variant="vertical" />
);
export const WordRotationLandscape: React.FC<WordRotationProps> = (p) => (
  <WordRotationInner {...p} variant="landscape" />
);
