/**
 * asc-cdl.tsx
 *
 * ASC CDL (American Society of Cinematographers Color Decision List)
 * controls. Slope / Offset / Power per channel, plus Saturation.
 */
import { ControlRow, SubSection } from "../components/color-controls";

interface ASCCDLProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

function getNum(obj: Record<string, unknown>, key: string, fallback: number) {
  return typeof obj[key] === "number" ? (obj[key] as number) : fallback;
}

function ChannelCDL({
  title,
  prefix,
  params,
  onUpdate,
}: {
  title: string;
  prefix: string;
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}) {
  return (
    <div className="border-t border-border/20 pt-2">
      <div className="text-[9px] font-medium text-muted-foreground">{title}</div>
      <ControlRow
        label="Slope"
        value={getNum(params, "slope", 1)}
        onChange={(v) => onUpdate(`${prefix}.slope`, v)}
        min={0}
        max={2}
        step={0.01}
        onReset={() => onUpdate(`${prefix}.slope`, 1)}
      />
      <ControlRow
        label="Offset"
        value={getNum(params, "offset", 0)}
        onChange={(v) => onUpdate(`${prefix}.offset`, v)}
        min={-1}
        max={1}
        step={0.01}
        onReset={() => onUpdate(`${prefix}.offset`, 0)}
      />
      <ControlRow
        label="Power"
        value={getNum(params, "power", 1)}
        onChange={(v) => onUpdate(`${prefix}.power`, v)}
        min={0}
        max={2}
        step={0.01}
        onReset={() => onUpdate(`${prefix}.power`, 1)}
      />
    </div>
  );
}

export function ASCCDL({ params, onUpdate }: ASCCDLProps) {
  const cdl = (params.ascCDL || {}) as Record<string, unknown>;
  const enabled = true;

  return (
    <div className="space-y-2 p-2">
      <SubSection
        title="ASC CDL"
        active={enabled}
        onActiveChange={(v) => onUpdate("ascCDL.enabled", v)}
        onReset={() => onUpdate("ascCDL", {})}
      >
        <ChannelCDL title="Red" prefix="ascCDL.red" params={cdl as Record<string, unknown>} onUpdate={onUpdate} />
        <ChannelCDL title="Green" prefix="ascCDL.green" params={cdl as Record<string, unknown>} onUpdate={onUpdate} />
        <ChannelCDL title="Blue" prefix="ascCDL.blue" params={cdl as Record<string, unknown>} onUpdate={onUpdate} />
        <div className="border-t border-border/20 pt-2">
          <ControlRow
            label="Saturation"
            value={getNum(cdl, "saturation", 1)}
            onChange={(v) => onUpdate("ascCDL.saturation", v)}
            min={0}
            max={2}
            step={0.01}
            onReset={() => onUpdate("ascCDL.saturation", 1)}
          />
        </div>
      </SubSection>
    </div>
  );
}
