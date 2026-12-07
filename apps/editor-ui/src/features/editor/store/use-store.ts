/**
 * useStore - Pure React implementation
 * No Zustand - uses useState only
 */

import { useState, useCallback, useEffect } from "react";
import type { Moveable } from "@interactify/toolkit";
import { useBackground, useViewTimeline } from "../engine";
import { setBackground as setBackgroundCmd, setViewTimeline as setViewTimelineCmd } from "../engine/commands";
import { useEngineZoom, useEngineSelector } from "../engine/engine-provider";
import { dispatchEditorCommand } from "../bridge/dispatch-facade";

export const EDIT_OBJECT   = "EDIT_OBJECT";
export const ADD_ANIMATION = "ADD_ANIMATION";
export const ADD_ITEMS     = "ADD_ITEMS";
export const LAYER_DELETE  = "LAYER_DELETE";
export const ADD_TRACK     = "ADD_TRACK";

let idCounter = 0;
export const generateId = () => `id-${Date.now()}-${++idCounter}`;

export interface ITrackItem {
  id: string;
  type: string;
  name?: string;
  display: { from: number; to: number };
  trim: { from: number; to: number };
  details: Record<string, unknown>;
  metadata?: Record<string, unknown>;
  [key: string]: unknown;
}

interface IScrollState {
  left?: number;
  top?: number;
}

interface ScaleState {
  index: number;
  unit: number;
  zoom: number;
  segments: number;
}

const defaultScale: ScaleState = { index: 7, unit: 300, zoom: 1 / 300, segments: 5 };
const defaultScroll: IScrollState = { left: 0, top: 0 };

export function useStore() {
  // Phase 4: `playerRef` / `setPlayerRef` are gone with the Remotion player.
  // The scene Moveable ref survives — it is UI geometry, not a time source.
  const [sceneMoveableRef, setSceneMoveableRef] = useState<React.RefObject<Moveable> | null>(null);
  const [scroll, setScroll] = useState<IScrollState>(defaultScroll);

  // The project owns ui.scrollX/Y; the local copy is only a fast pan buffer.
  // Hydrate it when the engine value changes so the two can never disagree
  // (U2).
  const engineScrollX = useEngineSelector((s) => s.ui?.scrollX ?? 0);
  const engineScrollY = useEngineSelector((s) => s.ui?.scrollY ?? 0);
  useEffect(() => {
    setScroll({ left: engineScrollX, top: engineScrollY });
  }, [engineScrollX, engineScrollY]);
  
  const background = useBackground();
  const viewTimeline = useViewTimeline();
  
  const setSceneMoveableRefWrapper = useCallback((ref: React.RefObject<Moveable>) => {
    setSceneMoveableRef(ref);
  }, []);
  
  const setScrollWrapper = useCallback((newScroll: IScrollState) => {
    setScroll(newScroll);
  }, []);
  
  const setBackgroundWrapper = useCallback((bg: { type: "color" | "image"; value: string }) => {
    void dispatchEditorCommand(setBackgroundCmd(bg));
  }, []);
  
  const setViewTimelineWrapper = useCallback((visible: boolean) => {
    void dispatchEditorCommand(setViewTimelineCmd(visible));
  }, []);

  const engineZoom = useEngineZoom();
  
  return {
    sceneMoveableRef,
    scroll,
    scale: { index: 7, unit: 300, zoom: engineZoom, segments: 5 },
    zoom: engineZoom,
    setSceneMoveableRef: setSceneMoveableRefWrapper,
    setScroll: setScrollWrapper,
    background,
    viewTimeline,
    setBackground: setBackgroundWrapper,
    setViewTimeline: setViewTimelineWrapper,
  };
}

export default useStore;