"use client";

/**
 * curve-toolbar — Each Pair + bezier readout + stats (plan §1.13, Phase 3)
 *
 * Shown between graph and preset rail on wider layouts, or as a bar above
 * the Apply row. For Phase 3: Each Pair checkbox, pair count, bezier readout.
 */

import React from "react";
import { Copy, ClipboardPaste } from "lucide-react";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";

export interface CurveToolbarProps {
  eachPair: boolean;
  onEachPairChange: (v: boolean) => void;
  pairCount: number;
  bezierReadout: string | null;
  onCopyBezier?: () => void;
  onPasteBezier?: () => void;
  copied?: boolean;
}

export const CurveToolbar: React.FC<CurveToolbarProps> = ({
  eachPair,
  onEachPairChange,
  pairCount,
  bezierReadout,
  onCopyBezier,
  onPasteBezier,
  copied,
}) => {
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <div className="flex items-center gap-1.5">
          <Checkbox id="each-pair" checked={eachPair} onCheckedChange={(v) => onEachPairChange(!!v)} className="size-3.5 rounded-[4px] border-white/20 data-[state=checked]:bg-[#A48BF0] data-[state=checked]:border-[#A48BF0]" />
          <Label htmlFor="each-pair" className="text-[11px] tracking-wide text-white/60 cursor-pointer select-none">
            Each pair
          </Label>
          {pairCount > 1 && <span className="text-[10px] tabular-nums text-white/25">({pairCount})</span>}
        </div>
        {bezierReadout && (
          <div className="flex-1 min-w-0 flex items-center gap-1 ml-2">
            <code className="flex-1 min-w-0 text-[10px] tabular-nums tracking-wide text-white/40 truncate bg-[#0A0A0D] border border-white/[0.06] rounded px-1.5 py-1">
              {bezierReadout}
            </code>
            <Button variant="ghost" size="icon" className="h-6 w-6 shrink-0" onClick={onCopyBezier} title="Copy">
              <Copy className="w-3 h-3" />
            </Button>
            <Button variant="ghost" size="icon" className="h-6 w-6 shrink-0" onClick={onPasteBezier} title="Paste">
              <ClipboardPaste className="w-3 h-3" />
            </Button>
            {copied && <span className="text-[10px] text-emerald-400 shrink-0">Copied</span>}
          </div>
        )}
      </div>
    </div>
  );
};

export default CurveToolbar;
