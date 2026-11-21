"use client";

/**
 * TabStrip — the single shared tab bar for the audio workspace panels.
 *
 * Historical copies differed only in density, the breakpoint at which labels
 * appear, and an optional title. Those are props; the active-underline and
 * focus behavior live here once.
 */
import { cn } from "@/lib/utils";
import React from "react";

export interface TabItem<T extends string> {
  id: T;
  label: string;
  icon?: React.ReactNode;
  title?: string;
}

export interface TabStripProps<T extends string> {
  tabs: ReadonlyArray<TabItem<T>>;
  value: T;
  onChange: (id: T) => void;
  ariaLabel: string;
  /** "compact" = px-2.5 / 10px; "normal" = px-3 / 11px. */
  size?: "compact" | "normal";
  /** Tailwind class controlling when the label is visible (literal from caller). */
  labelClassName?: string;
  className?: string;
}

export function TabStrip<T extends string>({
  tabs,
  value,
  onChange,
  ariaLabel,
  size = "normal",
  labelClassName = "hidden sm:inline",
  className,
}: TabStripProps<T>) {
  return (
    <div
      className={cn(
        "flex items-stretch min-w-0 overflow-x-auto scrollbar-none",
        className,
      )}
      role="tablist"
      aria-label={ariaLabel}
    >
      {tabs.map((tab) => {
        const active = value === tab.id;
        return (
          <button
            key={tab.id}
            type="button"
            role="tab"
            aria-selected={active}
            title={tab.title ?? tab.label}
            onClick={() => onChange(tab.id)}
            className={cn(
              "relative h-full flex items-center gap-1.5 font-medium transition-colors whitespace-nowrap flex-none outline-none focus-visible:ring-1 focus-visible:ring-inset focus-visible:ring-[#A78BFA]/60",
              size === "compact" ? "px-2.5 text-[10px]" : "px-3 text-[11px]",
              active ? "text-[#E7E8EF]" : "text-[#858A99] hover:text-[#C9CBD4]",
            )}
          >
            {tab.icon}
            <span className={labelClassName}>{tab.label}</span>
            {active && (
              <span
                aria-hidden
                className="absolute left-2 right-2 bottom-0 h-[2px] rounded-t-full bg-[#A78BFA]"
              />
            )}
          </button>
        );
      })}
    </div>
  );
}

export default TabStrip;
