import React from 'react';
import {
  AbsoluteFill,
  interpolate,
  useCurrentFrame,
  useVideoConfig,
} from 'remotion';
import type { ProgressBarProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

/**
 * A reusable animated progress bar preset.
 *
 * The fill interpolates from `startValue` to `endValue` across the first
 * 80% of the composition, then holds at `endValue` for the remaining
 * 20% so viewers can register the final state. A subtle shimmer sweeps
 * across the bar while it is in motion.
 *
 * The bar is sized relative to the variant's smaller dimension so it
 * looks well-proportioned in 1:1, 9:16, and 16:9 canvases.
 */
const ProgressBarInner: React.FC<ProgressBarProps & { variant?: Variant }> = (props) => {
  const variant: Variant = props.variant ?? 'landscape';
  const frame = useCurrentFrame();
  const { durationInFrames, width, height } = useVideoConfig();

  const rampEndFrame = Math.max(1, Math.round(durationInFrames * 0.8));
  const progress = interpolate(
    frame,
    [0, rampEndFrame],
    [props.startValue, props.endValue],
    { extrapolateRight: 'clamp' }
  );

  // The whole composition fades in across the first ~20 frames, then
  // fades out at the tail so the loop reads cleanly when re-embedded.
  const opacity = interpolate(
    frame,
    [0, 20, Math.max(21, durationInFrames - 20), durationInFrames],
    [0, 1, 1, 0],
    { extrapolateRight: 'clamp' }
  );

  // Auto-size the bar to ~60% of the smaller canvas dimension, with
  // sensible per-variant tweaks. This keeps it readable in every ratio.
  const baseSize = Math.min(width, height);
  const barWidth = Math.min(
    props.barWidth,
    Math.round(
      variant === 'vertical'
        ? baseSize * 0.78
        : variant === 'square'
          ? baseSize * 0.7
          : baseSize * 1.0
    )
  );
  const barHeight = Math.max(
    8,
    Math.min(props.barHeight, Math.round(barWidth * 0.06))
  );
  const fontSize = Math.max(16, Math.round(barHeight * 1.1));

  // Shimmer is a gradient that translates across the bar on a loop.
  const shimmerX = interpolate(
    frame,
    [0, 60],
    [-barWidth, barWidth],
    { extrapolateRight: 'wrap' }
  );
  const fillWidth = (progress / 100) * barWidth;

  const fontFamily = props.fontFamily || 'system-ui, sans-serif';

  return (
    <AbsoluteFill
      style={{
        backgroundColor: props.backgroundColor,
        justifyContent: 'center',
        alignItems: 'center',
        opacity,
      }}
    >
      <div style={{ width: barWidth }}>
        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            marginBottom: Math.round(barHeight * 0.7),
          }}
        >
          <span
            style={{
              color: props.textColor,
              fontSize,
              fontFamily,
            }}
          >
            {props.title}
          </span>
          {props.showPercent ? (
            <span
              style={{
                color: props.valueColor,
                fontSize,
                fontWeight: 'bold',
                fontFamily,
              }}
            >
              {Math.round(progress)}%
            </span>
          ) : null}
        </div>
        <div
          style={{
            width: '100%',
            height: barHeight,
            backgroundColor: props.trackColor,
            borderRadius: barHeight / 2,
            overflow: 'hidden',
            position: 'relative',
          }}
        >
          <div
            style={{
              width: fillWidth,
              height: '100%',
              background: `linear-gradient(90deg, ${props.barColorStart}, ${props.barColorEnd})`,
              borderRadius: barHeight / 2,
            }}
          >
            {props.showShimmer ? (
              <div
                style={{
                  position: 'absolute',
                  top: 0,
                  left: 0,
                  width: barWidth,
                  height: '100%',
                  transform: `translateX(${shimmerX}px)`,
                  background:
                    'linear-gradient(90deg, transparent 0%, rgba(255,255,255,0.25) 50%, transparent 100%)',
                  pointerEvents: 'none',
                }}
              />
            ) : null}
          </div>
        </div>
      </div>
    </AbsoluteFill>
  );
};

export const ProgressBarSquare: React.FC<ProgressBarProps> = (p) => (
  <ProgressBarInner {...p} variant="square" />
);
export const ProgressBarVertical: React.FC<ProgressBarProps> = (p) => (
  <ProgressBarInner {...p} variant="vertical" />
);
export const ProgressBarLandscape: React.FC<ProgressBarProps> = (p) => (
  <ProgressBarInner {...p} variant="landscape" />
);
