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
  "ocx-cross-dissolve": {},
  "ocx-additive-dissolve": {},
  "ocx-non-additive-dissolve": {},
  "ocx-film-dissolve": {
    "u_exposure": 30
  },
  "ocx-dip-to-black": {},
  "ocx-dip-to-white": {
    "u_dipColor_r": 1,
    "u_dipColor_g": 1,
    "u_dipColor_b": 1
  },
  "wipe": {
    "u_softness": 0,
    "u_direction": 0
  },
  "ocx-checkerboard": {
    "u_width": 50,
    "u_height": 50
  },
  "clockWipe": {
    "u_startAngle": -90,
    "u_softness": 0
  },
  "ocx-inset": {
    "u_softness": 0
  },
  "ocx-pinwheel": {
    "u_blades": 4,
    "u_softness": 0
  },
  "ocx-radial-wipe": {
    "u_angle": 0,
    "u_softness": 0
  },
  "ocx-random-blocks": {
    "u_blockSize": 30
  },
  "ocx-random-wipe": {},
  "ocx-spiral-boxes": {},
  "ocx-wedge-wipe": {
    "u_softness": 0
  },
  "slide": {
    "u_direction": 1
  },
  "ocx-push": {
    "u_direction": 1
  },
  "ocx-center-split": {
    "u_splitDir": 0,
    "u_softness": 0
  },
  "ocx-whip": {
    "u_direction": 1,
    "u_blur": 30
  },
  "ocx-band-slide": {
    "u_bands": 4,
    "u_direction": 0
  },
  "circle": {
    "u_softness": 0
  },
  "iris-round": {
    "u_softness": 0
  },
  "ocx-iris-box": {
    "u_softness": 0
  },
  "ocx-iris-diamond": {
    "u_softness": 0
  },
  "ocx-iris-cross": {
    "u_softness": 0
  },
  "ocx-cross-zoom": {
    "u_zoomAmount": 200
  },
  "ocx-page-peel": {
    "u_shadow": 1
  },
  "ocx-page-turn": {},
  "ocx-block-motion": {
    "u_intensity": 50
  },
  "ocx-flip-motion": {
    "u_intensity": 50
  },
  "ocx-fold-motion": {
    "u_intensity": 50
  },
  "ocx-pop-motion": {
    "u_intensity": 50
  },
  "ocx-pull-motion": {
    "u_intensity": 50
  },
  "ocx-spin-motion": {
    "u_intensity": 50
  },
  "ocx-spring-motion": {
    "u_intensity": 50
  },
  "ocx-typewriter-impact": {
    "u_intensity": 50
  },
  "ocx-earthquake": {
    "u_intensity": 50
  },
  "ocx-flicker": {
    "u_intensity": 50,
    "u_flickerSpeed": 5
  },
  "ocx-glitch-2": {
    "u_intensity": 50,
    "u_blockSize": 20
  },
  "ocx-liquid-distortion": {
    "u_intensity": 50
  },
  "ocx-vhs-damage": {
    "u_intensity": 50
  },
  "ocx-blur-to-color": {
    "u_dipColor_r": 0,
    "u_dipColor_g": 0,
    "u_dipColor_b": 0
  },
  "ocx-burn-chroma": {},
  "ocx-chaos": {},
  "ocx-mosaic-impact": {
    "u_blockSize": 30
  },
  "ocx-star-wipe-impact": {
    "u_points": 5
  },
  "ocx-stretch-impact": {},
  "ocx-motion-camera": {
    "u_cameraMove": 0
  },
  "ocx-motion-tween": {},
  "ocx-shape-flow": {
    "u_shape": 0
  },
  "ocx-3d-roll": {
    "u_intensity": 50
  },
  "ocx-3d-spin": {
    "u_intensity": 50
  },
  "ocx-film-roll": {
    "u_intensity": 50
  },
  "ocx-louver": {
    "u_intensity": 50,
    "u_panels": 8
  },
  "ocx-mirror-impact": {
    "u_intensity": 50
  },
  "ocx-page-peel-impact": {
    "u_intensity": 50
  },
  "ocx-panel-wipe": {
    "u_intensity": 50,
    "u_panels": 4
  },
  "ocx-plateau-wipe": {
    "u_intensity": 50
  },
  "ocx-slice": {
    "u_intensity": 50,
    "u_slices": 8
  },
  "ocx-split-impact": {
    "u_intensity": 50,
    "u_orientation": 0
  },
  "ocx-stretch-wipe": {
    "u_intensity": 50
  },
  "ocx-wave-impact": {
    "u_intensity": 50,
    "u_amplitude": 50
  },
  "ocx-vr-chroma-leaks": {
    "u_intensity": 50
  },
  "ocx-vr-gradient-wipe": {
    "u_intensity": 50
  },
  "ocx-vr-iris-wipe": {
    "u_intensity": 50
  },
  "ocx-vr-random-blocks": {
    "u_intensity": 50
  },
  "ocx-vr-spherical-blur": {
    "u_intensity": 50
  }
};

export const TRANSITION_DEFAULT_UNIFORM_KINDS: readonly string[] = Object.keys(TRANSITION_DEFAULT_UNIFORMS);
