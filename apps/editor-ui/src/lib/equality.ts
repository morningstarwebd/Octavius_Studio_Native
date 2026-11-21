/**
 * Shared equality helpers.
 *
 * `shallowEqual` is the robust engine-grade version (primitives, null,
 * non-plain objects handled explicitly). `arraysEqual` recursively compares
 * nested arrays and is used by the color-picker memo comparators.
 */

export const shallowEqual = <T>(a: T, b: T): boolean => {
  if (Object.is(a, b)) return true;
  if (typeof a !== "object" || a === null || typeof b !== "object" || b === null) {
    return false;
  }
  const aKeys = Object.keys(a as Record<string, unknown>);
  const bKeys = Object.keys(b as Record<string, unknown>);
  if (aKeys.length !== bKeys.length) return false;
  for (let i = 0; i < aKeys.length; i++) {
    const k = aKeys[i] as string;
    if ((a as Record<string, unknown>)[k] !== (b as Record<string, unknown>)[k]) {
      return false;
    }
  }
  return true;
};

export function arraysEqual(a: unknown, b: unknown): boolean {
  if (Array.isArray(a) && Array.isArray(b)) {
    if (a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) {
      if (!arraysEqual(a[i], b[i])) return false;
    }
    return true;
  }
  return a === b;
}
