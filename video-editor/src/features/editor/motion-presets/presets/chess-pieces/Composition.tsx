import React from 'react';
import {
  AbsoluteFill,
  useCurrentFrame,
  useVideoConfig,
  spring,
  interpolate,
  Easing,
} from 'remotion';
import type { ChessPiecesProps } from './schema';
import {
  PIECE_ORDER,
  PIECE_LABELS,
  Piece,
  type PieceKey,
} from './pieces';

type Aspect = 'square' | 'vertical' | 'landscape';

interface LayoutSpec {
  cardWidth: number;
  cardHeight: number;
  cardRadius: number;
  pieceSize: number;
  pieceOffsetY: number;
  labelOffsetY: number;
  labelSize: number;
}

const Layouts: Record<Aspect, LayoutSpec> = {
  square: {
    cardWidth: 520,
    cardHeight: 520,
    cardRadius: 100,
    pieceSize: 360,
    pieceOffsetY: 30,
    labelOffsetY: 240,
    labelSize: 36,
  },
  vertical: {
    cardWidth: 620,
    cardHeight: 760,
    cardRadius: 120,
    pieceSize: 460,
    pieceOffsetY: 80,
    labelOffsetY: 340,
    labelSize: 44,
  },
  landscape: {
    cardWidth: 520,
    cardHeight: 520,
    cardRadius: 100,
    pieceSize: 360,
    pieceOffsetY: 30,
    labelOffsetY: 240,
    labelSize: 36,
  },
};

const mix = (a: string, b: string, t: number): string => {
  const pa = parseHex(a);
  const pb = parseHex(b);
  if (!pa || !pb) return a;
  const r = Math.round(pa[0] * (1 - t) + pb[0] * t);
  const g = Math.round(pa[1] * (1 - t) + pb[1] * t);
  const bl = Math.round(pa[2] * (1 - t) + pb[2] * t);
  return 'rgb(' + r + ', ' + g + ', ' + bl + ')';
};

const parseHex = (c: string): [number, number, number] | null => {
  const m = c.trim().match(/^#?([0-9a-fA-F]{6})$/);
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};

type PieceStageProps = { kind: PieceKey; size: number; appear: number; exit: number; rise: number; color: string; glow: string; breathe: number };
const PieceStage = ({ kind, size, appear, exit, rise, color, glow, breathe }: PieceStageProps) => {
  const visible = appear * (1 - exit);
  const baseScale = 0.9 + 0.1 * breathe;
  const entryScale = interpolate(appear, [0, 1], [0.6, 1]);
  const exitScale = interpolate(exit, [0, 1], [1, 1.15]);
  const scale = baseScale * entryScale * exitScale;
  return (
    <div
      style={{
        position: 'absolute',
        inset: 0,
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        opacity: visible,
        transform: 'translateY(' + rise + 'px) scale(' + scale + ')',
        color,
        filter: 'drop-shadow(0 0 22px ' + glow + ') drop-shadow(0 18px 28px rgba(0,0,0,0.35))',
      }}
    >
      <div style={{ width: size, height: size }}>
        <Piece kind={kind} color={color} />
      </div>
    </div>
  );
};

type CardProps = { width: number; height: number; radius: number; color: string; border: string; accent: string; appear: number; breathe: number; children: React.ReactNode };
const Card = ({ width, height, radius, color, border, accent, appear, breathe, children }: CardProps) => {
  return (
    <div
      style={{
        position: 'absolute',
        left: '50%',
        top: '50%',
        width,
        height,
        transform: 'translate(-50%, -50%) scale(' + (appear * (1 + 0.012 * breathe)) + ')',
        borderRadius: radius,
        background: 'linear-gradient(180deg, ' + mix(color, '#ffffff', 0.08) + ' 0%, ' + color + ' 45%, ' + mix(color, '#000000', 0.3) + ' 100%)',
        boxShadow: '0 30px 80px rgba(0,0,0,0.55), 0 0 0 1.5px ' + border + '33, inset 0 0 0 1.5px ' + border + '22, inset 0 -40px 80px rgba(0,0,0,0.45)',
        overflow: 'hidden',
        opacity: appear,
      }}
    >
      <div
        style={{
          position: 'absolute',
          top: 0,
          left: 0,
          right: 0,
          height: '55%',
          background:
            'linear-gradient(180deg, rgba(255,255,255,0.18) 0%, rgba(255,255,255,0.04) 50%, rgba(255,255,255,0) 100%)',
          pointerEvents: 'none',
        }}
      />
      <div
        style={{
          position: 'absolute',
          inset: 0,
          background:
            'linear-gradient(120deg, rgba(255,255,255,0) 30%, rgba(255,255,255,0.10) 45%, rgba(255,255,255,0) 60%)',
          pointerEvents: 'none',
        }}
      />
      <svg
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
        style={{
          position: 'absolute',
          left: 0,
          right: 0,
          bottom: 0,
          width: '100%',
          height: '45%',
          opacity: 0.65,
        }}
      >
        <defs>
          <linearGradient id="wave" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={mix(color, '#000000', 0.4)} stopOpacity="0" />
            <stop offset="100%" stopColor={mix(color, '#000000', 0.55)} stopOpacity="0.85" />
          </linearGradient>
        </defs>
        <path
          d="M 0 55 Q 25 35 50 50 T 100 45 L 100 100 L 0 100 Z"
          fill="url(#wave)"
        />
      </svg>
      <div
        style={{
          position: 'absolute',
          top: -20,
          left: '50%',
          width: '70%',
          height: 80,
          transform: 'translateX(-50%)',
          background: 'radial-gradient(ellipse at center, ' + accent + '55 0%, transparent 70%)',
          pointerEvents: 'none',
        }}
      />
      {children}
    </div>
  );
};

type LabelProps = { text: string; size: number; color: string; fontFamily: string; appear: number; yOffset: number };
const Label = ({ text, size, color, fontFamily, appear, yOffset }: LabelProps) => {
  return (
    <div
      style={{
        position: 'absolute',
        left: '50%',
        top: 'calc(50% + ' + yOffset + 'px)',
        transform: 'translate(-50%, -50%)',
        fontFamily,
        fontSize: size,
        fontWeight: 600,
        letterSpacing: 6,
        color,
        opacity: appear,
        textShadow: '0 2px 18px ' + color + '55',
        pointerEvents: 'none',
      }}
    >
      {text}
    </div>
  );
};

const buildFrame = (width: number, height: number, props: ChessPiecesProps, aspect: Aspect) => {
  const Frame: React.FC = () => {
    const frame = useCurrentFrame();
    const { fps } = useVideoConfig();
    const layout = Layouts[aspect];

    const totalSeconds =
      props.entryDurationSeconds +
      props.holdDurationSeconds +
      props.exitDurationSeconds;
    const totalFrames = Math.max(1, Math.round(totalSeconds * fps));

    const rawStage = frame / totalFrames;
    const stage = props.loop ? rawStage % 1 : Math.min(1, rawStage);

    const entryEnd =
      props.entryDurationSeconds /
      (props.entryDurationSeconds +
        props.holdDurationSeconds +
        props.exitDurationSeconds);
    const exitStart = 1 - props.exitDurationSeconds / totalSeconds;

    const cardEntry = spring({
      frame,
      fps,
      config: { damping: 16, stiffness: 90, mass: 0.7 },
      durationInFrames: Math.max(
        1,
        Math.round(props.entryDurationSeconds * fps),
      ),
    });
    const cardExit = interpolate(
      stage,
      [exitStart, 1],
      [0, 1],
      {
        extrapolateLeft: 'clamp',
        extrapolateRight: 'clamp',
        easing: Easing.in(Easing.cubic),
      },
    );
    const cardAppear = Math.min(cardEntry, 1 - cardExit);

    const pulseT = (frame * props.pulseSpeed) / fps;
    const breathe = 0.5 + 0.5 * Math.sin(pulseT * Math.PI);

    const holdStart = entryEnd;
    const holdEnd = exitStart;
    const holdLen = Math.max(0.001, holdEnd - holdStart);
    const holdT = (stage - holdStart) / holdLen;
    const pieceCount = PIECE_ORDER.length;
    const cycleLen = props.cycleDurationSeconds;
    const totalHoldSeconds = props.holdDurationSeconds;
    const cyclesTotal = Math.max(1, totalHoldSeconds / cycleLen);
    let rawIdx = Math.floor(holdT * cyclesTotal);
    if (rawIdx < 0) rawIdx = 0;
    if (rawIdx > pieceCount * cyclesTotal - 1) rawIdx = Math.floor(pieceCount * cyclesTotal - 1);
    const cycIdx = rawIdx;
    const cycPos = (holdT * cyclesTotal) % 1;
    const currentIdx = cycIdx % pieceCount;
    const currentPiece = PIECE_ORDER[currentIdx] || PIECE_ORDER[0];

    const pieceEntry = spring({
      frame: Math.round(cycPos * Math.max(1, Math.round(cycleLen * fps))),
      fps,
      config: { damping: 14, stiffness: 130, mass: 0.6 },
      durationInFrames: Math.max(
        1,
        Math.round(cycleLen * fps * 0.45),
      ),
    });
    const pieceExit = interpolate(
      cycPos,
      [0.7, 1],
      [0, 1],
      { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' },
    );
    const pieceRise =
      interpolate(pieceExit, [0, 1], [0, -28]) +
      interpolate(pieceEntry, [0, 1], [16, 0]);

    const labelOpacity = pieceEntry * (1 - pieceExit);

    return (
      <AbsoluteFill
        style={{
          background:
            'radial-gradient(circle at 50% 35%, ' +
            props.backgroundTop +
            ' 0%, ' +
            props.backgroundTop +
            ' 35%, ' +
            props.backgroundBottom +
            ' 100%)',
          overflow: 'hidden',
        }}
      >
        <div
          style={{
            position: 'absolute',
            left: '50%',
            top: '50%',
            width: layout.cardWidth * 1.4,
            height: layout.cardHeight * 1.4,
            transform: 'translate(-50%, -50%)',
            background:
              'radial-gradient(circle at 50% 50%, ' +
              props.accentColor +
              '33 0%, transparent 65%)',
            opacity: cardAppear * (0.8 + 0.2 * breathe),
            pointerEvents: 'none',
          }}
        />
        <div
          style={{
            position: 'absolute',
            inset: 0,
            background:
              'linear-gradient(140deg, rgba(255,255,255,0) 30%, rgba(255,255,255,0.04) 50%, rgba(255,255,255,0) 70%)',
            pointerEvents: 'none',
          }}
        />

        <Card
          width={layout.cardWidth}
          height={layout.cardHeight}
          radius={layout.cardRadius}
          color={props.cardColor}
          border={props.cardBorder}
          accent={props.accentColor}
          appear={cardAppear}
          breathe={breathe}
        >
          <PieceStage
            kind={currentPiece}
            size={layout.pieceSize}
            appear={pieceEntry}
            exit={pieceExit}
            rise={pieceRise}
            color={props.pieceColor}
            glow={props.pieceGlow}
            breathe={breathe}
          />
        </Card>

        {props.showLabel && (
          <Label
            text={PIECE_LABELS[currentPiece]}
            size={layout.labelSize}
            color={props.pieceColor}
            fontFamily={props.fontFamily}
            appear={labelOpacity * cardAppear}
            yOffset={layout.labelOffsetY}
          />
        )}
      </AbsoluteFill>
    );
  };
  return Frame;
};

export const ChessPiecesSquare: React.FC<ChessPiecesProps> = (props) => {
  const F = buildFrame(1080, 1080, props, 'square');
  return <F />;
};

export const ChessPiecesVertical: React.FC<ChessPiecesProps> = (props) => {
  const F = buildFrame(1080, 1920, props, 'vertical');
  return <F />;
};

export const ChessPiecesLandscape: React.FC<ChessPiecesProps> = (props) => {
  const F = buildFrame(1920, 1080, props, 'landscape');
  return <F />;
};


