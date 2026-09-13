/**
 * common/subtitle-edit.tsx — Word/group level editing panel
 */

import React from "react";
import { useEngineDispatch } from "../../engine/engine-provider";
import { updateDetails } from "../../engine/commands";

interface SubtitleEditProps {
  clipId: string;
  details: Record<string, unknown>;
  onPropertyChange: (key: string, value: unknown) => void;
}

const SubtitleEdit: React.FC<SubtitleEditProps> = ({
  clipId,
  details,
  onPropertyChange,
}) => {
  const words = (details.words as Array<{
    word: string;
    start: number;
    end: number;
    is_keyword?: boolean;
    is_power?: boolean;
  }>) || [];

  const text = (details.text as string) || "";

  return (
    <div className="flex flex-col gap-3">
      {/* Selected Text Display */}
      <div className="flex flex-col gap-1.5">
        <span className="text-[10px] text-muted-foreground uppercase tracking-wider">
          Caption Text
        </span>
        <div className="rounded-md bg-white/5 border border-white/10 px-3 py-2 text-[11px] text-zinc-200 min-h-[32px]">
          {text || "No text"}
        </div>
      </div>

      {/* Word Count */}
      <div className="flex items-center justify-between">
        <span className="text-[10px] text-muted-foreground">
          Total Words
        </span>
        <span className="text-[10px] text-zinc-300 font-mono">
          {words.length}
        </span>
      </div>

      {/* Power Word Count */}
      <div className="flex items-center justify-between">
        <span className="text-[10px] text-muted-foreground">
          Power Words
        </span>
        <span className="text-[10px] text-emerald-400 font-mono">
          {words.filter((w) => w.is_power || w.is_keyword).length}
        </span>
      </div>

      {/* Word List */}
      {words.length > 0 && (
        <div className="flex flex-col gap-1.5">
          <span className="text-[10px] text-muted-foreground uppercase tracking-wider">
            Words
          </span>
          <div className="flex flex-wrap gap-1">
            {words.map((w, i) => {
              const isPower = w.is_power || w.is_keyword;
              return (
                <span
                  key={i}
                  className={`inline-flex items-center px-1.5 py-0.5 rounded text-[10px] cursor-pointer transition-colors ${
                    isPower
                      ? "bg-emerald-500/20 text-emerald-400 border border-emerald-500/30"
                      : "bg-white/5 text-zinc-400 border border-white/10 hover:bg-white/10"
                  }`}
                  title={isPower ? "Power Word" : "Normal Word"}
                >
                  {w.word}
                </span>
              );
            })}
          </div>
        </div>
      )}

      {/* Layout Info */}
      <div className="flex flex-col gap-1.5 mt-1">
        <span className="text-[10px] text-muted-foreground uppercase tracking-wider">
          Layout
        </span>
        <div className="flex items-center gap-2">
          <select
            value={(details.textAlign as string) || "center"}
            onChange={(e) => onPropertyChange("textAlign", e.target.value)}
            className="flex-1 bg-white/5 border border-white/10 rounded px-2 py-1 text-[10px] text-zinc-300 focus:outline-none focus:border-emerald-500/50"
          >
            <option value="left">Left</option>
            <option value="center">Center</option>
            <option value="right">Right</option>
          </select>
          <select
            value={(() => {
              const tt = (details.textTransform as string) || "none";
              if (tt === "uppercase") return "T";
              if (tt === "lowercase") return "t";
              if (tt === "capitalize") return "Tt";
              return "none";
            })()}
            onChange={(e) => {
              const v = e.target.value;
              const map: Record<string, string> = {
                T: "uppercase",
                t: "lowercase",
                Tt: "capitalize",
                none: "none",
              };
              onPropertyChange("textTransform", map[v] || "none");
            }}
            className="bg-white/5 border border-white/10 rounded px-2 py-1 text-[10px] text-zinc-300 focus:outline-none focus:border-emerald-500/50"
          >
            <option value="none">Aa</option>
            <option value="T">TT</option>
            <option value="t">tt</option>
            <option value="Tt">Tt</option>
          </select>
        </div>
      </div>
    </div>
  );
};

export default SubtitleEdit;
