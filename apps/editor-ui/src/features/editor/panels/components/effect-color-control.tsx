/**
 * panels/components/effect-color-control.tsx
 * Color control with explicit OK/Cancel confirmation popover.
 */

"use client";

import React, { useState, useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";

export const EffectColorControl: React.FC<{
  value: string;
  disabled?: boolean;
  onCommit: (hex: string) => void;
}> = ({ value, disabled, onCommit }) => {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<string>(value || "#ffffff");
  const [pos, setPos] = useState<{ top: number; left: number } | null>(null);
  const anchorRef = useRef<HTMLDivElement | null>(null);
  const popRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (open) setDraft(value || "#ffffff");
  }, [open, value]);

  const openPopover = () => {
    const rect = anchorRef.current?.getBoundingClientRect();
    if (rect) {
      const left = Math.max(8, Math.min(rect.left, window.innerWidth - 190));
      const top = Math.min(rect.bottom + 6, window.innerHeight - 180);
      setPos({ top, left });
    }
    setOpen(true);
  };

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (anchorRef.current?.contains(t) || popRef.current?.contains(t)) return;
      setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [open]);

  const safeHex = (v: string) =>
    /^#[0-9a-fA-F]{6}$/.test(v.trim()) ? v.trim() : "#ffffff";

  return (
    <div ref={anchorRef} className="relative flex items-center shrink-0">
      <button
        type="button"
        disabled={disabled}
        onClick={() => (open ? setOpen(false) : openPopover())}
        title="Pick color"
        className={cn(
          "w-5 h-5 rounded border border-border/60 cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed",
          open && "ring-1 ring-primary"
        )}
        style={{ backgroundColor: safeHex(draft) }}
      />
      {open && !disabled && pos && createPortal(
        <div
          ref={popRef}
          style={{ position: "fixed", top: pos.top, left: pos.left, zIndex: 9999 }}
          className="w-44 rounded-md border border-border bg-popover text-popover-foreground p-2 shadow-xl"
        >
          <input
            type="color"
            value={safeHex(draft)}
            onChange={(e) => setDraft(e.target.value)}
            className="w-full h-8 rounded cursor-pointer bg-transparent"
          />
          <div className="mt-1.5 flex items-center gap-1">
            <Input
              type="text"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              className="pc-compact-input h-5 text-[10px] px-1 py-0 font-mono bg-transparent border-border/40"
              placeholder="#rrggbb"
            />
          </div>
          <div className="mt-2 flex justify-end gap-1">
            <button
              type="button"
              onClick={() => setOpen(false)}
              className="px-2 py-0.5 text-[10px] rounded border border-border/60 hover:bg-muted/60"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={() => {
                onCommit(safeHex(draft));
                setOpen(false);
              }}
              className="px-2 py-0.5 text-[10px] rounded bg-primary text-primary-foreground hover:bg-primary/90"
            >
              OK
            </button>
          </div>
        </div>,
        document.body
      )}
    </div>
  );
};
