/**
 * color-workspace/hsl-secondary.tsx — HSL Secondary section
 * Uses shared ControlRow, SubSection, ColorWheel from color-controls.tsx
 */

import { SubSection, ControlRow, ColorWheel } from "../components/color-controls";

interface HSLSecondaryProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

export function HSLSecondary({ params, onUpdate }: HSLSecondaryProps) {
  const enabled = true;
  const keyParams = (params.key || {}) as Record<string, unknown>;
  const hslRange = (keyParams.hsl || {}) as Record<string, unknown>;
  const refine = (params.refine || {}) as Record<string, unknown>;
  const correction = (params.correction || {}) as Record<string, unknown>;
  const correctionColor = (correction.color || {}) as Record<string, unknown>;

  const getNum = (obj: Record<string, unknown>, key: string, fallback: number) =>
    typeof obj[key] === "number" ? (obj[key] as number) : fallback;

  return (
    <div className="space-y-2">
      <SubSection
        title="HSL Secondary"
        active={enabled}
        onActiveChange={(v) => onUpdate("enabled", v)}
        onReset={() => onUpdate("key", {})}
      >
        <div className="space-y-1 mb-2">
          <span className="text-[8px] text-muted-foreground font-medium">HSL Range</span>
          <ControlRow label="Hue" value={getNum(hslRange, "h", 0)} onChange={(v) => onUpdate("key.hsl.h", v)} min={0} max={360} onReset={() => onUpdate("key.hsl.h", 0)} />
          <ControlRow label="Saturation" value={getNum(hslRange, "s", 50)} onChange={(v) => onUpdate("key.hsl.s", v)} min={0} max={100} onReset={() => onUpdate("key.hsl.s", 50)} />
          <ControlRow label="Luminance" value={getNum(hslRange, "l", 50)} onChange={(v) => onUpdate("key.hsl.l", v)} min={0} max={100} onReset={() => onUpdate("key.hsl.l", 50)} />
        </div>

        <div className="border-t border-border/20 pt-2 space-y-1">
          <span className="text-[8px] text-muted-foreground font-medium">Refine</span>
          <ControlRow label="Denoise" value={getNum(refine, "denoise", 0)} onChange={(v) => onUpdate("refine.denoise", v)} min={0} max={100} onReset={() => onUpdate("refine.denoise", 0)} />
          <ControlRow label="Blur" value={getNum(refine, "blur", 0)} onChange={(v) => onUpdate("refine.blur", v)} min={0} max={100} onReset={() => onUpdate("refine.blur", 0)} />
          {/* Feather = % of the key range width. 2 is the canonical default
              (the value the renderers used to hard-code). */}
          <ControlRow label="Feather" value={getNum(refine, "feather", 2)} onChange={(v) => onUpdate("refine.feather", v)} min={0} max={100} onReset={() => onUpdate("refine.feather", 2)} />
        </div>

        <div className="border-t border-border/20 pt-2">
          <span className="text-[8px] text-muted-foreground font-medium">Correction</span>
          <div className="flex justify-center py-2">
            <ColorWheel
              value={{ r: getNum(correctionColor, "r", 0), g: getNum(correctionColor, "g", 0), b: getNum(correctionColor, "b", 0) }}
              onChange={(c) => {
                onUpdate("correction.color.r", c.r);
                onUpdate("correction.color.g", c.g);
                onUpdate("correction.color.b", c.b);
              }}
              outerRing
            />
          </div>
          <ControlRow label="Temperature" value={getNum(correction, "temperature", 0)} onChange={(v) => onUpdate("correction.temperature", v)} onReset={() => onUpdate("correction.temperature", 0)} />
          <ControlRow label="Tint" value={getNum(correction, "tint", 0)} onChange={(v) => onUpdate("correction.tint", v)} onReset={() => onUpdate("correction.tint", 0)} />
          <ControlRow label="Contrast" value={getNum(correction, "contrast", 0)} onChange={(v) => onUpdate("correction.contrast", v)} onReset={() => onUpdate("correction.contrast", 0)} />
          <ControlRow label="Saturation" value={getNum(correction, "saturation", 0)} onChange={(v) => onUpdate("correction.saturation", v)} onReset={() => onUpdate("correction.saturation", 0)} />
        </div>
      </SubSection>
    </div>
  );
}
