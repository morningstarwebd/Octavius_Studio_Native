// Part 1 of the split module (mechanical; logic unchanged).

/**
 * video-transitions.ts
 * ─────────────────────────────────────────────────────────────
 * Complete Video Transitions Registry for AutoCaptionSoftware editor.
 *
 * HOW IT WORKS:
 *  Each transition:
 *   - Has a `kind` that maps to a Remotion presentation (see transition-presentations/)
 *   - Carries `controls[]` for tweakable params (duration, direction, etc.)
 *   - Has a `category` for grouping in the transitions panel
 *
 * To apply a transition between two clips, use the existing
 * dispatch(ADD_TRANSITION, ...) flow and reference the `kind`.
 * The TransitionSeries in the player resolves it to its presentation.
 *
 * NATIVE KINDS (already have Remotion presentations):
 *   fade, slide, wipe, flip, clockWipe, star, circle, rectangle, none
 *
 * FILM IMPACT / EXTENDED KINDS:
 *   These are CSS/SVG animation driven and use the same presentation
 *   slot system — each maps to a presentation component you create in
 *   player/transitions/presentations/.
 */

export type TransitionCategory =
  | "dissolve"
  | "animation-looks"
  | "distortion-looks"
  | "essential-looks"
  | "smart-looks"
  | "transformer-looks"
  | "immersive-video"
  | "iris"
  | "ocx-page-peel"
  | "slide"
  | "wipe"
  | "zoom";

export type TransitionControlType = "range" | "color" | "select" | "toggle";

export interface TransitionControl {
  key: string;
  label: string;
  type: TransitionControlType;
  default: number | string | boolean;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  options?: { label: string; value: string }[];
}

export interface VideoTransitionDef {
  id: string;
  kind: string;
  name: string;
  category: TransitionCategory;
  description: string;
  defaultDuration: number;
  hasDirection?: boolean;
  controls: TransitionControl[];
  preview?: string;
}

export const durationControl: TransitionControl = {
  key: "duration",
  label: "Duration",
  type: "range",
  default: 0.5,
  min: 0.1,
  max: 5,
  step: 0.05,
  unit: "s",
};

export const directionControl: TransitionControl = {
  key: "direction",
  label: "Direction",
  type: "select",
  default: "from-right",
  options: [
    { label: "From Left", value: "from-left" },
    { label: "From Right", value: "from-right" },
    { label: "From Top", value: "from-top" },
    { label: "From Bottom", value: "from-bottom" },
  ],
};

export const easingControl: TransitionControl = {
  key: "easing",
  label: "Easing",
  type: "select",
  default: "ease-in-out",
  options: [
    { label: "Linear", value: "linear" },
    { label: "Ease In", value: "ease-in" },
    { label: "Ease Out", value: "ease-out" },
    { label: "Ease In Out", value: "ease-in-out" },
    { label: "Spring", value: "spring" },
  ],
};

export const softnessFactor: TransitionControl = {
  key: "softness",
  label: "Softness",
  type: "range",
  default: 0,
  min: 0,
  max: 100,
  step: 1,
  unit: "%",
};

// ─────────────────────────────────────────────────────────────────────────────
// DISSOLVE
// ─────────────────────────────────────────────────────────────────────────────

export const ADDITIVE_DISSOLVE: VideoTransitionDef = {
  id: "ocx-tr-additive-dissolve",
  kind: "ocx-additive-dissolve",
  name: "Additive Dissolve",
  category: "dissolve",
  description: "Additive dissolve: incoming clip pixels accumulate on top of outgoing (A + B*progress). Highlights bloom and clip during overlap.",
  defaultDuration: 0.5,
  controls: [durationControl],
};

export const CROSS_DISSOLVE: VideoTransitionDef = {
  id: "ocx-tr-cross-dissolve",
  kind: "fade",
  name: "Cross Dissolve",
  category: "dissolve",
  description: "Classic fade between two clips.",
  defaultDuration: 0.5,
  controls: [durationControl],
  preview: "https://ik.imagekit.io/wombo/transitions-v2/fade.webp",
};

export const DIP_TO_BLACK: VideoTransitionDef = {
  id: "ocx-tr-dip-black",
  kind: "ocx-dip-to-black",
  name: "Dip to Black",
  category: "dissolve",
  description: "Both clips fade through black.",
  defaultDuration: 0.5,
  controls: [durationControl],
};

export const DIP_TO_WHITE: VideoTransitionDef = {
  id: "ocx-tr-dip-white",
  kind: "ocx-dip-to-white",
  name: "Dip to White",
  category: "dissolve",
  description: "Both clips fade through white.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "dipColor", label: "Dip Color", type: "color", default: "#ffffff" }],
};

export const FILM_DISSOLVE: VideoTransitionDef = {
  id: "ocx-tr-film-dissolve",
  kind: "ocx-film-dissolve",
  name: "Film Dissolve",
  category: "dissolve",
  description: "Optical printer simulation with lifted blacks, compressed highlights, desaturation, and warm shift.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "u_exposure", label: "Film Look", type: "range", default: 30, min: 0, max: 100, step: 1, unit: "%" }],
};

export const NON_ADDITIVE_DISSOLVE: VideoTransitionDef = {
  id: "ocx-tr-non-additive-dissolve",
  kind: "ocx-non-additive-dissolve",
  name: "Non-Additive Dissolve",
  category: "dissolve",
  description: "Maximum channel dissolve — keeps highest luminance pixel.",
  defaultDuration: 0.5,
  controls: [durationControl],
};

// ─────────────────────────────────────────────────────────────────────────────
// IRIS
// ─────────────────────────────────────────────────────────────────────────────

export const IRIS_BOX: VideoTransitionDef = {
  id: "ocx-tr-iris-box",
  kind: "ocx-iris-box",
  name: "Iris Box",
  category: "iris",
  description: "Rectangular iris reveal from center.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, softnessFactor],
};

export const IRIS_CROSS: VideoTransitionDef = {
  id: "ocx-tr-iris-cross",
  kind: "ocx-iris-cross",
  name: "Iris Cross",
  category: "iris",
  description: "Cross-shaped iris reveal.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, softnessFactor],
};

export const IRIS_DIAMOND: VideoTransitionDef = {
  id: "ocx-tr-iris-diamond",
  kind: "ocx-iris-diamond",
  name: "Iris Diamond",
  category: "iris",
  description: "Diamond-shaped iris reveal.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, softnessFactor],
};

export const IRIS_ROUND: VideoTransitionDef = {
  id: "ocx-tr-iris-round",
  kind: "circle",
  name: "Iris Round",
  category: "iris",
  description: "Circular iris reveal — classic projector look.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, softnessFactor],
  preview: "https://ik.imagekit.io/wombo/transitions-v2/circle.webp",
};

// ─────────────────────────────────────────────────────────────────────────────
// PAGE PEEL
// ─────────────────────────────────────────────────────────────────────────────

export const PAGE_PEEL: VideoTransitionDef = {
  id: "ocx-tr-page-peel",
  kind: "ocx-page-peel",
  name: "Page Peel",
  category: "ocx-page-peel",
  description: "Peels the clip back like a page to reveal the next.",
  defaultDuration: 0.75,
  controls: [
    durationControl,
    directionControl,
    { key: "shadow", label: "Shadow", type: "toggle", default: true },
  ],
};

export const PAGE_TURN: VideoTransitionDef = {
  id: "ocx-tr-page-turn",
  kind: "ocx-page-turn",
  name: "Page Turn",
  category: "ocx-page-peel",
  description: "Full page turn showing the underside.",
  defaultDuration: 0.75,
  controls: [
    durationControl,
    directionControl,
    { key: "backContent", label: "Back Content", type: "select", default: "black", options: [{ label: "Black", value: "black" }, { label: "Matte", value: "matte" }, { label: "Transparent", value: "transparent" }] },
  ],
};

// ─────────────────────────────────────────────────────────────────────────────
// SLIDE
// ─────────────────────────────────────────────────────────────────────────────

export const BAND_SLIDE: VideoTransitionDef = {
  id: "ocx-tr-band-slide",
  kind: "ocx-band-slide",
  name: "Band Slide",
  category: "slide",
  description: "Multiple strips slide in opposite directions.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "bands", label: "Bands", type: "range", default: 4, min: 2, max: 20, step: 1 }, directionControl, easingControl],
};

export const CENTER_SPLIT: VideoTransitionDef = {
  id: "ocx-tr-center-split",
  kind: "ocx-center-split",
  name: "Center Split",
  category: "slide",
  description: "Clip splits from the center and slides out both ways.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "splitDirection", label: "Split", type: "select", default: "horizontal", options: [{ label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] }, easingControl, softnessFactor],
};

export const PUSH: VideoTransitionDef = {
  id: "ocx-tr-push",
  kind: "ocx-push",
  name: "Push",
  category: "slide",
  description: "New clip pushes old clip off the edge.",
  defaultDuration: 0.5,
  controls: [durationControl, directionControl, easingControl],
};

export const SLIDE: VideoTransitionDef = {
  id: "ocx-tr-slide",
  kind: "slide",
  name: "Slide",
  category: "slide",
  description: "New clip slides over the old clip.",
  defaultDuration: 0.5,
  hasDirection: true,
  controls: [durationControl, directionControl, easingControl],
  preview: "https://ik.imagekit.io/wombo/transitions-v2/slide-right.webp",
};

export const WHIP: VideoTransitionDef = {
  id: "ocx-tr-whip",
  kind: "ocx-whip",
  name: "Whip",
  category: "slide",
  description: "High-speed whip pan between clips.",
  defaultDuration: 0.3,
  controls: [
    durationControl,
    directionControl,
    { key: "blur", label: "Blur Amount", type: "range", default: 80, min: 0, max: 100, step: 1, unit: "%" },
  ],
};

// ─────────────────────────────────────────────────────────────────────────────
// WIPE
// ─────────────────────────────────────────────────────────────────────────────

export const CHECKERBOARD: VideoTransitionDef = {
  id: "ocx-tr-checkerboard",
  kind: "ocx-checkerboard",
  name: "CheckerBoard",
  category: "wipe",
  description: "Checkerboard pattern transition.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "width", label: "Block Width", type: "range", default: 50, min: 5, max: 200, step: 1, unit: "px" }, { key: "height", label: "Block Height", type: "range", default: 50, min: 5, max: 200, step: 1, unit: "px" }],
};

export const CLOCK_WIPE: VideoTransitionDef = {
  id: "ocx-tr-clock-wipe",
  kind: "clockWipe",
  name: "Clock Wipe",
  category: "wipe",
  description: "Radial sweep like a clock hand.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "startAngle", label: "Start Angle", type: "range", default: -90, min: -180, max: 180, step: 1, unit: "°" }, softnessFactor],
  preview: "https://ik.imagekit.io/wombo/transitions-v2/clock-wipe.webp",
};

export const INSET: VideoTransitionDef = {
  id: "ocx-tr-inset",
  kind: "ocx-inset",
  name: "Inset",
  category: "wipe",
  description: "New clip appears in a small box that expands to fill frame.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, softnessFactor],
};

export const PINWHEEL: VideoTransitionDef = {
  id: "ocx-tr-pinwheel",
  kind: "ocx-pinwheel",
  name: "Pinwheel",
  category: "wipe",
  description: "Spinning pinwheel sectors reveal the next clip.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "blades", label: "Blades", type: "range", default: 4, min: 2, max: 12, step: 1 }, softnessFactor],
};

export const RADIAL_WIPE: VideoTransitionDef = {
  id: "ocx-tr-radial-wipe",
  kind: "ocx-radial-wipe",
  name: "Radial Wipe",
  category: "wipe",
  description: "Radial sweep wipe from any start angle.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "angle", label: "Sweep Angle", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°" }, softnessFactor],
};

export const RANDOM_BLOCKS: VideoTransitionDef = {
  id: "ocx-tr-random-blocks",
  kind: "ocx-random-blocks",
  name: "Random Blocks",
  category: "wipe",
  description: "Blocks randomly dissolve to reveal the next clip.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "blockSize", label: "Block Size", type: "range", default: 30, min: 5, max: 200, step: 5, unit: "px" }],
};

export const RANDOM_WIPE: VideoTransitionDef = {
  id: "ocx-tr-random-wipe",
  kind: "ocx-random-wipe",
  name: "Random Wipe",
  category: "wipe",
  description: "Random pixel or line wipe.",
  defaultDuration: 0.5,
  controls: [durationControl],
};

export const SPIRAL_BOXES: VideoTransitionDef = {
  id: "ocx-tr-spiral-boxes",
  kind: "ocx-spiral-boxes",
  name: "Spiral Boxes",
  category: "wipe",
  description: "Boxes spiral inward to reveal the next clip.",
  defaultDuration: 0.75,
  controls: [durationControl],
};

export const WEDGE_WIPE: VideoTransitionDef = {
  id: "ocx-tr-wedge-wipe",
  kind: "ocx-wedge-wipe",
  name: "Wedge Wipe",
  category: "wipe",
  description: "Wedge-shaped radial wipe with optional feathered edge.",
  defaultDuration: 0.5,
  controls: [durationControl, softnessFactor],
};

export const WIPE: VideoTransitionDef = {
  id: "ocx-tr-wipe",
  kind: "wipe",
  name: "Wipe",
  category: "wipe",
  description: "Clean directional wipe.",
  defaultDuration: 0.5,
  hasDirection: true,
  controls: [durationControl, directionControl, softnessFactor],
  preview: "https://ik.imagekit.io/wombo/transitions-v2/wipe-right.webp",
};

// ─────────────────────────────────────────────────────────────────────────────
// ZOOM
// ─────────────────────────────────────────────────────────────────────────────

export const CROSS_ZOOM: VideoTransitionDef = {
  id: "ocx-tr-cross-zoom",
  kind: "ocx-cross-zoom",
  name: "Cross Zoom",
  category: "zoom",
  description: "Energetic zoom through the transition point.",
  defaultDuration: 0.4,
  controls: [
    durationControl,
    { key: "zoomAmount", label: "Zoom Amount", type: "range", default: 200, min: 100, max: 500, step: 10, unit: "%" },
    easingControl,
  ],
};

// ─────────────────────────────────────────────────────────────────────────────
// FILM IMPACT — ANIMATION
// ─────────────────────────────────────────────────────────────────────────────

export const makeFilmImpactAnimation = (id: string, kind: string, name: string, description: string): VideoTransitionDef => ({
  id,
  kind,
  name,
  category: "animation-looks",
  description,
  defaultDuration: 0.5,
  controls: [
    durationControl,
    easingControl,
    { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" },
  ],
});

export const OCX_BLOCK_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-block-motion", "ocx-block-motion", "FI: Block Motion Impacts", "Blocks animate across the cut point.");
export const OCX_FLIP_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-flip-motion", "ocx-flip-motion", "FI: Flip Motion Impacts", "Clip flips over like a card.");
export const OCX_FOLD_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-fold-motion", "ocx-fold-motion", "FI: Fold Motion Impacts", "Accordion fold between clips.");
export const OCX_POP_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-pop-motion", "ocx-pop-motion", "FI: Pop Motion Impacts", "Scale pop impact transition.");
export const OCX_PULL_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-pull-motion", "ocx-pull-motion", "FI: Pull Motion Impacts", "Pulls the clip away from canvas.");
export const OCX_SPIN_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-spin-motion", "ocx-spin-motion", "FI: Spin Motion Impacts", "Spinning enter/exit.");
export const OCX_SPRING_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-spring-motion", "ocx-spring-motion", "FI: Spring Motion Impacts", "Springy overshoot motion.");
export const OCX_TYPEWRITER: VideoTransitionDef = makeFilmImpactAnimation("t-fi-typewriter", "ocx-typewriter-impact", "FI: Typewriter Impacts", "Text typewriter reveal transition.");

// ─────────────────────────────────────────────────────────────────────────────
// FILM IMPACT — DISTORTIONS
// ─────────────────────────────────────────────────────────────────────────────

export const makeFilmImpactDistortion = (id: string, kind: string, name: string, description: string, extraControls: TransitionControl[] = []): VideoTransitionDef => ({
  id,
  kind,
  name,
  category: "distortion-looks",
  description,
  defaultDuration: 0.5,
  controls: [
    durationControl,
    { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" },
    ...extraControls,
  ],
});

export const OCX_EARTHQUAKE: VideoTransitionDef = makeFilmImpactDistortion("t-fi-earthquake", "ocx-earthquake", "FI: Earthquake Impacts", "Screen shake earthquake at cut.");
export const OCX_FLICKER: VideoTransitionDef = makeFilmImpactDistortion("t-fi-flicker", "ocx-flicker", "FI: Flicker Impacts", "Random exposure flicker through the cut.", [{ key: "flickerSpeed", label: "Speed", type: "range", default: 5, min: 1, max: 30, step: 1 }]);
export const OCX_GLITCH_2: VideoTransitionDef = makeFilmImpactDistortion("t-fi-glitch-2", "ocx-glitch-2", "FI: Glitch 2.0 Impacts", "Advanced digital glitch corruption.", [{ key: "blockSize", label: "Block Size", type: "range", default: 20, min: 1, max: 200, step: 1, unit: "px" }]);
export const OCX_LIQUID_DISTORTION: VideoTransitionDef = makeFilmImpactDistortion("t-fi-liquid", "ocx-liquid-distortion", "FI: Liquid Distortion Impacts", "Fluid liquid wave between clips.");
export const OCX_VHS_DAMAGE: VideoTransitionDef = makeFilmImpactDistortion("t-fi-vhs-damage", "ocx-vhs-damage", "FI: VHS Damage Impacts", "VHS tape damage and dropout effect.");
