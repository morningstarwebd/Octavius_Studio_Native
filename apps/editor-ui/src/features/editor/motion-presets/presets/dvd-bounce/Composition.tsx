import React, { useMemo } from 'react';
import { AbsoluteFill, useCurrentFrame, useVideoConfig } from 'remotion';
import type { DvdBounceProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

const PALETTE: ReadonlyArray<readonly [number, number, number]> = [
  [  0, 92, 58],
  [ 22, 95, 58],
  [ 48, 95, 54],
  [ 95, 80, 50],
  [130, 75, 48],
  [175, 85, 52],
  [205, 90, 58],
  [245, 80, 60],
  [285, 80, 60],
  [320, 90, 60],
  [345, 95, 60],
  [ 12, 95, 60],
];

const FLASH_FRAMES = 10;

const DvdBounceInner: React.FC<DvdBounceProps & { variant?: Variant }> = (
  props,
) => {
  const variant: Variant = props.variant ?? 'square';
  const frame = useCurrentFrame();
  const { width, height, fps } = useVideoConfig();

  const base = Math.min(width, height);
  const LW = Math.max(40, Math.round(base * props.logoSize));
  const LH = LW;

  const startX = Math.round((width  - LW) * props.startOffsetX);
  const startY = Math.round((height - LH) * props.startOffsetY);

  const speed = props.speed;
  const vx = (variant === 'vertical' ? speed * 0.78 : speed);
  const vy = (variant === 'landscape' ? speed * 0.78 : speed);

  const { x, y, bounces, lastBounceFrame } = useMemo(() => {
    let px = startX;
    let py = startY;
    let pvx = vx;
    let pvy = vy;
    let count = 0;
    let lastB = -1;

    const maxX = width  - LW;
    const maxY = height - LH;

    for (let f = 0; f <= frame; f++) {
      px += pvx;
      py += pvy;

      if (px <= 0)    { px = 0;    pvx =  Math.abs(pvx); count++; lastB = f; }
      if (px >= maxX) { px = maxX; pvx = -Math.abs(pvx); count++; lastB = f; }
      if (py <= 0)    { py = 0;    pvy =  Math.abs(pvy); count++; lastB = f; }
      if (py >= maxY) { py = maxY; pvy = -Math.abs(pvy); count++; lastB = f; }
    }

    return { x: px, y: py, bounces: count, lastBounceFrame: lastB };
  }, [frame, width, height, LW, LH, startX, startY, vx, vy]);

  const colorIndex = bounces % PALETTE.length;
  const [h, s, l] = PALETTE[colorIndex];
  const fill = `hsl(${h} ${s}% ${l}%)`;

  const flashOpacity = (() => {
    if (!props.showFlash) return 0;
    if (lastBounceFrame < 0) return 0;
    const dt = frame - lastBounceFrame;
    if (dt < 0 || dt >= FLASH_FRAMES) return 0;
    return 0.55 * (1 - dt / FLASH_FRAMES);
  })();

  return (
    <AbsoluteFill style={{ backgroundColor: props.colorBackground }}>
      <div
        style={{
          position: 'absolute',
          left: 0,
          top: 0,
          width: LW,
          height: LH,
          transform: `translate3d(${x}px, ${y}px, 0)`,
        }}
      >
        <DvdLogo
          width={LW}
          height={LH}
          fill={fill}
          fps={fps}
        />
      </div>

      {flashOpacity > 0 && (
        <AbsoluteFill
          style={{
            backgroundColor: '#ffffff',
            opacity: flashOpacity,
            pointerEvents: 'none',
          }}
        />
      )}

      {props.showBounceCounter && (
        <div
          style={{
            position: 'absolute',
            top: 18,
            left: 22,
            color: '#888',
            fontSize: Math.round(base * 0.018),
            letterSpacing: '0.1em',
            textTransform: 'uppercase',
            fontFamily:
              'system-ui, -apple-system, "Segoe UI", Roboto, sans-serif',
            userSelect: 'none',
          }}
        >
          Bounces: <span style={{ color: '#fff' }}>{bounces}</span>
        </div>
      )}
    </AbsoluteFill>
  );
};

const DvdLogo: React.FC<{
  width: number;
  height: number;
  fill: string;
  fps: number;
}> = ({ width, height, fill }) => {
  return (
    <svg
      width={width}
      height={height}
      viewBox="0 0 200 200"
      style={{ display: 'block' }}
    >
      <defs>
        <linearGradient id="dvdSheen" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%"   stopColor="rgba(255,255,255,0.35)" />
          <stop offset="50%"  stopColor="rgba(255,255,255,0)" />
          <stop offset="100%" stopColor="rgba(0,0,0,0.22)" />
        </linearGradient>
        <clipPath id="dvdClip">
          <rect x="0" y="0" width="200" height="200" rx="22" ry="22" />
        </clipPath>
      </defs>

      <rect
        x="0" y="0" width="200" height="200" rx="22" ry="22"
        fill={fill}
      />
      <rect
        x="0" y="0" width="200" height="200" rx="22" ry="22"
        fill="url(#dvdSheen)"
      />

      <g clipPath="url(#dvdClip)">
        <text
          x="100" y="100"
          textAnchor="middle"
          dominantBaseline="central"
          fontFamily="system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif"
          fontWeight={800}
          fontSize="78"
          fill="#000"
          letterSpacing="-1"
        >
          DVD
        </text>

        <path
          d="M 40 100 A 60 60 0 0 1 160 100"
          fill="none"
          stroke="rgba(0,0,0,0.55)"
          strokeWidth="3"
          strokeLinecap="round"
        />
      </g>
    </svg>
  );
};

export const DvdBounceSquare: React.FC<DvdBounceProps> = (p) => (
  <DvdBounceInner {...p} variant="square" />
);
export const DvdBounceVertical: React.FC<DvdBounceProps> = (p) => (
  <DvdBounceInner {...p} variant="vertical" />
);
export const DvdBounceLandscape: React.FC<DvdBounceProps> = (p) => (
  <DvdBounceInner {...p} variant="landscape" />
);
