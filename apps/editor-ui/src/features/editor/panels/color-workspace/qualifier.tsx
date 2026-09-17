/**
 * qualifier.tsx
 *
 * Qualifier (HSL secondary-style selection + mask controls) shown
 * when the "Qualifier" tool is active. Operates on the global grading
 * params namespace.
 */
import { ControlRow, SubSection, ColorWheel } from "../components/color-controls";

interface QualifierProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

function getNum(obj: Record<string, unknown>, key: string, fallback: number) {
  return typeof obj[key] === "number" ? (obj[key] as number) : fallback;
}

export function Qualifier({ params, onUpdate }: QualifierProps) {
  const qual = (params.qualifier || {}) as Record<string, unknown>;
  const range = (qual.range || {}) as Record<string, unknown>;
  const refine = (qual.refine || {}) as Record<string, unknown>;
  const correction = (qual.correction || {}) as Record<string, unknown>;
  const correctionColor = (correction.color || { r: 0, g: 0, b: 0 }) as Record<string, unknown>;
  const enabled = true;

  return (
    <div className="space-y-2 p-2">
      <SubSection
        title="Qualifier"
        active={enabled}
        onActiveChange={(v) => onUpdate("qualifier.enabled", v)}
        onReset={() => onUpdate("qualifier", {})}
      >
        <div className="text-[9px] font-medium text-muted-foreground">HSL Range</div>
        <ControlRow
          label="Hue"
          value={getNum(range, "hue", 0)}
          onChange={(v) => onUpdate("qualifier.range.hue", v)}
          min={0}
          max={360}
          onReset={() => onUpdate("qualifier.range.hue", 0)}
        />
        <ControlRow
          label="Sat"
          value={getNum(range, "sat", 50)}
          onChange={(v) => onUpdate("qualifier.range.sat", v)}
          min={0}
          max={100}
          onReset={() => onUpdate("qualifier.range.sat", 50)}
        />
        <ControlRow
          label="Luma"
          value={getNum(range, "luma", 50)}
          onChange={(v) => onUpdate("qualifier.range.luma", v)}
          min={0}
          max={100}
          onReset={() => onUpdate("qualifier.range.luma", 50)}
        />

        <div className="border-t border-border/20 my-2" />
        <div className="text-[9px] font-medium text-muted-foreground">Mask</div>
        <ControlRow
          label="Strength"
          value={getNum(qual, "strength", 100)}
          onChange={(v) => onUpdate("qualifier.strength", v)}
          min={0}
          max={100}
          onReset={() => onUpdate("qualifier.strength", 100)}
        />
        <ControlRow
          label="Denoise"
          value={getNum(refine, "denoise", 0)}
          onChange={(v) => onUpdate("qualifier.refine.denoise", v)}
          min={0}
          max={100}
          onReset={() => onUpdate("qualifier.refine.denoise", 0)}
        />
        <ControlRow
          label="Blur"
          value={getNum(refine, "blur", 0)}
          onChange={(v) => onUpdate("qualifier.refine.blur", v)}
          min={0}
          max={100}
          onReset={() => onUpdate("qualifier.refine.blur", 0)}
        />

        <div className="border-t border-border/20 my-2" />
        <div className="text-[9px] font-medium text-muted-foreground">Correction</div>
        <div className="flex justify-center py-2">
          <ColorWheel
            value={{
              r: getNum(correctionColor, "r", 0),
              g: getNum(correctionColor, "g", 0),
              b: getNum(correctionColor, "b", 0),
            }}
            onChange={(c) => {
              onUpdate("qualifier.correction.color.r", c.r);
              onUpdate("qualifier.correction.color.g", c.g);
              onUpdate("qualifier.correction.color.b", c.b);
            }}
            outerRing
          />
        </div>
        <ControlRow
          label="Temperature"
          value={getNum(correction, "temperature", 0)}
          onChange={(v) => onUpdate("qualifier.correction.temperature", v)}
          onReset={() => onUpdate("qualifier.correction.temperature", 0)}
        />
        <ControlRow
          label="Tint"
          value={getNum(correction, "tint", 0)}
          onChange={(v) => onUpdate("qualifier.correction.tint", v)}
          onReset={() => onUpdate("qualifier.correction.tint", 0)}
        />
        <ControlRow
          label="Contrast"
          value={getNum(correction, "contrast", 0)}
          onChange={(v) => onUpdate("qualifier.correction.contrast", v)}
          onReset={() => onUpdate("qualifier.correction.contrast", 0)}
        />
        <ControlRow
          label="Saturation"
          value={getNum(correction, "saturation", 0)}
          onChange={(v) => onUpdate("qualifier.correction.saturation", v)}
          onReset={() => onUpdate("qualifier.correction.saturation", 0)}
        />

        <div className="flex items-center gap-2 py-1">
          <input
            type="checkbox"
            checked={!!qual.viewMask}
            onChange={(e) => onUpdate("qualifier.viewMask", e.target.checked)}
            className="w-3 h-3"
          />
          <span className="text-[9px] text-muted-foreground">View Mask</span>
        </div>
      </SubSection>
    </div>
  );
}
