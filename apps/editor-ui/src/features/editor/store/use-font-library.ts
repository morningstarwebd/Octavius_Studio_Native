import { create } from "zustand";
import { persist } from "zustand/middleware";

interface FontLibraryState {
  favorites: string[];
  recentlyUsed: string[];
  activeCategory: string;
  searchQuery: string;
  
  toggleFavorite: (fontId: string) => void;
  addToRecentlyUsed: (fontId: string) => void;
  setActiveCategory: (category: string) => void;
  setSearchQuery: (query: string) => void;
  isFavorite: (fontId: string) => boolean;
}

export const useFontLibrary = create<FontLibraryState>()(
  persist(
    (set, get) => ({
      favorites: [],
      recentlyUsed: [],
      activeCategory: "all",
      searchQuery: "",
      
      toggleFavorite: (fontId: string) => {
        const { favorites } = get();
        const newFavorites = favorites.includes(fontId)
          ? favorites.filter((id) => id !== fontId)
          : [...favorites, fontId];
        set({ favorites: newFavorites });
      },
      
      addToRecentlyUsed: (fontId: string) => {
        const { recentlyUsed } = get();
        const newRecentlyUsed = [fontId, ...recentlyUsed.filter((id) => id !== fontId)].slice(0, 20);
        set({ recentlyUsed: newRecentlyUsed });
      },
      
      setActiveCategory: (category: string) => set({ activeCategory: category }),
      setSearchQuery: (query: string) => set({ searchQuery: query }),
      
      isFavorite: (fontId: string) => get().favorites.includes(fontId),
    }),
    {
      name: "font-library-storage",
      partialize: (state) => ({
        favorites: state.favorites,
        recentlyUsed: state.recentlyUsed,
      }),
    }
  )
);
