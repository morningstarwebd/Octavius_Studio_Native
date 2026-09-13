import React from 'react';
import {
  useCurrentFrame,
  useVideoConfig,
  AbsoluteFill,
  interpolate,
  Easing,
} from 'remotion';
import type { CounterStatsProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

const formatNumber = (value: number, decimals: number): string => {
  if (decimals > 0) {
    return value.toFixed(decimals);
  }
  return Math.round(value).toLocaleString('en-US');
};

const CounterStatsInner: React.FC<
  CounterStatsProps & { variant?: Variant }
> = ({
  backgroundColor,
  accentColor,
  labelColor,
  fontFamily,
  countDurationSeconds,
  staggerSeconds,
  holdSeconds,
  exitSeconds,
  entrySeconds,
  fontWeight,
  labelWeight,
  metrics,
  variant = 'landscape',
}) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();

  const safeMetrics =
    metrics.length > 0
      ? metrics
      : [{ label: '', target: 0, prefix: '', suffix: '', decimals: 0 }];

  // --- Typography scaling based on canvas size ---
  const baseSize = Math.min(width, height);
  const typeScale = baseSize / 1080; // 1080 baseline

  // Layout: side-by-side for square/landscape, stacked for vertical
  const isVertical = variant === 'vertical';
  // Number font sized so the widest value (,000 = 7 glyphs) plus two
  // siblings fit comfortably inside the canvas with the side padding.
  const numberFontSize = Math.max(
    24,
    Math.round((isVertical ? 120 : 88) * typeScale),
  );
  const labelFontSize = Math.max(
    12,
    Math.round((isVertical ? 26 : 20) * typeScale),
  );
  const gap = Math.max(12, Math.round(36 * typeScale));
  const columnGap = Math.max(20, Math.round(60 * typeScale));
  const rowGap = Math.max(20, Math.round(40 * typeScale));
  const underlineWidth = Math.max(36, Math.round(96 * typeScale));
  const underlineHeight = Math.max(2, Math.round(4 * typeScale));

  // --- Timing constants in frames ---
  const entryFrames = Math.max(1, Math.round(entrySeconds * fps));
  const countFrames = Math.max(1, Math.round(countDurationSeconds * fps));
  const staggerFrames = Math.max(0, Math.round(staggerSeconds * fps));
  const holdFrames = Math.max(0, Math.round(holdSeconds * fps));
  const exitFrames = Math.max(0, Math.round(exitSeconds * fps));

  // Total length so the last metric has time to count, hold, and exit
  const totalFrames =
    entryFrames +
    staggerFrames * (safeMetrics.length - 1) +
    countFrames +
    holdFrames +
    exitFrames;

  // --- Container entry / exit fade (no flicker) ---
  const containerOpacity = interpolate(
    frame,
    [0, entryFrames, totalFrames - exitFrames, totalFrames],
    [0, 1, 1, 0],
    {
      extrapolateLeft: 'clamp',
      extrapolateRight: 'clamp',
      easing: Easing.bezier(0.22, 1, 0.36, 1),
    },
  );
  const containerY = interpolate(
    frame,
    [0, entryFrames],
    [16, 0],
    {
      extrapolateLeft: 'clamp',
      extrapolateRight: 'clamp',
      easing: Easing.bezier(0.22, 1, 0.36, 1),
    },
  );

  return (
    <AbsoluteFill
      style={{
        backgroundColor,
        fontFamily,
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        opacity: containerOpacity,
        transform: `translateY(${containerY}px)`,
        padding: `${Math.round(baseSize * 0.08)}px`,
      }}
    >
      <div
        style={{
          display: 'flex',
          flexDirection: isVertical ? 'column' : 'row',
          alignItems: 'center',
          justifyContent: 'center',
          gap: isVertical ? `${rowGap}px` : `${columnGap}px`,
          color: accentColor,
        }}
      >
        {safeMetrics.map((metric, index) => {
          const metricStart =
            entryFrames + index * staggerFrames;
          const metricEnd = metricStart + countFrames;

          // 0..1 progress for THIS metric, clamped so values don't run past
          // their start (would cause overlap with the stagger).
          const t = interpolate(
            frame,
            [metricStart, metricEnd],
            [0, 1],
            {
              extrapolateLeft: 'clamp',
              extrapolateRight: 'clamp',
              easing: Easing.bezier(0.16, 1, 0.3, 1),
            },
          );

          // Per-metric entry fade: each one fades in just before counting.
          // This guarantees zero overlap between metrics and no flicker on
          // the very first frame.
          const metricOpacity = interpolate(
            frame,
            [
              metricStart - Math.min(entryFrames, 6),
              metricStart,
              totalFrames - exitFrames,
              totalFrames,
            ],
            [0, 1, 1, 0],
            {
              extrapolateLeft: 'clamp',
              extrapolateRight: 'clamp',
            },
          );

          const metricY = interpolate(
            frame,
            [metricStart - Math.min(entryFrames, 6), metricStart],
            [12, 0],
            {
              extrapolateLeft: 'clamp',
              extrapolateRight: 'clamp',
              easing: Easing.bezier(0.22, 1, 0.36, 1),
            },
          );

          const display = formatNumber(
            metric.target * t,
            metric.decimals,
          );

          return (
            <div
              key={`${metric.label}-${index}`}
              style={{
                display: 'flex',
                flexDirection: 'column',
                alignItems: 'center',
                justifyContent: 'center',
                gap: `${gap}px`,
                opacity: metricOpacity,
                transform: `translateY(${metricY}px)`,
                minWidth: isVertical ? 'auto' : Math.round(180 * typeScale),
              }}
            >
              <div
                style={{
                  fontSize: labelFontSize,
                  fontWeight: labelWeight,
                  color: labelColor,
                  letterSpacing: Math.max(1, Math.round(4 * typeScale)),
                  textTransform: 'uppercase',
                  lineHeight: 1,
                }}
              >
                {metric.label}
              </div>
              <div
                style={{
                  display: 'flex',
                  alignItems: 'baseline',
                  justifyContent: 'center',
                  lineHeight: 1,
                  fontSize: numberFontSize,
                  fontWeight,
                  color: accentColor,
                  fontVariantNumeric: 'tabular-nums',
                  whiteSpace: 'nowrap',
                }}
              >
                {metric.prefix}
                <span>{display}</span>
                {metric.suffix}
              </div>
              <div
                style={{
                  width: underlineWidth,
                  height: underlineHeight,
                  backgroundColor: accentColor,
                  borderRadius: underlineHeight,
                  opacity: 0.85,
                }}
              />
            </div>
          );
        })}
      </div>
      {void totalFrames}
    </AbsoluteFill>
  );
};

export const CounterStatsSquare: React.FC<CounterStatsProps> = (p) => (
  <CounterStatsInner {...p} variant="square" />
);
export const CounterStatsVertical: React.FC<CounterStatsProps> = (p) => (
  <CounterStatsInner {...p} variant="vertical" />
);
export const CounterStatsLandscape: React.FC<CounterStatsProps> = (p) => (
  <CounterStatsInner {...p} variant="landscape" />
);

