"use client";

import React, { useEffect, useRef } from "react";
import { Clipboard, Scissors } from "lucide-react";

export interface MaskContextMenuProps {
  x: number;
  y: number;
  onClose: () => void;
  onRename: () => void;
  onCut: () => void;
  onCopy: () => void;
  onPaste: () => void;
  onClear: () => void;
}

/** Right-click menu for one mask row (rename / cut / copy / paste / clear). */
export const MaskContextMenu: React.FC<MaskContextMenuProps> = ({
  x,
  y,
  onClose,
  onRename,
  onCut,
  onCopy,
  onPaste,
  onClear,
}) => {
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, [onClose]);

  return (
    <div
      ref={menuRef}
      className="fixed z-50 bg-black border border-border/50 rounded-md py-1 min-w-[120px]"
      style={{ left: x, top: y }}
    >
      <button
        onClick={() => { onRename(); onClose(); }}
        className="w-full text-left px-3 py-1.5 text-[9px] hover:bg-muted/30"
      >
        Rename
      </button>
      <button
        onClick={() => { onCut(); onClose(); }}
        className="w-full text-left px-3 py-1.5 text-[9px] hover:bg-muted/30 flex items-center gap-2"
      >
        <Scissors className="w-3 h-3" /> Cut
      </button>
      <button
        onClick={() => { onCopy(); onClose(); }}
        className="w-full text-left px-3 py-1.5 text-[9px] hover:bg-muted/30 flex items-center gap-2"
      >
        <Clipboard className="w-3 h-3" /> Copy
      </button>
      <button
        onClick={() => { onPaste(); onClose(); }}
        className="w-full text-left px-3 py-1.5 text-[9px] hover:bg-muted/30 flex items-center gap-2"
      >
        <Clipboard className="w-3 h-3" /> Paste
      </button>
      <div className="border-t border-border/30 my-1" />
      <button
        onClick={() => { onClear(); onClose(); }}
        className="w-full text-left px-3 py-1.5 text-[9px] hover:bg-red-500/20 text-red-400"
      >
        Clear
      </button>
    </div>
  );
};

export default MaskContextMenu;
