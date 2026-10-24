/**
 * useDataState - Compatibility wrapper
 * Now uses engine store instead of Zustand.
 *
 * The engine holds ONLY canonical FontData[]. UI family grouping
 * (ICompactFont[]) is derived — never dispatched, never persisted.
 */

import { useCallback } from "react";
import { useFonts, useCompactFonts } from "../engine";
import { setFonts as setFontsCmd } from "../engine/commands";
import type { FontData } from "../engine/engine-core";
import { dispatchEditorCommand } from "../bridge/dispatch-facade";

export function useDataState() {
  const fonts = useFonts();
  const compactFonts = useCompactFonts();
  const setFonts = useCallback(
    (fonts: FontData[]) => void dispatchEditorCommand(setFontsCmd(fonts)),
    []
  );

  return {
    fonts,
    compactFonts,
    setFonts,
  };
}

export default useDataState;
