import type { FontData } from "../engine/engine-core";
import { ICompactFont, IFont } from "../interfaces/editor";
import { groupBy } from "lodash";

export const loadFonts = async (
  fonts: { family: string; url?: string; weight?: string; style?: string }[]
) => {
  for (const font of fonts) {
    if (!font.url) continue;
    try {
      // Remove any existing font with same family + weight + style to avoid
      // duplicates, then re-register from the URL.
      const existing = Array.from(document.fonts).find(
        (f) =>
          f.family === font.family &&
          (!font.weight || f.weight === font.weight) &&
          (!font.style || f.style === font.style)
      );
      if (existing) {
        document.fonts.delete(existing);
      }
      const descriptors: FontFaceDescriptors = {};
      if (font.weight) descriptors.weight = font.weight;
      if (font.style) descriptors.style = font.style;
      const loaded = await new FontFace(
        font.family,
        `url(${font.url})`,
        descriptors
      ).load();
      document.fonts.add(loaded);
    } catch (e) {
      console.warn(
        `[fonts] Failed to load "${font.family}" (weight:${font.weight || "400"}) from ${font.url}:`,
        e
      );
    }
  }
};

// ─── Canonical ingestion ───────────────────────────────────────────────────
// The font catalog arrives as legacy UI/DB rows. Convert ONCE, here, into the
// engine-canonical FontData. Everything downstream (engine state, snapshot
// writer, UI grouping) consumes only FontData.

export const toFontData = (catalog: IFont[]): FontData[] =>
  catalog.map((f) => ({
    name: f.family,
    postScriptName: f.postScriptName,
    url: f.url,
    category: f.category,
    preview: f.preview,
  }));

/**
 * Normalize font entries loaded from a persisted project blob.
 *
 * Old blobs store raw catalog rows (family-keyed, DB residue) and a redundant
 * compactFonts array. This collapses whatever is in `fonts` into canonical
 * FontData, dropping entries without a resolvable family or PostScript name,
 * so save -> reload round-trips without losing font identity.
 */
export const normalizePersistedFonts = (
  raw: Array<Partial<FontData> & { family?: string }> | undefined
): FontData[] =>
  (raw ?? [])
    .map((f) => ({
      name: f.name ?? f.family ?? "",
      postScriptName: f.postScriptName ?? "",
      url: f.url,
      category: f.category,
      preview: f.preview,
    }))
    .filter((f) => f.name && f.postScriptName);

const styleLabelOf = (postScriptName: string): string => {
  const end = postScriptName.lastIndexOf("-");
  if (end === -1) return "Regular";
  return postScriptName.substring(end + 1).replace("Italic", " Italic");
};

const toStyleRow = (f: FontData): IFont => ({
  family: f.name,
  fullName: styleLabelOf(f.postScriptName),
  postScriptName: f.postScriptName,
  url: f.url,
  preview: f.preview,
  category: f.category,
});

/**
 * Derive the UI family grouping from canonical engine state.
 * Pure view-model computation — the result is never dispatched or persisted.
 */
export const groupFontFamilies = (fonts: FontData[]): ICompactFont[] => {
  const fontsGroupedByFamily = groupBy(fonts, (font) => font.name);

  return Object.keys(fontsGroupedByFamily).map((family) => {
    const fontsInFamily = fontsGroupedByFamily[family];
    const regularFont = fontsInFamily.find((font) =>
      /regular/i.test(font.postScriptName)
    );
    const defaultEntry = regularFont ?? fontsInFamily[0];
    return {
      family,
      styles: fontsInFamily.map(toStyleRow),
      default: toStyleRow(defaultEntry),
    };
  });
};
