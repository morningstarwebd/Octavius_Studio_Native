import React from 'react';
import {
  AbsoluteFill,
  spring,
  useCurrentFrame,
  useVideoConfig,
} from 'remotion';
import type { GoldPriceHistogramProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

/**
 * Gold Price Histogram preset.
 *
 * Takes monthly gold prices and bins them into price-range buckets
 * (e.g. 2000-2100, 2100-2200, ...). Each bar represents the number
 * of months whose price fell in that range. Bars are flush against
 * each other (no gap) — the defining visual difference between a
 * histogram and a categorical bar chart. The header fades in first,
 * bars grow from the baseline with a staggered spring, and the
 * count above each bar counts up as it grows.
 *
 * Layout is scaled from the smaller canvas dimension so the chart
 * reads well in 1:1, 9:16, and 16:9 canvases.
 */
const GoldPriceHistogramInner: React.FC<
  GoldPriceHistogramProps & { variant?: Variant }
> = (props) => {
  const variant: Variant = props.variant ?? 'landscape';
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();

  const data = props.data;
  const edges = props.binEdges;

  // Bin the data: each entry {from, to, count, label}.
  type Bin = { from: number; to: number; count: number; label: string };
  const bins: Bin[] = [];
  for (let i = 0; i < edges.length - 1; i++) {
    const from = edges[i];
    const to = edges[i + 1];
    // Half-open interval [from, to), except the last bin which is
    // closed on the right so the maximum value is included.
    const isLast = i === edges.length - 2;
    const count = data.filter((d) => {
      if (isLast) {
        return d.price >= from && d.price <= to;
      }
      return d.price >= from && d.price < to;
    }).length;
    bins.push({
      from,
      to,
      count,
      label: `${from}-${to}`,
    });
  }

  const maxCount = Math.max(1, ...bins.map((b) => b.count));
  const yAxisMax = Math.max(
    props.yAxisSteps[props.yAxisSteps.length - 1] ?? maxCount,
    maxCount
  );

  // Size layout from the smaller canvas dimension so the chart looks
  // well-proportioned regardless of aspect ratio.
  const baseSize = Math.min(width, height);
  const padding = Math.round(baseSize * 0.046);
  const headerHeight = Math.round(baseSize * 0.085);
  const labelHeight = Math.round(baseSize * 0.04);
  const barRadius = Math.max(1, Math.round(baseSize * 0.003));
  const axisBorderWidth = Math.max(1, Math.round(baseSize * 0.0015));

  const titleFontSize = Math.max(18, Math.round(baseSize * 0.034));
  const unitFontSize = Math.max(11, Math.round(baseSize * 0.019));
  const yAxisFontSize = Math.max(10, Math.round(baseSize * 0.016));
  const xAxisFontSize = Math.max(10, Math.round(baseSize * 0.016));
  const valueLabelFontSize = Math.max(9, Math.round(baseSize * 0.015));
  const yAxisLabelWidth = Math.round(baseSize * 0.06);

  const chartHeight = height - padding * 2 - headerHeight - labelHeight;
  const chartWidth = width - padding * 2;

  const headerOpacity = spring({
    frame,
    fps,
    config: { damping: 20, stiffness: 100 },
  });

  // Reference `variant` so the parameter is not flagged as unused.
  void variant;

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
              {step}
            </div>
          ))}
        </div>

        {/* Chart area */}
        <div
          style={{
            position: 'relative',
            display: 'flex',
            alignItems: 'flex-end',
            height: chartHeight,
            flex: 1,
            borderLeft: `${axisBorderWidth}px solid ${props.colorAxis}`,
            borderBottom: `${axisBorderWidth}px solid ${props.colorAxis}`,
            paddingLeft: Math.round(padding * 0.16),
          }}
        >
          {/* Grid lines */}
          {props.showGrid &&
            props.yAxisSteps.slice(1, -1).map((step) => {
              const y =
                chartHeight -
                (step / yAxisMax) * (chartHeight - labelHeight) -
                labelHeight * 0.1;
              return (
                <div
                  key={`grid-${step}`}
                  style={{
                    position: 'absolute',
                    left: 0,
                    right: 0,
                    top: Math.max(
                      0,
                      Math.min(chartHeight - labelHeight, y)
                    ),
                    height: 1,
                    backgroundColor: props.colorGrid,
                    pointerEvents: 'none',
                  }}
                />
              );
            })}

          {/* Bars (touching, no gap) */}
          <div
            style={{
              position: 'relative',
              display: 'flex',
              alignItems: 'flex-end',
              width: '100%',
              height: '100%',
            }}
          >
            {bins.map((bin, i) => {
              const delay = i * props.staggerDelayFrames;
              const progress = spring({
                frame: frame - delay - props.barsStartFrame,
                fps,
                config: { damping: 18, stiffness: 80 },
              });

              const normalizedHeight =
                (bin.count / yAxisMax) * (chartHeight - labelHeight);
              const barHeight = Math.max(0, normalizedHeight * progress);
              const displayCount = Math.round(bin.count * progress);

              return (
                <div
                  key={`${bin.label}-${i}`}
                  style={{
                    position: 'relative',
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
                      position: 'relative',
                      width: '100%',
                      height: barHeight,
                      background: `linear-gradient(180deg, ${props.colorBarAccent} 0%, ${props.colorBar} 100%)`,
                      borderRadius:
                        i === 0
                          ? `${barRadius}px ${barRadius}px 0 0`
                          : '0',
                      minHeight: barHeight > 0 ? 2 : 0,
                      boxShadow: `0 0 ${Math.round(
                        baseSize * 0.012
                      )}px ${props.colorBar}55`,
                    }}
                  >
                    {props.showValueLabels &&
                      barHeight > valueLabelFontSize * 2.5 && (
                        <span
                          style={{
                            position: 'absolute',
                            top: Math.round(valueLabelFontSize * 0.4),
                            left: '50%',
                            transform: 'translateX(-50%)',
                            color: props.colorBackground,
                            fontSize: valueLabelFontSize,
                            fontWeight: 700,
                            opacity: progress,
                          }}
                        >
                          {displayCount}
                        </span>
                      )}
                  </div>
                </div>
              );
            })}

            {/* X-axis labels overlaid at the bottom */}
            <div
              style={{
                position: 'absolute',
                left: 0,
                right: 0,
                bottom: 0,
                display: 'flex',
                height: labelHeight,
              }}
            >
              {bins.map((bin, i) => (
                <div
                  key={`label-${bin.label}-${i}`}
                  style={{
                    flex: 1,
                    color: props.colorMuted,
                    fontSize: xAxisFontSize,
                    textAlign: 'center',
                    height: '100%',
                    lineHeight: `${labelHeight}px`,
                  }}
                >
                  {bin.label}
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
    </AbsoluteFill>
  );
};

export const GoldPriceHistogramSquare: React.FC<GoldPriceHistogramProps> = (
  p
) => <GoldPriceHistogramInner {...p} variant="square" />;
export const GoldPriceHistogramVertical: React.FC<GoldPriceHistogramProps> = (
  p
) => <GoldPriceHistogramInner {...p} variant="vertical" />;
export const GoldPriceHistogramLandscape: React.FC<GoldPriceHistogramProps> = (
  p
) => <GoldPriceHistogramInner {...p} variant="landscape" />;
