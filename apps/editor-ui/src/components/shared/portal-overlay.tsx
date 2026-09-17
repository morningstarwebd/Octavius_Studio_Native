"use client";

import React, { useLayoutEffect, useRef, useState, useEffect } from "react";
import { createPortal } from "react-dom";

/** Viewport-clamped position helper — keeps menus/overlays on-screen. */
function useViewportClamp(
  x: number,
  y: number,
  menuRef: React.RefObject<HTMLElement | null>,
) {
  const [pos, setPos] = useState({ x, y });
  useLayoutEffect(() => {
    const el = menuRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const gutter = 8;
    const maxX = window.innerWidth - rect.width - gutter;
    const maxY = window.innerHeight - rect.height - gutter;
    setPos({
      x: Math.max(gutter, Math.min(x, maxX)),
      y: Math.max(gutter, Math.min(y, maxY)),
    });
  }, [x, y]);
  return pos;
}

/**
 * PortalModal — fullscreen scrim + centered card, rendered at document.body.
 * Escapes every panel's overflow-hidden / transform containing block.
 * z-[10050] sits above floating panels (z-[9999]) and their chrome (z-[10000]).
 */
export function PortalModal({
  children,
  onClose,
  scrimClassName = "bg-black/50",
  contentClassName,
}: {
  children: React.ReactNode;
  onClose?: () => void;
  scrimClassName?: string;
  contentClassName?: string;
}) {
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  useEffect(() => {
    if (!onClose) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  if (!mounted) return null;
  return createPortal(
    <div
      className={`fixed inset-0 z-[10050] flex items-center justify-center ${scrimClassName}`}
      onClick={onClose}
      role="presentation"
    >
      <div
        className={contentClassName}
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-modal="true"
      >
        {children}
      </div>
    </div>,
    document.body,
  );
}

/**
 * PortalContextMenu — viewport-clamped menu at (x,y), portaled to body.
 * Dismisses on click outside / Escape. z-[10001] above panels.
 */
export function PortalContextMenu({
  x,
  y,
  onClose,
  children,
  minWidth = 160,
}: {
  x: number;
  y: number;
  onClose: () => void;
  children: React.ReactNode;
  minWidth?: number;
}) {
  const menuRef = useRef<HTMLDivElement>(null);
  const pos = useViewportClamp(x, y, menuRef);

  useEffect(() => {
    const onDocClick = () => onClose();
    // Defer so the opening click doesn't immediately close it.
    const id = window.setTimeout(() => {
      document.addEventListener("click", onDocClick);
    }, 0);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.clearTimeout(id);
      document.removeEventListener("click", onDocClick);
      window.removeEventListener("keydown", onKey);
    };
  }, [onClose]);

  return createPortal(
    <div
      ref={menuRef}
      className="fixed z-[10001] bg-card border border-border rounded-md shadow-xl py-1 animate-in fade-in slide-in-from-top-1 duration-100"
      style={{ left: pos.x, top: pos.y, minWidth }}
      onClick={(e) => e.stopPropagation()}
      role="menu"
    >
      {children}
    </div>,
    document.body,
  );
}
