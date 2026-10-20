/**
 * transitions/params.ts
 * ─────────────────────────────────────────────────────────────
 * Canonical transition parameter contract.
 *
 * WHY THIS EXISTS
 * Transition controls are not numeric-only: `select` (direction, easing),
 * `color` (dip colour) and `toggle` (reverse, flags) all author
 * string/boolean values, while the WebGL shader path consumes
 * `Record<string, number>` uniforms (`gl.uniform1f`). Before this module
 * the panel cast the widened bag back to `Record<string, number>`, which
 * let a string reach `uniform1f` and silently become NaN — a broken
 * preview with no error.
 *
 * THE CONTRACT
 *   project state  → TransitionParams (typed: number | string | boolean)
 *   render bridge  → Record<string, number> (uniforms)
 *
 * `encodeTransitionParams` is the ONLY place that crosses the boundary,
 * and it does so per control type:
 *   range   → the number verbatim (the uniform value)
 *   select  → the option INDEX as a number (stable, invertible against the
 *             registry's `options` array — no string hashing)
 *   toggle  → 1.0 / 0.0
 *   color   → three numeric channels `<key>R`, `<key>G`, `<key>B`
 *             (0..255), matching the effect-system `colorR/G/B` convention
 *
 * Unknown keys (uniforms a transition consumed before its control was
 * declared) pass through unchanged when numeric, and are dropped when not
 * — never NaN.
 */

import type { TransitionControl, VideoTransitionDef } from "../data/video-transitions";

export type TransitionParamValue = number | string | boolean;

/** The project-state bag: exactly the value types controls can author. */
export type TransitionParams = Record<string, TransitionParamValue>;

/** The renderer/native bridge bag: shader uniforms only. */
export type TransitionUniformBag = Record<string, number>;

/**
 * Control keys that are NOT shader uniforms (they live on the transition
 * itself as first-class fields: `duration`, `easing`, `alignment`,
 * `reverse`, `placement`).
 *
 * The Rust encoder (`octavius_core::transitions::STRUCTURAL_TRANSITION_KEYS`)
 * filters the same set, so the two boundaries cannot drift.
 */
const STRUCTURAL_KEYS = new Set([
  "duration",
  "easing",
  "alignment",
  "reverse",
  "placement",
]);

/**
 * The canonical softness band scale.
 *
 * The panel controls softness in PERCENT (0..100); every render backend
 * consumes a BAND — the smoothstep half-width around the progress edge, in
 * normalised progress space:
 *
 * ```text
 * s_band = clamp(s_ui, 0, 100) / 100 × 0.15
 * ```
 *
 * The conversion happens ONCE, here, at the boundary. A backend consumes the
 * band directly and must not divide by 100 again — that double conversion is
 * what made the native wipe 666× too wide.
 *
 * Mirrors `octavius_core::transitions::SOFTNESS_BAND_SCALE` and
 * `ner_evaluation::transition_eval::softness_band`; the three are pinned
 * together by the parity test.
 */
export const SOFTNESS_BAND_SCALE = 0.15;

/** The canonical softness band for a UI softness value (percent). */
export function softnessBand(softnessUi: number): number {
  if (!Number.isFinite(softnessUi)) return 0;
  return (Math.min(100, Math.max(0, softnessUi)) / 100) * SOFTNESS_BAND_SCALE;
}

/**
 * Default params for a transition def, with each control's real default
 * typed as declared (number stays number, select keeps its string value,
 * color keeps the hex string, toggle the boolean). Structural keys
 * (duration/easing) are omitted: they are first-class transition fields.
 */
export function defaultTransitionParams(def: VideoTransitionDef): TransitionParams {
  const params: TransitionParams = {};
  for (const ctrl of def.controls) {
    if (STRUCTURAL_KEYS.has(ctrl.key)) continue;
    if (ctrl.default !== undefined && ctrl.default !== null) {
      params[ctrl.key] = ctrl.default;
    }
  }
  return params;
}

function controlOf(
  def: VideoTransitionDef | undefined,
  key: string,
): TransitionControl | undefined {
  return def?.controls.find((c) => c.key === key);
}

/** Read a numeric control (range) with the def default as fallback. */
export function readNumberParam(
  params: TransitionParams | undefined,
  ctrl: TransitionControl,
): number {
  const raw = params?.[ctrl.key];
  if (typeof raw === "number" && Number.isFinite(raw)) return raw;
  return typeof ctrl.default === "number" ? ctrl.default : 0;
}

/** Read a string control (select/color) as a string value. */
export function readStringParam(
  params: TransitionParams | undefined,
  ctrl: TransitionControl,
): string {
  const raw = params?.[ctrl.key];
  if (typeof raw === "string") return raw;
  if (typeof ctrl.default === "string") return ctrl.default;
  return "";
}

/** Read a boolean control (toggle). */
export function readBoolParam(
  params: TransitionParams | undefined,
  ctrl: TransitionControl,
): boolean {
  const raw = params?.[ctrl.key];
  if (typeof raw === "boolean") return raw;
  return ctrl.default === true;
}

/** Option index for a select control (its uniform encoding). */
export function readSelectIndex(
  params: TransitionParams | undefined,
  ctrl: TransitionControl,
): number {
  const value = readStringParam(params, ctrl);
  const idx = ctrl.options?.findIndex((o) => o.value === value) ?? -1;
  if (idx >= 0) return idx;
  // Fall back to the default option's index.
  const defIdx =
    ctrl.options?.findIndex((o) => o.value === ctrl.default) ?? 0;
  return defIdx >= 0 ? defIdx : 0;
}

/** `#rrggbb` → [r, g, b] 0..255. Invalid input → black. */
export function hexToRgb(hex: string): [number, number, number] {
  const h = hex.trim().replace(/^#/, "");
  if (h.length === 3) {
    const r = parseInt(h[0] + h[0], 16);
    const g = parseInt(h[1] + h[1], 16);
    const b = parseInt(h[2] + h[2], 16);
    if ([r, g, b].every((v) => !Number.isNaN(v))) return [r, g, b];
    return [0, 0, 0];
  }
  if (h.length === 6) {
    const r = parseInt(h.slice(0, 2), 16);
    const g = parseInt(h.slice(2, 4), 16);
    const b = parseInt(h.slice(4, 6), 16);
    if ([r, g, b].every((v) => !Number.isNaN(v))) return [r, g, b];
  }
  return [0, 0, 0];
}

/**
 * Convert the typed project-state bag into shader uniforms. This is the
 * only sanctioned crossing point between the two contracts.
 *
 * Falls back to the shader's own `defaultUniforms` for any declared
 * control the project never set (merged by the caller via
 * `resolveParameters`), so a transition applied with defaults still
 * renders identically to one edited by hand.
 */
export function encodeTransitionParams(
  def: VideoTransitionDef | undefined,
  params: TransitionParams | undefined,
): TransitionUniformBag {
  const out: TransitionUniformBag = {};
  if (!params) return out;

  for (const [key, value] of Object.entries(params)) {
    if (STRUCTURAL_KEYS.has(key)) continue;
    const ctrl = controlOf(def, key);

    if (ctrl) {
      switch (ctrl.type) {
        case "range":
          if (typeof value === "number" && Number.isFinite(value)) {
            // Softness is the one range whose unit changes at the boundary:
            // the panel speaks percent, the backends speak the band.
            out[key] = ctrl.key === "softness" ? softnessBand(value) : value;
          }
          break;
        case "select": {
          // Prefer the option index for the authored value; a number is
          // already an index (older saves / engine-authored params).
          if (typeof value === "number" && Number.isFinite(value)) {
            out[key] = value;
          } else {
            out[key] = readSelectIndex(params, ctrl);
          }
          break;
        }
        case "toggle":
          out[key] = value === true || value === 1 ? 1 : 0;
          break;
        case "color": {
          const hex =
            typeof value === "string"
              ? value
              : typeof ctrl.default === "string"
                ? ctrl.default
                : "#000000";
          const [r, g, b] = hexToRgb(hex);
          // Canonical colour convention: 0..1 channels, matching the GLSL
          // uniforms (`u_dipColor_r` and friends) and the WGSL dip colour.
          // The retired 0..255 convention did not match the only consumer,
          // so any non-white dip colour was clamped to white.
          out[`${key}R`] = r / 255;
          out[`${key}G`] = g / 255;
          out[`${key}B`] = b / 255;
          break;
        }
      }
      continue;
    }

    // Unknown key: pass through only when it is already a finite number,
    // so legacy uniform names keep working and strings can never become
    // NaN in `uniform1f`.
    if (typeof value === "number" && Number.isFinite(value)) {
      out[key] = value;
    }
  }
  return out;
}

/**
 * Merge the encoded user bag over the shader defaults. Mirrors
 * `resolveParameters`, but operates on the typed contract so colors and
 * toggles survive the trip.
 */
export function resolveUniformBag(
  def: VideoTransitionDef | undefined,
  params: TransitionParams | undefined,
  shaderDefaults: Record<string, number> | undefined,
): TransitionUniformBag {
  return { ...(shaderDefaults ?? {}), ...encodeTransitionParams(def, params) };
}

/** Normalise any legacy bag (numbers only) into the typed contract. */
export function normalizeLegacyParams(
  legacy: Record<string, number> | undefined,
): TransitionParams {
  const out: TransitionParams = {};
  for (const [k, v] of Object.entries(legacy ?? {})) {
    if (Number.isFinite(v)) out[k] = v;
  }
  return out;
}
