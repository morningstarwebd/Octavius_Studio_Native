"use client";

/**
 * monitor-view-menu.tsx — single, grouped entry point for the Program
 * Monitor's view settings. The previous transport strip carried four
 * unrelated segmented controls (display mode, quality, guides, clip scale)
 * side by side, which collided in compact panels. All of them live here now;
 * the strip keeps only transport, timecode and this one trigger.
 */

import * as React from "react";
import { ChevronDown } from "@/components/shared/premium-lucide";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import type { DisplayMode } from "../player/preview-geometry";
import DisplayModeControl from "./display-mode-control";
import PreviewQualityControl from "./preview-quality-control";
import ScaleControl from "./scale-control";

const sectionLabel = "mb-1.5 text-[9px] font-medium uppercase tracking-[0.14em] text-white/35";

const MonitorViewMenu: React.FC<{
  mode: DisplayMode;
  onModeChange: (next: DisplayMode) => void;
}> = ({ mode, onModeChange }) => (
  <Popover>
    <PopoverTrigger asChild>
      <button
        type="button"
        title="Monitor view options"
        className="flex h-[30px] flex-none items-center gap-1.5 rounded-[7px] border border-white/[0.065] bg-[#15171D] px-2.5 text-[11px] font-medium text-white/55 transition-colors hover:bg-white/[0.05] hover:text-white/85 focus-visible:outline focus-visible:outline-1 focus-visible:outline-[rgba(167,139,250,0.55)]"
      >
        View
        <ChevronDown className="h-3 w-3 opacity-50" />
      </button>
    </PopoverTrigger>
    <PopoverContent
      align="end"
      side="top"
      sideOffset={8}
      className="w-[248px] border-white/[0.08] bg-[#13151B] p-3"
    >
      <div className="space-y-3">
        <section>
          <h4 className={sectionLabel}>Display</h4>
          <DisplayModeControl mode={mode} onChange={onModeChange} />
        </section>
        <section>
          <h4 className={sectionLabel}>Playback quality</h4>
          <PreviewQualityControl />
        </section>
        <section>
          <h4 className={sectionLabel}>Clip scale</h4>
          <ScaleControl />
        </section>
      </div>
    </PopoverContent>
  </Popover>
);

export default MonitorViewMenu;
