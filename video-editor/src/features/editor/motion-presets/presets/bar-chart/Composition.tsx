import React from 'react';
import {
  AbsoluteFill,
  spring,
  useCurrentFrame,
  useVideoConfig,
} from 'remotion';
import type { BarChartProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

/**
 * Bar chart preset.
 *
 * Bars grow from the baseline with a staggered spring. The header
 * (title + unit) fades in slightly ahead of the first bar. Layout
 * sizes itself from the smaller canvas dimension so the chart reads
 * well in 1:1, 9:16, and 16:9 canvases.
 */
const BarChartInner: React.FC<BarChartProps & { variant?: Variant }> = (
  props
) => {
  const variant: Variant = props.variant ?? 'landscape';
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();

  const data = props.data;
  const minPrice = props.minPrice;
  const maxPrice = props.maxPrice;
  const priceRange = maxPrice - minPrice;

  // Size layout from the smaller canvas dimension so the chart looks
  // well-proportioned regardless of aspect ratio.
  const baseSize = Math.min(width, height);
  const padding = Math.round(baseSize * 0.046);
  const headerHeight = Math.round(baseSize * 0.085);
  const labelHeight = Math.round(baseSize * 0.04);
  const barGap = Math.max(4, Math.round(baseSize * 0.009));
  const barRadius = Math.max(2, Math.round(baseSize * 0.005));
  const axisBorderWidth = Math.max(1, Math.round(baseSize * 0.0015));

  const titleFontSize = Math.max(18, Math.round(baseSize * 0.034));
  const unitFontSize = Math.max(11, Math.round(baseSize * 0.019));
  const yAxisFontSize = Math.max(10, Math.round(baseSize * 0.016));
  const xAxisFontSize = Math.max(10, Math.round(baseSize * 0.016));
  const valueLabelFontSize = Math.max(9, Math.round(baseSize * 0.015));
  const yAxisLabelWidth = Math.round(baseSize * 0.06);

  const chartHeight =
    height - padding * 2 - headerHeight - labelHeight;
  const chartWidth = width - padding * 2;

  const headerOpacity = spring({
    frame,
    fps,
    config: { damping: 20, stiffness: 100 },
  });

  return (
    <AbsoluteFill
      style={{
        backgroundColor: props.colorBackground,
        padding,
        display: 'flex',
        flexDirection: 'column',
        fontFamily: props.fontFamily,
      }}
    >
      {/* Header */}
      <div
        style={{
          height: headerHeight,
          opacity: headerOpacity,
          marginBottom: Math.round(padding * 0.2),
        }}
      >
        <div
          style={{
            color: props.colorText,
            fontSize: titleFontSize,
            fontWeight: 600,
          }}
        >
          {props.title}
        </div>
        <div
          style={{
            color: props.colorMuted,
            fontSize: unitFontSize,
            marginTop: Math.round(unitFontSize * 0.25),
          }}
        >
          {props.unit}
        </div>
      </div>

      {/* Chart container */}
      <div
        style={{
          display: 'flex',
          alignItems: 'flex-end',
          width: chartWidth,
          flex: 1,
        }}
      >
        {/* Y-Axis */}
        <div
          style={{
            display: 'flex',
            flexDirection: 'column',
            justifyContent: 'space-between',
            height: chartHeight,
            paddingRight: Math.round(padding * 0.24),
            marginBottom: labelHeight,
          }}
        >
          {props.yAxisSteps.slice().reverse().map((step) => (
            <div
              key={step}
              style={{
                color: props.colorMuted,
                fontSize: yAxisFontSize,
                textAlign: 'right',
                minWidth: yAxisLabelWidth,
              }}
            >
              {step.toLocaleString()}
            </div>
          ))}
        </div>

        {/* Chart area */}
        <div
          style={{
            display: 'flex',
            alignItems: 'flex-end',
            gap: barGap,
            height: chartHeight,
            flex: 1,
            borderLeft: `${axisBorderWidth}px solid ${props.colorAxis}`,
            borderBottom: `${axisBorderWidth}px solid ${props.colorAxis}`,
            paddingLeft: Math.round(padding * 0.16),
          }}
        >
          {data.map((item, i) => {
            const delay = i * props.staggerDelayFrames;
            const progress = spring({
              frame: frame - delay - props.barsStartFrame,
              fps,
              config: { damping: 18, stiffness: 80 },
            });

            const normalizedHeight =
              ((item.price - minPrice) / priceRange) * chartHeight;
            const barHeight = normalizedHeight * progress;

            return (
              <div
                key={`${item.month}-${i}`}
                style={{
                  textAlign: 'center',
                  flex: 1,
                  height: '100%',
                  display: 'flex',
                  flexDirection: 'column',
                  justifyContent: 'flex-end',
                }}
              >
                <div
                  style={{
                    width: '100%',
                    height: barHeight,
                    backgroundColor: props.colorBar,
                    borderRadius: `${barRadius}px ${barRadius}px 0 0`,
                    display: 'flex',
                    justifyContent: 'center',
                    alignItems: 'flex-start',
                    paddingTop: Math.round(valueLabelFontSize * 0.5),
                    minHeight: barHeight > 0 ? 4 : 0,
                  }}
                >
                  {props.showValueLabels && barHeight > valueLabelFontSize * 2.5 && (
                    <span
                      style={{
                        color: props.colorBackground,
                        fontSize: valueLabelFontSize,
                        fontWeight: 600,
                        opacity: progress,
                      }}
                    >
                      {item.price.toLocaleString()}
                    </span>
                  )}
                </div>
                <div
                  style={{
                    color: props.colorMuted,
                    fontSize: xAxisFontSize,
                    marginTop: Math.round(padding * 0.16),
                    height: labelHeight - Math.round(padding * 0.16),
                  }}
                >
                  {item.month}
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </AbsoluteFill>
  );
};

export const BarChartSquare: React.FC<BarChartProps> = (p) => (
  <BarChartInner {...p} variant="square" />
);
export const BarChartVertical: React.FC<BarChartProps> = (p) => (
  <BarChartInner {...p} variant="vertical" />
);
export const BarChartLandscape: React.FC<BarChartProps> = (p) => (
  <BarChartInner {...p} variant="landscape" />
);
