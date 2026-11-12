/**
 * audio-effects/param-rules.ts — Numeric parameter validation rules for
 * effect defs (relocated from audio/graph/graph-validator.ts during the
 * TS audio DSP runtime removal; the chain-spec validator died with the
 * Web Audio graph, these two stay — the defs and the AI tools consume them).
 */

export interface ParamValidationContext {
  /** Render/preview sample rate — Nyquist checks need it. Default 48000. */
  sampleRate?: number;
}

export interface ParamRule {
  key: string;
  min?: number;
  max?: number;
  /** Value must stay below sampleRate/2 (frequencies). */
  belowNyquist?: boolean;
  positive?: boolean;
}

/**
 * Validate numeric params against rules + dynamic Nyquist.
 * Returns human-readable error strings; empty array = valid.
 */
export function validateNumericParams(
  params: Record<string, unknown>,
  rules: ParamRule[],
  ctx: ParamValidationContext = {}
): string[] {
  const errors: string[] = [];
  const nyquist = (ctx.sampleRate ?? 48000) / 2;
  for (const rule of rules) {
    const v = params[rule.key];
    if (v === undefined || v === null) continue; // absent → default applies
    if (typeof v !== "number" || !Number.isFinite(v)) {
      errors.push(`${rule.key}: not a finite number (${String(v)})`);
      continue;
    }
    if (rule.positive && v <= 0) errors.push(`${rule.key}: must be > 0 (got ${v})`);
    if (rule.min !== undefined && v < rule.min) errors.push(`${rule.key}: ${v} < min ${rule.min}`);
    if (rule.max !== undefined && v > rule.max) errors.push(`${rule.key}: ${v} > max ${rule.max}`);
    if (rule.belowNyquist && v >= nyquist) {
      errors.push(`${rule.key}: ${v} Hz exceeds Nyquist ${nyquist} Hz @ ${nyquist * 2} Hz sample rate`);
    }
  }
  return errors;
}

/**
 * Convenience: build Nyquist-aware frequency rules from EffectControl ranges
 * whose unit is Hz.
 */
export function hzRulesFromControls(
  controls: { key: string; type: string; min?: number; max?: number; unit?: string }[]
): ParamRule[] {
  return controls
    .filter((c) => c.type === "range" && c.unit === "Hz")
    .map((c) => ({ key: c.key, min: c.min, max: c.max, belowNyquist: true, positive: true }));
}
