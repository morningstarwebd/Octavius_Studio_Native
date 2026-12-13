// Part 2 of the split module (mechanical; logic unchanged).
import type { TransitionCategory, TransitionControl, VideoTransitionDef } from "./transitions-base";
import { ADDITIVE_DISSOLVE, BAND_SLIDE, CENTER_SPLIT, CHECKERBOARD, CLOCK_WIPE, CROSS_DISSOLVE, CROSS_ZOOM, DIP_TO_BLACK, DIP_TO_WHITE, FILM_DISSOLVE, OCX_BLOCK_MOTION, OCX_EARTHQUAKE, OCX_FLICKER, OCX_FLIP_MOTION, OCX_FOLD_MOTION, OCX_GLITCH_2, OCX_LIQUID_DISTORTION, OCX_POP_MOTION, OCX_PULL_MOTION, OCX_SPIN_MOTION, OCX_SPRING_MOTION, OCX_TYPEWRITER, OCX_VHS_DAMAGE, INSET, IRIS_BOX, IRIS_CROSS, IRIS_DIAMOND, IRIS_ROUND, NON_ADDITIVE_DISSOLVE, PAGE_PEEL, PAGE_TURN, PINWHEEL, PUSH, RADIAL_WIPE, RANDOM_BLOCKS, RANDOM_WIPE, SLIDE, SPIRAL_BOXES, WEDGE_WIPE, WHIP, WIPE, durationControl, easingControl } from "./transitions-base";


// ─────────────────────────────────────────────────────────────────────────────
// FILM IMPACT — ESSENTIALS
// ─────────────────────────────────────────────────────────────────────────────

export const makeFilmImpactEssential = (id: string, kind: string, name: string, description: string, extras: TransitionControl[] = []): VideoTransitionDef => ({
  id,
  kind,
  name,
  category: "essential-looks",
  description,
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, ...extras],
});

export const OCX_BLUR_TO_COLOR: VideoTransitionDef = makeFilmImpactEssential("t-fi-blur-color", "ocx-blur-to-color", "FI: Blur to Color Impacts", "Blur out to a solid color, then in.", [{ key: "color", label: "Dip Color", type: "color", default: "#000000" }]);
export const OCX_BURN_CHROMA: VideoTransitionDef = makeFilmImpactEssential("t-fi-burn-chroma", "ocx-burn-chroma", "FI: Burn Chroma Impacts", "Chromatic burn through transition.");
export const OCX_CHAOS: VideoTransitionDef = makeFilmImpactEssential("t-fi-chaos", "ocx-chaos", "FI: Chaos Impacts", "Random chaotic pixel scatter.");
export const OCX_MOSAIC_IMPACT: VideoTransitionDef = makeFilmImpactEssential("t-fi-mosaic", "ocx-mosaic-impact", "FI: Mosaic Impacts", "Pixelation builds and dissolves.", [{ key: "blockSize", label: "Block Size", type: "range", default: 30, min: 1, max: 200, step: 1, unit: "px" }]);
export const OCX_STAR_WIPE: VideoTransitionDef = makeFilmImpactEssential("t-fi-star-wipe", "ocx-star-wipe-impact", "FI: Star Wipe Impacts", "Star-shaped wipe.", [{ key: "points", label: "Points", type: "range", default: 5, min: 3, max: 12, step: 1 }]);
export const OCX_STRETCH: VideoTransitionDef = makeFilmImpactEssential("t-fi-stretch", "ocx-stretch-impact", "FI: Stretch Impacts", "Elastic stretch transition.");

// ─────────────────────────────────────────────────────────────────────────────
// SMART TOOLS
// ─────────────────────────────────────────────────────────────────────────────

export const OCX_MOTION_CAMERA: VideoTransitionDef = {
  id: "ocx-tr-motion-camera",
  kind: "ocx-motion-camera",
  name: "Regal Motion",
  category: "smart-looks",
  description: "Simulates a real camera movement to join two clips.",
  defaultDuration: 0.75,
  controls: [
    durationControl,
    { key: "cameraMove", label: "Camera Move", type: "select", default: "dolly-in", options: [{ label: "Dolly In", value: "dolly-in" }, { label: "Dolly Out", value: "dolly-out" }, { label: "Pan Left", value: "pan-left" }, { label: "Pan Right", value: "pan-right" }, { label: "Tilt Up", value: "tilt-up" }, { label: "Tilt Down", value: "tilt-down" }] },
    easingControl,
  ],
};

export const OCX_MOTION_TWEEN: VideoTransitionDef = {
  id: "ocx-tr-motion-tween",
  kind: "ocx-motion-tween",
  name: "Regal Tween",
  category: "smart-looks",
  description: "Morphs between two clip positions/scales using tween curves.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl],
};

export const OCX_SHAPE_FLOW: VideoTransitionDef = {
  id: "ocx-tr-shape-flow",
  kind: "ocx-shape-flow",
  name: "Regal Flow",
  category: "smart-looks",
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
  id, kind, name, category: "transformer-looks", description, defaultDuration: 0.5,
  controls: [durationControl, easingControl, { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" }, ...extras],
});

export const FI_3D_ROLL: VideoTransitionDef = makeFilmImpactTransformer("t-fi-3d-roll", "ocx-3d-roll", "FI: 3D Roll Impacts", "3D cylinder roll between clips.");
export const FI_3D_SPIN: VideoTransitionDef = makeFilmImpactTransformer("t-fi-3d-spin", "ocx-3d-spin", "FI: 3D Spin Impacts", "3D cube spin transition.");
export const OCX_FILM_ROLL: VideoTransitionDef = makeFilmImpactTransformer("t-fi-film-roll", "ocx-film-roll", "FI: Film Roll Impacts", "Classic film roll wind-on effect.");
export const OCX_LOUVER: VideoTransitionDef = makeFilmImpactTransformer("t-fi-louver", "ocx-louver", "FI: Louver Impacts", "Venetian blind flip panels.", [{ key: "panels", label: "Panels", type: "range", default: 8, min: 2, max: 24, step: 1 }]);
export const OCX_MIRROR_IMPACT: VideoTransitionDef = makeFilmImpactTransformer("t-fi-mirror", "ocx-mirror-impact", "FI: Mirror Impacts", "Mirror reflection transition.");
export const OCX_PAGE_PEEL_IMPACT: VideoTransitionDef = makeFilmImpactTransformer("t-fi-page-peel", "ocx-page-peel-impact", "FI: Page Peel Impacts", "Animated page peel with shadow.");
export const OCX_PANEL_WIPE: VideoTransitionDef = makeFilmImpactTransformer("t-fi-panel-wipe", "ocx-panel-wipe", "FI: Panel Wipe Impacts", "Multi-panel wipe across the frame.", [{ key: "panels", label: "Panels", type: "range", default: 4, min: 2, max: 12, step: 1 }]);
export const OCX_PLATEAU_WIPE: VideoTransitionDef = makeFilmImpactTransformer("t-fi-plateau-wipe", "ocx-plateau-wipe", "FI: Plateau Wipe Impacts", "Plateau-shaped reveal wipe.");
export const OCX_SLICE: VideoTransitionDef = makeFilmImpactTransformer("t-fi-slice", "ocx-slice", "FI: Slice Impacts", "Slices clip into strips that slide apart.", [{ key: "slices", label: "Slices", type: "range", default: 8, min: 2, max: 32, step: 1 }]);
export const OCX_SPLIT_IMPACT: VideoTransitionDef = makeFilmImpactTransformer("t-fi-split", "ocx-split-impact", "FI: Split Impacts", "Splits the frame into sections.", [{ key: "orientation", label: "Orientation", type: "select", default: "horizontal", options: [{ label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] }]);
export const OCX_STRETCH_WIPE: VideoTransitionDef = makeFilmImpactTransformer("t-fi-stretch-wipe", "ocx-stretch-wipe", "FI: Stretch Wipe Impacts", "Elastic stretch wipe transition.");
export const OCX_WAVE: VideoTransitionDef = makeFilmImpactTransformer("t-fi-wave", "ocx-wave-impact", "FI: Wave Impacts", "Wave distortion wipe.", [{ key: "amplitude", label: "Amplitude", type: "range", default: 50, min: 0, max: 200, step: 1, unit: "px" }]);

// ─────────────────────────────────────────────────────────────────────────────
// IMMERSIVE VIDEO (360 transitions)
// ─────────────────────────────────────────────────────────────────────────────

export const makeImmersive = (id: string, kind: string, name: string, description: string): VideoTransitionDef => ({
  id, kind, name, category: "immersive-video", description, defaultDuration: 0.75,
  controls: [durationControl, { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" }],
});

export const OCX_VR_CHROMA_LEAKS: VideoTransitionDef = makeImmersive("t-vr-chroma", "ocx-vr-chroma-leaks", "FI: Chroma Leaks", "360° chromatic leak transition.");
export const OCX_VR_GRADIENT_WIPE: VideoTransitionDef = makeImmersive("t-vr-gradient", "ocx-vr-gradient-wipe", "FI: Gradient Wipe", "Gradient wipe for 360° content.");
export const OCX_VR_IRIS_WIPE: VideoTransitionDef = makeImmersive("t-vr-iris", "ocx-vr-iris-wipe", "FI: Iris Wipe", "Iris wipe adapted for 360° projection.");
export const OCX_VR_RANDOM_BLOCKS: VideoTransitionDef = makeImmersive("t-vr-random-blocks", "ocx-vr-random-blocks", "FI: Random Blocks", "Random block dissolve for 360°.");
export const OCX_VR_SPHERICAL_BLUR: VideoTransitionDef = makeImmersive("t-vr-spherical-blur", "ocx-vr-spherical-blur", "FI: Spherical Blur", "Spherical blur transition for VR.");

// ─────────────────────────────────────────────────────────────────────────────
// MASTER REGISTRY
// ─────────────────────────────────────────────────────────────────────────────

// FilmImpact Transformers and Smart Tools disabled per product decision.
// Definitions stay in the registry and still appear in the Transitions panel,
// but are GRAYED OUT and cannot be applied. Renderer support remains so old
// projects keep rendering and exporting.
export const DISABLED_TRANSITION_CATEGORIES = new Set<TransitionCategory>([
  "smart-looks",
  "transformer-looks",
]);

export const DISABLED_TRANSITION_KINDS = new Set(
  [
    OCX_MOTION_CAMERA, OCX_MOTION_TWEEN, OCX_SHAPE_FLOW,
    FI_3D_ROLL, FI_3D_SPIN, OCX_FILM_ROLL, OCX_LOUVER, OCX_MIRROR_IMPACT, OCX_PAGE_PEEL_IMPACT,
    OCX_PANEL_WIPE, OCX_PLATEAU_WIPE, OCX_SLICE, OCX_SPLIT_IMPACT, OCX_STRETCH_WIPE, OCX_WAVE,
  ].filter((t) => DISABLED_TRANSITION_CATEGORIES.has(t.category)).map((t) => t.kind)
);

export function isTransitionDisabled(kind: string): boolean {
  return DISABLED_TRANSITION_KINDS.has(kind);
}

export const VIDEO_TRANSITIONS: VideoTransitionDef[] = [
  ADDITIVE_DISSOLVE, CROSS_DISSOLVE, DIP_TO_BLACK, DIP_TO_WHITE, FILM_DISSOLVE, NON_ADDITIVE_DISSOLVE,
  OCX_BLOCK_MOTION, OCX_FLIP_MOTION, OCX_FOLD_MOTION, OCX_POP_MOTION, OCX_PULL_MOTION, OCX_SPIN_MOTION, OCX_SPRING_MOTION, OCX_TYPEWRITER,
  OCX_EARTHQUAKE, OCX_FLICKER, OCX_GLITCH_2, OCX_LIQUID_DISTORTION, OCX_VHS_DAMAGE,
  OCX_BLUR_TO_COLOR, OCX_BURN_CHROMA, OCX_CHAOS, OCX_MOSAIC_IMPACT,
  OCX_STAR_WIPE, OCX_STRETCH,
  OCX_MOTION_CAMERA, OCX_MOTION_TWEEN, OCX_SHAPE_FLOW,
  FI_3D_ROLL, FI_3D_SPIN, OCX_FILM_ROLL, OCX_LOUVER, OCX_MIRROR_IMPACT, OCX_PAGE_PEEL_IMPACT,
  OCX_PANEL_WIPE, OCX_PLATEAU_WIPE, OCX_SLICE, OCX_SPLIT_IMPACT, OCX_STRETCH_WIPE, OCX_WAVE,
  OCX_VR_CHROMA_LEAKS, OCX_VR_GRADIENT_WIPE, OCX_VR_IRIS_WIPE,
  OCX_VR_RANDOM_BLOCKS, OCX_VR_SPHERICAL_BLUR,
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
  if (kind === "ocx-cross-dissolve") kind = "fade";
  if (kind === "iris-round") kind = "circle";
  // Legacy underscore ids resolve to their base arms (the legacy dispatch
  // strips "_legacy" and renders with the base kernel).
  // NOTE: split_legacy is intentionally NOT mapped: legacy `split` (two halves
  // sliding horizontally) differs from host center-split (four quadrants
  // moving diagonally). It is adopted as its own kind in the wipe batch.
  const DONOR_LEGACY_ALIAS: Record<string, string> = {
    cross_dissolve_legacy: "ocx-cross-dissolve",
    additive_dissolve_legacy: "ocx-additive-dissolve",
    film_dissolve_legacy: "ocx-film-dissolve",
    dip_to_black_legacy: "ocx-dip-to-black",
    dip_to_white_legacy: "ocx-dip-to-white",
    clock_wipe_legacy: "clockWipe",
    radial_wipe_legacy: "ocx-radial-wipe",
    push_legacy: "ocx-push",
    whip_legacy: "ocx-whip",
    slide_legacy: "slide",
    cross_zoom_legacy: "ocx-cross-zoom",
  };
  if (DONOR_LEGACY_ALIAS[kind] !== undefined) kind = DONOR_LEGACY_ALIAS[kind];
  // Catalogue rebrand: historical spellings (donor underscore ids, pre-rebrand
  // host kinds, legacy fi-* kinds, ocx-tr-* catalogue ids) resolve to the
  // canonical ocx-* kind so old saved projects keep working.
  const LEGACY_KIND_SPECIALS: Record<string, string> = {
    iris_round: "circle",
    clock_wipe: "clockWipe",
    morph_cut: "ocx-cross-dissolve",
    "iris-round": "circle",
  };
  const BASIC_KINDS = new Set(["none", "fade", "slide", "wipe", "flip", "clockWipe", "star", "circle", "rectangle"]);
  if (LEGACY_KIND_SPECIALS[kind] !== undefined) kind = LEGACY_KIND_SPECIALS[kind];
  else if (kind.startsWith("ocx-tr-")) kind = "ocx-" + kind.slice(7);
  else if (kind.startsWith("fi-")) kind = "ocx-" + kind.slice(3);
  else if (kind.includes("_")) kind = "ocx-" + kind.replace(/_/g, "-");
  else if (!kind.startsWith("ocx-") && !BASIC_KINDS.has(kind)) kind = "ocx-" + kind;
  if (kind === "ocx-cross-dissolve") kind = "fade";
  return VIDEO_TRANSITIONS.find((t) => t.kind === kind) ?? ADOPTED_VIDEO_TRANSITIONS.find((t) => t.kind === kind);
}

export const ADOPTED_VIDEO_TRANSITIONS: VideoTransitionDef[] = [
  {
    id: "ocx-tr-linear-wipe",
    kind: "ocx-linear-wipe",
    name: "Linear Wipe",
    category: "wipe",
    description: "Original-faithful linear field wipe with angle, feather, and border controls.",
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
    id: "ocx-tr-soft-wipe",
    kind: "ocx-soft-wipe",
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
    id: "ocx-tr-neon-wipe",
    kind: "ocx-neon-wipe",
    name: "Neon Wipe",
    category: "wipe",
    description: "Field wipe with luminous neon core and glowing halo.",
    defaultDuration: 0.5,
    controls: [
      durationControl,
      { key: "angle", label: "Angle", type: "range", default: 90, min: 0, max: 360, step: 1, unit: "°" },
      { key: "ocx-glow", label: "Glow Width", type: "range", default: 40, min: 1, max: 200, step: 1, unit: "px" },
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
  "animation-looks": "Film Impact Animation",
  "distortion-looks": "Film Impact Distortions",
  "essential-looks": "Film Impact Essentials",
  "smart-looks": "Film Impact Smart Tools",
  "transformer-looks": "Film Impact Transformers",
  "immersive-video": "Immersive Video",
  "iris": "Iris",
  "ocx-page-peel": "Page Peel",
  "slide": "Slide",
  "wipe": "Wipe",
  "zoom": "Zoom",
};

export const TRANSITION_CATEGORY_ORDER: TransitionCategory[] = [
  "dissolve", "animation-looks", "distortion-looks", "essential-looks",
  "smart-looks", "transformer-looks",
  "immersive-video", "iris", "ocx-page-peel", "slide", "wipe", "zoom",
];