/**
 * Easing Catalog — 36 provisional presets (PRD §7, audit §1.8)
 *
 * Architecture: this is the single display + param contract for easing presets.
 * The catalog is PROVISIONAL until reference evidence is reconciled (PRD §7).
 * Replacing a display name or adding/removing a preset is a 1-line edit here
 * with no engine change. The `id` is stable and serialized into snapshots
 * (`Keyframe.presetRef.id`), so it must never be reused for a different curve.
 *
 * Families and evaluator shapes are intentionally kept separate from the exact
 * physics formulas (Phase 5). For physics families the evaluator here is just
 * the param contract + safe linear fallback — the precise equations will be
 * locked with golden curves in Phase 5.
 */

export type EasingFamily =
  | "linear"
  | "polynomial"
  | "sine"
  | "expo"
  | "circ"
  | "ease"
  | "snappy"
  | "back"
  | "overshoot"
  | "elastic"
  | "bounce"
  | "bezier";

export type SourceStatus = "observed" | "inferred" | "proposed";

export interface EasingParamDef {
  key: string;
  label: string;
  min: number;
  max: number;
  step: number;
  default: number;
  unit?: string;
}

export type EasingEvaluator =
  | { kind: "linear" }
  | { kind: "bezier"; x1: number; y1: number; x2: number; y2: number }
  | { kind: "polynomial"; power: number; direction: "in" | "out" | "inout" }
  | { kind: "sine"; direction: "in" | "out" | "inout" }
  | { kind: "expo"; direction: "in" | "out" | "inout" }
  | { kind: "circ"; direction: "in" | "out" | "inout" }
  | { kind: "ease"; variant: "in" | "out" | "inout" | "base" }
  | { kind: "snappy" }
  // Physics — param contracts only in Phase 1; equations finalized Phase 5
  | { kind: "back"; direction: "in" | "out" | "inout" }
  | { kind: "overshoot" }
  | { kind: "elastic"; direction: "in" | "out" | "inout" }
  | { kind: "bounce"; direction: "in" | "out" | "inout" }
  | { kind: "spring" };

export interface EasingPreset {
  id: string;
  name: string;
  family: EasingFamily;
  evaluator: EasingEvaluator;
  params: EasingParamDef[];
  mayExceed01: boolean;
  isMonotonic: boolean;
  sourceStatus: SourceStatus;
}

// ─── Param contracts (family defaults) ──────────────────────────────────────

const BACK_AMOUNT: EasingParamDef = {
  key: "amount",
  label: "Overshoot",
  min: 0,
  max: 3,
  step: 0.05,
  default: 1.70158,
};

const OVERSHOOT_AMOUNT: EasingParamDef = {
  key: "amount",
  label: "Amount",
  min: 0,
  max: 3,
  step: 0.05,
  default: 1.2,
};

const ELASTIC_PARAMS: EasingParamDef[] = [
  { key: "amplitude", label: "Amplitude", min: 0.1, max: 3, step: 0.05, default: 1 },
  { key: "frequency", label: "Frequency", min: 0.5, max: 8, step: 0.1, default: 2.5 },
  { key: "damping", label: "Damping", min: 0.1, max: 10, step: 0.1, default: 2 },
];

const BOUNCE_PARAMS: EasingParamDef[] = [
  { key: "decay", label: "Decay", min: 0.1, max: 1, step: 0.02, default: 0.4 },
  { key: "count", label: "Bounces", min: 1, max: 6, step: 1, default: 3 },
];

const SPRING_PARAMS: EasingParamDef[] = [
  { key: "stiffness", label: "Stiffness", min: 20, max: 600, step: 5, default: 170 },
  { key: "damping", label: "Damping", min: 0.5, max: 40, step: 0.5, default: 12 },
  { key: "mass", label: "Mass", min: 0.1, max: 5, step: 0.1, default: 1 },
];

// ─── 36 presets — 24 observed + 12 provisional ─────────────────────────────

export const EASING_PRESETS: readonly EasingPreset[] = [
  // ── 24 source-observed (PRD §7 table) ──────────────────────────────────
  { id: "quadOut",     name: "Quad Out",     family: "polynomial", evaluator: { kind: "polynomial", power: 2, direction: "out" },    params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "expoOut",     name: "Expo Out",     family: "expo",       evaluator: { kind: "expo", direction: "out" },                      params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "quadIn",      name: "Quad In",      family: "polynomial", evaluator: { kind: "polynomial", power: 2, direction: "in" },     params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "easeOut",     name: "Ease Out",     family: "ease",       evaluator: { kind: "ease", variant: "out" },                        params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "ease",        name: "Ease",         family: "ease",       evaluator: { kind: "ease", variant: "base" },                       params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "quartOut",    name: "Quart Out",    family: "polynomial", evaluator: { kind: "polynomial", power: 4, direction: "out" },    params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "cubicInOut",  name: "Cubic InOut",  family: "polynomial", evaluator: { kind: "polynomial", power: 3, direction: "inout" },  params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "easeInOut",   name: "Ease InOut",   family: "ease",       evaluator: { kind: "ease", variant: "inout" },                      params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "snappy",      name: "Snappy",       family: "snappy",     evaluator: { kind: "snappy" },                                       params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "sineInOut",   name: "Sine InOut",   family: "sine",       evaluator: { kind: "sine", direction: "inout" },                    params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "sineIn",      name: "Sine In",      family: "sine",       evaluator: { kind: "sine", direction: "in" },                       params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "sineOut",     name: "Sine Out",     family: "sine",       evaluator: { kind: "sine", direction: "out" },                      params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "quadInOut",   name: "Quad InOut",   family: "polynomial", evaluator: { kind: "polynomial", power: 2, direction: "inout" },  params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "linear",      name: "Linear",       family: "linear",     evaluator: { kind: "linear" },                                      params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "cubicIn",     name: "Cubic In",     family: "polynomial", evaluator: { kind: "polynomial", power: 3, direction: "in" },     params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "cubicOut",    name: "Cubic Out",    family: "polynomial", evaluator: { kind: "polynomial", power: 3, direction: "out" },    params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "quartIn",     name: "Quart In",     family: "polynomial", evaluator: { kind: "polynomial", power: 4, direction: "in" },     params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "easeIn",      name: "Ease In",      family: "ease",       evaluator: { kind: "ease", variant: "in" },                         params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "quartInOut",  name: "Quart InOut",  family: "polynomial", evaluator: { kind: "polynomial", power: 4, direction: "inout" },  params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "quintIn",     name: "Quint In",     family: "polynomial", evaluator: { kind: "polynomial", power: 5, direction: "in" },     params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "quintOut",    name: "Quint Out",    family: "polynomial", evaluator: { kind: "polynomial", power: 5, direction: "out" },    params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "elastic",     name: "Elastic",      family: "elastic",    evaluator: { kind: "elastic", direction: "out" },                   params: [...ELASTIC_PARAMS], sourceStatus: "observed", mayExceed01: true, isMonotonic: false },
  { id: "quintInOut",  name: "Quint InOut",  family: "polynomial", evaluator: { kind: "polynomial", power: 5, direction: "inout" },  params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },
  { id: "expoIn",      name: "Expo In",      family: "expo",       evaluator: { kind: "expo", direction: "in" },                       params: [], sourceStatus: "observed", mayExceed01: false, isMonotonic: true },

  // ── 12 provisional (inferred/proposed — §1.8) ────────────────────────────
  { id: "expoInOut",   name: "Expo InOut",   family: "expo",       evaluator: { kind: "expo", direction: "inout" },                    params: [], sourceStatus: "inferred", mayExceed01: false, isMonotonic: true },
  { id: "backIn",      name: "Back In",      family: "back",       evaluator: { kind: "back", direction: "in" },                       params: [{ ...BACK_AMOUNT }], sourceStatus: "inferred", mayExceed01: true, isMonotonic: false },
  { id: "backOut",     name: "Back Out",     family: "back",       evaluator: { kind: "back", direction: "out" },                      params: [{ ...BACK_AMOUNT }], sourceStatus: "inferred", mayExceed01: true, isMonotonic: false },
  { id: "backInOut",   name: "Back InOut",   family: "back",       evaluator: { kind: "back", direction: "inout" },                    params: [{ ...BACK_AMOUNT }], sourceStatus: "inferred", mayExceed01: true, isMonotonic: false },
  { id: "bounceOut",   name: "Bounce Out",   family: "bounce",     evaluator: { kind: "bounce", direction: "out" },                    params: [...BOUNCE_PARAMS], sourceStatus: "inferred", mayExceed01: false, isMonotonic: false },
  { id: "bounceIn",    name: "Bounce In",    family: "bounce",     evaluator: { kind: "bounce", direction: "in" },                     params: [...BOUNCE_PARAMS], sourceStatus: "inferred", mayExceed01: false, isMonotonic: false },
  { id: "bounceInOut", name: "Bounce InOut", family: "bounce",     evaluator: { kind: "bounce", direction: "inout" },                  params: [...BOUNCE_PARAMS], sourceStatus: "inferred", mayExceed01: false, isMonotonic: false },
  { id: "elasticOut",  name: "Elastic Out",  family: "elastic",    evaluator: { kind: "elastic", direction: "out" },                   params: [...ELASTIC_PARAMS], sourceStatus: "inferred", mayExceed01: true, isMonotonic: false },
  { id: "elasticIn",   name: "Elastic In",   family: "elastic",    evaluator: { kind: "elastic", direction: "in" },                    params: [...ELASTIC_PARAMS], sourceStatus: "inferred", mayExceed01: true, isMonotonic: false },
  { id: "overshoot",   name: "Overshoot",    family: "overshoot",  evaluator: { kind: "overshoot" },                                    params: [{ ...OVERSHOOT_AMOUNT }], sourceStatus: "inferred", mayExceed01: true, isMonotonic: false },
  { id: "circOut",     name: "Circ Out",     family: "circ",       evaluator: { kind: "circ", direction: "out" },                      params: [], sourceStatus: "proposed", mayExceed01: false, isMonotonic: true },
  { id: "spring",      name: "Spring",       family: "elastic",    evaluator: { kind: "spring" },                                       params: [...SPRING_PARAMS], sourceStatus: "proposed", mayExceed01: true, isMonotonic: false },
] as const;

// ─── Lookups ─────────────────────────────────────────────────────────────────

const BY_ID = new Map<string, EasingPreset>(EASING_PRESETS.map((p) => [p.id, p as EasingPreset]));
const BY_NAME = new Map<string, EasingPreset>(
  EASING_PRESETS.map((p) => [p.name.toLowerCase(), p as EasingPreset]),
);

export function getPreset(id: string): EasingPreset | undefined {
  return BY_ID.get(id);
}

export function getPresetByName(name: string): EasingPreset | undefined {
  return BY_NAME.get(name.toLowerCase());
}

export function isKnownPresetId(id: string): boolean {
  return BY_ID.has(id);
}

/** Display labels for the preset rail — same order as EASING_PRESETS. */
export function presetLabels(): string[] {
  return EASING_PRESETS.map((p) => p.name);
}
