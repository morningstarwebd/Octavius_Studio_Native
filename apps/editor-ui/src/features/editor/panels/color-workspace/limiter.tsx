/**
 * limiter.tsx
 *
 * Video Limiter section shown when the "Limiter" tool is active.
 * Offers safe broadcast and luma/chroma limiting with the standard
 * broadcast-safe targets. Reuses shared ControlRow.
 */
import { ControlRow, SubSection } from "../components/color-controls";

interface LimiterProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

function getNum(obj: Record<string, unknown>, key: string, fallback: number) {
  return typeof obj[key] === "number" ? (obj[key] as number) : fallback;
}

export function Limiter({ params, onUpdate }: LimiterProps) {
  const limiter = (params.limiter || {}) as Record<string, unknown>;
  const enabled = true;

  return (
    <div className="space-y-2 p-2">
      <SubSection
        title="Video Limiter"
        active={enabled}
        onActiveChange={(v) => onUpdate("limiter.enabled", v)}
        onReset={() => onUpdate("limiter", {})}
      >
        <div className="flex items-center gap-2 py-1">
          <span className="text-[9px] text-muted-foreground w-16">Target</span>
          <select
            className="flex-1 h-5 text-[9px] bg-background border border-border/50 rounded px-1"
            value={(limiter.target as string) || "broadcastSafe"}
            onChange={(e) => onUpdate("limiter.target", e.target.value)}
          >
            <option value="broadcastSafe">Broadcast Safe</option>
            <option value="rec709">Rec.709</option>
            <option value="rec2020">Rec.2020</option>
          </select>
        </div>

        <div className="border-t border-border/20 my-2" />
        <div className="text-[9px] font-medium text-muted-foreground">Luma Limit</div>
        <ControlRow
          label="Low"
          value={getNum(limiter, "lumaLow", 0)}
          onChange={(v) => onUpdate("limiter.lumaLow", v)}
          min={-50}
          max={50}
          onReset={() => onUpdate("limiter.lumaLow", 0)}
        />
        <ControlRow
          label="High"
          value={getNum(limiter, "lumaHigh", 100)}
          onChange={(v) => onUpdate("limiter.lumaHigh", v)}
          min={50}
          max={150}
          onReset={() => onUpdate("limiter.lumaHigh", 100)}
        />

        <div className="border-t border-border/20 my-2" />
        <div className="text-[9px] font-medium text-muted-foreground">Chroma Limit</div>
        <ControlRow
          label="Low"
          value={getNum(limiter, "chromaLow", 0)}
          onChange={(v) => onUpdate("limiter.chromaLow", v)}
          min={-50}
          max={50}
          onReset={() => onUpdate("limiter.chromaLow", 0)}
        />
        <ControlRow
          label="High"
          value={getNum(limiter, "chromaHigh", 100)}
          onChange={(v) => onUpdate("limiter.chromaHigh", v)}
          min={50}
          max={150}
          onReset={() => onUpdate("limiter.chromaHigh", 100)}
        />

        <div className="flex items-center gap-2 py-1">
          <input
            type="checkbox"
            checked={!!limiter.softClip}
            onChange={(e) => onUpdate("limiter.softClip", e.target.checked)}
            className="w-3 h-3"
          />
          <span className="text-[9px] text-muted-foreground">Soft Clip</span>
        </div>
      </SubSection>
    </div>
  );
}
