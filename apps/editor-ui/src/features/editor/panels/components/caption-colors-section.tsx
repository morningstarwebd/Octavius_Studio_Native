"use client";

import React, { useState } from "react";
import { Input } from "@/components/ui/input";
import { ChevronDown, ChevronRight, X } from "lucide-react";
import ColorPicker from "@/components/color-picker";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";

interface CaptionColorsSectionProps {
  clipId: string;
  details: Record<string, any>;
  onPropertyChange: (property: string, value: any) => void;
}

export const CaptionColorsSection: React.FC<CaptionColorsSectionProps> = ({
  clipId,
  details,
  onPropertyChange,
}) => {
  const [isOpen, setIsOpen] = useState(false);
  const [appearedColorOpen, setAppearedColorOpen] = useState(false);
  const [activeColorOpen, setActiveColorOpen] = useState(false);
  const [activeFillColorOpen, setActiveFillColorOpen] = useState(false);
  const [emphasizeColorOpen, setEmphasizeColorOpen] = useState(false);

  const appearedColor = details.appearedColor || "#ffffff";
  const activeColor = details.activeColor || "#ffffff";
  const activeFillColor = details.activeFillColor || "#ffffff";
  const isKeywordColor = details.isKeywordColor || "transparent";

  const ColorRow = ({
    label,
    value,
    open,
    onOpenChange,
    onChange,
    title,
  }: {
    label: string;
    value: string;
    open: boolean;
    onOpenChange: (v: boolean) => void;
    onChange: (v: string) => void;
    title: string;
  }) => (
    <div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
      <span className="text-[10px] text-muted-foreground w-12 flex-none truncate">{label}</span>
      <div className="flex-1 min-w-0">
        <Popover open={open} onOpenChange={onOpenChange}>
          <PopoverTrigger asChild>
            <div className="relative">
              <div
                style={{ background: value }}
                className="absolute left-0.5 top-0.5 h-5 w-5 flex-none cursor-pointer rounded border border-border"
              />
              <Input className="pointer-events-none h-6 pl-8 text-[10px]" value={value} onChange={() => {}} />
            </div>
          </PopoverTrigger>
          <PopoverContent className="z-[300] w-[280px] p-4" side="bottom" align="end">
            <div className="flex w-[266px] cursor-grab justify-between rounded-t-lg bg-popover px-4 pt-4">
              <p className="text-sm font-bold">{title}</p>
              <X className="h-4 w-4 cursor-pointer text-muted-foreground" onClick={() => onOpenChange(false)} />
            </div>
            <ColorPicker
              value={value}
              format="hex"
              solid
              onChange={onChange}
            />
          </PopoverContent>
        </Popover>
      </div>
    </div>
  );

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
        <span className="truncate">Caption Colors</span>
      </div>
      {isOpen && (
        <div className="pb-0.5 px-1.5">
          <ColorRow
            label="Appeared"
            value={appearedColor}
            open={appearedColorOpen}
            onOpenChange={setAppearedColorOpen}
            onChange={(v) => onPropertyChange("appearedColor", v)}
            title="Appeared Color"
          />

          <ColorRow
            label="Active"
            value={activeColor}
            open={activeColorOpen}
            onOpenChange={setActiveColorOpen}
            onChange={(v) => onPropertyChange("activeColor", v)}
            title="Active Color"
          />

          <ColorRow
            label="Fill"
            value={activeFillColor}
            open={activeFillColorOpen}
            onOpenChange={setActiveFillColorOpen}
            onChange={(v) => onPropertyChange("activeFillColor", v)}
            title="Active Fill Color"
          />

          <ColorRow
            label="Emphasize"
            value={isKeywordColor}
            open={emphasizeColorOpen}
            onOpenChange={setEmphasizeColorOpen}
            onChange={(v) => onPropertyChange("isKeywordColor", v)}
            title="Emphasize Color"
          />
        </div>
      )}
    </div>
  );
};
