/**
 * transitions/uniform-defaults.ts
 *
 * Static default uniform values per transition kind. Extracted verbatim from
 * the removed WebGL transition-shader registry (render/transition-shaders/).
 * The native engine resolves defaults from its own Rust tables; this map
 * exists ONLY so the export snapshot can emit fully-resolved resolvedControls
 * for the Rust runtime (see render/export/snapshot.ts). Do not hand-edit
 * without updating the native runtime defaults in lockstep.
 */

export const TRANSITION_DEFAULT_UNIFORMS: Record<string, Record<string, number>> =
{
  "fade": {},
  "cross-dissolve": {},
  "additive-dissolve": {},
  "non-additive-dissolve": {},
  "film-dissolve": {
    "u_exposure": 30
  },
  "dip-to-black": {},
  "dip-to-white": {
    "u_dipColor_r": 1,
    "u_dipColor_g": 1,
    "u_dipColor_b": 1
  },
  "wipe": {
    "u_softness": 0,
    "u_direction": 0
  },
  "checkerboard": {
    "u_width": 50,
    "u_height": 50
  },
  "clockWipe": {
    "u_startAngle": -90,
    "u_softness": 0
  },
  "inset": {
    "u_softness": 0
  },
  "pinwheel": {
    "u_blades": 4,
    "u_softness": 0
  },
  "radial-wipe": {
    "u_angle": 0,
    "u_softness": 0
  },
  "random-blocks": {
    "u_blockSize": 30
  },
  "random-wipe": {},
  "spiral-boxes": {},
  "wedge-wipe": {
    "u_softness": 0
  },
  "slide": {
    "u_direction": 1
  },
  "push": {
    "u_direction": 1
  },
  "center-split": {
    "u_splitDir": 0,
    "u_softness": 0
  },
  "whip": {
    "u_direction": 1,
    "u_blur": 30
  },
  "band-slide": {
    "u_bands": 4,
    "u_direction": 0
  },
  "circle": {
    "u_softness": 0
  },
  "iris-round": {
    "u_softness": 0
  },
  "iris-box": {
    "u_softness": 0
  },
  "iris-diamond": {
    "u_softness": 0
  },
  "iris-cross": {
    "u_softness": 0
  },
  "cross-zoom": {
    "u_zoomAmount": 200
  },
  "page-peel": {
    "u_shadow": 1
  },
  "page-turn": {},
  "fi-block-motion": {
    "u_intensity": 50
  },
  "fi-flip-motion": {
    "u_intensity": 50
  },
  "fi-fold-motion": {
    "u_intensity": 50
  },
  "fi-pop-motion": {
    "u_intensity": 50
  },
  "fi-pull-motion": {
    "u_intensity": 50
  },
  "fi-spin-motion": {
    "u_intensity": 50
  },
  "fi-spring-motion": {
    "u_intensity": 50
  },
  "fi-typewriter-impact": {
    "u_intensity": 50
  },
  "fi-earthquake": {
    "u_intensity": 50
  },
  "fi-flicker": {
    "u_intensity": 50,
    "u_flickerSpeed": 5
  },
  "fi-glitch-2": {
    "u_intensity": 50,
    "u_blockSize": 20
  },
  "fi-liquid-distortion": {
    "u_intensity": 50
  },
  "fi-vhs-damage": {
    "u_intensity": 50
  },
  "fi-blur-to-color": {
    "u_dipColor_r": 0,
    "u_dipColor_g": 0,
    "u_dipColor_b": 0
  },
  "fi-burn-chroma": {},
  "fi-chaos": {},
  "fi-mosaic-impact": {
    "u_blockSize": 30
  },
  "fi-star-wipe-impact": {
    "u_points": 5
  },
  "fi-stretch-impact": {},
  "fi-motion-camera": {
    "u_cameraMove": 0
  },
  "fi-motion-tween": {},
  "fi-shape-flow": {
    "u_shape": 0
  },
  "fi-3d-roll": {
    "u_intensity": 50
  },
  "fi-3d-spin": {
    "u_intensity": 50
  },
  "fi-film-roll": {
    "u_intensity": 50
  },
  "fi-louver": {
    "u_intensity": 50,
    "u_panels": 8
  },
  "fi-mirror-impact": {
    "u_intensity": 50
  },
  "fi-page-peel-impact": {
    "u_intensity": 50
  },
  "fi-panel-wipe": {
    "u_intensity": 50,
    "u_panels": 4
  },
  "fi-plateau-wipe": {
    "u_intensity": 50
  },
  "fi-slice": {
    "u_intensity": 50,
    "u_slices": 8
  },
  "fi-split-impact": {
    "u_intensity": 50,
    "u_orientation": 0
  },
  "fi-stretch-wipe": {
    "u_intensity": 50
  },
  "fi-wave-impact": {
    "u_intensity": 50,
    "u_amplitude": 50
  },
  "vr-chroma-leaks": {
    "u_intensity": 50
  },
  "vr-gradient-wipe": {
    "u_intensity": 50
  },
  "vr-iris-wipe": {
    "u_intensity": 50
  },
  "vr-random-blocks": {
    "u_intensity": 50
  },
  "vr-spherical-blur": {
    "u_intensity": 50
  }
};

export const TRANSITION_DEFAULT_UNIFORM_KINDS: readonly string[] = Object.keys(TRANSITION_DEFAULT_UNIFORMS);
