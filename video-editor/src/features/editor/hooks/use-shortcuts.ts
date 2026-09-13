"use client";

/**
 * hooks/use-shortcuts.ts — central keyboard shortcut registry.
 *
 * One place that knows every global shortcut, so:
 *  - handlers never conflict silently (registering the same keys twice logs
 *    a warning in dev),
 *  - the Help → Keyboard Shortcuts menu can list what exists
 *    (getRegisteredShortcuts),
 *  - new shortcuts migrate incrementally without touching existing ones.
 *
 * Usage:
 *   useShortcut("mod+z", () => engineStore.undo(), { description: "Undo" });
 *   useShortcut("Escape", close, { description: "Close fullscreen panel" });
 *
 * Key syntax: "mod" = Ctrl (Win/Linux) or Cmd (macOS); combos are
 * space-separated modifiers + a single key, e.g. "mod+shift+z", "mod+alt+k".
 */

import { useEffect, useRef } from "react";

export interface ShortcutDef {
  id: string;
  /** Canonical combo, e.g. "mod+z", "mod+shift+z", "mod+y", "Escape". */
  keys: string;
  description: string;
  handler: (e: KeyboardEvent) => void;
}

const registry = new Map<string, ShortcutDef>();
/** alias combo (normalized) -> canonical combo */
const comboIndex = new Map<string, string>();

export function normalizeCombo(keys: string): string {
  const parts = keys.trim().split(/[+\s]+/).filter(Boolean).map((p) => p.toLowerCase());
  const mods = parts.slice(0, -1).sort().join("+");
  const key = parts[parts.length - 1];
  return mods ? `${mods}+${key}` : key ?? "";
}

export function registerShortcut(def: ShortcutDef): () => void {
  const combo = normalizeCombo(def.keys);
  const existing = comboIndex.get(combo);
  if (existing && existing !== def.id) {
    console.warn(
      `[shortcuts] combo "${combo}" already bound to "${existing}" — overriding with "${def.id}". ` +
        `Migrate the older handler or pick different keys.`,
    );
  }
  registry.set(def.id, { ...def, keys: combo });
  comboIndex.set(combo, def.id);
  return () => {
    registry.delete(def.id);
    comboIndex.delete(combo);
  };
}

export function getRegisteredShortcuts(): ShortcutDef[] {
  return [...registry.values()].sort((a, b) => a.keys.localeCompare(b.keys));
}

function comboFromEvent(e: KeyboardEvent): string {
  const mods: string[] = [];
  if (e.ctrlKey || e.metaKey) mods.push("mod");
  if (e.shiftKey) mods.push("shift");
  if (e.altKey) mods.push("alt");
  const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
  return mods.length ? `${mods.sort().join("+")}+${key}` : key;
}

function isTextTarget(e: KeyboardEvent): boolean {
  return (
    e.target instanceof HTMLInputElement ||
    e.target instanceof HTMLTextAreaElement ||
    (e.target instanceof HTMLElement && e.target.isContentEditable)
  );
}

let globalListenerAttached = false;

function attachGlobalListener(): void {
  if (globalListenerAttached || typeof window === "undefined") return;
  globalListenerAttached = true;
  window.addEventListener(
    "keydown",
    (e) => {
      const combo = comboFromEvent(e);
      const def = [...registry.values()].find((d) => d.keys === combo);
      if (!def) return;
      // Text-field guard: combos WITH a modifier keep working in inputs
      // (e.g. Ctrl+Z in an input is the browser's undo — we still want the
      // editor's undo for canvas-level edits only when NOT in a field);
      // bare-key shortcuts (Escape etc.) also stay active.
      if (isTextTarget(e) && !combo.includes("+")) {
        // bare key inside a text field — let it type
        return;
      }
      def.handler(e);
    },
    { capture: true },
  );
}

export interface UseShortcutOptions {
  description: string;
  /** Skip inside text inputs/textareas (default true for bare keys only). */
  disabled?: boolean;
}

export function useShortcut(
  keys: string,
  handler: (e: KeyboardEvent) => void,
  options: UseShortcutOptions,
): void {
  const idRef = useRef(`${keys}#${Math.random().toString(36).slice(2, 8)}`);
  const handlerRef = useRef(handler);
  handlerRef.current = handler;
  const disabledRef = useRef(options.disabled ?? false);
  disabledRef.current = options.disabled ?? false;

  useEffect(() => {
    if (disabledRef.current) return;
    attachGlobalListener();
    const unregister = registerShortcut({
      id: idRef.current,
      keys,
      description: options.description,
      handler: (e) => {
        if (isTextTarget(e)) return;
        // Modifier combos are editor-level commands — stop the browser's own
        // handling (e.g. Ctrl+Z browser undo). Bare keys (Escape etc.) pass
        // through untouched, matching the pre-registry handlers.
        if (keys.toLowerCase().includes("mod")) e.preventDefault();
        handlerRef.current(e);
      },
    });
    return unregister;
    // `keys`/description are part of the identity; handlers read from the ref.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [keys, options.description]);
}
