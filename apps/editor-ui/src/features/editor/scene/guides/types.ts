/**
 * scene/guides/types.ts — Preview Guide state model
 *
 * Pure UI state. Never touches clip/track/media/effect/keyframe/export.
 * Lives in Project.ui.guides (see engine-core.ts).
 */

// ── Composition guides ───────────────────────────────────────────────────────

export type CompositionGuideType =
  | "none"
  | "thirds"
  | "golden"
  | "center"
  | "diagonals"
  | "grid4x4";

export interface CompositionGuideState {
  enabled: boolean;
  type: CompositionGuideType;
  opacity: number; // 0–1
  lineWidth: number; // px in canvas space (1–3 typical)
  color: string; // CSS color
}

// ── Aspect ratio preview ─────────────────────────────────────────────────────

export type AspectPresetId =
  | "16:9"
  | "9:16"
  | "1:1"
  | "4:5"
  | "2:3"
  | "2.39:1"
  | "custom";

export interface AspectRatioGuideState {
  enabled: boolean;
  preset: AspectPresetId | null;
  /** Resolved numeric ratio (width/height). Used when preset is "custom" or to avoid recomputing. */
  ratio: number | null;
  /** Custom ratio numerator/denominator when preset === "custom" */
  customRatio: number | null;
  maskOpacity: number; // 0–1 for dimmed outside
  borderEnabled: boolean;
}

// ── Safe zones ───────────────────────────────────────────────────────────────

export interface Rect {
  /** Normalized 0–1 in composition space */
  x: number;
  y: number;
  w: number;
  h: number;
}

export type SafeZoneKind = "action" | "title" | "subtitle" | "platform";

export interface SafeZonePreset {
  id: string;
  name: string;
  platform?: string;
  aspectRatio?: number;
  zones: Partial<Record<SafeZoneKind, Rect>>;
}

export interface SafeZoneGuideState {
  enabled: boolean;
  presetId: string | null;
  /** Per-kind toggles so each zone is independently toggleable */
  visibleKinds: Record<SafeZoneKind, boolean>;
  opacity: number;
}

// ── Custom overlay ───────────────────────────────────────────────────────────

export interface CustomOverlayGuideState {
  enabled: boolean;
  assetId: string | null;
  /** Resolved URL for rendering (object URL or data URL). Null until resolved. Transient — not persisted. */
  resolvedUrl?: string | null;
  opacity: number;
  scale: number;
  position: { x: number; y: number }; // normalized 0–1 center
}

// ── Root ─────────────────────────────────────────────────────────────────────

export interface PreviewGuideState {
  visible: boolean; // master switch — hides all but remembers sub-states
  /** Snap moved clips to guide lines (optional for backward compatibility). */
  snapToGuides?: boolean;
  composition: CompositionGuideState;
  aspectRatio: AspectRatioGuideState;
  safeZone: SafeZoneGuideState;
  customOverlay: CustomOverlayGuideState;
}

// ── Composition space abstraction (§5 correction) ────────────────────────────

export interface CompositionSpace {
  width: number;
  height: number;
}

/**
 * Active frame inside the project canvas after aspect-ratio framing.
 * Origin is top-left of the canvas; rect is centered.
 */
export interface ActiveFrame {
  x: number;
  y: number;
  width: number;
  height: number;
}
