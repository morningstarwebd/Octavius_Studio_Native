import React from 'react';
import {
  AbsoluteFill,
  useCurrentFrame,
  useVideoConfig,
  spring,
  interpolate,
  Easing,
} from 'remotion';
import type { ConnectedNodesProps } from './schema';

type Aspect = 'square' | 'vertical' | 'landscape';

const NodeSpec = {
  square: {
    width: 1080,
    height: 1080,
    topCurve: [
      { x: 880, y: 80, r: 24 },
      { x: 700, y: 230, r: 22 },
      { x: 500, y: 360, r: 24 },
      { x: 300, y: 470, r: 26 },
    ],
    bottomCurve: [
      { x: 200, y: 610, r: 24 },
      { x: 80, y: 800, r: 22 },
      { x: 40, y: 1000, r: 28 },
    ],
  },
  vertical: {
    width: 1080,
    height: 1920,
    topCurve: [
      { x: 940, y: 100, r: 30 },
      { x: 760, y: 320, r: 24 },
      { x: 560, y: 520, r: 26 },
      { x: 360, y: 700, r: 30 },
    ],
    bottomCurve: [
      { x: 200, y: 1000, r: 28 },
      { x: 100, y: 1280, r: 24 },
      { x: 60, y: 1600, r: 32 },
    ],
  },
  landscape: {
    width: 1920,
    height: 1080,
    topCurve: [
      { x: 1680, y: 80, r: 28 },
      { x: 1440, y: 220, r: 24 },
      { x: 1180, y: 340, r: 26 },
      { x: 920, y: 450, r: 30 },
    ],
    bottomCurve: [
      { x: 500, y: 640, r: 26 },
      { x: 240, y: 820, r: 24 },
      { x: 80, y: 1000, r: 32 },
    ],
  },
} as const;

const Curve: React.FC<{
  points: { x: number; y: number; r: number }[];
  progress: number;
  color: string;
  strokeWidth: number;
  width: number;
  height: number;
}> = ({ points, progress, color, strokeWidth, width, height }) => {
  if (points.length < 2) return null;

  // Smooth path through points using cubic Bezier (Catmull-Rom approximation)
  const buildPath = (pts: { x: number; y: number; r: number }[]) => {
    let d = 'M ' + pts[0].x + ' ' + pts[0].y;
    for (let i = 0; i < pts.length - 1; i++) {
      const p0 = pts[i - 1] || pts[i];
      const p1 = pts[i];
      const p2 = pts[i + 1];
      const p3 = pts[i + 2] || p2;
      const c1x = p1.x + (p2.x - p0.x) / 6;
      const c1y = p1.y + (p2.y - p0.y) / 6;
      const c2x = p2.x - (p3.x - p1.x) / 6;
      const c2y = p2.y - (p3.y - p1.y) / 6;
      d += ' C ' + c1x + ' ' + c1y + ' ' + c2x + ' ' + c2y + ' ' + p2.x + ' ' + p2.y;
    }
    return d;
  };

  const d = buildPath(points);

  return (
    <svg
      style={{ position: 'absolute', inset: 0, width: '100%', height: '100%' }}
      width={width}
      height={height}
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="xMidYMid slice"
    >
      <path
        d={d}
        stroke={color}
        strokeWidth={strokeWidth}
        fill="none"
        strokeLinecap="round"
        strokeDasharray={1000}
        strokeDashoffset={1000 * (1 - progress)}
        opacity={progress}
      />
    </svg>
  );
};

const Dot: React.FC<{
  x: number;
  y: number;
  r: number;
  color: string;
  appear: number;
  pulse: number;
}> = ({ x, y, r, color, appear, pulse }) => {
  const scale = appear * (0.92 + 0.08 * pulse);
  return (
    <div
      style={{
        position: 'absolute',
        left: x,
        top: y,
        width: r * 2,
        height: r * 2,
        borderRadius: '50%',
        backgroundColor: color,
        transform: `translate(-50%, -50%) scale(${scale})`,
        opacity: appear,
        boxShadow: `0 ${r * 0.18}px ${r * 0.7}px rgba(0,0,0,0.35)`,
      }}
    />
  );
};

const PlayButton: React.FC<{
  size: number;
  color: string;
  glow: string;
  appear: number;
  breathe: number;
  rotation: number;
}> = ({ size, color, glow, appear, breathe, rotation }) => {
  const scale = appear * (0.95 + 0.05 * breathe);
  return (
    <div
      style={{
        position: 'absolute',
        inset: 0,
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        opacity: appear,
        transform: `scale(${scale})`,
        pointerEvents: 'none',
      }}
    >
      <div
        style={{
          width: size,
          height: size,
          position: 'relative',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          filter: `drop-shadow(0 8px 30px ${glow}) drop-shadow(0 0 60px ${glow})`,
        }}
      >
        <svg
          viewBox="0 0 100 100"
          width={size}
          height={size}
          style={{ transform: `rotate(${rotation}deg)` }}
        >
          <path d="M 35 22 L 80 50 L 35 78 Z" fill={color} />
        </svg>
      </div>
    </div>
  );
};

const parseHex = (c: string): [number, number, number] | null => {
  const m = c.trim().match(/^#?([0-9a-fA-F]{6})$/);
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};

const mix = (a: string, b: string, t: number): string => {
  const pa = parseHex(a);
  const pb = parseHex(b);
  if (!pa || !pb) return a;
  const r = Math.round(pa[0] + (pb[0] - pa[0]) * t);
  const g = Math.round(pa[1] + (pb[1] - pa[1]) * t);
  const bl = Math.round(pa[2] + (pb[2] - pa[2]) * t);
  return '#' + [r, g, bl].map((v) => v.toString(16).padStart(2, '0')).join('');
};

const buildFrame = (
  width: number,
  height: number,
  props: ConnectedNodesProps,
  aspect: Aspect,
) => {
  const Frame: React.FC = () => {
    const frame = useCurrentFrame();
    const { fps } = useVideoConfig();
    const speed = props.pulseSpeed;

    const totalSeconds =
      props.entryDurationSeconds + props.holdDurationSeconds + props.exitDurationSeconds;
    const totalFrames = Math.max(1, Math.round(totalSeconds * fps));

    const rawStage = frame / totalFrames;
    const stage = props.loop ? rawStage % 1 : Math.min(1, rawStage);

    const entry = spring({
      frame,
      fps,
      config: { damping: 18, stiffness: 80, mass: 0.7 },
      durationInFrames: Math.max(1, Math.round(props.entryDurationSeconds * fps)),
    });

    const entryEnd = props.entryDurationSeconds / totalSeconds;
    const exitStart = 1 - props.exitDurationSeconds / totalSeconds;
    const exit = interpolate(
      stage,
      [exitStart, 1],
      [0, 1],
      { extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: Easing.in(Easing.cubic) },
    );

    const pulseT = (frame * speed) / fps;
    const breathe = 0.5 + 0.5 * Math.sin(pulseT * Math.PI);

    const drawProgress = interpolate(
      stage,
      [0, entryEnd * 0.9],
      [0, 1],
      { extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: Easing.out(Easing.cubic) },
    );

    const dotAppear = interpolate(
      stage,
      [entryEnd * 0.15, entryEnd * 0.95],
      [0, 1],
      { extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: Easing.out(Easing.cubic) },
    );

    const rotation = interpolate(stage, [0, 1], [-4, 4]);

    const globalAppear = Math.min(entry, 1 - exit);

    const spec = NodeSpec[aspect];
    const baseStroke = Math.max(2.5, Math.min(width, height) * 0.0045);

    const topProgress = interpolate(drawProgress, [0, 0.85], [0, 1], {
      extrapolateLeft: 'clamp',
      extrapolateRight: 'clamp',
    });
    const bottomProgress = interpolate(drawProgress, [0.15, 1], [0, 1], {
      extrapolateLeft: 'clamp',
      extrapolateRight: 'clamp',
    });

    return (
      <AbsoluteFill
        style={{
          backgroundColor: props.edgeColor,
          overflow: 'hidden',
        }}
      >
        {/* Soft radial gradient -- the breathing glow center */}
        <div
          style={{
            position: 'absolute',
            inset: 0,
            background: `radial-gradient(circle at 50% 50%, ${props.centerColor} 0%, ${props.centerColor} 28%, ${mix(props.centerColor, props.edgeColor, 0.35)} 55%, ${props.edgeColor} 100%)`,
            opacity: globalAppear,
            transform: `scale(${1 + breathe * 0.04})`,
            transformOrigin: '50% 50%',
          }}
        />

        {/* Top-right curve */}
        <div style={{ position: 'absolute', inset: 0, opacity: globalAppear }}>
          <Curve
            points={spec.topCurve as unknown as { x: number; y: number; r: number }[]}
            progress={topProgress}
            color={props.curveColor}
            strokeWidth={baseStroke}
            width={width}
            height={height}
          />
        </div>

        {/* Bottom-left curve */}
        <div style={{ position: 'absolute', inset: 0, opacity: globalAppear }}>
          <Curve
            points={spec.bottomCurve as unknown as { x: number; y: number; r: number }[]}
            progress={bottomProgress}
            color={props.curveColor}
            strokeWidth={baseStroke}
            width={width}
            height={height}
          />
        </div>

        {/* Dots -- top curve */}
        {spec.topCurve.map((p, i) => (
          <Dot
            key={'t' + i}
            x={p.x}
            y={p.y}
            r={p.r}
            color={props.dotColor}
            appear={dotAppear * globalAppear}
            pulse={0.5 + 0.5 * Math.sin(pulseT * Math.PI * 2 + i * 0.6)}
          />
        ))}

        {/* Dots -- bottom curve */}
        {spec.bottomCurve.map((p, i) => (
          <Dot
            key={'b' + i}
            x={p.x}
            y={p.y}
            r={p.r}
            color={props.dotColor}
            appear={dotAppear * globalAppear}
            pulse={0.5 + 0.5 * Math.sin(pulseT * Math.PI * 2 + i * 0.6 + Math.PI)}
          />
        ))}

        {/* Center play button */}
        <PlayButton
          size={Math.min(width, height) * 0.16}
          color={props.playColor}
          glow={props.playButtonGlow}
          appear={dotAppear * globalAppear}
          breathe={breathe}
          rotation={rotation}
        />
      </AbsoluteFill>
    );
  };
  return Frame;
};

export const ConnectedNodesSquare: React.FC<ConnectedNodesProps> = (props) => {
  const F = buildFrame(1080, 1080, props, 'square');
  return <F />;
};

export const ConnectedNodesVertical: React.FC<ConnectedNodesProps> = (props) => {
  const F = buildFrame(1080, 1920, props, 'vertical');
  return <F />;
};

export const ConnectedNodesLandscape: React.FC<ConnectedNodesProps> = (props) => {
  const F = buildFrame(1920, 1080, props, 'landscape');
  return <F />;
};
