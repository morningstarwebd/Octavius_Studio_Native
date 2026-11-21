"use client";

/**
 * SectionRenderer / SectionShell — shared property-section chrome.
 *
 * SectionShell is one collapsible section header + body wrapper.
 * SectionRenderer adds descriptor-driven numeric rows on top of it.
 * Neither imports a store: callers inject read/write/reset adapters.
 */
import { FieldRow } from "@/components/ui/field-row";
import { ChevronDown, ChevronRight } from "lucide-react";
import React, { useState } from "react";

export interface RangeFieldSpec {
  kind: "range";
  key: string;
  label: string;
  min: number;
  max: number;
  step?: number;
  defaultValue: number;
  unit?: string;
}

export interface SectionSpec {
  title: string;
  defaultOpen?: boolean;
  fields: readonly RangeFieldSpec[];
}

export interface SectionShellProps {
  title: string;
  defaultOpen?: boolean;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  children: React.ReactNode;
  /** Body padding class; defaults to the property-panel convention. */
  bodyClassName?: string;
  /** Header controls rendered beside the title (switch, reset, ...). */
  actions?: React.ReactNode;
  /** When false the body is hidden even while open. Default: true. */
  enabled?: boolean;
}

export const SectionShell: React.FC<SectionShellProps> = ({
  title,
  defaultOpen = false,
  open,
  onOpenChange,
  children,
  bodyClassName = "pb-1 px-1.5",
  actions,
  enabled = true,
}) => {
  const [internalOpen, setInternalOpen] = useState(defaultOpen);
  const isOpen = open ?? internalOpen;
  const toggle = () => {
    if (onOpenChange) onOpenChange(!isOpen);
    else setInternalOpen(!isOpen);
  };

  const chevron = isOpen ? (
    <ChevronDown className="w-2 h-2 shrink-0" />
  ) : (
    <ChevronRight className="w-2 h-2 shrink-0" />
  );

  return (
    <div className="border-b border-border/30">
      {actions ? (
        <div className="flex items-center justify-between px-1.5 py-0.5">
          <button
            type="button"
            onClick={toggle}
            aria-expanded={isOpen}
            className="flex items-center gap-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors"
          >
            {chevron}
            <span>{title}</span>
          </button>
          {actions}
        </div>
      ) : (
        <button
          type="button"
          onClick={toggle}
          aria-expanded={isOpen}
          className="flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer"
        >
          {chevron}
          <span className="truncate">{title}</span>
        </button>
      )}
      {isOpen && enabled && <div className={bodyClassName}>{children}</div>}
    </div>
  );
};

export interface SectionRendererProps {
  section: SectionSpec;
  read: (key: string) => number;
  write: (key: string, value: number) => void;
  reset: (key: string, defaultValue: number) => void;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
}

export const SectionRenderer: React.FC<SectionRendererProps> = ({
  section,
  read,
  write,
  reset,
  open,
  onOpenChange,
}) => (
  <SectionShell
    title={section.title}
    defaultOpen={section.defaultOpen}
    open={open}
    onOpenChange={onOpenChange}
  >
    {section.fields.map((field) => (
      <FieldRow
        key={field.key}
        label={field.label}
        value={read(field.key)}
        min={field.min}
        max={field.max}
        step={field.step}
        unit={field.unit}
        defaultValue={field.defaultValue}
        precision={2}
        onChange={(v) => write(field.key, v)}
        onReset={() => reset(field.key, field.defaultValue)}
      />
    ))}
  </SectionShell>
);

export default SectionRenderer;
