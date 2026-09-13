"use client";

import React, { useState } from "react";
import { ChevronDown, ChevronRight } from "lucide-react";

interface CollapsibleSectionProps {
  title: string;
  defaultOpen?: boolean;
  children: React.ReactNode;
}

export function CollapsibleSection({
  title,
  defaultOpen = false,
  children,
}: CollapsibleSectionProps) {
  const [open, setOpen] = useState(defaultOpen);

  return (
    <div className="border-b border-border/20 last:border-b-0">
      <button
        type="button"
        onClick={() => setOpen(!open)}
        className="flex items-center gap-1 w-full px-2 py-1.5 text-left hover:bg-white/5 transition-colors"
      >
        {open ? (
          <ChevronDown className="w-2.5 h-2.5 text-muted-foreground shrink-0" />
        ) : (
          <ChevronRight className="w-2.5 h-2.5 text-muted-foreground shrink-0" />
        )}
        <span className="text-[10px] text-zinc-500 font-semibold uppercase tracking-wider">
          {title}
        </span>
      </button>
      {open && (
        <div className="px-2 pb-2 pt-0.5 flex flex-col gap-2">
          {children}
        </div>
      )}
    </div>
  );
}
