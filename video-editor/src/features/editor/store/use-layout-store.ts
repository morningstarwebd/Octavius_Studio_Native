/**
 * useLayoutStore - Compatibility wrapper
 * Now uses engine store instead of Zustand
 */

import { useMemo, useCallback } from "react";
import { useLayoutState, useEngineSelector, engineStore, selectActiveClip } from "../engine";
import { setLayout as setLayoutCmd, setCropTarget as setCropTargetCmd, setSelection as setSelectionCmd, setWorkspace as setWorkspaceCmd } from "../engine/commands";

export function useLayoutStore() {
  const state = useLayoutState();
  const activeClip = useEngineSelector(selectActiveClip);

  const setCropTarget = useCallback((target: string | null) => {
    engineStore.dispatch(setCropTargetCmd(target));
  }, []);

  const setActiveMenuItem = useCallback((activeMenuItem: string | null) => {
    engineStore.dispatch(setLayoutCmd({ activeMenuItem }));
  }, []);

  const setShowVideoScopes = useCallback((showVideoScopes: boolean) => {
    engineStore.dispatch(setLayoutCmd({ showVideoScopes }));
  }, []);

  const setWorkspace = useCallback((workspace: "edit" | "color") => {
    engineStore.dispatch(setWorkspaceCmd(workspace));
  }, []);
  
  const setShowMenuItem = useCallback((showMenuItem: boolean) => {
    engineStore.dispatch(setLayoutCmd({ showMenuItem }));
  }, []);
  
  const setShowControlItem = useCallback((showControlItem: boolean) => {
    engineStore.dispatch(setLayoutCmd({ showControlItem }));
  }, []);
  
  const setShowToolboxItem = useCallback((showToolboxItem: boolean) => {
    engineStore.dispatch(setLayoutCmd({ showToolboxItem }));
  }, []);
  
  const setActiveToolboxItem = useCallback((activeToolboxItem: string | null) => {
    engineStore.dispatch(setLayoutCmd({ activeToolboxItem }));
  }, []);
  
  const setFloatingControl = useCallback((floatingControl: string | null) => {
    engineStore.dispatch(setLayoutCmd({ floatingControl }));
  }, []);
  
  const setDrawerOpen = useCallback((drawerOpen: boolean) => {
    engineStore.dispatch(setLayoutCmd({ drawerOpen }));
  }, []);
  
  const setControItemDrawerOpen = useCallback((controItemDrawerOpen: boolean) => {
    engineStore.dispatch(setLayoutCmd({ controItemDrawerOpen }));
  }, []);
  
  const setTypeControlItem = useCallback((typeControlItem: string) => {
    engineStore.dispatch(setLayoutCmd({ typeControlItem }));
  }, []);
  
  const setLabelControlItem = useCallback((labelControlItem: string) => {
    engineStore.dispatch(setLayoutCmd({ labelControlItem }));
  }, []);
  
  const setTrackItem = useCallback((item: any) => {
    if (item?.id) {
      engineStore.dispatch(setSelectionCmd([item.id]));
    } else {
      engineStore.dispatch(setSelectionCmd([]));
    }
  }, []);

  const trackItem = useMemo(() => {
    if (!activeClip) return null;
    return { ...activeClip, id: activeClip.id, details: activeClip.details } as any;
  }, [activeClip]);
  
  return useMemo(() => ({
    ...state,
    trackItem,
    setCropTarget,
    setActiveMenuItem,
    setShowMenuItem,
    setShowControlItem,
    setShowToolboxItem,
    setActiveToolboxItem,
    setFloatingControl,
    setDrawerOpen,
    setTrackItem,
    setControItemDrawerOpen,
    setTypeControlItem,
    setLabelControlItem,
    setShowVideoScopes,
    setWorkspace,
  }), [
    state,
    trackItem,
    setCropTarget,
    setActiveMenuItem,
    setShowMenuItem,
    setShowControlItem,
    setShowToolboxItem,
    setActiveToolboxItem,
    setFloatingControl,
    setDrawerOpen,
    setTrackItem,
    setControItemDrawerOpen,
    setTypeControlItem,
    setLabelControlItem,
    setShowVideoScopes,
    setWorkspace,
  ]);
}

export default useLayoutStore;