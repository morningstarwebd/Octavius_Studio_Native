/**
 * effect-context-menu.tsx
 * Right-click context menu for effect operations
 */

"use client";

import React, { useState, useLayoutEffect, useRef, useEffect } from "react";
import { createPortal } from "react-dom";
import { Copy, Clipboard, Trash2, Scissors } from "lucide-react";

interface EffectContextMenuProps {
  effect: any;
  clipId: string;
  hasClipboard: boolean;
  clipboardCount: number;
  onCutEffect: () => void;
  onCopyEffect: () => void;
  onCopyAllEffects: () => void;
  onPasteEffects: () => void;
  onRemoveEffect: () => void;
  children: React.ReactNode;
}

export function EffectContextMenu({
  effect,
  clipId,
  hasClipboard,
  clipboardCount,
  onCutEffect,
  onCopyEffect,
  onCopyAllEffects,
  onPasteEffects,
  onRemoveEffect,
  children,
}: EffectContextMenuProps) {
  const [menuPos, setMenuPos] = useState<{x: number, y: number} | null>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const [clampedPos, setClampedPos] = useState<{ x: number; y: number } | null>(null);

  useLayoutEffect(() => {
    if (!menuPos || !menuRef.current) return;
    const rect = menuRef.current.getBoundingClientRect();
    const gutter = 8;
    const maxX = window.innerWidth - rect.width - gutter;
    const maxY = window.innerHeight - rect.height - gutter;
    setClampedPos({
      x: Math.max(gutter, Math.min(menuPos.x, maxX)),
      y: Math.max(gutter, Math.min(menuPos.y, maxY)),
    });
  }, [menuPos]);

  useEffect(() => {
    if (!menuPos) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMenuPos(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [menuPos]);

  const handleContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setMenuPos({ x: e.clientX, y: e.clientY });
    setClampedPos(null);
  };

  const closeMenu = () => {
    setMenuPos(null);
    setClampedPos(null);
  };

  const handleAction = (action: () => void) => {
    action();
    closeMenu();
  };

  return (
    <div onContextMenu={handleContextMenu} className="relative">
      {children}

      {menuPos &&
        createPortal(
          <>
            {/* Backdrop */}
            <div className="fixed inset-0 z-[10001]" onClick={closeMenu} />
            {/* Menu */}
            <div
              ref={menuRef}
              className="fixed z-[10002] min-w-[120px] rounded-md border bg-popover p-1 shadow-md"
              style={{
                left: clampedPos ? clampedPos.x : menuPos.x,
                top: clampedPos ? clampedPos.y : menuPos.y,
              }}
            >
            <button
              className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-sm hover:bg-accent"
              onClick={() => handleAction(onCutEffect)}
            >
              <Scissors className="h-4 w-4" />
              Cut
            </button>
            <button
              className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-sm hover:bg-accent"
              onClick={() => handleAction(onCopyEffect)}
            >
              <Copy className="h-4 w-4" />
              Copy
            </button>
            <button
              className={`flex w-full items-center gap-2 rounded px-2 py-1.5 text-sm hover:bg-accent ${!hasClipboard ? 'opacity-50' : ''}`}
              onClick={() => hasClipboard && handleAction(onPasteEffects)}
            >
              <Clipboard className="h-4 w-4" />
              Paste
            </button>
            <div className="my-1 h-px bg-border" />
            <button
              className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-sm hover:bg-red-500/20 text-red-500"
              onClick={() => handleAction(onRemoveEffect)}
            >
              <Trash2 className="h-4 w-4" />
              Delete
            </button>
          </div>
          </>,
          document.body
        )}
    </div>
  );
}

export function AppliedEffectsContextMenu({
  effects,
  hasClipboard,
  clipboardCount,
  onCopyAllEffects,
  onPasteEffects,
  onRemoveAllEffects,
  children,
}: {
  effects: any[];
  hasClipboard: boolean;
  clipboardCount: number;
  onCopyAllEffects: () => void;
  onPasteEffects: () => void;
  onRemoveAllEffects: () => void;
  children?: React.ReactNode;
}) {
  return <div className="effects-list">{children}</div>;
}

export default EffectContextMenu;