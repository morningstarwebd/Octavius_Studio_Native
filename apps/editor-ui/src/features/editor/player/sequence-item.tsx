import React from "react";
import type {
  IAudio,
  ICaption,
  IHillAudioBars,
  IIllustration,
  IImage,
  ITrackItem,
  ILinealAudioBars,
  IProgressBar,
  IProgressFrame,
  IRadialAudioBars,
  IShape,
  IText,
  IVideo,
  IWaveAudioBars
} from "@/features/editor/types";
import {
  AdjustmentLayer,
  Audio,
  Caption,
  HillAudioBars,
  Illustration,
  Image,
  LinealAudioBars,
  MotionGraphic,
  ProgressBar,
  ProgressFrame,
  RadialAudioBars,
  Shape,
  Text,
  Video,
  WaveAudioBars
} from "./items";
import { ColorMatte } from "./items/color-matte";
import { SequenceItemOptions } from "./base-sequence";

export const SequenceItem: Record<string, React.ComponentType<any>> = {
  adjustment: AdjustmentLayer,
  text: Text,
  caption: Caption,
  shape: Shape,
  video: Video,
  audio: Audio,
  image: Image,
  colormatte: ColorMatte,
  illustration: Illustration,
  progressBar: ProgressBar,
  linealAudioBars: LinealAudioBars,
  waveAudioBars: WaveAudioBars,
  hillAudioBars: HillAudioBars,
  progressFrame: ProgressFrame,
  radialAudioBars: RadialAudioBars,
  "motion-graphic": MotionGraphic,
};

export interface SequenceItemRendererProps {
  item: ITrackItem;
  options: SequenceItemOptions;
}

function SequenceItemRendererInner({ item, options }: SequenceItemRendererProps) {
  const Component = SequenceItem[item.type];
  if (!Component) {
    console.warn("No component found for type:", item.type);
    return null;
  }
  // Disabled clips render nothing. IMPORTANT: we unmount the item subtree
  // here instead of letting the item early-return internally — item
  // components invoke BaseSequence() as a plain function, so BaseSequence's
  // hooks become part of the item's own hook list. An enabled→disabled
  // toggle that early-returns inside the item would drop those hooks and
  // crash with "Rendered fewer hooks than expected". Swapping the subtree
  // to null guarantees a clean unmount/remount cycle instead.
  if ((item.details as { enabled?: boolean } | undefined)?.enabled === false) {
    return null;
  }
  return <Component item={item} options={options} />;
}

export const SequenceItemRenderer = React.memo(SequenceItemRendererInner) as React.FC<SequenceItemRendererProps>;