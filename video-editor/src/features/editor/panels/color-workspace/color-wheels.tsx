/**
 * color-workspace/color-wheels.tsx — Color Wheels section
 * Uses shared AmountSlider, SubSection, ColorWheel from color-controls.tsx
 */

import { SubSection, ColorWheel, AmountSlider } from "../components/color-controls";

interface ColorWheelsProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

export function ColorWheels({ params, onUpdate }: ColorWheelsProps) {
  const wheels = (params.colorWheelsAndMatch || {}) as Record<string, unknown>;
  const shadows = (wheels.shadows || {}) as Record<string, unknown>;
  const midtones = (wheels.midtones || {}) as Record<string, unknown>;
  const highlights = (wheels.highlights || {}) as Record<string, unknown>;
  const enabled = true;

  const getNum = (obj: Record<string, unknown>, key: string, fallback: number) =>
    typeof obj[key] === "number" ? (obj[key] as number) : fallback;

  return (
    <div className="space-y-2">
      <SubSection
        title="Color Wheels"
        active={enabled}
        onActiveChange={(v) => onUpdate("enabled", v)}
        onReset={() => onUpdate("colorWheelsAndMatch", {})}
      >
        <div className="flex flex-col items-center gap-3 py-2">
          <div className="flex justify-around w-full">
            <div className="flex flex-col items-center gap-1">
              <span className="text-[8px] text-muted-foreground">Shadows</span>
              <ColorWheel
                value={{ r: getNum(shadows, "r", 0), g: getNum(shadows, "g", 0), b: getNum(shadows, "b", 0) }}
                onChange={(c) => {
                  onUpdate("colorWheelsAndMatch.shadows.r", c.r);
                  onUpdate("colorWheelsAndMatch.shadows.g", c.g);
                  onUpdate("colorWheelsAndMatch.shadows.b", c.b);
                }}
                size={100}
                outerRing
              />
              <AmountSlider value={getNum(wheels, "shadowsAmount", 0)} onChange={(v) => onUpdate("colorWheelsAndMatch.shadowsAmount", v)} ariaLabel="Shadows amount" />
            </div>
            <div className="flex flex-col items-center gap-1">
              <span className="text-[8px] text-muted-foreground">Highlights</span>
              <ColorWheel
                value={{ r: getNum(highlights, "r", 0), g: getNum(highlights, "g", 0), b: getNum(highlights, "b", 0) }}
                onChange={(c) => {
                  onUpdate("colorWheelsAndMatch.highlights.r", c.r);
                  onUpdate("colorWheelsAndMatch.highlights.g", c.g);
                  onUpdate("colorWheelsAndMatch.highlights.b", c.b);
                }}
                size={100}
                outerRing
              />
              <AmountSlider value={getNum(wheels, "highlightsAmount", 0)} onChange={(v) => onUpdate("colorWheelsAndMatch.highlightsAmount", v)} ariaLabel="Highlights amount" />
            </div>
          </div>
          <div className="flex flex-col items-center gap-1">
            <span className="text-[8px] text-muted-foreground">Midtones</span>
            <ColorWheel
              value={{ r: getNum(midtones, "r", 0), g: getNum(midtones, "g", 0), b: getNum(midtones, "b", 0) }}
              onChange={(c) => {
                onUpdate("colorWheelsAndMatch.midtones.r", c.r);
                onUpdate("colorWheelsAndMatch.midtones.g", c.g);
                onUpdate("colorWheelsAndMatch.midtones.b", c.b);
              }}
              size={100}
              outerRing
            />
            <AmountSlider value={getNum(wheels, "midtonesAmount", 0)} onChange={(v) => onUpdate("colorWheelsAndMatch.midtonesAmount", v)} ariaLabel="Midtones amount" />
          </div>
        </div>
      </SubSection>
    </div>
  );
}
