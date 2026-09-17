import React from 'react';
import {
  useCurrentFrame,
  useVideoConfig,
  AbsoluteFill,
  interpolate,
  spring,
} from 'remotion';
import type { TypewriterHighlightProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

const TypewriterHighlightInner: React.FC<
  TypewriterHighlightProps & { variant?: Variant }
> = ({
  fullText,
  highlightWord,
  caretSymbol,
  colorBackground,
  colorText,
  colorHighlight,
  charFrames,
  cursorBlinkFrames,
  highlightDelayFrames,
  fontWeight,
  variant = 'landscape',
}) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();

  // Auto-size the type so it reads well in every aspect ratio. The base
  // size scales with the smaller canvas dimension, with a per-variant
  // tweak so vertical 9:16 gets a slightly larger face and landscape
  // 16:9 stays compact and centered.
  const baseSize = Math.min(width, height);
  const FONT_SIZE = Math.max(
    40,
    Math.round(
      variant === 'vertical'
        ? baseSize * 0.11
        : variant === 'square'
          ? baseSize * 0.12
          : Math.max(56, Math.round(width * 0.075))
    )
  );

  const entranceProgress = spring({
    fps,
    frame,
    config: { damping: 18, stiffness: 140, mass: 0.9 },
    durationInFrames: 22,
  });

  const containerOpacity = interpolate(entranceProgress, [0, 1], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  const typedChars = Math.min(
    fullText.length,
    Math.floor(frame / charFrames),
  );
  const typedText = fullText.slice(0, typedChars);
  const typingDone = typedChars >= fullText.length;

  const caretOpacity = interpolate(
    frame % cursorBlinkFrames,
    [0, cursorBlinkFrames / 2, cursorBlinkFrames],
    [1, 0, 1],
    { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' },
  );

  const typeEndFrame = fullText.length * charFrames;
  const highlightStart = typeEndFrame + highlightDelayFrames;

  const finalLayerOpacity = frame >= highlightStart ? 1 : 0;

  const highlightWordIndex = fullText.indexOf(highlightWord);
  const hasHighlight = highlightWordIndex >= 0;

  const preText = hasHighlight ? fullText.slice(0, highlightWordIndex) : '';
  const postText = hasHighlight
    ? fullText.slice(highlightWordIndex + highlightWord.length)
    : '';

  const highlightProgress = spring({
    fps,
    frame: frame - highlightStart,
    config: { damping: 22, stiffness: 180, mass: 0.9 },
    durationInFrames: 22,
  });

  const highlightScaleX = interpolate(highlightProgress, [0, 1], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  // Side padding so the typewriter never grazes the canvas edge in
  // narrow aspect ratios.
  const sidePadding = Math.round(baseSize * 0.06);

  return (
    <AbsoluteFill
      style={{
        backgroundColor: colorBackground,
        fontFamily: 'Inter, sans-serif',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        padding: `0 ${sidePadding}px`,
      }}
    >
      <div
        style={{
          position: 'relative',
          opacity: containerOpacity,
          textAlign: 'center',
          maxWidth: width,
        }}
      >
        {/* Typewriter layer */}
        <div
          style={{
            color: colorText,
            fontSize: FONT_SIZE,
            fontWeight: fontWeight,
            whiteSpace: 'pre',
            lineHeight: 1.1,
          }}
        >
          <span>{typedText}</span>
          {!typingDone && (
            <span style={{ opacity: caretOpacity }}>{caretSymbol}</span>
          )}
        </div>

        {/* Final highlighted layer */}
        <div
          style={{
            position: 'absolute',
            inset: 0,
            color: colorText,
            fontSize: FONT_SIZE,
            fontWeight: fontWeight,
            whiteSpace: 'pre',
            lineHeight: 1.1,
            opacity: finalLayerOpacity,
          }}
        >
          {hasHighlight ? (
            <>
              <span>{preText}</span>
              <span style={{ position: 'relative', display: 'inline-block' }}>
                <span
                  style={{
                    position: 'absolute',
                    left: '-0.12em',
                    right: '-0.12em',
                    top: '50%',
                    height: '1.05em',
                    transform: `translateY(-50%) scaleX(${highlightScaleX})`,
                    transformOrigin: 'left center',
                    backgroundColor: colorHighlight,
                    borderRadius: '0.2em',
                    zIndex: 0,
                  }}
                />
                <span style={{ position: 'relative', zIndex: 1 }}>
                  {highlightWord}
                </span>
              </span>
              <span>{postText}</span>
            </>
          ) : (
            <span>{fullText}</span>
          )}
        </div>
      </div>
    </AbsoluteFill>
  );
};

export const TypewriterHighlightSquare: React.FC<TypewriterHighlightProps> = (
  p
) => <TypewriterHighlightInner {...p} variant="square" />;
export const TypewriterHighlightVertical: React.FC<TypewriterHighlightProps> = (
  p
) => <TypewriterHighlightInner {...p} variant="vertical" />;
export const TypewriterHighlightLandscape: React.FC<TypewriterHighlightProps> = (
  p
) => <TypewriterHighlightInner {...p} variant="landscape" />;
