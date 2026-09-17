// @ts-nocheck
import React from 'react';
import {
  AbsoluteFill,
  Easing,
  Sequence,
  interpolate,
  spring,
  useCurrentFrame,
  useVideoConfig,
} from 'remotion';
import type { AIBenchmarkProps } from './schema';
import { BENCHMARKS, MODELS, OVERALL_SCORES } from './data';

/* ------------------------------------------------------------------ */
/* Small presentational helpers                                       */
/* ------------------------------------------------------------------ */

const FONT_STACK =
  '"Inter", "Segoe UI", system-ui, -apple-system, "Helvetica Neue", Arial, sans-serif';

const rankBadge = (rank) => '#' + rank;

const AnimatedBar = ({ x, y, width, height, value, color, accent, label, score, revealFrom }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const grow = spring({
    frame: Math.max(0, frame - revealFrom),
    fps,
    config: { damping: 18, stiffness: 90, mass: 0.7 },
  });
  const fillW = Math.max(0, Math.min(1, value / 100)) * width * grow;
  const pulse = interpolate(
    frame,
    [revealFrom + 50, revealFrom + 80],
    [0, 1],
    { extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: Easing.out(Easing.quad) },
  );
  return (
    <g>
      <rect x={x} y={y} width={width} height={height} rx={height / 2} fill="#1b2236" />
      <rect
        x={x}
        y={y}
        width={fillW}
        height={height}
        rx={height / 2}
        fill={`url(#grad-${label})`}
      />
      <circle
        cx={x + fillW}
        cy={y + height / 2}
        r={height * 0.55}
        fill={accent}
        opacity={0.35 + 0.5 * pulse}
      />
      <circle cx={x + fillW} cy={y + height / 2} r={height * 0.22} fill="#fff" opacity={0.85} />
    </g>
  );
};

const BackgroundGrid = ({ color }) => {
  const frame = useCurrentFrame();
  const drift = (frame * 0.4) % 80;
  return (
    <AbsoluteFill style={{ overflow: 'hidden' }}>
      <div
        style={{
          position: 'absolute',
          inset: 0,
          background:
            'radial-gradient(1200px 700px at 20% 0%, #1b2856 0%, transparent 60%),' +
            'radial-gradient(1000px 600px at 90% 100%, #341a4a 0%, transparent 65%)',
        }}
      />
      <svg width="100%" height="100%">
        <defs>
          <pattern id="grid" width="80" height="80" patternUnits="userSpaceOnUse">
            <path d="M 80 0 L 0 0 0 80" fill="none" stroke={color} strokeWidth="1" />
          </pattern>
        </defs>
        <rect width="100%" height="100%" fill="url(#grid)" opacity="0.18"
              transform={`translate(${-drift} ${-drift})`} />
      </svg>
    </AbsoluteFill>
  );
};

const TitleScene = ({ props }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const enter = spring({ frame, fps, config: { damping: 14, stiffness: 90, mass: 0.6 } });
  const opacity = interpolate(enter, [0, 1], [0, 1]);
  const translateY = interpolate(enter, [0, 1], [40, 0]);
  const subOp = interpolate(frame, [0.6 * fps, 1.4 * fps], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  return (
    <AbsoluteFill
      style={{
        justifyContent: 'center',
        alignItems: 'center',
        fontFamily: FONT_STACK,
        color: '#f5f7ff',
      }}
    >
      <div style={{ opacity, transform: `translateY(${translateY}px)`, textAlign: 'center' }}>
        <div
          style={{
            fontSize: 28,
            letterSpacing: 8,
            textTransform: 'uppercase',
            color: props.brandAccent,
            marginBottom: 24,
            opacity: subOp,
          }}
        >
          2025 Snapshot
        </div>
        <div style={{ fontSize: 120, fontWeight: 800, letterSpacing: -3, lineHeight: 1 }}>
          {props.title}
        </div>
        <div style={{ marginTop: 28, fontSize: 36, color: '#aab3d5', maxWidth: 1200, opacity: subOp }}>
          {props.subtitle}
        </div>
        <div
          style={{
            marginTop: 40,
            display: 'inline-flex',
            gap: 18,
            opacity: interpolate(frame, [1.2 * fps, 1.8 * fps], [0, 1], {
              extrapolateLeft: 'clamp',
              extrapolateRight: 'clamp',
            }),
          }}
        >
          {MODELS.slice(0, 4).map((m) => (
            <div
              key={m.id}
              style={{
                padding: '10px 18px',
                borderRadius: 999,
                background: 'rgba(255,255,255,0.06)',
                border: `1px solid ${m.color}55`,
                color: m.accent,
                fontSize: 22,
                fontWeight: 600,
              }}
            >
              {m.name}
            </div>
          ))}
        </div>
      </div>
    </AbsoluteFill>
  );
};

const GroupedChart = ({ props, startFrame }) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const localFrame = frame - startFrame;
  const padding = { left: 320, right: 220, top: 260, bottom: 120 };
  const chartW = width - padding.left - padding.right;
  const chartH = height - padding.top - padding.bottom;
  const rowCount = MODELS.length;
  const rowGap = 14;
  const rowH = (chartH - rowGap * (rowCount - 1)) / rowCount;
  const colCount = BENCHMARKS.length;
  const colGap = 18;
  const colW = (chartW - colGap * (colCount - 1)) / colCount;
  const barH = Math.max(10, rowH * 0.62);
  const enter = spring({
    frame: localFrame,
    fps,
    config: { damping: 18, stiffness: 90, mass: 0.6 },
  });
  const headerOp = interpolate(localFrame, [0, 0.5 * fps], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const ticks = [0, 25, 50, 75, 100];
  return (
    <AbsoluteFill style={{ fontFamily: FONT_STACK, color: '#f5f7ff' }}>
      <div
        style={{
          position: 'absolute',
          top: 60,
          left: 0,
          right: 0,
          textAlign: 'center',
          fontSize: 56,
          fontWeight: 800,
          letterSpacing: -1,
          opacity: headerOp,
          transform: `translateY(${interpolate(headerOp, [0, 1], [20, 0])}px)`,
        }}
      >
        Benchmark Breakdown
      </div>
      <div
        style={{
          position: 'absolute',
          top: 130,
          left: 0,
          right: 0,
          textAlign: 'center',
          fontSize: 26,
          color: '#aab3d5',
          opacity: headerOp,
        }}
      >
        6 frontier models, 5 popular benchmarks, higher is better
      </div>
      <svg width={width} height={height} style={{ position: 'absolute', inset: 0 }}>
        <defs>
          {MODELS.map((m) => (
            <linearGradient key={m.id} id={`grad-${m.id}`} x1="0" y1="0" x2="1" y2="0">
              <stop offset="0%" stopColor={m.color} stopOpacity="0.55" />
              <stop offset="100%" stopColor={m.color} stopOpacity="1" />
            </linearGradient>
          ))}
        </defs>
        {ticks.map((t) => {
          const y = padding.top + chartH - (t / 100) * chartH;
          return (
            <g key={t} opacity={0.6}>
              <line
                x1={padding.left}
                x2={padding.left + chartW}
                y1={y}
                y2={y}
                stroke="#2a3559"
                strokeDasharray="2 6"
              />
              <text
                x={padding.left - 16}
                y={y + 6}
                textAnchor="end"
                fill="#7d88b0"
                fontSize={20}
                fontFamily={FONT_STACK}
              >
                {t}
              </text>
            </g>
          );
        })}
        {BENCHMARKS.map((bench, ci) => {
          const cx = padding.left + ci * (colW + colGap);
          return (
            <g key={`hdr-${bench.key}`} opacity={interpolate(enter, [0, 1], [0, 1])}>
              <text
                x={cx + colW / 2}
                y={padding.top - 70}
                textAnchor="middle"
                fill="#e8ecff"
                fontSize={28}
                fontWeight={700}
                fontFamily={FONT_STACK}
              >
                {bench.label}
              </text>
              <text
                x={cx + colW / 2}
                y={padding.top - 42}
                textAnchor="middle"
                fill="#7d88b0"
                fontSize={16}
                fontFamily={FONT_STACK}
              >
                {bench.description}
              </text>
            </g>
          );
        })}
        {MODELS.map((m, mi) => {
          const ry = padding.top + mi * (rowH + rowGap);
          const revealBase = mi * 4;
          return (
            <g key={`row-${m.id}`} opacity={interpolate(enter, [0, 1], [0, 1])}>
              <text
                x={padding.left - 28}
                y={ry + rowH / 2 + 4}
                textAnchor="end"
                fontSize={26}
                fontWeight={700}
                fill="#f5f7ff"
                fontFamily={FONT_STACK}
              >
                {m.name}
              </text>
              <text
                x={padding.left - 28}
                y={ry + rowH / 2 + 28}
                textAnchor="end"
                fontSize={16}
                fill="#7d88b0"
                fontFamily={FONT_STACK}
              >
                {m.vendor}
              </text>
              {BENCHMARKS.map((bench, ci) => {
                const cx = padding.left + ci * (colW + colGap);
                return (
                  <AnimatedBar
                    key={`${m.id}-${bench.key}`}
                    x={cx}
                    y={ry + (rowH - barH) / 2}
                    width={colW}
                    height={barH}
                    value={m.scores[bench.key]}
                    color={m.color}
                    accent={m.accent}
                    label={m.id}
                    score={m.scores[bench.key]}
                    revealFrom={revealBase + ci * 2}
                  />
                );
              })}
            </g>
          );
        })}
      </svg>
    </AbsoluteFill>
  );
};

const LeaderboardPodium = ({ props, startFrame }) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const localFrame = frame - startFrame;
  const headerOp = interpolate(localFrame, [0, 0.5 * fps], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const layout = [OVERALL_SCORES[1], OVERALL_SCORES[0], OVERALL_SCORES[2]];
  const podiumBaseY = height - 180;
  const columnW = 360;
  const heights = [260, 360, 200];
  const startX = (width - columnW * 3) / 2;
  return (
    <AbsoluteFill style={{ fontFamily: FONT_STACK, color: '#f5f7ff' }}>
      <div
        style={{
          position: 'absolute',
          top: 60,
          left: 0,
          right: 0,
          textAlign: 'center',
          fontSize: 56,
          fontWeight: 800,
          letterSpacing: -1,
          opacity: headerOp,
        }}
      >
        Overall Leaderboard
      </div>
      <div
        style={{
          position: 'absolute',
          top: 130,
          left: 0,
          right: 0,
          textAlign: 'center',
          fontSize: 26,
          color: '#aab3d5',
          opacity: headerOp,
        }}
      >
        Mean of MMLU, HumanEval, GSM8K, ARC-AGI, HellaSwag
      </div>
      <svg width={width} height={height} style={{ position: 'absolute', inset: 0 }}>
        {layout.map((m, i) => {
          const h = heights[i];
          const x = startX + i * columnW + 30;
          const y = podiumBaseY - h;
          const enter = spring({
            frame: localFrame - i * 6,
            fps,
            config: { damping: 14, stiffness: 80, mass: 0.8 },
          });
          const dy = interpolate(enter, [0, 1], [300, 0]);
          return (
            <g key={m.id} transform={`translate(0 ${dy})`}>
              <defs>
                <linearGradient id={`pod-${m.id}`} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor={m.color} stopOpacity="1" />
                  <stop offset="100%" stopColor={m.color} stopOpacity="0.4" />
                </linearGradient>
              </defs>
              <rect
                x={x}
                y={y}
                width={columnW - 60}
                height={h}
                rx={20}
                fill={`url(#pod-${m.id})`}
                stroke={m.accent}
                strokeWidth={2}
              />
              <text
                x={x + (columnW - 60) / 2}
                y={y + 80}
                textAnchor="middle"
                fontSize={72}
                fontFamily={FONT_STACK}
              >
                {rankBadge(i === 0 ? 2 : i === 1 ? 1 : 3)}
              </text>
              <text
                x={x + (columnW - 60) / 2}
                y={y + 130}
                textAnchor="middle"
                fontSize={32}
                fontWeight={700}
                fill="#0a0e1c"
                fontFamily={FONT_STACK}
              >
                {m.name}
              </text>
              <text
                x={x + (columnW - 60) / 2}
                y={y + 170}
                textAnchor="middle"
                fontSize={24}
                fill="#0a0e1c"
                opacity={0.7}
                fontFamily={FONT_STACK}
              >
                {m.vendor}
              </text>
              <text
                x={x + (columnW - 60) / 2}
                y={y + h - 24}
                textAnchor="middle"
                fontSize={40}
                fontWeight={800}
                fill="#0a0e1c"
                fontFamily={FONT_STACK}
              >
                {m.overall.toFixed(1)}
              </text>
            </g>
          );
        })}
        <line
          x1={startX}
          x2={startX + columnW * 3}
          y1={podiumBaseY}
          y2={podiumBaseY}
          stroke="#3a4470"
          strokeWidth={2}
        />
      </svg>
    </AbsoluteFill>
  );
};

const FinalRanking = ({ props }) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const localFrame = frame;
  const headerOp = interpolate(localFrame, [0, 0.5 * fps], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const rowH = 78;
  const startY = 200;
  const maxBarW = width - 700;
  const leftX = 360;
  const maxScore = 100;
  return (
    <AbsoluteFill style={{ fontFamily: FONT_STACK, color: '#f5f7ff' }}>
      <div
        style={{
          position: 'absolute',
          top: 60,
          left: 0,
          right: 0,
          textAlign: 'center',
          fontSize: 56,
          fontWeight: 800,
          letterSpacing: -1,
          opacity: headerOp,
        }}
      >
        Final Standings
      </div>
      <div
        style={{
          position: 'absolute',
          top: 130,
          left: 0,
          right: 0,
          textAlign: 'center',
          fontSize: 26,
          color: '#aab3d5',
          opacity: headerOp,
        }}
      >
        Ranked by mean score across all benchmarks
      </div>
      <svg width={width} height={height} style={{ position: 'absolute', inset: 0 }}>
        <defs>
          {MODELS.map((m) => (
            <linearGradient key={m.id} id={`row-${m.id}`} x1="0" y1="0" x2="1" y2="0">
              <stop offset="0%" stopColor={m.color} stopOpacity="0.25" />
              <stop offset="100%" stopColor={m.color} stopOpacity="1" />
            </linearGradient>
          ))}
        </defs>
        {OVERALL_SCORES.map((m, i) => {
          const y = startY + i * (rowH + 12);
          const revealFrom = i * 4;
          const t = Math.max(0, localFrame - revealFrom);
          const safeGrow = Math.max(0, Math.min(1, t / 30));
          const barW = safeGrow * (m.overall / maxScore) * maxBarW;
          const rowOp = safeGrow;
          return (
            <g key={m.id} opacity={rowOp}>
              <text
                x={leftX - 60}
                y={y + rowH / 2 + 10}
                textAnchor="end"
                fontSize={32}
                fontWeight={800}
                fill={i === 0 ? props.brandAccent : '#dde3ff'}
                fontFamily={FONT_STACK}
              >
                {i + 1}
              </text>
              <text
                x={leftX}
                y={y + 30}
                fontSize={26}
                fontWeight={700}
                fill="#f5f7ff"
                fontFamily={FONT_STACK}
              >
                {m.name}
              </text>
              <text
                x={leftX}
                y={y + 58}
                fontSize={18}
                fill="#7d88b0"
                fontFamily={FONT_STACK}
              >
                {m.vendor}
              </text>
              <rect
                x={leftX + 240}
                y={y + 20}
                width={barW}
                height={rowH - 40}
                rx={(rowH - 40) / 2}
                fill={`url(#row-${m.id})`}
              />
              <text
                x={leftX + 240 + barW + 20}
                y={y + rowH / 2 + 10}
                fontSize={32}
                fontWeight={800}
                fill="#f5f7ff"
                fontFamily={FONT_STACK}
              >
                {m.overall.toFixed(1)}
              </text>
            </g>
          );
        })}
      </svg>
      <div
        style={{
          position: 'absolute',
          bottom: 60,
          left: 0,
          right: 0,
          textAlign: 'center',
          opacity: interpolate(localFrame, [1.5 * fps, 2.2 * fps], [0, 1], {
            extrapolateLeft: 'clamp',
            extrapolateRight: 'clamp',
          }),
        }}
      >
        <div
          style={{
            display: 'inline-block',
            padding: '16px 36px',
            borderRadius: 999,
            background: 'rgba(255,255,255,0.08)',
            border: `1px solid ${props.brandAccent}66`,
            color: props.brandAccent,
            fontSize: 28,
            fontWeight: 700,
            letterSpacing: 1,
          }}
        >
          Like, Subscribe, Drop your favorite in the comments
        </div>
      </div>
    </AbsoluteFill>
  );
};

export const AIBenchmark = (props) => {
  const { fps } = useVideoConfig();
  const TITLE_END = 4 * fps;
  const GROUPED_END = TITLE_END + 8 * fps;
  const PODIUM_END = GROUPED_END + 6 * fps;
  const FINAL_END = PODIUM_END + 8 * fps;
  return (
    <AbsoluteFill style={{ background: `linear-gradient(180deg, ${props.backgroundTop} 0%, ${props.backgroundBottom} 100%)` }}>
      <BackgroundGrid color="#3a4a78" />
      <Sequence from={0} durationInFrames={TITLE_END} layout="none">
        <TitleScene props={props} />
      </Sequence>
      <Sequence from={TITLE_END} durationInFrames={GROUPED_END - TITLE_END} layout="none">
        <GroupedChart props={props} startFrame={TITLE_END} />
      </Sequence>
      <Sequence from={GROUPED_END} durationInFrames={PODIUM_END - GROUPED_END} layout="none">
        <LeaderboardPodium props={props} startFrame={GROUPED_END} />
      </Sequence>
      <Sequence from={PODIUM_END} durationInFrames={FINAL_END - PODIUM_END} layout="none">
        <FinalRanking props={props} />
      </Sequence>
    </AbsoluteFill>
  );
};

export { aiBenchmarkMeta } from './meta';
