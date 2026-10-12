/**
 * panels/components/finite-control.ts
 *
 * PREVIEW_FIX 4.1 — one finite numeric resolver for control values.
 * Leaf module (no React/DOM imports) so contract tests can import it
 * without mounting a panel.
 *
 * Guarantees a finite, in-bounds number: finite raw wins, then finite
 * default, then finite min, then 0; clamped to the control's own bounds.
 * Never silently clamps to [0,100] — min/max come from the caller.
 */
export function finiteControlValue(args: {
  raw: unknown;
  defaultValue?: unknown;
  min?: number;
  max?: number;
}): number {
  const isFiniteNumber = (v: unknown): v is number =>
    typeof v === "number" && Number.isFinite(v);
  let value: number;
  if (isFiniteNumber(args.raw)) value = args.raw;
  else if (isFiniteNumber(args.defaultValue)) value = args.defaultValue;
  else if (isFiniteNumber(args.min)) value = args.min;
  else value = 0;
  if (isFiniteNumber(args.min)) value = Math.max(args.min, value);
  if (isFiniteNumber(args.max)) value = Math.min(args.max, value);
  return value;
}
