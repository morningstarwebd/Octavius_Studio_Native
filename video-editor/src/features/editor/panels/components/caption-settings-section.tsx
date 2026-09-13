"use client";

import React, { useState } from "react";
import { Button } from "@/components/ui/button";
import { ChevronDown, ChevronRight } from "lucide-react";

interface CaptionSettingsSectionProps {
  clipId: string;
  details: Record<string, any>;
  onPropertyChange: (property: string, value: any) => void;
}

export const CaptionSettingsSection: React.FC<CaptionSettingsSectionProps> = ({
  clipId,
  details,
  onPropertyChange,
}) => {
  const [isOpen, setIsOpen] = useState(true);

  const linesPerCaption = details.linesPerCaption || 2;
  const wordsPerLine = details.wordsPerLine || "punctuationOrPause";
  const showObject = details.showObject || "page";
  const animation = details.animation || "none";

  return (
    <div className="border-b border-border/30">
      <div
        role="button"
        tabIndex={0}
        onClick={() => setIsOpen(!isOpen)}
        onKeyDown={(e) => e.key === 'Enter' && setIsOpen(!isOpen)}
        className="flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer"
      >
        {isOpen ? <ChevronDown className="w-2 h-2 shrink-0" /> : <ChevronRight className="w-2 h-2 shrink-0" />}
        <span className="truncate">Caption Settings</span>
      </div>
      {isOpen && (
        <div className="pb-0.5 px-1.5">
          {/* Lines Per Page */}
          <div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
            <span className="text-[10px] text-muted-foreground w-12 flex-none truncate">Lines</span>
            <div className="flex-1 min-w-0">
              <div className="flex gap-1">
                {[1, 2, 3, 4, 5].map((num) => (
                  <Button
                    key={num}
                    variant={linesPerCaption === num ? "secondary" : "ghost"}
                    size="sm"
                    className="h-5 w-5 p-0 text-[10px]"
                    onClick={() => onPropertyChange("linesPerCaption", num)}
                  >
                    {num}
                  </Button>
                ))}
              </div>
            </div>
          </div>

          {/* Words Per Line */}
          <div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
            <span className="text-[10px] text-muted-foreground w-12 flex-none truncate">Words</span>
            <div className="flex-1 min-w-0">
              <div className="flex gap-1">
                {[
                  { value: "punctuationOrPause", label: "Auto" },
                  { value: "singleWord", label: "1" },
                  { value: "twoWords", label: "2" },
                ].map((option) => (
                  <Button
                    key={option.value}
                    variant={wordsPerLine === option.value ? "secondary" : "ghost"}
                    size="sm"
                    className="h-5 px-1 text-[9px] flex-1"
                    onClick={() => onPropertyChange("wordsPerLine", option.value)}
                  >
                    {option.label}
                  </Button>
                ))}
              </div>
            </div>
          </div>

          {/* Show Object */}
          <div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
            <span className="text-[10px] text-muted-foreground w-12 flex-none truncate">Show</span>
            <div className="flex-1 min-w-0">
              <div className="flex gap-1">
                {["page", "line", "word"].map((option) => (
                  <Button
                    key={option}
                    variant={showObject === option ? "secondary" : "ghost"}
                    size="sm"
                    className="h-5 px-1 text-[9px] flex-1 capitalize"
                    onClick={() => onPropertyChange("showObject", option)}
                  >
                    {option}
                  </Button>
                ))}
              </div>
            </div>
          </div>

          {/* Animation */}
          <div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
            <span className="text-[10px] text-muted-foreground w-12 flex-none truncate">Anim</span>
            <div className="flex-1 min-w-0">
              <div className="flex gap-1">
                {["none", "fade", "scale", "slide"].map((option) => (
                  <Button
                    key={option}
                    variant={animation === option ? "secondary" : "ghost"}
                    size="sm"
                    className="h-5 px-1 text-[9px] flex-1 capitalize"
                    onClick={() => onPropertyChange("animation", option)}
                  >
                    {option}
                  </Button>
                ))}
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
