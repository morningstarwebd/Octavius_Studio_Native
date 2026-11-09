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
  | "film-impact-animation"
  | "film-impact-distortions"
  | "film-impact-essentials"
  | "film-impact-smart-tools"
  | "film-impact-transformers"
  | "immersive-video"
  | "iris"
  | "page-peel"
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
  id: "t-additive-dissolve",
  kind: "additive-dissolve",
  name: "Additive Dissolve",
  category: "dissolve",
  description: "Premiere Pro-accurate additive dissolve: incoming clip pixels accumulate on top of outgoing (A + B*progress). Highlights bloom and clip during overlap.",
  defaultDuration: 0.5,
  controls: [durationControl],
};

export const CROSS_DISSOLVE: VideoTransitionDef = {
  id: "t-cross-dissolve",
  kind: "fade",
  name: "Cross Dissolve",
  category: "dissolve",
  description: "Classic fade between two clips.",
  defaultDuration: 0.5,
  controls: [durationControl],
  preview: "https://ik.imagekit.io/wombo/transitions-v2/fade.webp",
};

export const DIP_TO_BLACK: VideoTransitionDef = {
  id: "t-dip-black",
  kind: "dip-to-black",
  name: "Dip to Black",
  category: "dissolve",
  description: "Both clips fade through black.",
  defaultDuration: 0.5,
  controls: [durationControl],
};

export const DIP_TO_WHITE: VideoTransitionDef = {
  id: "t-dip-white",
  kind: "dip-to-white",
  name: "Dip to White",
  category: "dissolve",
  description: "Both clips fade through white.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "dipColor", label: "Dip Color", type: "color", default: "#ffffff" }],
};

export const FILM_DISSOLVE: VideoTransitionDef = {
  id: "t-film-dissolve",
  kind: "film-dissolve",
  name: "Film Dissolve",
  category: "dissolve",
  description: "Optical printer simulation with lifted blacks, compressed highlights, desaturation, and warm shift.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "u_exposure", label: "Film Look", type: "range", default: 30, min: 0, max: 100, step: 1, unit: "%" }],
};

export const NON_ADDITIVE_DISSOLVE: VideoTransitionDef = {
  id: "t-non-additive-dissolve",
  kind: "non-additive-dissolve",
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
  id: "t-iris-box",
  kind: "iris-box",
  name: "Iris Box",
  category: "iris",
  description: "Rectangular iris reveal from center.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, softnessFactor],
};

export const IRIS_CROSS: VideoTransitionDef = {
  id: "t-iris-cross",
  kind: "iris-cross",
  name: "Iris Cross",
  category: "iris",
  description: "Cross-shaped iris reveal.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, softnessFactor],
};

export const IRIS_DIAMOND: VideoTransitionDef = {
  id: "t-iris-diamond",
  kind: "iris-diamond",
  name: "Iris Diamond",
  category: "iris",
  description: "Diamond-shaped iris reveal.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, softnessFactor],
};

export const IRIS_ROUND: VideoTransitionDef = {
  id: "t-iris-round",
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
  id: "t-page-peel",
  kind: "page-peel",
  name: "Page Peel",
  category: "page-peel",
  description: "Peels the clip back like a page to reveal the next.",
  defaultDuration: 0.75,
  controls: [
    durationControl,
    directionControl,
    { key: "shadow", label: "Shadow", type: "toggle", default: true },
  ],
};

export const PAGE_TURN: VideoTransitionDef = {
  id: "t-page-turn",
  kind: "page-turn",
  name: "Page Turn",
  category: "page-peel",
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
  id: "t-band-slide",
  kind: "band-slide",
  name: "Band Slide",
  category: "slide",
  description: "Multiple strips slide in opposite directions.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "bands", label: "Bands", type: "range", default: 4, min: 2, max: 20, step: 1 }, directionControl, easingControl],
};

export const CENTER_SPLIT: VideoTransitionDef = {
  id: "t-center-split",
  kind: "center-split",
  name: "Center Split",
  category: "slide",
  description: "Clip splits from the center and slides out both ways.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "splitDirection", label: "Split", type: "select", default: "horizontal", options: [{ label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] }, easingControl, softnessFactor],
};

export const PUSH: VideoTransitionDef = {
  id: "t-push",
  kind: "push",
  name: "Push",
  category: "slide",
  description: "New clip pushes old clip off the edge.",
  defaultDuration: 0.5,
  controls: [durationControl, directionControl, easingControl],
};

export const SLIDE: VideoTransitionDef = {
  id: "t-slide",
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
  id: "t-whip",
  kind: "whip",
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
  id: "t-checkerboard",
  kind: "checkerboard",
  name: "CheckerBoard",
  category: "wipe",
  description: "Checkerboard pattern transition.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "width", label: "Block Width", type: "range", default: 50, min: 5, max: 200, step: 1, unit: "px" }, { key: "height", label: "Block Height", type: "range", default: 50, min: 5, max: 200, step: 1, unit: "px" }],
};

export const CLOCK_WIPE: VideoTransitionDef = {
  id: "t-clock-wipe",
  kind: "clockWipe",
  name: "Clock Wipe",
  category: "wipe",
  description: "Radial sweep like a clock hand.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "startAngle", label: "Start Angle", type: "range", default: -90, min: -180, max: 180, step: 1, unit: "°" }, softnessFactor],
  preview: "https://ik.imagekit.io/wombo/transitions-v2/clock-wipe.webp",
};

export const INSET: VideoTransitionDef = {
  id: "t-inset",
  kind: "inset",
  name: "Inset",
  category: "wipe",
  description: "New clip appears in a small box that expands to fill frame.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, softnessFactor],
};

export const PINWHEEL: VideoTransitionDef = {
  id: "t-pinwheel",
  kind: "pinwheel",
  name: "Pinwheel",
  category: "wipe",
  description: "Spinning pinwheel sectors reveal the next clip.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "blades", label: "Blades", type: "range", default: 4, min: 2, max: 12, step: 1 }, softnessFactor],
};

export const RADIAL_WIPE: VideoTransitionDef = {
  id: "t-radial-wipe",
  kind: "radial-wipe",
  name: "Radial Wipe",
  category: "wipe",
  description: "Radial sweep wipe from any start angle.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "angle", label: "Sweep Angle", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°" }, softnessFactor],
};

export const RANDOM_BLOCKS: VideoTransitionDef = {
  id: "t-random-blocks",
  kind: "random-blocks",
  name: "Random Blocks",
  category: "wipe",
  description: "Blocks randomly dissolve to reveal the next clip.",
  defaultDuration: 0.5,
  controls: [durationControl, { key: "blockSize", label: "Block Size", type: "range", default: 30, min: 5, max: 200, step: 5, unit: "px" }],
};

export const RANDOM_WIPE: VideoTransitionDef = {
  id: "t-random-wipe",
  kind: "random-wipe",
  name: "Random Wipe",
  category: "wipe",
  description: "Random pixel or line wipe.",
  defaultDuration: 0.5,
  controls: [durationControl],
};

export const SPIRAL_BOXES: VideoTransitionDef = {
  id: "t-spiral-boxes",
  kind: "spiral-boxes",
  name: "Spiral Boxes",
  category: "wipe",
  description: "Boxes spiral inward to reveal the next clip.",
  defaultDuration: 0.75,
  controls: [durationControl],
};

export const WEDGE_WIPE: VideoTransitionDef = {
  id: "t-wedge-wipe",
  kind: "wedge-wipe",
  name: "Wedge Wipe",
  category: "wipe",
  description: "Wedge-shaped radial wipe with optional feathered edge.",
  defaultDuration: 0.5,
  controls: [durationControl, softnessFactor],
};

export const WIPE: VideoTransitionDef = {
  id: "t-wipe",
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
  id: "t-cross-zoom",
  kind: "cross-zoom",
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
  category: "film-impact-animation",
  description,
  defaultDuration: 0.5,
  controls: [
    durationControl,
    easingControl,
    { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" },
  ],
});

export const FI_BLOCK_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-block-motion", "fi-block-motion", "FI: Block Motion Impacts", "Blocks animate across the cut point.");
export const FI_FLIP_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-flip-motion", "fi-flip-motion", "FI: Flip Motion Impacts", "Clip flips over like a card.");
export const FI_FOLD_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-fold-motion", "fi-fold-motion", "FI: Fold Motion Impacts", "Accordion fold between clips.");
export const FI_POP_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-pop-motion", "fi-pop-motion", "FI: Pop Motion Impacts", "Scale pop impact transition.");
export const FI_PULL_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-pull-motion", "fi-pull-motion", "FI: Pull Motion Impacts", "Pulls the clip away from canvas.");
export const FI_SPIN_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-spin-motion", "fi-spin-motion", "FI: Spin Motion Impacts", "Spinning enter/exit.");
export const FI_SPRING_MOTION: VideoTransitionDef = makeFilmImpactAnimation("t-fi-spring-motion", "fi-spring-motion", "FI: Spring Motion Impacts", "Springy overshoot motion.");
export const FI_TYPEWRITER: VideoTransitionDef = makeFilmImpactAnimation("t-fi-typewriter", "fi-typewriter-impact", "FI: Typewriter Impacts", "Text typewriter reveal transition.");

// ─────────────────────────────────────────────────────────────────────────────
// FILM IMPACT — DISTORTIONS
// ─────────────────────────────────────────────────────────────────────────────

export const makeFilmImpactDistortion = (id: string, kind: string, name: string, description: string, extraControls: TransitionControl[] = []): VideoTransitionDef => ({
  id,
  kind,
  name,
  category: "film-impact-distortions",
  description,
  defaultDuration: 0.5,
  controls: [
    durationControl,
    { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" },
    ...extraControls,
  ],
});

export const FI_EARTHQUAKE: VideoTransitionDef = makeFilmImpactDistortion("t-fi-earthquake", "fi-earthquake", "FI: Earthquake Impacts", "Screen shake earthquake at cut.");
export const FI_FLICKER: VideoTransitionDef = makeFilmImpactDistortion("t-fi-flicker", "fi-flicker", "FI: Flicker Impacts", "Random exposure flicker through the cut.", [{ key: "flickerSpeed", label: "Speed", type: "range", default: 5, min: 1, max: 30, step: 1 }]);
export const FI_GLITCH_2: VideoTransitionDef = makeFilmImpactDistortion("t-fi-glitch-2", "fi-glitch-2", "FI: Glitch 2.0 Impacts", "Advanced digital glitch corruption.", [{ key: "blockSize", label: "Block Size", type: "range", default: 20, min: 1, max: 200, step: 1, unit: "px" }]);
export const FI_LIQUID_DISTORTION: VideoTransitionDef = makeFilmImpactDistortion("t-fi-liquid", "fi-liquid-distortion", "FI: Liquid Distortion Impacts", "Fluid liquid wave between clips.");
export const FI_VHS_DAMAGE: VideoTransitionDef = makeFilmImpactDistortion("t-fi-vhs-damage", "fi-vhs-damage", "FI: VHS Damage Impacts", "VHS tape damage and dropout effect.");
