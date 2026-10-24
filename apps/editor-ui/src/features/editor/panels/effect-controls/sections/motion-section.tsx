import React from "react";
import { Input } from "@/components/ui/input";
import { EffectSection } from "../../components/effect-section";
import { PropertyRow } from "../../effect-controls-panel";
import type { Clip } from "../../../engine/engine-core";

interface MotionSectionProps {
  activeClip: Clip;
  clipId: string;
  clipLocalTime: number;
  details: Record<string, any>;
  dispatchEditRaf: (property: string, value: any) => void;
  dispatchTransformRaf: (transformUpdate: Record<string, any>) => void;
}

export const ColormatteSection: React.FC<{
  details: Record<string, any>;
  dispatchEditRaf: (property: string, value: any) => void;
}> = ({ details, dispatchEditRaf }) => (
  <EffectSection title="Color" defaultOpen>
    <div className="flex items-center gap-2 px-3 py-2">
      <input
        type="color"
        value={typeof details.color === "string" ? details.color : "#3B82F6"}
        onChange={(e) => dispatchEditRaf("color", e.target.value)}
        className="w-10 h-8 rounded border border-border/40 cursor-pointer bg-transparent"
      />
      <Input
        value={typeof details.color === "string" ? details.color : "#3B82F6"}
        onChange={(e) => dispatchEditRaf("color", e.target.value)}
        className="flex-1 h-8 text-xs font-mono"
      />
    </div>
  </EffectSection>
);

export const MotionSection: React.FC<MotionSectionProps> = ({
  activeClip,
  clipId,
  clipLocalTime,
  details,
  dispatchEditRaf,
  dispatchTransformRaf,
}) => (
  <EffectSection title="Motion" defaultOpen>
    <PropertyRow
      clipId={clipId}
      property="positionX"
      label="Position X"
      value={activeClip.transform?.x ?? details.left ?? 0}
      min={-4000}
      max={4000}
      step={1}
      unit="px"
      currentTimeMs={clipLocalTime}
      onChange={(v) => {
        dispatchEditRaf("left", v);
        dispatchTransformRaf({ x: v });
      }}
    />
    <PropertyRow
      clipId={clipId}
      property="positionY"
      label="Position Y"
      value={activeClip.transform?.y ?? details.top ?? 0}
      min={-4000}
      max={4000}
      step={1}
      unit="px"
      currentTimeMs={clipLocalTime}
      onChange={(v) => {
        dispatchEditRaf("top", v);
        dispatchTransformRaf({ y: v });
      }}
    />
    <PropertyRow
      clipId={clipId}
      property="scale"
      label="Scale"
      value={
        activeClip.transform?.scaleX !== undefined
          ? activeClip.transform.scaleX * 100
          : details.scale !== undefined
          ? Number(details.scale)
          : 100
      }
      min={1}
      max={500}
      step={1}
      unit="%"
      currentTimeMs={clipLocalTime}
      onChange={(v) => {
        const scaleFactor = v / 100;
        dispatchTransformRaf({ scaleX: scaleFactor, scaleY: scaleFactor });
        dispatchEditRaf("scale", v);
      }}
    />
    <PropertyRow
      clipId={clipId}
      property="rotation"
      label="Rotation"
      value={activeClip.transform?.rotate ?? details.rotate ?? 0}
      min={-360}
      max={360}
      step={1}
      unit="°"
      currentTimeMs={clipLocalTime}
      onChange={(v) => {
        dispatchEditRaf("rotate", v);
        dispatchTransformRaf({ rotate: v });
      }}
    />
    <PropertyRow
      clipId={clipId}
      property="anchorX"
      label="Anchor X"
      value={activeClip.transform?.anchorX !== undefined ? activeClip.transform.anchorX * 100 : 50}
      min={0}
      max={100}
      step={1}
      unit="%"
      currentTimeMs={clipLocalTime}
      onChange={(v) => {
        dispatchTransformRaf({ anchorX: v / 100 });
        dispatchEditRaf("anchorX", v / 100);
      }}
    />
    <PropertyRow
      clipId={clipId}
      property="anchorY"
      label="Anchor Y"
      value={activeClip.transform?.anchorY !== undefined ? activeClip.transform.anchorY * 100 : 50}
      min={0}
      max={100}
      step={1}
      unit="%"
      currentTimeMs={clipLocalTime}
      onChange={(v) => {
        dispatchTransformRaf({ anchorY: v / 100 });
        dispatchEditRaf("anchorY", v / 100);
      }}
    />
  </EffectSection>
);
