import React from 'react';
import {
  useCurrentFrame,
  useVideoConfig,
  AbsoluteFill,
  interpolate,
  Easing,
} from 'remotion';
import type { DiamondCounterProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

const DiamondCounterInner: React.FC<
  DiamondCounterProps & { variant?: Variant }
> = ({
  backgroundColor,
  diamondFrom,
  diamondTo,
  glowColor,
  numberColor,
  fontFamily,
  startNumber,
  endNumber,
  durationSeconds,
  fontWeight,
  variant = 'square',
}) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();

  // --- Canvas-relative sizing (1080 baseline) ---
  const baseSize = Math.min(width, height);
  const typeScale = baseSize / 1080;

  // Diamond size: ~38% of the min edge so it sits comfortably with glow room.
  const diamondSize = Math.round(baseSize * 0.38);
  const numberFontSize = Math.round(diamondSize * 0.72);
  const glowBlur = Math.round(diamondSize * 0.18);

  // Total frames: derived from durationSeconds so 4 or 5 both work.
  const totalFrames = Math.max(1, Math.round(durationSeconds * fps));

  // 0..1 progress through the whole composition.
  const progress = interpolate(frame, [0, totalFrames], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.linear,
  });

  // Total integer steps the counter walks through.
  const totalSteps = Math.max(1, endNumber - startNumber);
  // Use a continuous counter and floor it so it feels snappy. We pad the
  // effective range so the endNumber actually lands on its own frame at
  // the end (without padding, the last integer is unreachable because
  // progress never quite reaches 1.0 at the final frame).
  const paddedProgress = Math.min(1, progress * 1.02);
  const exact = startNumber + paddedProgress * totalSteps;
  const displayNumber = Math.min(
    endNumber,
    Math.floor(exact),
  );

  // Local progress 0..1 inside the *current* number step, so each new
  // number can pop in with a quick scale + slight blur-clear.
  const local = exact - Math.floor(exact);
  // Quick punch on the leading edge of each step, settled by ~35%.
  const pop = interpolate(local, [0, 0.18, 0.35, 1], [0.18, 0, 0, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.bezier(0.22, 1, 0.36, 1),
  });
  const numberScale = 1 - pop;

  // Diamond exit fade only — start fully visible so frame 0 already
  // shows the diamond and number 1. The fade is short enough (~50ms) to
  // feel like a soft endcap.
  const fadeFrames = Math.min(3, totalFrames);
  const containerOpacity = interpolate(
    frame,
    [totalFrames - fadeFrames, totalFrames],
    [1, 0],
    {
      extrapolateLeft: 'clamp',
      extrapolateRight: 'clamp',
    },
  );

  // Subtle rotation that slows near the end for a satisfying settle.
  const rotation = interpolate(progress, [0, 1], [-3, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.bezier(0.22, 1, 0.36, 1),
  });

  // Soft pulsing glow that breathes with the counter.
  const glowPulse = 0.85 + 0.15 * Math.sin(progress * Math.PI * 6);

  // Layout: center the diamond; vertical variant gets a small headline
  // hint above the diamond, but the hero is the diamond itself.
  const isVertical = variant === 'vertical';
  const headlineFontSize = Math.max(14, Math.round(28 * typeScale));

  return (
    <AbsoluteFill
      style={{
        backgroundColor,
        fontFamily,
        opacity: containerOpacity,
      }}
    >
      <AbsoluteFill
        style={{
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          justifyContent: 'center',
          gap: isVertical ? `${Math.round(baseSize * 0.12)}px` : `${Math.round(baseSize * 0.04)}px`,
        }}
      >
        {isVertical ? (
          <div
            style={{
              color: numberColor,
              opacity: 0.55,
              fontSize: headlineFontSize,
              fontWeight: 500,
              letterSpacing: Math.max(2, Math.round(6 * typeScale)),
              textTransform: 'uppercase',
            }}
          >
            Counting
          </div>
        ) : null}

        <div
          style={{
            position: 'relative',
            width: diamondSize,
            height: diamondSize,
            transform: `rotate(45deg) rotate(${-rotation}deg)`,
          }}
        >
          {/* Outer halo glow */}
          <div
            style={{
              position: 'absolute',
              inset: -Math.round(diamondSize * 0.25),
              borderRadius: '50%',
              background: `radial-gradient(circle, ${glowColor}55 0%, ${glowColor}22 45%, transparent 70%)`,
              filter: `blur(${glowBlur}px)`,
              opacity: glowPulse,
            }}
          />
          {/* Diamond body with violet gradient */}
          <div
            style={{
              position: 'absolute',
              inset: 0,
              borderRadius: Math.round(diamondSize * 0.06),
              background: `linear-gradient(135deg, ${diamondFrom} 0%, ${diamondTo} 100%)`,
              boxShadow: `0 0 ${Math.round(diamondSize * 0.4)}px ${glowColor}88, inset 0 0 ${Math.round(diamondSize * 0.12)}px rgba(255,255,255,0.18)`,
            }}
          />
          {/* Subtle inner highlight stripe for a glassy feel */}
          <div
            style={{
              position: 'absolute',
              inset: Math.round(diamondSize * 0.06),
              borderRadius: Math.round(diamondSize * 0.03),
              background:
                'linear-gradient(160deg, rgba(255,255,255,0.18) 0%, rgba(255,255,255,0) 55%)',
              pointerEvents: 'none',
            }}
          />
          {/* Number, de-rotated so it reads upright */}
          <div
            style={{
              position: 'absolute',
              inset: 0,
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              transform: `rotate(-45deg) scale(${numberScale})`,
            }}
          >
            <span
              style={{
                color: numberColor,
                fontSize: numberFontSize,
                fontWeight,
                lineHeight: 1,
                fontVariantNumeric: 'tabular-nums',
                textShadow: `0 0 ${Math.round(diamondSize * 0.05)}px rgba(0,0,0,0.35)`,
                letterSpacing: '-0.02em',
              }}
            >
              {displayNumber}
            </span>
          </div>
        </div>
      </AbsoluteFill>
    </AbsoluteFill>
  );
};

export const DiamondCounterSquare: React.FC<DiamondCounterProps> = (p) => (
  <DiamondCounterInner {...p} variant="square" />
);
export const DiamondCounterVertical: React.FC<DiamondCounterProps> = (p) => (
  <DiamondCounterInner {...p} variant="vertical" />
);
export const DiamondCounterLandscape: React.FC<DiamondCounterProps> = (p) => (
  <DiamondCounterInner {...p} variant="landscape" />
);






