"use client";

import { createContext, useContext, useState, useCallback, useRef, useLayoutEffect, useEffect, useMemo } from "react";
import type { ReactNode } from "react";
import { runGenie, captureLayoutRects, animateFLIP } from "./panels/panel-animation-layer";
import { prefersReducedMotion, GENIE_DURATIONS, GENIE_EASINGS } from "./panels/genie-animation";

export interface PanelVisibility {
  projectPanel: boolean;
  effectControls: boolean;
  preview: boolean;
  sourceMonitor: boolean;
  audioMeters: boolean;
  keyframePanel: boolean;
  timeline: boolean;
  videoScopes: boolean;
  rotoscopePanel: boolean;
  audioLab: boolean;
  aiChat: boolean;
}

const defaultPanelVisibility: PanelVisibility = {
  projectPanel: true,
  effectControls: true,
  preview: true,
  sourceMonitor: true,
  audioMeters: false,
  keyframePanel: true,
  timeline: true,
  videoScopes: false,
  rotoscopePanel: false,
  audioLab: false,
  aiChat: false,
};

type AnimatedPanel = Exclude<keyof PanelVisibility, "aiChat">;
const ANIMATED: ReadonlySet<string> = new Set<string>([
  "projectPanel",
  "effectControls",
  "preview",
  "sourceMonitor",
  "audioMeters",
  "keyframePanel",
  "timeline",
  "videoScopes",
  "rotoscopePanel",
  "audioLab",
]);

interface PanelVisibilityCtx {
  panelVisibility: PanelVisibility;
  togglePanel: (panel: keyof PanelVisibility) => void;
  setPanelVisible: (panel: keyof PanelVisibility, visible: boolean) => void;
  /** Animated hide/show — used by the editor layout. Falls back to instant when needed. */
  togglePanelAnimated: (panel: keyof PanelVisibility, sourceEl?: HTMLElement | null) => void;
  revealing: Record<string, boolean>;
}

const PanelVisibilityContext = createContext<PanelVisibilityCtx>({
  panelVisibility: defaultPanelVisibility,
  togglePanel: () => {},
  setPanelVisible: () => {},
  togglePanelAnimated: () => {},
  revealing: {},
});

export const usePanelVisibility = () => useContext(PanelVisibilityContext);

export function PanelVisibilityProvider({ children }: { children: ReactNode }) {
  const [panelVisibility, setPanelVisibility] = useState<PanelVisibility>(defaultPanelVisibility);
  // Guards concurrent animations for the same panel
  const animatingRef = useRef<Set<string>>(new Set());
  // Last known rect for each panel — fallback only, fresh geometry is authoritative
  const lastRectRef = useRef<Map<string, DOMRect>>(new Map());
  // Pending FLIP state — captured before commit, consumed in layout effect before paint
  const pendingFlipRef = useRef<{ oldRects: Map<string, DOMRect>; direction: "hide" | "show" } | null>(null);
  // Tracks panels that are mid-show and should render invisibly until reveal
  const [revealing, setRevealing] = useState<Record<string, boolean>>({});

  // Layout FLIP: run before paint after every visibility change that had a pending old snapshot
  useLayoutEffect(() => {
    const pending = pendingFlipRef.current;
    if (!pending) return;
    pendingFlipRef.current = null;
    const newRects = captureLayoutRects();
    const duration = pending.direction === "hide" ? GENIE_DURATIONS.hide : GENIE_DURATIONS.show;
    const easing = pending.direction === "hide" ? GENIE_EASINGS.hide : GENIE_EASINGS.show;
    animateFLIP(pending.oldRects, newRects, duration, easing);
  }, [panelVisibility]);

  // F3: stale geometry cache invalidation — a window resize changes where
  // every panel belongs; the rect captured at hide time is no longer valid.
  // Fresh measurement on show is authoritative; the cache is kept only for
  // potential debug use, so clear it on resize.
  useEffect(() => {
    const onResize = () => lastRectRef.current.clear();
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  const togglePanel = useCallback((panel: keyof PanelVisibility) => {
    setPanelVisibility((prev) => ({ ...prev, [panel]: !prev[panel] }));
  }, []);

  const setPanelVisible = useCallback((panel: keyof PanelVisibility, visible: boolean) => {
    setPanelVisibility((prev) => ({ ...prev, [panel]: visible }));
  }, []);

  const togglePanelAnimated = useCallback(
    (panel: keyof PanelVisibility, sourceEl?: HTMLElement | null) => {
      if (!ANIMATED.has(panel as string)) {
        setPanelVisibility((prev) => ({ ...prev, [panel]: !prev[panel] }));
        return;
      }
      const key = panel as string;
      if (animatingRef.current.has(key)) return;
      if (prefersReducedMotion()) {
        setPanelVisibility((prev) => ({ ...prev, [panel]: !prev[panel] }));
        return;
      }

      const isVisible = panelVisibility[panel];
      const animated = panel as AnimatedPanel;

      if (isVisible) {
        // ── HIDE: single coordinated layout transition
        // OLD → NEW is computed from geometry; every staying panel FLIPs old→new
        // while the hiding panel genies to Window. No generic expand.
        const el = sourceEl ?? document.querySelector<HTMLElement>(`[data-genie-panel="${key}"]`);
        const rect = el?.getBoundingClientRect() ?? null;
        if (!rect || rect.width < 8 || rect.height < 8) {
          setPanelVisibility((prev) => ({ ...prev, [panel]: !prev[panel] }));
          return;
        }
        lastRectRef.current.set(key, rect);
        const oldRects = captureLayoutRects();
        pendingFlipRef.current = { oldRects, direction: "hide" };
        animatingRef.current.add(key);
        // Fire genie (async) — it snapshots before we mutate
        const p = runGenie(animated, "hide", { fromRect: rect });
        // Commit hidden at genie START — real panel disappears behind overlay
        // New layout will FLIP in useLayoutEffect before paint (no flash)
        queueMicrotask(() => {
          setPanelVisibility((prev) => ({ ...prev, [panel]: false }));
        });
        void p.finally(() => {
          animatingRef.current.delete(key);
        });
      } else {
        // ── SHOW: single coordinated layout transition
        // OLD (without A) → NEW (with A). Every staying panel FLIPs old→new
        // while A genies Window→newRect. Geometry is ALWAYS derived from the
        // current committed layout — lastRectRef (cached at hide time) is
        // never used as a flight destination (F3). Fresh measurement after
        // mount is authoritative; if it fails we retry one frame rather than
        // falling back to stale geometry.
        const oldRects = captureLayoutRects();
        pendingFlipRef.current = { oldRects, direction: "show" };
        animatingRef.current.add(key);
        setRevealing((prev) => ({ ...prev, [key]: true }));
        setPanelVisibility((prev) => ({ ...prev, [panel]: true }));
        requestAnimationFrame(() => {
          requestAnimationFrame(async () => {
            // Fresh geometry is authoritative — never fall back to stale stored rect.
            let toRect: DOMRect | null = null;
            const fresh = document.querySelector<HTMLElement>(`[data-genie-panel="${key}"]`)?.getBoundingClientRect() ?? null;
            if (fresh && fresh.width > 8 && fresh.height > 8) toRect = fresh;
            // One-frame retry: the panel may not have settled its flex size yet
            // (react-resizable-panels commits layout asynchronously on mount).
            if (!toRect || toRect.width < 8 || toRect.height < 8) {
              await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
              const retry = document.querySelector<HTMLElement>(`[data-genie-panel="${key}"]`)?.getBoundingClientRect() ?? null;
              if (retry && retry.width > 8 && retry.height > 8) toRect = retry;
            }
            if (!toRect || toRect.width < 8 || toRect.height < 8) {
              // No valid current geometry: reveal instantly without a
              // mispositioned genie flight (F2-style trustworthy fallback).
              setRevealing((prev) => {
                const n = { ...prev };
                delete n[key];
                return n;
              });
              animatingRef.current.delete(key);
              return;
            }
            let didArrive = false;
            const onArrive = () => {
              if (didArrive) return;
              didArrive = true;
              setRevealing((prev) => {
                const n = { ...prev };
                delete n[key];
                return n;
              });
            };
            try {
              await runGenie(animated, "show", { toRect, onArrive });
              onArrive();
            } catch (error) {
              // A throwing genie would otherwise leave `revealing[key]` true
              // forever — the panel nominally visible, actually hidden.
              console.error("[panel-visibility] genie show failed; revealing instantly", error);
              onArrive();
            } finally {
              animatingRef.current.delete(key);
              onArrive();
            }
          });
        });
      }
    },
    [panelVisibility]
  );

  // Expose for non-React callers (e.g., timeline's direct engine dispatch) so they can trigger genie
  useEffect(() => {
    if (typeof window !== "undefined") {
      (window as any).__panelToggleAnimated = togglePanelAnimated;
    }
    return () => {
      if (typeof window !== "undefined" && (window as any).__panelToggleAnimated === togglePanelAnimated) {
        delete (window as any).__panelToggleAnimated;
      }
    };
  }, [togglePanelAnimated]);



  const ctxValue = useMemo<PanelVisibilityCtx>(() => ({
    panelVisibility, togglePanel, setPanelVisible, togglePanelAnimated, revealing,
  }), [panelVisibility, togglePanel, setPanelVisible, togglePanelAnimated, revealing]);

  return (
    <PanelVisibilityContext.Provider value={ctxValue}>
      {children}
    </PanelVisibilityContext.Provider>
  );
}

// Helper for wrappers to check if a panel is in its reveal-invisible phase
export function useIsRevealing(panel: keyof PanelVisibility): boolean {
  const { revealing } = useContext(PanelVisibilityContext);
  return !!revealing[panel as string];
}
