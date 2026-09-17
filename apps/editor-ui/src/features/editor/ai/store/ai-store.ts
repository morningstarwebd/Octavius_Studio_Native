import { create } from "zustand";
import type { AIConnectionConfig } from "../types";

/**
 * In-memory ONLY credential/connection store.
 *
 * Deliberately NOT persisted (no zustand `persist`, no localStorage, no IndexedDB).
 * On page reload this store is empty — the user re-enters their key.
 * This keeps API credentials out of Project, EngineStore, autosave, and exports.
 */
interface AIStoreState {
  connection: AIConnectionConfig | null;
  setConnection: (cfg: AIConnectionConfig | null) => void;
  clearConnection: () => void;
}

export type { AIConnectionConfig };

export const useAIStore = create<AIStoreState>((set) => ({
  connection: null,
  setConnection: (cfg) => set({ connection: cfg }),
  clearConnection: () => set({ connection: null }),
}));

export function getAIConnection(): AIConnectionConfig | null {
  return useAIStore.getState().connection;
}
