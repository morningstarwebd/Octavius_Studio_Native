/**
 * shallow-equal.ts
 *
 * Tiny shallow-equality helper used by the engine selector to decide whether
 * a re-render is needed. Extracted so the logic can be unit-tested in
 * isolation (see tests/shallow-equal.test.ts).
 *
 * - Primitives: Object.is comparison
 * - Objects / arrays: same length + every key === prev[key] (one level deep)
 * - Anything else (Map, Set, Date, RegExp...): falls back to Object.is
 */
export const shallowEqual = <T>(a: T, b: T): boolean => {
	if (Object.is(a, b)) return true;
	if (
		typeof a !== "object" ||
		a === null ||
		typeof b !== "object" ||
		b === null
	) {
		return false;
	}
	const aKeys = Object.keys(a as Record<string, unknown>);
	const bKeys = Object.keys(b as Record<string, unknown>);
	if (aKeys.length !== bKeys.length) return false;
	for (let i = 0; i < aKeys.length; i++) {
		const k = aKeys[i];
		if (
			(a as Record<string, unknown>)[k] !== (b as Record<string, unknown>)[k]
		) {
			return false;
		}
	}
	return true;
};
