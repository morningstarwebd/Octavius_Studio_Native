/**
 * Vitest-shaped `expect` over `node:assert/strict`.
 *
 * The repo runs a single harness (`node --import tsx --test tests/*.test.ts`),
 * so unit tests get `node:test` for structure and this helper for the matcher
 * syntax they were authored with. Only the matchers actually used are
 * implemented; anything else throws instead of silently passing.
 */

import assert from "node:assert/strict";

type Matcher = {
	toBe(expected: unknown): void;
	toEqual(expected: unknown): void;
	toBeCloseTo(expected: number, digits?: number): void;
	toBeGreaterThan(expected: number): void;
	toBeGreaterThanOrEqual(expected: number): void;
	toBeLessThan(expected: number): void;
	toBeLessThanOrEqual(expected: number): void;
	toBeNull(): void;
	toBeUndefined(): void;
	toBeDefined(): void;
	toBeTruthy(): void;
	toBeFalsy(): void;
	toHaveLength(expected: number): void;
	toContain(expected: unknown): void;
	toMatchObject(expected: object): void;
	toThrow(): void;
	readonly not: Matcher;
};

function isObject(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}

function deepEqual(actual: unknown, expected: unknown): boolean {
	try {
		assert.deepStrictEqual(actual, expected);
		return true;
	} catch {
		return false;
	}
}

/** `expected` is a subset pattern: objects and arrays are matched key by key. */
function matchesSubset(actual: unknown, expected: unknown): boolean {
	if (Array.isArray(expected)) {
		return (
			Array.isArray(actual) &&
			actual.length === expected.length &&
			expected.every((entry, index) => matchesSubset(actual[index], entry))
		);
	}
	if (isObject(expected)) {
		if (!isObject(actual)) return false;
		return Object.entries(expected).every(([key, want]) =>
			matchesSubset(actual[key], want),
		);
	}
	return Object.is(actual, expected) || deepEqual(actual, expected);
}

function display(value: unknown): string {
	if (typeof value === "string") return JSON.stringify(value);
	if (value === null || typeof value !== "object") return String(value);
	try {
		return JSON.stringify(value);
	} catch {
		return "[unserialisable]";
	}
}

function build(actual: unknown, negated: boolean): Matcher {
	const expect = (ok: boolean, message: string) => {
		if (negated === ok)
			assert.fail(negated ? `unexpected: ${message}` : message);
	};
	const matcher: Matcher = {
		toBe(expected) {
			expect(
				Object.is(actual, expected),
				`expected ${String(actual)} to be ${String(expected)}`,
			);
		},
		toEqual(expected) {
			let ok = true;
			try {
				assert.deepStrictEqual(actual, expected);
			} catch {
				ok = false;
			}
			expect(ok, `expected ${display(actual)} to equal ${display(expected)}`);
		},
		toBeCloseTo(expected, digits = 2) {
			const delta = 10 ** -digits / 2;
			expect(
				typeof actual === "number" && Math.abs(actual - expected) < delta,
				`expected ${String(actual)} to be close to ${expected} (+/-${delta})`,
			);
		},
		toBeGreaterThan(expected) {
			expect(
				Number(actual) > expected,
				`expected ${String(actual)} > ${expected}`,
			);
		},
		toBeGreaterThanOrEqual(expected) {
			expect(
				Number(actual) >= expected,
				`expected ${String(actual)} >= ${expected}`,
			);
		},
		toBeLessThan(expected) {
			expect(
				Number(actual) < expected,
				`expected ${String(actual)} < ${expected}`,
			);
		},
		toBeLessThanOrEqual(expected) {
			expect(
				Number(actual) <= expected,
				`expected ${String(actual)} <= ${expected}`,
			);
		},
		toBeNull() {
			expect(actual === null, `expected ${String(actual)} to be null`);
		},
		toBeUndefined() {
			expect(
				actual === undefined,
				`expected ${String(actual)} to be undefined`,
			);
		},
		toBeDefined() {
			expect(actual !== undefined, "expected value to be defined");
		},
		toBeTruthy() {
			expect(Boolean(actual), `expected ${String(actual)} to be truthy`);
		},
		toBeFalsy() {
			expect(!actual, `expected ${String(actual)} to be falsy`);
		},
		toHaveLength(expected) {
			const length = (actual as { length: number } | null)?.length;
			expect(
				length === expected,
				`expected length ${String(length)} to be ${expected}`,
			);
		},
		toContain(expected) {
			if (typeof actual === "string") {
				expect(
					actual.includes(expected as string),
					`expected string to contain ${String(expected)}`,
				);
				return;
			}
			expect(
				Array.isArray(actual) &&
					actual.some((item) => Object.is(item, expected)),
				`expected array to contain ${String(expected)}`,
			);
		},
		toMatchObject(expected) {
			expect(
				matchesSubset(actual, expected),
				`expected ${display(actual)} to match ${display(expected)}`,
			);
		},
		toThrow() {
			let threw = false;
			try {
				(actual as () => unknown)();
			} catch {
				threw = true;
			}
			expect(threw, "expected the function to throw");
		},
		get not() {
			return build(actual, !negated);
		},
	};
	return matcher;
}

export function expect(actual: unknown): Matcher {
	return build(actual, false);
}
