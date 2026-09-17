import React, { useMemo } from 'react';
import { Noise } from '../../primitives/noise';
import {
  figureStrokes,
  constructionOrder,
  type Stroke,
} from './figure';
import type { LivingSilhouetteProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

const toPath = (points: Array<[number, number]>, width: number, height: number) => {
  if (points.length === 0) return '';
  let d = '';
  for (let i = 0; i < points.length; i++) {
    const [x, y] = points[i];
    d += (i === 0 ? 'M' : 'L') + (x * width).toFixed(2) + ' ' + (y * height).toFixed(2) + ' ';
  }
  return d.trim();
};

const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);

const regionProgress = (
  region: Stroke['region'],
  entryFrames: number,
  frame: number,
): number => {
  const order = constructionOrder;
  const idx = order.indexOf(region);
  if (idx < 0) return 1;
  const slice = entryFrames / order.length;
  const start = idx * slice;
  const rampFrames = Math.max(8, slice * 0.6);
  return clamp01((frame - start) / rampFrames);
};

const frameMap = (
  variant: Variant,
  width: number,
  height: number,
  props: LivingSilhouetteProps,
) => {
  const margin = 0.1;
  let figureScale: number;
  let anchor: { x: number; y: number };
  if (variant === 'square') {
    figureScale = 0.92;
    anchor = { x: 0.5, y: 0.55 };
  } else if (variant === 'vertical') {
    figureScale = 0.78;
    anchor = { x: 0.5, y: 0.52 };
  } else {
    figureScale = 0.78;
    anchor = { x: 0.42, y: 0.58 };
  }
  const drawW = width * (1 - margin * 2);
  const drawH = height * (1 - margin * 2);
  const finalScale = figureScale * props.figureScale;
  const fw = drawW * finalScale;
  const fh = drawH * finalScale;
  const ox = width * anchor.x - fw / 2 + props.figureOffsetX * width;
  const oy = height * anchor.y - fh / 2 + props.figureOffsetY * height;
  return {
    map: (u: [number, number]): [number, number] => [ox + u[0] * fw, oy + u[1] * fh],
  };
};

export const LivingFigure: React.FC<{
  variant: Variant;
  width: number;
  height: number;
  frame: number;
  fps: number;
  entryFrames: number;
  exitFrames: number;
  exitStart: number;
  props: LivingSilhouetteProps;
}> = ({ variant, width, height, frame, fps, entryFrames, exitFrames, exitStart, props }) => {
  const noiseMap = useMemo(() => {
    const m: Record<string, Noise> = {};
    for (const r of constructionOrder) {
      m[r] = new Noise(stringSeed(r));
    }
    return m;
  }, []);

  const fm = frameMap(variant, width, height, props);
  const tBase = (frame / fps) * props.swaySpeed;
  const tMicro = frame * 0.08;

  const camZoom = 1 + (props.zoomAmount * 0.03) * (frame / (entryFrames + props.holdDurationSeconds * fps + exitFrames));
  const camDriftX = props.driftSpeed * 0.004 * Math.sin(tBase * 0.6);
  const camDriftY = props.driftSpeed * 0.004 * Math.cos(tBase * 0.45 + 1.1);
  const breath = 1 + Math.sin(tBase * 0.9) * 0.006 * props.breathingIntensity;
  const sway = Math.sin(tBase * 0.5 + 0.4) * 0.6 * props.swaySpeed;
  const figRot = (props.figureRotation + sway) * (Math.PI / 180);

  const paths: Array<{ d: string; key: number; weight: number; opacity: number }> = [];
  for (let s = 0; s < figureStrokes.length; s++) {
    const stroke = figureStrokes[s];
    const inst = (stroke.instability ?? 0.5) * props.instabilityAmount * props.edgeInstability;
    const jx = (props.jitterIntensity * inst * 0.012) * width;
    const jy = (props.jitterIntensity * inst * 0.012) * height;
    const noise = noiseMap[stroke.region];
    const regionT = constructionOrder.indexOf(stroke.region);
    const phase = s * 0.37 + regionT * 1.7;
    const rp = regionProgress(stroke.region, entryFrames, frame);
    if (rp <= 0.001 && frame < entryFrames) continue;
    const exitRegion = constructionOrder.length - 1 - regionT;
    const slice = exitFrames / constructionOrder.length;
    const exitStartRegion = exitStart + exitRegion * slice;
    const exitRamp = Math.max(8, slice * 0.6);
    const localExit = clamp01((frame - exitStartRegion) / exitRamp);
    if (frame > exitStart && localExit >= 0.999) continue;
    const newPts: Array<[number, number]> = [];
    for (let p = 0; p < stroke.points.length; p++) {
      const pt = stroke.points[p];
      const nx = noise.perlin2(pt[0] * 1.6 + phase, tBase * 0.3 + pt[1] * 1.2);
      const ny = noise.perlin2(pt[1] * 1.6 + phase + 5.1, tBase * 0.3 + pt[0] * 1.2);
      const mx = Math.sin(tMicro + phase * 3.0 + p * 1.3) * 0.4;
      const my = Math.cos(tMicro + phase * 2.7 + p * 1.1) * 0.4;
      const px = pt[0] * width + (nx + mx * 0.3) * jx;
      const py = pt[1] * height + (ny + my * 0.3) * jy;
      newPts.push(fm.map([px / width, py / height]));
    }
    const visibleCount = Math.max(2, Math.floor(newPts.length * rp));
    if (visibleCount < 2) continue;
    const visiblePts = newPts.slice(0, visibleCount);
    const breathOp = 0.92 + 0.08 * Math.sin(tBase * 1.7 + phase);
    const redrawT = (frame * 0.05 * props.redrawSpeed + phase) % 1;
    const redraw = redrawT < 0.08 ? redrawT / 0.08 : redrawT > 0.92 ? (1 - redrawT) / 0.08 : 1;
    const op = clamp01(breathOp * redraw) * (1 - localExit) * props.figureOpacity;
    if (op <= 0.02) continue;
    paths.push({
      d: toPath(visiblePts, 1, 1),
      key: s,
      weight: (stroke.weight ?? 1) * props.strokeThickness,
      opacity: op,
    });
  }

  const baseStrokeWidth = Math.max(1.2, width * 0.0028);

  return (
    <g
      transform={
        'translate(' +
        (width / 2 + camDriftX * width) +
        ' ' +
        (height / 2 + camDriftY * height) +
        ') ' +
        'scale(' + camZoom + ') ' +
        'translate(' + (-width / 2) + ' ' + (-height / 2) + ') ' +
        'translate(' + width / 2 + ' ' + height / 2 + ') ' +
        'scale(' + breath + ') ' +
        'rotate(' + figRot + ') ' +
        'translate(' + (-width / 2) + ' ' + (-height / 2) + ')'
      }
    >
      {paths.map((p) => (
        <path
          key={p.key}
          d={p.d}
          stroke={props.inkColor}
          strokeWidth={baseStrokeWidth * p.weight}
          strokeLinecap="round"
          strokeLinejoin="round"
          fill="none"
          opacity={p.opacity}
        />
      ))}
    </g>
  );
};

function stringSeed(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}
