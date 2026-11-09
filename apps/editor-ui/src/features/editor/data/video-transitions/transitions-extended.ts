// Part 2 of the split module (mechanical; logic unchanged).
import type { TransitionCategory, TransitionControl, VideoTransitionDef } from "./transitions-base";
import { ADDITIVE_DISSOLVE, BAND_SLIDE, CENTER_SPLIT, CHECKERBOARD, CLOCK_WIPE, CROSS_DISSOLVE, CROSS_ZOOM, DIP_TO_BLACK, DIP_TO_WHITE, FILM_DISSOLVE, FI_BLOCK_MOTION, FI_EARTHQUAKE, FI_FLICKER, FI_FLIP_MOTION, FI_FOLD_MOTION, FI_GLITCH_2, FI_LIQUID_DISTORTION, FI_POP_MOTION, FI_PULL_MOTION, FI_SPIN_MOTION, FI_SPRING_MOTION, FI_TYPEWRITER, FI_VHS_DAMAGE, INSET, IRIS_BOX, IRIS_CROSS, IRIS_DIAMOND, IRIS_ROUND, NON_ADDITIVE_DISSOLVE, PAGE_PEEL, PAGE_TURN, PINWHEEL, PUSH, RADIAL_WIPE, RANDOM_BLOCKS, RANDOM_WIPE, SLIDE, SPIRAL_BOXES, WEDGE_WIPE, WHIP, WIPE, durationControl, easingControl } from "./transitions-base";


// ─────────────────────────────────────────────────────────────────────────────
// FILM IMPACT — ESSENTIALS
// ─────────────────────────────────────────────────────────────────────────────

export const makeFilmImpactEssential = (id: string, kind: string, name: string, description: string, extras: TransitionControl[] = []): VideoTransitionDef => ({
  id,
  kind,
  name,
  category: "film-impact-essentials",
  description,
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, ...extras],
});

export const FI_BLUR_TO_COLOR: VideoTransitionDef = makeFilmImpactEssential("t-fi-blur-color", "fi-blur-to-color", "FI: Blur to Color Impacts", "Blur out to a solid color, then in.", [{ key: "color", label: "Dip Color", type: "color", default: "#000000" }]);
export const FI_BURN_CHROMA: VideoTransitionDef = makeFilmImpactEssential("t-fi-burn-chroma", "fi-burn-chroma", "FI: Burn Chroma Impacts", "Chromatic burn through transition.");
export const FI_CHAOS: VideoTransitionDef = makeFilmImpactEssential("t-fi-chaos", "fi-chaos", "FI: Chaos Impacts", "Random chaotic pixel scatter.");
export const FI_MOSAIC_IMPACT: VideoTransitionDef = makeFilmImpactEssential("t-fi-mosaic", "fi-mosaic-impact", "FI: Mosaic Impacts", "Pixelation builds and dissolves.", [{ key: "blockSize", label: "Block Size", type: "range", default: 30, min: 1, max: 200, step: 1, unit: "px" }]);
export const FI_STAR_WIPE: VideoTransitionDef = makeFilmImpactEssential("t-fi-star-wipe", "fi-star-wipe-impact", "FI: Star Wipe Impacts", "Star-shaped wipe.", [{ key: "points", label: "Points", type: "range", default: 5, min: 3, max: 12, step: 1 }]);
export const FI_STRETCH: VideoTransitionDef = makeFilmImpactEssential("t-fi-stretch", "fi-stretch-impact", "FI: Stretch Impacts", "Elastic stretch transition.");

// ─────────────────────────────────────────────────────────────────────────────
// FILM IMPACT — SMART TOOLS
// ─────────────────────────────────────────────────────────────────────────────

export const FI_MOTION_CAMERA: VideoTransitionDef = {
  id: "t-fi-motion-camera",
  kind: "fi-motion-camera",
  name: "FI: Motion Camera",
  category: "film-impact-smart-tools",
  description: "Simulates a real camera movement to join two clips.",
  defaultDuration: 0.75,
  controls: [
    durationControl,
    { key: "cameraMove", label: "Camera Move", type: "select", default: "dolly-in", options: [{ label: "Dolly In", value: "dolly-in" }, { label: "Dolly Out", value: "dolly-out" }, { label: "Pan Left", value: "pan-left" }, { label: "Pan Right", value: "pan-right" }, { label: "Tilt Up", value: "tilt-up" }, { label: "Tilt Down", value: "tilt-down" }] },
    easingControl,
  ],
};

export const FI_MOTION_TWEEN: VideoTransitionDef = {
  id: "t-fi-motion-tween",
  kind: "fi-motion-tween",
  name: "FI: Motion Tween",
  category: "film-impact-smart-tools",
  description: "Morphs between two clip positions/scales using tween curves.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl],
};

export const FI_SHAPE_FLOW: VideoTransitionDef = {
  id: "t-fi-shape-flow",
  kind: "fi-shape-flow",
  name: "FI: Shape Flow",
  category: "film-impact-smart-tools",
  description: "Custom shape matte wipe between clips.",
  defaultDuration: 0.5,
  controls: [
    durationControl,
    { key: "shape", label: "Shape", type: "select", default: "circle", options: [{ label: "Circle", value: "circle" }, { label: "Star", value: "star" }, { label: "Diamond", value: "diamond" }, { label: "Heart", value: "heart" }] },
    easingControl,
  ],
};

// ─────────────────────────────────────────────────────────────────────────────
// FILM IMPACT — TRANSFORMERS
// ─────────────────────────────────────────────────────────────────────────────

export const makeFilmImpactTransformer = (id: string, kind: string, name: string, description: string, extras: TransitionControl[] = []): VideoTransitionDef => ({
  id, kind, name, category: "film-impact-transformers", description, defaultDuration: 0.5,
  controls: [durationControl, easingControl, { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" }, ...extras],
});

export const FI_3D_ROLL: VideoTransitionDef = makeFilmImpactTransformer("t-fi-3d-roll", "fi-3d-roll", "FI: 3D Roll Impacts", "3D cylinder roll between clips.");
export const FI_3D_SPIN: VideoTransitionDef = makeFilmImpactTransformer("t-fi-3d-spin", "fi-3d-spin", "FI: 3D Spin Impacts", "3D cube spin transition.");
export const FI_FILM_ROLL: VideoTransitionDef = makeFilmImpactTransformer("t-fi-film-roll", "fi-film-roll", "FI: Film Roll Impacts", "Classic film roll wind-on effect.");
export const FI_LOUVER: VideoTransitionDef = makeFilmImpactTransformer("t-fi-louver", "fi-louver", "FI: Louver Impacts", "Venetian blind flip panels.", [{ key: "panels", label: "Panels", type: "range", default: 8, min: 2, max: 24, step: 1 }]);
export const FI_MIRROR_IMPACT: VideoTransitionDef = makeFilmImpactTransformer("t-fi-mirror", "fi-mirror-impact", "FI: Mirror Impacts", "Mirror reflection transition.");
export const FI_PAGE_PEEL_IMPACT: VideoTransitionDef = makeFilmImpactTransformer("t-fi-page-peel", "fi-page-peel-impact", "FI: Page Peel Impacts", "Animated page peel with shadow.");
export const FI_PANEL_WIPE: VideoTransitionDef = makeFilmImpactTransformer("t-fi-panel-wipe", "fi-panel-wipe", "FI: Panel Wipe Impacts", "Multi-panel wipe across the frame.", [{ key: "panels", label: "Panels", type: "range", default: 4, min: 2, max: 12, step: 1 }]);
export const FI_PLATEAU_WIPE: VideoTransitionDef = makeFilmImpactTransformer("t-fi-plateau-wipe", "fi-plateau-wipe", "FI: Plateau Wipe Impacts", "Plateau-shaped reveal wipe.");
export const FI_SLICE: VideoTransitionDef = makeFilmImpactTransformer("t-fi-slice", "fi-slice", "FI: Slice Impacts", "Slices clip into strips that slide apart.", [{ key: "slices", label: "Slices", type: "range", default: 8, min: 2, max: 32, step: 1 }]);
export const FI_SPLIT_IMPACT: VideoTransitionDef = makeFilmImpactTransformer("t-fi-split", "fi-split-impact", "FI: Split Impacts", "Splits the frame into sections.", [{ key: "orientation", label: "Orientation", type: "select", default: "horizontal", options: [{ label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] }]);
export const FI_STRETCH_WIPE: VideoTransitionDef = makeFilmImpactTransformer("t-fi-stretch-wipe", "fi-stretch-wipe", "FI: Stretch Wipe Impacts", "Elastic stretch wipe transition.");
export const FI_WAVE: VideoTransitionDef = makeFilmImpactTransformer("t-fi-wave", "fi-wave-impact", "FI: Wave Impacts", "Wave distortion wipe.", [{ key: "amplitude", label: "Amplitude", type: "range", default: 50, min: 0, max: 200, step: 1, unit: "px" }]);

// ─────────────────────────────────────────────────────────────────────────────
// IMMERSIVE VIDEO (360 transitions)
// ─────────────────────────────────────────────────────────────────────────────

export const makeImmersive = (id: string, kind: string, name: string, description: string): VideoTransitionDef => ({
  id, kind, name, category: "immersive-video", description, defaultDuration: 0.75,
  controls: [durationControl, { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" }],
});

export const FI_VR_CHROMA_LEAKS: VideoTransitionDef = makeImmersive("t-vr-chroma", "vr-chroma-leaks", "FI: Chroma Leaks", "360° chromatic leak transition.");
export const FI_VR_GRADIENT_WIPE: VideoTransitionDef = makeImmersive("t-vr-gradient", "vr-gradient-wipe", "FI: Gradient Wipe", "Gradient wipe for 360° content.");
export const FI_VR_IRIS_WIPE: VideoTransitionDef = makeImmersive("t-vr-iris", "vr-iris-wipe", "FI: Iris Wipe", "Iris wipe adapted for 360° projection.");
export const FI_VR_RANDOM_BLOCKS: VideoTransitionDef = makeImmersive("t-vr-random-blocks", "vr-random-blocks", "FI: Random Blocks", "Random block dissolve for 360°.");
export const FI_VR_SPHERICAL_BLUR: VideoTransitionDef = makeImmersive("t-vr-spherical-blur", "vr-spherical-blur", "FI: Spherical Blur", "Spherical blur transition for VR.");

// ─────────────────────────────────────────────────────────────────────────────
// MASTER REGISTRY
// ─────────────────────────────────────────────────────────────────────────────

// FilmImpact Transformers and Smart Tools disabled per product decision.
// Definitions stay in the registry and still appear in the Transitions panel,
// but are GRAYED OUT and cannot be applied. Renderer support remains so old
// projects keep rendering and exporting.
export const DISABLED_TRANSITION_CATEGORIES = new Set<TransitionCategory>([
  "film-impact-smart-tools",
  "film-impact-transformers",
]);

export const DISABLED_TRANSITION_KINDS = new Set(
  [
    FI_MOTION_CAMERA, FI_MOTION_TWEEN, FI_SHAPE_FLOW,
    FI_3D_ROLL, FI_3D_SPIN, FI_FILM_ROLL, FI_LOUVER, FI_MIRROR_IMPACT, FI_PAGE_PEEL_IMPACT,
    FI_PANEL_WIPE, FI_PLATEAU_WIPE, FI_SLICE, FI_SPLIT_IMPACT, FI_STRETCH_WIPE, FI_WAVE,
  ].filter((t) => DISABLED_TRANSITION_CATEGORIES.has(t.category)).map((t) => t.kind)
);

export function isTransitionDisabled(kind: string): boolean {
  return DISABLED_TRANSITION_KINDS.has(kind);
}

export const VIDEO_TRANSITIONS: VideoTransitionDef[] = [
  ADDITIVE_DISSOLVE, CROSS_DISSOLVE, DIP_TO_BLACK, DIP_TO_WHITE, FILM_DISSOLVE, NON_ADDITIVE_DISSOLVE,
  FI_BLOCK_MOTION, FI_FLIP_MOTION, FI_FOLD_MOTION, FI_POP_MOTION, FI_PULL_MOTION, FI_SPIN_MOTION, FI_SPRING_MOTION, FI_TYPEWRITER,
  FI_EARTHQUAKE, FI_FLICKER, FI_GLITCH_2, FI_LIQUID_DISTORTION, FI_VHS_DAMAGE,
  FI_BLUR_TO_COLOR, FI_BURN_CHROMA, FI_CHAOS, FI_MOSAIC_IMPACT,
  FI_STAR_WIPE, FI_STRETCH,
  FI_MOTION_CAMERA, FI_MOTION_TWEEN, FI_SHAPE_FLOW,
  FI_3D_ROLL, FI_3D_SPIN, FI_FILM_ROLL, FI_LOUVER, FI_MIRROR_IMPACT, FI_PAGE_PEEL_IMPACT,
  FI_PANEL_WIPE, FI_PLATEAU_WIPE, FI_SLICE, FI_SPLIT_IMPACT, FI_STRETCH_WIPE, FI_WAVE,
  FI_VR_CHROMA_LEAKS, FI_VR_GRADIENT_WIPE, FI_VR_IRIS_WIPE,
  FI_VR_RANDOM_BLOCKS, FI_VR_SPHERICAL_BLUR,
  IRIS_BOX, IRIS_CROSS, IRIS_DIAMOND, IRIS_ROUND,
  PAGE_PEEL, PAGE_TURN,
  BAND_SLIDE, CENTER_SPLIT, PUSH, SLIDE, WHIP,
  CHECKERBOARD, CLOCK_WIPE, INSET,
  PINWHEEL, RADIAL_WIPE, RANDOM_BLOCKS, RANDOM_WIPE, SPIRAL_BOXES,
  WEDGE_WIPE, WIPE,
  CROSS_ZOOM,
];

export function getTransitionDef(kind: string): VideoTransitionDef | undefined {
  // Canonical aliases: editor stores "fade" for cross-dissolve and "circle" for
  // iris-round, but the parity harness / legacy snapshots may use the legacy
  // names. Resolve aliases before lookup so preview and pipeline stay consistent.
  if (kind === "cross-dissolve") kind = "fade";
  if (kind === "iris-round") kind = "circle";
  // Donor (FilmCraft) legacy ids: pixel-identical to the base arms
  // (filmcraft-main/crates/render/src/transitions/legacy.rs strips "_legacy"
  // and dispatches on the base id). Resolve to host canonical kinds.
  // NOTE: split_legacy is intentionally NOT mapped: donor `split` (two halves
  // sliding horizontally) differs from host center-split (four quadrants
  // moving diagonally). It is adopted as its own kind in the wipe batch.
  const DONOR_LEGACY_ALIAS: Record<string, string> = {
    cross_dissolve_legacy: "cross-dissolve",
    additive_dissolve_legacy: "additive-dissolve",
    film_dissolve_legacy: "film-dissolve",
    dip_to_black_legacy: "dip-to-black",
    dip_to_white_legacy: "dip-to-white",
    clock_wipe_legacy: "clockWipe",
    radial_wipe_legacy: "radial-wipe",
    push_legacy: "push",
    whip_legacy: "whip",
    slide_legacy: "slide",
    cross_zoom_legacy: "cross-zoom",
  };
  if (DONOR_LEGACY_ALIAS[kind] !== undefined) kind = DONOR_LEGACY_ALIAS[kind];
  if (kind === "cross-dissolve") kind = "fade";
  return VIDEO_TRANSITIONS.find((t) => t.kind === kind) ?? ADOPTED_VIDEO_TRANSITIONS.find((t) => t.kind === kind);
}

export const ADOPTED_VIDEO_TRANSITIONS: VideoTransitionDef[] = [
  {
    id: "t-linear-wipe",
    kind: "linear-wipe",
    name: "Linear Wipe",
    category: "wipe",
    description: "Donor-faithful linear field wipe with angle, feather, and border controls.",
    defaultDuration: 0.5,
    controls: [
      durationControl,
      { key: "angle", label: "Angle", type: "range", default: 90, min: 0, max: 360, step: 1, unit: "°" },
      { key: "feather", label: "Feather", type: "range", default: 0, min: 0, max: 1000, step: 1, unit: "px" },
      { key: "border_width", label: "Border Width", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "px" },
      { key: "border_color", label: "Border Color", type: "color", default: "#000000" },
    ],
  },
  {
    id: "t-soft-wipe",
    kind: "soft-wipe",
    name: "Soft Wipe",
    category: "wipe",
    description: "Linear field wipe with wide soft feather.",
    defaultDuration: 0.5,
    controls: [
      durationControl,
      { key: "angle", label: "Angle", type: "range", default: 90, min: 0, max: 360, step: 1, unit: "°" },
      { key: "feather", label: "Feather", type: "range", default: 300, min: 0, max: 1000, step: 1, unit: "px" },
      { key: "border_width", label: "Border Width", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "px" },
      { key: "border_color", label: "Border Color", type: "color", default: "#000000" },
    ],
  },
  {
    id: "t-neon-wipe",
    kind: "neon-wipe",
    name: "Neon Wipe",
    category: "wipe",
    description: "Field wipe with luminous neon core and glowing halo.",
    defaultDuration: 0.5,
    controls: [
      durationControl,
      { key: "angle", label: "Angle", type: "range", default: 90, min: 0, max: 360, step: 1, unit: "°" },
      { key: "glow", label: "Glow Width", type: "range", default: 40, min: 1, max: 200, step: 1, unit: "px" },
      { key: "amount", label: "Glow Intensity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%" },
      { key: "color", label: "Neon Color", type: "color", default: "#33e6ff" },
    ],
  },
];

export function getTransitionsByCategory(category: TransitionCategory): VideoTransitionDef[] {
  return VIDEO_TRANSITIONS.filter((t) => t.category === category);
}

export const TRANSITION_CATEGORY_LABELS: Record<TransitionCategory, string> = {
  "dissolve": "Dissolve",
  "film-impact-animation": "Film Impact Animation",
  "film-impact-distortions": "Film Impact Distortions",
  "film-impact-essentials": "Film Impact Essentials",
  "film-impact-smart-tools": "Film Impact Smart Tools",
  "film-impact-transformers": "Film Impact Transformers",
  "immersive-video": "Immersive Video",
  "iris": "Iris",
  "page-peel": "Page Peel",
  "slide": "Slide",
  "wipe": "Wipe",
  "zoom": "Zoom",
};

export const TRANSITION_CATEGORY_ORDER: TransitionCategory[] = [
  "dissolve", "film-impact-animation", "film-impact-distortions", "film-impact-essentials",
  "film-impact-smart-tools", "film-impact-transformers",
  "immersive-video", "iris", "page-peel", "slide", "wipe", "zoom",
];