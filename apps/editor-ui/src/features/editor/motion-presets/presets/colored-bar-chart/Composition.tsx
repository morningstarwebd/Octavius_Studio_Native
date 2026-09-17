import React from 'react';
import {
  AbsoluteFill,
  spring,
  useCurrentFrame,
  useVideoConfig,
} from 'remotion';
import type { ColoredBarChartProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

/**
 * Colored bar chart preset.
 *
 * Each bar grows from a baseline with a staggered spring and is tinted
 * with its own color plus a soft drop-shadow glow. The value above
 * each bar counts up to the final figure as the bar grows, and the
 * day label fades in once the bar has reached its target height.
 *
 * The original snippet used `@remotion/shapes` `<Rect />`; this preset
 * reproduces the same look with a plain rounded `<div />` so it does
 * not pull in an extra dependency. Layout is scaled from the smaller
 * canvas dimension so the chart reads well in 1:1, 9:16, and 16:9.
 */
const ColoredBarChartInner: React.FC<
  ColoredBarChartProps & { variant?: Variant }
> = (props) => {
  const variant: Variant = props.variant ?? 'landscape';
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();

  const data = props.data;
  const maxValue = Math.max(...data.map((d) => d.value), 1);

  // Size layout from the smaller canvas dimension so the chart looks
  // well-proportioned regardless of aspect ratio.
  const baseSize = Math.min(width, height);
  const padding = Math.round(baseSize * 0.056);
  const paddingBottom = Math.round(baseSize * 0.093);
  const barGap = Math.max(8, Math.round(baseSize * 0.022));
  const labelHeight = Math.round(baseSize * 0.05);
  const chartHeight = Math.round(baseSize * 0.5);
  const barMaxHeight = Math.round(chartHeight * 0.75);
  const barWidth = Math.min(
    props.barWidth,
    Math.round(
      (width - padding * 2 - barGap * (data.length - 1)) / data.length
    )
  );
  const barCornerRadius = Math.max(
    2,
    Math.min(props.barCornerRadius, Math.round(barWidth * 0.18))
  );
  const valueFontSize = Math.max(12, Math.round(barWidth * 0.22));
  const labelFontSize = Math.max(10, Math.round(baseSize * 0.018));
  const glowBlur = Math.max(4, Math.round(barWidth * 0.1));

  return (
    <AbsoluteFill
      style={{
        backgroundColor: props.colorBackground,
        justifyContent: 'center',
        alignItems: 'flex-end',
        padding,
        paddingBottom,
        fontFamily: props.fontFamily,
      }}
    >
      <div
        style={{
          display: 'flex',
          alignItems: 'flex-end',
          gap: barGap,
          height: chartHeight,
          width: '100%',
          justifyContent: 'center',
        }}
      >
        {data.map((item, i) => {
          const delay = i * props.staggerDelayFrames;
          const progress = spring({
            frame: frame - delay,
            fps,
            config: {
              damping: props.springDamping,
              stiffness: props.springStiffness,
            },
          });

          const targetHeight = (item.value / maxValue) * barMaxHeight;
          const height = Math.max(1, targetHeight * progress);
          const valueText = Math.round(item.value * progress);

          return (
            <div
              key={`${item.label}-${i}`}
              style={{
                textAlign: 'center',
                position: 'relative',
              }}
            >
              <div
                style={{
                  position: 'relative',
                  width: barWidth,
                  height,
                }}
              >
                <div
                  style={{
                    position: 'absolute',
                    inset: 0,
                    width: barWidth,
                    height,
                    backgroundColor: item.color,
                    borderRadius: barCornerRadius,
                    filter: `drop-shadow(0 0 ${glowBlur}px ${item.color}${props.glowAlphaHex})`,
                  }}
                />
                {props.showValueLabels && valueText > 0 && (
                  <span
                    style={{
                      position: 'absolute',
                      top: Math.max(6, Math.round(valueFontSize * 0.5)),
                      left: '50%',
                      transform: 'translateX(-50%)',
                      color: props.colorValue,
                      fontSize: valueFontSize,
                      fontWeight: 'bold',
                      opacity: progress,
                    }}
                  >
                    {valueText}
                  </span>
                )}
              </div>
              <div
                style={{
                  color: props.colorLabel,
                  fontSize: labelFontSize,
                  marginTop: Math.round(labelFontSize * 0.7),
                  height: labelHeight,
                  opacity: progress,
                }}
              >
                {item.label}
              </div>
            </div>
          );
        })}
      </div>
    </AbsoluteFill>
  );
};

export const ColoredBarChartSquare: React.FC<ColoredBarChartProps> = (p) => (
  <ColoredBarChartInner {...p} variant="square" />
);
export const ColoredBarChartVertical: React.FC<ColoredBarChartProps> = (p) => (
  <ColoredBarChartInner {...p} variant="vertical" />
);
export const ColoredBarChartLandscape: React.FC<ColoredBarChartProps> = (p) => (
  <ColoredBarChartInner {...p} variant="landscape" />
);
