import type { FontCatalogItem } from "./types";

/**
 * Fonts shipped with the editor. The TTFs live in `public/fonts` for the DOM
 * preview and are compiled into the native renderer
 * (`evaluation::text_renderer::bundled_font_faces`), so preview and export
 * load the same bytes without a network fetch.
 */
export const BUNDLED_FONTS: FontCatalogItem[] = [
  {
    id: "bundled-inter-regular",
    family: "Inter",
    fullName: "Inter Regular",
    postScriptName: "Inter-Regular",
    style: "Inter-Regular",
    url: "/fonts/Inter-Regular.ttf",
    category: "sans-serif",
  },
  {
    id: "bundled-inter-medium",
    family: "Inter",
    fullName: "Inter Medium",
    postScriptName: "Inter-Medium",
    style: "Inter-Medium",
    url: "/fonts/Inter-Medium.ttf",
    category: "sans-serif",
  },
  {
    id: "bundled-inter-semibold",
    family: "Inter",
    fullName: "Inter SemiBold",
    postScriptName: "Inter-SemiBold",
    style: "Inter-SemiBold",
    url: "/fonts/Inter-SemiBold.ttf",
    category: "sans-serif",
  },
  {
    id: "bundled-inter-bold",
    family: "Inter",
    fullName: "Inter Bold",
    postScriptName: "Inter-Bold",
    style: "Inter-Bold",
    url: "/fonts/Inter-Bold.ttf",
    category: "sans-serif",
  },
  {
    id: "bundled-inter-italic",
    family: "Inter",
    fullName: "Inter Italic",
    postScriptName: "Inter-Italic",
    style: "Inter-Italic",
    url: "/fonts/Inter-Italic.ttf",
    category: "sans-serif",
  },
  {
    id: "bundled-jetbrains-mono-regular",
    family: "JetBrains Mono",
    fullName: "JetBrains Mono Regular",
    postScriptName: "JetBrainsMono-Regular",
    style: "JetBrainsMono-Regular",
    url: "/fonts/JetBrainsMono-Regular.ttf",
    category: "monospace",
  },
];
