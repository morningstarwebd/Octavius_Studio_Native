import React from 'react';
import {
  AbsoluteFill,
  interpolate,
  spring,
  useCurrentFrame,
  useVideoConfig,
} from 'remotion';
import type { BenchmarkBarsProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

/**
 * Benchmark Bars preset.
 *
 * Each bar gets its own color from the data, and the chart sits inside
 * a frosted-glass card with a soft outer glow. Bars grow with a
 * staggered spring. Sizing scales with the smaller canvas dimension
 * so the layout reads well in 1:1, 9:16, and 16:9 canvases.
 */
const BenchmarkBarsInner: React.FC<
  BenchmarkBarsProps & { variant?: Variant }
> = (props) => {
  const variant: Variant = props.variant ?? 'landscape';
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();

  const data = props.data;
  const minScore = props.minScore;
  const maxScore = props.maxScore;
  const scoreRange = maxScore - minScore;

  // Size everything from the smaller canvas dimension so the layout
  // is consistent across aspect ratios.
  const baseSize = Math.min(width, height);
  const padding = Math.round(baseSize * 0.05);
  const cardRadius = Math.round(baseSize * 0.03);
  const cardBorderWidth = Math.max(1, Math.round(baseSize * 0.0015));
  const cardPadding = Math.round(baseSize * 0.05);
  const cardGap = Math.round(baseSize * 0.035);

  const titleFontSize = Math.max(22, Math.round(baseSize * 0.042));
  const subtitleFontSize = Math.max(12, Math.round(baseSize * 0.02));
  const nameFontSize = Math.max(11, Math.round(baseSize * 0.022));
  const valueFontSize = Math.max(11, Math.round(baseSize * 0.022));
  const rowGap = Math.max(8, Math.round(baseSize * 0.018));
  const barHeight = Math.max(14, Math.round(baseSize * 0.032));
  const barRadius = Math.max(4, Math.round(barHeight * 0.4));
  const trackInset = Math.round(baseSize * 0.005);

  const headerHeight =
    titleFontSize + subtitleFontSize + Math.round(baseSize * 0.015);
  const rowHeight = barHeight + nameFontSize + rowGap;

  // Total content height (header + stack of rows) drives the card size.
  const rowsHeight = data.length * rowHeight;
  const cardWidth = width - padding * 2;
  const cardHeight = Math.min(
    height - padding * 2,
    cardPadding * 2 + headerHeight + cardGap + rowsHeight
  );
  // Center the card within the canvas.
  const cardTop = Math.round((height - cardHeight) / 2);
  const cardLeft = Math.round((width - cardWidth) / 2);

  // Whole-card entrance: fades + lifts in over the first ~25 frames.
  const cardEntrance = spring({
    frame,
    fps,
    config: { damping: 22, stiffness: 110, mass: 0.9 },
  });
  const cardOpacity = interpolate(cardEntrance, [0, 1], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const cardTranslateY = interpolate(cardEntrance, [0, 1], [24, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  // Soft glow that pulses gently to bring the glass to life.
  const glow = interpolate(
    frame % 120,
    [0, 60, 120],
    [0.55, 0.85, 0.55],
    { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' }
  );

  return (
    <AbsoluteFill
      style={{
        backgroundColor: props.colorBackground,
        fontFamily: props.fontFamily,
      }}
    >
      {/* Outer ambient glow */}
      <div
        style={{
          position: 'absolute',
          left: cardLeft,
          top: cardTop,
          width: cardWidth,
          height: cardHeight,
          borderRadius: cardRadius,
          background:
            'radial-gradient(120% 80% at 50% 0%, rgba(120,180,255,0.18), rgba(120,180,255,0) 60%)',
          filter: `blur(${Math.round(baseSize * 0.02)}px)`,
          opacity: glow,
          pointerEvents: 'none',
        }}
      />

      {/* Frosted glass card */}
      <div
        style={{
          position: 'absolute',
          left: cardLeft,
          top: cardTop,
          width: cardWidth,
          height: cardHeight,
          borderRadius: cardRadius,
          background: props.colorGlassFill,
          border: `${cardBorderWidth}px solid ${props.colorGlassBorder}`,
          boxShadow: `0 ${Math.round(baseSize * 0.02)}px ${Math.round(
            baseSize * 0.06
          )}px rgba(0,0,0,0.45), inset 0 1px 0 rgba(255,255,255,0.08)`,
          backdropFilter: 'blur(20px) saturate(140%)',
          WebkitBackdropFilter: 'blur(20px) saturate(140%)',
          padding: cardPadding,
          opacity: cardOpacity,
          transform: `translateY(${cardTranslateY}px)`,
          display: 'flex',
          flexDirection: 'column',
        }}
      >
        {/* Header */}
        <div style={{ marginBottom: cardGap }}>
          <div
            style={{
              color: props.colorText,
              fontSize: titleFontSize,
              fontWeight: 700,
              letterSpacing: -0.5,
              lineHeight: 1.1,
            }}
          >
            {props.title}
          </div>
          <div
            style={{
              color: props.colorMuted,
              fontSize: subtitleFontSize,
              marginTop: Math.round(subtitleFontSize * 0.4),
              fontWeight: 400,
            }}
          >
            {props.subtitle}
          </div>
        </div>

        {/* Bars */}
        <div
          style={{
            display: 'flex',
            flexDirection: 'column',
            gap: rowGap,
            flex: 1,
            justifyContent: 'center',
          }}
        >
          {data.map((item, i) => {
            const delay = i * props.staggerDelayFrames;
            const progress = spring({
              frame: frame - delay - props.barsStartFrame,
              fps,
              config: { damping: 18, stiffness: 90 },
            });

            const normalized =
              (item.score - minScore) / Math.max(0.0001, scoreRange);
            const fillPercent = Math.max(0, Math.min(1, normalized));
            const fillWidth = `calc(${fillPercent * 100}% - ${
              fillPercent === 1 ? 0 : 0
            }px)`;

            const labelOpacity = interpolate(
              progress,
              [0.4, 1],
              [0, 1],
              { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' }
            );

            return (
              <div
                key={`${item.name}-${i}`}
                style={{
                  display: 'flex',
                  flexDirection: 'column',
                  gap: Math.round(rowGap * 0.4),
                }}
              >
                <div
                  style={{
                    display: 'flex',
                    justifyContent: 'space-between',
                    alignItems: 'baseline',
                    color: props.colorText,
                    fontSize: nameFontSize,
                    fontWeight: 500,
                  }}
                >
                  <span>{item.name}</span>
                  {props.showValueLabels ? (
                    <span
                      style={{
                        color: item.color,
                        fontWeight: 700,
                        opacity: labelOpacity,
                        fontVariantNumeric: 'tabular-nums',
                      }}
                    >
                      {item.score}
                    </span>
                  ) : null}
                </div>

                {/* Track (the recessed glass behind the bar) */}
                <div
                  style={{
                    position: 'relative',
                    height: barHeight,
                    borderRadius: barRadius,
                    background: 'rgba(255,255,255,0.06)',
                    border: `1px solid ${props.colorAxis}`,
                    overflow: 'hidden',
                  }}
                >
                  {/* Filled bar */}
                  <div
                    style={{
                      position: 'absolute',
                      left: 0,
                      top: 0,
                      bottom: 0,
                      width: fillWidth,
                      transform: `scaleX(${progress})`,
                      transformOrigin: 'left center',
                      borderRadius: barRadius,
                      background: `linear-gradient(90deg, ${item.color} 0%, ${item.color}cc 100%)`,
                      boxShadow: `0 0 ${Math.round(
                        baseSize * 0.025
                      )}px ${item.color}55, inset 0 1px 0 rgba(255,255,255,0.35)`,
                    }}
                  />
                  {/* Top highlight reflection for the glass look */}
                  <div
                    style={{
                      position: 'absolute',
                      left: trackInset,
                      right: trackInset,
                      top: 1,
                      height: Math.max(1, Math.round(barHeight * 0.18)),
                      borderRadius: barRadius,
                      background:
                        'linear-gradient(180deg, rgba(255,255,255,0.22), rgba(255,255,255,0))',
                      pointerEvents: 'none',
                    }}
                  />
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </AbsoluteFill>
  );
};

export const BenchmarkBarsSquare: React.FC<BenchmarkBarsProps> = (p) => (
  <BenchmarkBarsInner {...p} variant="square" />
);
export const BenchmarkBarsVertical: React.FC<BenchmarkBarsProps> = (p) => (
  <BenchmarkBarsInner {...p} variant="vertical" />
);
export const BenchmarkBarsLandscape: React.FC<BenchmarkBarsProps> = (p) => (
  <BenchmarkBarsInner {...p} variant="landscape" />
);
