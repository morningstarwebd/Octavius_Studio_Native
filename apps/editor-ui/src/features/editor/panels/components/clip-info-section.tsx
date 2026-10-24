/**
 * panels/components/clip-info-section.tsx
 * Clip Info display section.
 */

"use client";

import React from "react";
import type { Clip } from "../../engine/engine-core";
import { EffectSection } from "./effect-section";

export const ClipInfoSection: React.FC<{ activeClip: Clip }> = ({ activeClip }) => {
  return (
    <EffectSection title="Clip Info" defaultOpen={false}>
          <div className="px-3 py-2 space-y-1 text-xs text-muted-foreground">
            <div className="flex justify-between">
              <span>Type</span>
              <span className="text-foreground">{activeClip.type}</span>
            </div>
            <div className="flex justify-between">
              <span>Duration</span>
              <span className="text-foreground">
                {activeClip.display
                  ? `${((activeClip.display.to - activeClip.display.from) / 1000).toFixed(2)}s`
                  : "â€”"}
              </span>
            </div>
            <div className="flex justify-between">
              <span>Timeline In</span>
              <span className="text-foreground">
                {activeClip.display ? `${(activeClip.display.from / 1000).toFixed(2)}s` : "â€”"}
              </span>
            </div>
            <div className="flex justify-between">
              <span>Timeline Out</span>
              <span className="text-foreground">
                {activeClip.display ? `${(activeClip.display.to / 1000).toFixed(2)}s` : "â€”"}
              </span>
            </div>
          </div>
        </EffectSection>
  );
};
