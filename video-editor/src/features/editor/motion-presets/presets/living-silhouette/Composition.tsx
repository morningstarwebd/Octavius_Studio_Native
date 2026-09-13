import React from 'react';
import {
  AbsoluteFill,
  useCurrentFrame,
  useVideoConfig,
} from 'remotion';
import { LivingFigure } from './LivingFigure';
import { PaperLayer } from './PaperLayer';
import type { LivingSilhouetteProps } from './schema';

type Variant = 'square' | 'vertical' | 'landscape';

const Composition: React.FC<LivingSilhouetteProps & { variant?: Variant }> = (props) => {
  const variant: Variant = props.variant ?? 'square';
  const frame = useCurrentFrame();
  const { fps, width, height, durationInFrames } = useVideoConfig();

  const entryFrames = Math.round(props.entryDurationSeconds * fps);
  const exitFrames = Math.round(props.exitDurationSeconds * fps);
  const holdFrames = Math.round(props.holdDurationSeconds * fps);
  const exitStart = Math.min(durationInFrames - exitFrames, entryFrames + holdFrames);

  return (
    <AbsoluteFill style={{ backgroundColor: props.paperColor }}>
      <svg width={width} height={height} viewBox={'0 0 ' + width + ' ' + height} style={{ position: 'absolute', inset: 0 }}>
        <PaperLayer width={width} height={height} props={props} />
        <LivingFigure
          variant={variant}
          width={width}
          height={height}
          frame={frame}
          fps={fps}
          entryFrames={entryFrames}
          exitFrames={exitFrames}
          exitStart={exitStart}
          props={props}
        />
      </svg>
    </AbsoluteFill>
  );
};

export const LivingSilhouetteSquare: React.FC<LivingSilhouetteProps> = (p) => (
  <Composition {...p} variant="square" />
);
export const LivingSilhouetteVertical: React.FC<LivingSilhouetteProps> = (p) => (
  <Composition {...p} variant="vertical" />
);
export const LivingSilhouetteLandscape: React.FC<LivingSilhouetteProps> = (p) => (
  <Composition {...p} variant="landscape" />
);
