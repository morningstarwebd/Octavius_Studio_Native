/**
 * color-workspace/creative.tsx — Creative section
 * Uses shared ControlRow, SubSection, ColorWheel from color-controls.tsx
 */

import { ControlRow, SubSection, ColorWheel } from "../components/color-controls";
import { CREATIVE_LOOK_OPTIONS, COLOR_SPACE_OPTIONS } from "../../engine/lumetri-types";

interface CreativeProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

export function Creative({ params, onUpdate }: CreativeProps) {
  const adjustments = (params.adjustments || {}) as Record<string, unknown>;
  const tint = (params.tint || {}) as Record<string, unknown>;
  const shadowTint = (tint.shadowTint || {}) as Record<string, unknown>;
  const highlightTint = (tint.highlightTint || {}) as Record<string, unknown>;
  const enabled = true;

  const getNum = (obj: Record<string, unknown>, key: string, fallback: number) =>
    typeof obj[key] === "number" ? (obj[key] as number) : fallback;

  return (
    <div className="space-y-2">
      <SubSection
        title="Creative"
        active={enabled}
        onActiveChange={(v) => onUpdate("enabled", v)}
        onReset={() => {
          onUpdate("adjustments", {});
          onUpdate("tint", {});
          onUpdate("look", undefined);
        }}
      >
        <div className="flex items-center gap-2 py-1">
          <span className="text-[9px] text-muted-foreground w-16">Look</span>
          <select
            className="flex-1 h-5 text-[9px] bg-background border border-border/50 rounded px-1"
            value={(params.look as string) || "none"}
            onChange={(e) => onUpdate("look", e.target.value === "none" ? undefined : e.target.value)}
          >
            <option value="none">None</option>
            {CREATIVE_LOOK_OPTIONS.map((look) => (
              <option key={look.value} value={look.value}>{look.label}</option>
            ))}
          </select>
        </div>

        <div className="flex items-center gap-2 py-1">
          <span className="text-[9px] text-muted-foreground w-16">Color Space</span>
          <select
            className="flex-1 h-5 text-[9px] bg-background border border-border/50 rounded px-1"
            value={(params.colorSpace as string) || "rec709"}
            onChange={(e) => onUpdate("colorSpace", e.target.value)}
          >
            {COLOR_SPACE_OPTIONS.map((cs) => (
              <option key={cs.value} value={cs.value}>{cs.label}</option>
            ))}
          </select>
        </div>

        <ControlRow label="Intensity" value={getNum(adjustments, "intensity", 100)} onChange={(v) => onUpdate("adjustments.intensity", v)} min={0} max={100} onReset={() => onUpdate("adjustments.intensity", 100)} />

        <div className="border-t border-border/20 my-2" />

        <ControlRow label="Faded Film" value={getNum(adjustments, "fadedFilm", 0)} onChange={(v) => onUpdate("adjustments.fadedFilm", v)} onReset={() => onUpdate("adjustments.fadedFilm", 0)} />
        <ControlRow label="Sharpen" value={getNum(adjustments, "sharpen", 0)} onChange={(v) => onUpdate("adjustments.sharpen", v)} min={0} max={100} onReset={() => onUpdate("adjustments.sharpen", 0)} />
        <ControlRow label="Vibrance" value={getNum(adjustments, "vibrance", 0)} onChange={(v) => onUpdate("adjustments.vibrance", v)} onReset={() => onUpdate("adjustments.vibrance", 0)} />
        <ControlRow label="Saturation" value={getNum(adjustments, "saturation", 0)} onChange={(v) => onUpdate("adjustments.saturation", v)} onReset={() => onUpdate("adjustments.saturation", 0)} />

        <div className="border-t border-border/20 my-2" />

        <div className="flex justify-around py-2">
          <div className="flex flex-col items-center gap-1">
            <span className="text-[8px] text-muted-foreground">Shadow Tint</span>
            <ColorWheel
              value={{ r: getNum(shadowTint, "r", 0), g: getNum(shadowTint, "g", 0), b: getNum(shadowTint, "b", 0) }}
              onChange={(c) => {
                onUpdate("tint.shadowTint.r", c.r);
                onUpdate("tint.shadowTint.g", c.g);
                onUpdate("tint.shadowTint.b", c.b);
              }}
              size={100}
              outerRing
              ringRotation={180}
            />
          </div>
          <div className="flex flex-col items-center gap-1">
            <span className="text-[8px] text-muted-foreground">Highlight Tint</span>
            <ColorWheel
              value={{ r: getNum(highlightTint, "r", 0), g: getNum(highlightTint, "g", 0), b: getNum(highlightTint, "b", 0) }}
              onChange={(c) => {
                onUpdate("tint.highlightTint.r", c.r);
                onUpdate("tint.highlightTint.g", c.g);
                onUpdate("tint.highlightTint.b", c.b);
              }}
              size={100}
              outerRing
              ringRotation={180}
            />
          </div>
        </div>

        <ControlRow label="Tint Balance" value={getNum(tint, "balance", 0)} onChange={(v) => onUpdate("tint.balance", v)} onReset={() => onUpdate("tint.balance", 0)} />
      </SubSection>
    </div>
  );
}
