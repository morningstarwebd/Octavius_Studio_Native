/**
 * color-workspace/basic-correction.tsx — Basic Correction section
 * Uses shared ControlRow, SubSection from color-controls.tsx
 */

import { ControlRow, SubSection } from "../components/color-controls";
import { INPUT_LUT_OPTIONS } from "../../engine/lumetri-types";

interface BasicCorrectionProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

export function BasicCorrection({ params, onUpdate }: BasicCorrectionProps) {
  const wb = (params.whiteBalance || {}) as Record<string, unknown>;
  const light = (params.light || {}) as Record<string, unknown>;
  const enabled = true;

  const getNum = (obj: Record<string, unknown>, key: string, fallback: number) =>
    typeof obj[key] === "number" ? (obj[key] as number) : fallback;

  return (
    <div className="space-y-2">
      {/* Input LUT */}
      <div className="flex items-center gap-2 py-1">
        <span className="text-[9px] text-muted-foreground w-16">Input LUT</span>
        <select
          className="flex-1 h-5 text-[9px] bg-background border border-border/50 rounded px-1"
          value={(params.inputLUT as string) || "none"}
          onChange={(e) => onUpdate("inputLUT", e.target.value === "none" ? undefined : e.target.value)}
        >
          <option value="none">None</option>
          {INPUT_LUT_OPTIONS.map((lut) => (
            <option key={lut.value} value={lut.value}>{lut.label}</option>
          ))}
        </select>
      </div>

      <SubSection
        title="White Balance"
        active={enabled}
        onActiveChange={(v) => onUpdate("enabled", v)}
        onReset={() => {
          onUpdate("whiteBalance.temperature", 0);
          onUpdate("whiteBalance.tint", 0);
          onUpdate("whiteBalance.saturation", 100);
        }}
      >
        <ControlRow label="Temperature" value={getNum(wb, "temperature", 0)} onChange={(v) => onUpdate("whiteBalance.temperature", v)} onReset={() => onUpdate("whiteBalance.temperature", 0)} />
        <ControlRow label="Tint" value={getNum(wb, "tint", 0)} onChange={(v) => onUpdate("whiteBalance.tint", v)} onReset={() => onUpdate("whiteBalance.tint", 0)} />
        <ControlRow label="Saturation" value={getNum(wb, "saturation", 100)} onChange={(v) => onUpdate("whiteBalance.saturation", v)} min={0} max={200} onReset={() => onUpdate("whiteBalance.saturation", 100)} />
      </SubSection>

      <SubSection
        title="Light"
        active={enabled}
        onActiveChange={(v) => onUpdate("enabled", v)}
        onReset={() => {
          onUpdate("light.exposure", 0);
          onUpdate("light.contrast", 0);
          onUpdate("light.highlights", 0);
          onUpdate("light.shadows", 0);
          onUpdate("light.whites", 0);
          onUpdate("light.blacks", 0);
        }}
      >
        <ControlRow label="Exposure" value={getNum(light, "exposure", 0)} onChange={(v) => onUpdate("light.exposure", v)} min={-5} max={5} step={0.1} onReset={() => onUpdate("light.exposure", 0)} />
        <ControlRow label="Contrast" value={getNum(light, "contrast", 0)} onChange={(v) => onUpdate("light.contrast", v)} onReset={() => onUpdate("light.contrast", 0)} />
        <ControlRow label="Highlights" value={getNum(light, "highlights", 0)} onChange={(v) => onUpdate("light.highlights", v)} onReset={() => onUpdate("light.highlights", 0)} />
        <ControlRow label="Shadows" value={getNum(light, "shadows", 0)} onChange={(v) => onUpdate("light.shadows", v)} onReset={() => onUpdate("light.shadows", 0)} />
        <ControlRow label="Whites" value={getNum(light, "whites", 0)} onChange={(v) => onUpdate("light.whites", v)} onReset={() => onUpdate("light.whites", 0)} />
        <ControlRow label="Blacks" value={getNum(light, "blacks", 0)} onChange={(v) => onUpdate("light.blacks", v)} onReset={() => onUpdate("light.blacks", 0)} />
      </SubSection>
    </div>
  );
}
