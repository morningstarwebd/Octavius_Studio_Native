"use client";

/** Small portaled option menu shared by dock panel context menus. */

import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

export interface PanelMenuItem { label: string; checked?: boolean; disabled?: boolean; onClick: () => void }

export function SimpleMenu({ x, y, items, onClose }: { x: number; y: number; items: PanelMenuItem[]; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ x, y });
  useLayoutEffect(() => {
    const rect = ref.current?.getBoundingClientRect();
    if (!rect) return;
    setPos({
      x: Math.max(8, Math.min(x, window.innerWidth - rect.width - 8)),
      y: Math.max(8, Math.min(y, window.innerHeight - rect.height - 8)),
    });
  }, [x, y]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); };
    const onDown = () => onClose();
    window.addEventListener("keydown", onKey);
    const id = window.setTimeout(() => document.addEventListener("pointerdown", onDown), 0);
    return () => { window.clearTimeout(id); window.removeEventListener("keydown", onKey); document.removeEventListener("pointerdown", onDown); };
  }, [onClose]);
  return createPortal(
    <div ref={ref} role="menu" className="fixed z-[10001] min-w-[160px] rounded-md border border-border bg-card py-1 shadow-xl" style={{ left: pos.x, top: pos.y }} onClick={(e) => e.stopPropagation()}>
      {items.map((item) => (
        <button key={item.label} disabled={item.disabled} onClick={(e) => { e.stopPropagation(); item.onClick(); onClose(); }}
          className="flex w-full items-center gap-2 px-3 py-1.5 text-left text-xs hover:bg-white/5 disabled:opacity-40">
          <span className="w-3">{item.checked ? "✓" : ""}</span>{item.label}
        </button>
      ))}
    </div>, document.body,
  );
}
