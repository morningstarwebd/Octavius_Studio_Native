/**
 * lut-tool.tsx
 *
 * LUT selection tool. Reuses the existing INPUT_LUT_OPTIONS / CREATIVE_LOOK_OPTIONS
 * option lists. Includes a Creative LUT and a per-clip LUT field as well as
 * an intensity slider.
 */
import { ControlRow, SubSection } from "../components/color-controls";
import { INPUT_LUT_OPTIONS, CREATIVE_LOOK_OPTIONS } from "../../engine/lumetri-types";

interface LUTToolProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

function getNum(obj: Record<string, unknown>, key: string, fallback: number) {
  return typeof obj[key] === "number" ? (obj[key] as number) : fallback;
}

export function LUTTool({ params, onUpdate }: LUTToolProps) {
  const lut = (params.lut || {}) as Record<string, unknown>;
  const enabled = true;

  return (
    <div className="space-y-2 p-2">
      <SubSection
        title="LUT"
        active={enabled}
        onActiveChange={(v) => onUpdate("lut.enabled", v)}
        onReset={() => onUpdate("lut", {})}
      >
        <div className="flex items-center gap-2 py-1">
          <span className="text-[9px] text-muted-foreground w-16">Input LUT</span>
          <select
            className="flex-1 h-5 text-[9px] bg-background border border-border/50 rounded px-1"
            value={(lut.input as string) || "none"}
            onChange={(e) => onUpdate("lut.input", e.target.value === "none" ? undefined : e.target.value)}
          >
            <option value="none">None</option>
            {INPUT_LUT_OPTIONS.map((l) => (
              <option key={l.value} value={l.value}>{l.label}</option>
            ))}
          </select>
        </div>
        <div className="flex items-center gap-2 py-1">
          <span className="text-[9px] text-muted-foreground w-16">Creative</span>
          <select
            className="flex-1 h-5 text-[9px] bg-background border border-border/50 rounded px-1"
            value={(lut.creative as string) || "none"}
            onChange={(e) => onUpdate("lut.creative", e.target.value === "none" ? undefined : e.target.value)}
          >
            <option value="none">None</option>
            {CREATIVE_LOOK_OPTIONS.map((l) => (
              <option key={l.value} value={l.value}>{l.label}</option>
            ))}
          </select>
        </div>
        <ControlRow
          label="Intensity"
          value={getNum(lut, "intensity", 1)}
          onChange={(v) => onUpdate("lut.intensity", v)}
          min={0}
          max={1}
          step={0.01}
          onReset={() => onUpdate("lut.intensity", 1)}
        />
        <div className="flex items-center gap-2 py-1">
          <input
            type="checkbox"
            checked={!!lut.skinTone}
            onChange={(e) => onUpdate("lut.skinTone", e.target.checked)}
            className="w-3 h-3"
          />
          <span className="text-[9px] text-muted-foreground">Skin Tone Protection</span>
        </div>
      </SubSection>
    </div>
  );
}
