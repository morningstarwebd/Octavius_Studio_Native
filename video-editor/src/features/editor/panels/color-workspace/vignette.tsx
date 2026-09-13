/**
 * color-workspace/vignette.tsx — Vignette section
 * Uses shared ControlRow, SubSection from color-controls.tsx
 */

import { SubSection, ControlRow } from "../components/color-controls";

interface VignetteProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

export function Vignette({ params, onUpdate }: VignetteProps) {
  const vignette = (params.vignette || {}) as Record<string, unknown>;
  const enabled = true;

  const getNum = (obj: Record<string, unknown>, key: string, fallback: number) =>
    typeof obj[key] === "number" ? (obj[key] as number) : fallback;

  return (
    <div className="space-y-2">
      <SubSection
        title="Vignette"
        active={enabled}
        onActiveChange={(v) => onUpdate("enabled", v)}
        onReset={() => onUpdate("vignette", {})}
      >
        <ControlRow label="Amount" value={getNum(vignette, "amount", 0)} onChange={(v) => onUpdate("vignette.amount", v)} onReset={() => onUpdate("vignette.amount", 0)} />
        <ControlRow label="Midpoint" value={getNum(vignette, "midpoint", 50)} onChange={(v) => onUpdate("vignette.midpoint", v)} min={0} max={100} onReset={() => onUpdate("vignette.midpoint", 50)} />
        <ControlRow label="Roundness" value={getNum(vignette, "roundness", 0)} onChange={(v) => onUpdate("vignette.roundness", v)} onReset={() => onUpdate("vignette.roundness", 0)} />
        <ControlRow label="Feather" value={getNum(vignette, "feather", 50)} onChange={(v) => onUpdate("vignette.feather", v)} min={0} max={100} onReset={() => onUpdate("vignette.feather", 50)} />

        <div className="flex items-center gap-2 py-1">
          <input
            type="checkbox"
            checked={!!vignette.invert}
            onChange={(e) => onUpdate("vignette.invert", e.target.checked)}
            className="w-3 h-3"
          />
          <span className="text-[9px] text-muted-foreground">Invert</span>
        </div>
      </SubSection>
    </div>
  );
}
