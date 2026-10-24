import React from "react";
import { EffectSection } from "../../components/effect-section";
import { PropertyRow } from "../../effect-controls-panel";
import type { Clip } from "../../../engine/engine-core";

interface AdjustmentsCropSectionProps {
  activeClip: Clip;
  clipId: string;
  clipLocalTime: number;
  details: Record<string, any>;
  volumeValue: number;
  dispatchEditRaf: (property: string, value: any) => void;
  handleVolumeChangeRaf: (v: number) => void;
  handleAdjustment: (key: string, value: number) => void;
}

export const AdjustmentsSection: React.FC<{
  clipId: string;
  clipLocalTime: number;
  details: Record<string, any>;
  handleAdjustment: (key: string, value: number) => void;
}> = ({ clipId, clipLocalTime, details, handleAdjustment }) => (
  <EffectSection title="Adjustments" defaultOpen={false}>
    <PropertyRow
      clipId={clipId}
      property="blur"
      label="Blur"
      value={details.blur ?? 0}
      min={0}
      max={100}
      step={1}
      currentTimeMs={clipLocalTime}
      onChange={(v) => handleAdjustment("blur", v)}
    />
    <PropertyRow
      clipId={clipId}
      property="brightness"
      label="Brightness"
      value={details.brightness ?? 100}
      min={0}
      max={200}
      step={1}
      unit="%"
      currentTimeMs={clipLocalTime}
      onChange={(v) => handleAdjustment("brightness", v)}
    />
    <PropertyRow
      clipId={clipId}
      property="contrast"
      label="Contrast"
      value={details.contrast ?? 100}
      min={0}
      max={200}
      step={1}
      unit="%"
      currentTimeMs={clipLocalTime}
      onChange={(v) => handleAdjustment("contrast", v)}
    />
    <PropertyRow
      clipId={clipId}
      property="saturation"
      label="Saturation"
      value={details.saturation ?? 100}
      min={0}
      max={200}
      step={1}
      unit="%"
      currentTimeMs={clipLocalTime}
      onChange={(v) => handleAdjustment("saturation", v)}
    />
  </EffectSection>
);

export const AudioSection: React.FC<{
  clipId: string;
  clipLocalTime: number;
  volumeValue: number;
  handleVolumeChangeRaf: (v: number) => void;
}> = ({ clipId, clipLocalTime, volumeValue, handleVolumeChangeRaf }) => (
  <EffectSection title="Audio" defaultOpen>
    <PropertyRow
      clipId={clipId}
      property="volume"
      label="Volume"
      value={volumeValue}
      min={0}
      max={200}
      step={1}
      unit="%"
      currentTimeMs={clipLocalTime}
      onChange={handleVolumeChangeRaf}
    />
  </EffectSection>
);

export const CropSection: React.FC<{
  clipId: string;
  clipLocalTime: number;
  details: Record<string, any>;
  dispatchEditRaf: (property: string, value: any) => void;
}> = ({ clipId, clipLocalTime, details, dispatchEditRaf }) => (
  <EffectSection title="Crop" defaultOpen={false}>
    <PropertyRow
      clipId={clipId}
      property="cropLeft"
      label="Left"
      value={details.cropLeft ?? 0}
      min={0}
      max={100}
      step={1}
      unit="%"
      currentTimeMs={clipLocalTime}
      onChange={(v) => dispatchEditRaf("cropLeft", v)}
    />
    <PropertyRow
      clipId={clipId}
      property="cropRight"
      label="Right"
      value={details.cropRight ?? 0}
      min={0}
      max={100}
      step={1}
      unit="%"
      currentTimeMs={clipLocalTime}
      onChange={(v) => dispatchEditRaf("cropRight", v)}
    />
    <PropertyRow
      clipId={clipId}
      property="cropTop"
      label="Top"
      value={details.cropTop ?? 0}
      min={0}
      max={100}
      step={1}
      unit="%"
      currentTimeMs={clipLocalTime}
      onChange={(v) => dispatchEditRaf("cropTop", v)}
    />
    <PropertyRow
      clipId={clipId}
      property="cropBottom"
      label="Bottom"
      value={details.cropBottom ?? 0}
      min={0}
      max={100}
      step={1}
      unit="%"
      currentTimeMs={clipLocalTime}
      onChange={(v) => dispatchEditRaf("cropBottom", v)}
    />
  </EffectSection>
);
