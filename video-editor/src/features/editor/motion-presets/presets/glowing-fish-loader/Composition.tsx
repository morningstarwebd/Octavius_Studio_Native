import React from 'react';
import {
  AbsoluteFill,
  useCurrentFrame,
  useVideoConfig,
  interpolate,
  spring,
} from 'remotion';
import { Lottie } from '@remotion/lottie';
import type { GlowingFishLoaderProps } from './schema';
import animationDataJson from './glowing-fish-loader.json';

type Variant = 'square' | 'vertical' | 'landscape';

// The source Lottie was authored on a 700x700 canvas at 60 fps with content
// from frame 0 to ~430. We center it on the canvas and scale it to a
// comfortable portion of the shorter side so it reads well in every aspect
// ratio.
const LOTTIE_LOOP_LENGTH_FRAMES = 430;

const GlowingFishLoaderInner: React.FC<
  GlowingFishLoaderProps & { variant?: Variant }
> = ({
  backgroundColor,
  loaderColor,
  titleText,
  subtitleText,
  titleColor,
  subtitleColor,
  showCredits,
  fontFamily,
  titleFontSize,
  subtitleFontSize,
  entryDurationSeconds,
  holdDurationSeconds,
  exitDurationSeconds,
  showDebugDots,
  variant = 'landscape',
}) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();

  // The animation runs in three phases: entry, hold (the Lottie loop), and
  // exit. We compute a normalized progress 0..1 for each phase so the
  // spring + interpolation logic stays clean.
  const entryFrames = Math.max(1, Math.round(entryDurationSeconds * fps));
  const holdFrames = Math.max(1, Math.round(holdDurationSeconds * fps));
  const exitFrames = Math.max(1, Math.round(exitDurationSeconds * fps));
  const totalFrames = entryFrames + holdFrames + exitFrames;

  const entryProgress = spring({
    fps,
    frame,
    config: { damping: 15, stiffness: 100, mass: 0.8 },
    durationInFrames: entryFrames,
  });

  const exitStart = entryFrames + holdFrames;
  const exitProgress = spring({
    fps,
    frame: Math.max(0, frame - exitStart),
    config: { damping: 18, stiffness: 90, mass: 0.9 },
    durationInFrames: exitFrames,
  });

  const baseScale = interpolate(entryProgress, [0, 1], [0.5, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const exitScale = interpolate(exitProgress, [0, 1], [1, 0.85], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const scale = baseScale * exitScale;

  const baseOpacity = interpolate(entryProgress, [0, 1], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const exitOpacity = interpolate(exitProgress, [0, 1], [1, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const opacity = Math.min(baseOpacity, exitOpacity);

  // Slight floating motion in the hold phase to make the loop feel alive.
  const holdFrame = Math.min(Math.max(0, frame - entryFrames), holdFrames);
  const floatY = Math.sin((holdFrame / holdFrames) * Math.PI * 2) * 6;
  const floatRotate = Math.sin((holdFrame / holdFrames) * Math.PI * 2) * 1.2;

  // Scale the Lottie to fit comfortably inside the shorter side of the
  // canvas, leaving room above and below for the title block.
  const shortSide = Math.min(width, height);
  const lottieBox = Math.round(shortSide * 0.62);
  const titleBlockHeight = showCredits
    ? Math.round(shortSide * 0.16)
    : Math.round(shortSide * 0.08);

  // Position the loader above the title block, centered.
  const totalContentHeight = lottieBox + titleBlockHeight;
  const topOffset = Math.max(0, Math.round((height - totalContentHeight) / 2));

  // Drive the Lottie animation by remapping the hold phase onto the Lottie's
  // own frame range so we get a smooth, looping motion that respects the
  // overall composition duration.
  const lottieFrame = Math.floor(holdFrame % LOTTIE_LOOP_LENGTH_FRAMES);

  // Final wrap opacity so a frame outside the entry/exit windows still
  // renders. This is the visible flag for the whole composition.
  const visible = frame < totalFrames ? 1 : 0;

  const titleSize = Math.max(20, Math.round(titleFontSize * (shortSide / 1080)));
  const subtitleSize = Math.max(
    14,
    Math.round(subtitleFontSize * (shortSide / 1080)),
  );

  return (
    <AbsoluteFill
      style={{
        backgroundColor,
        fontFamily,
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        opacity: visible,
      }}
    >
      <div
        style={{
          position: 'relative',
          width: width,
          height: height,
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          justifyContent: 'flex-start',
          paddingTop: topOffset,
          gap: Math.round(shortSide * 0.04),
        }}
      >
        {/* Loader */}
        <div
          style={{
            width: lottieBox,
            height: lottieBox,
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            transform: 'scale(' + scale + ') translateY(' + floatY + 'px) rotate(' + floatRotate + 'deg)',
            opacity,
            filter: 'drop-shadow(0 0 ' + Math.round(lottieBox * 0.06) + 'px ' + loaderColor + '55)',
          }}
        >
          <Lottie
            animationData={animationDataJson}
            playbackRate={1}
            style={{ width: '100%', height: '100%' }}
          />
        </div>

        {/* Credits */}
        {showCredits && (
          <div
            style={{
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              justifyContent: 'center',
              textAlign: 'center',
              color: titleColor,
              opacity,
              transform: 'scale(' + scale + ')',
              paddingInline: Math.round(shortSide * 0.06),
            }}
          >
            <div
              style={{
                fontSize: titleSize,
                fontWeight: 700,
                lineHeight: 1.15,
                letterSpacing: 0.2,
              }}
            >
              {titleText}
            </div>
            <div
              style={{
                fontSize: subtitleSize,
                color: subtitleColor,
                marginTop: Math.max(4, Math.round(shortSide * 0.008)),
                lineHeight: 1.2,
              }}
            >
              {subtitleText}
            </div>
          </div>
        )}

        {/* Optional alignment dots in each corner. */}
        {showDebugDots && (
          <>
            <CornerDot x={20} y={20} />
            <CornerDot x={width - 36} y={20} />
            <CornerDot x={20} y={height - 36} />
            <CornerDot x={width - 36} y={height - 36} />
          </>
        )}
      </div>
    </AbsoluteFill>
  );
};

const CornerDot: React.FC<{ x: number; y: number }> = ({ x, y }) => (
  <div
    style={{
      position: 'absolute',
      left: x,
      top: y,
      width: 16,
      height: 16,
      borderRadius: 8,
      backgroundColor: '#ff00aa',
    }}
  />
);

export const GlowingFishLoaderSquare: React.FC<GlowingFishLoaderProps> = (p) => (
  <GlowingFishLoaderInner {...p} variant='square' />
);
export const GlowingFishLoaderVertical: React.FC<GlowingFishLoaderProps> = (p) => (
  <GlowingFishLoaderInner {...p} variant='vertical' />
);
export const GlowingFishLoaderLandscape: React.FC<GlowingFishLoaderProps> = (p) => (
  <GlowingFishLoaderInner {...p} variant='landscape' />
);
