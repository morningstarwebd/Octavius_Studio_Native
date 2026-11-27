/** Pure filtering/sorting helpers for the Project panel ≡ menu. */

export type SortField = "name" | "mediaType" | "duration" | "size";
export interface SortState { field: SortField; desc: boolean }
export interface MetadataFields { duration: boolean; dimensions: boolean; fps: boolean; size: boolean }

export interface AssetLike {
  fileName: string;
  type: string;
  duration?: number;
  fileSize: number;
}

export function matchesQuery(file: AssetLike, query: string): boolean {
  const q = query.trim().toLowerCase();
  return !q || file.fileName.toLowerCase().includes(q);
}

export function sortAssets<T extends AssetLike>(assets: T[], sort: SortState): T[] {
  const dir = sort.desc ? -1 : 1;
  return [...assets].sort((a, b) => {
    let cmp = 0;
    switch (sort.field) {
      case "name": cmp = a.fileName.localeCompare(b.fileName); break;
      case "mediaType": cmp = a.type.localeCompare(b.type); break;
      case "duration": cmp = (a.duration ?? 0) - (b.duration ?? 0); break;
      case "size": cmp = a.fileSize - b.fileSize; break;
    }
    return cmp * dir || a.fileName.localeCompare(b.fileName);
  });
}

export function formatMeta(file: AssetLike & { width?: number; height?: number; fps?: number }, fields: MetadataFields, formatSize: (n: number) => string): string {
  const parts: string[] = [];
  if (fields.duration && typeof file.duration === "number" && Number.isFinite(file.duration)) {
    const s = Math.max(0, Math.floor(file.duration));
    parts.push(`${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`);
  }
  if (fields.dimensions && file.width && file.height) parts.push(`${file.width}×${file.height}`);
  if (fields.fps && file.fps && Number.isFinite(file.fps)) parts.push(`${Math.round(file.fps)}fps`);
  if (fields.size) parts.push(formatSize(file.fileSize));
  return parts.join(" · ");
}
