/**
 * useDataState - Compatibility wrapper
 * Now uses engine store instead of Zustand.
 *
 * The engine holds ONLY canonical FontData[]. UI family grouping
 * (ICompactFont[]) is derived — never dispatched, never persisted.
 */

import { useFonts, useCompactFonts, engineStore } from "../engine";
import { setFonts as setFontsCmd } from "../engine/commands";
import type { FontData } from "../engine/engine-core";

export function useDataState() {
  const fonts = useFonts();
  const compactFonts = useCompactFonts();

  return {
    fonts,
    compactFonts,
    setFonts: (fonts: FontData[]) => engineStore.dispatch(setFontsCmd(fonts)),
  };
}

export default useDataState;
