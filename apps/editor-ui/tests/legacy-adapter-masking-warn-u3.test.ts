/**
 * tests/legacy-adapter-masking-warn-u3.test.ts
 *
 * U3 masking leg — behavioural evidence.
 *
 * The register records this leg as "verified implemented (source inspection)":
 * `legacy-state-adapter.ts:263-272` warns once per unknown `subscribeTo*` name
 * instead of masking it silently. Source inspection cannot prove the once-per-
 * name behaviour or that the mask still delivers the full snapshot, so this
 * test drives the adapter's Proxy directly and observes `console.warn`.
 *
 * Test-only: no production code is changed.
 *
 * RUN: node --import tsx --test tests/legacy-adapter-masking-warn-u3.test.ts
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { LegacyStateAdapter } from "../src/features/editor/engine/legacy-state-adapter";

type SubscribeFn = (callback: (value: unknown) => void) => { unsubscribe(): void };

let probeSeq = 0;

/** Unique per test run — the adapter deliberately dedupes by name. */
function unknownName(prefix: string): string {
	probeSeq += 1;
	return `subscribeTo${prefix}${process.pid}_${Date.now()}_${probeSeq}`;
}

function captureWarnings(run: () => void): string[] {
	const original = console.warn;
	const warnings: string[] = [];
	console.warn = (...args: unknown[]) => {
		warnings.push(args.map((a) => String(a)).join(" "));
	};
	try {
		run();
	} finally {
		console.warn = original;
	}
	return warnings;
}

test("an unknown subscribeTo name is masked with the full snapshot and warned once", () => {
	const adapter = new LegacyStateAdapter();
	try {
		const name = unknownName("U3UnknownProbe");
		const received: unknown[] = [];
		let subscribe: SubscribeFn | null = null;

		const warnings = captureWarnings(() => {
			subscribe = (adapter.state as Record<string, SubscribeFn>)[name];
			assert.equal(typeof subscribe, "function", "the Proxy must synthesize the method");
			const sub = subscribe!((value) => received.push(value));
			sub.unsubscribe();
		});

		assert.equal(received.length, 1, "the callback fires once at registration");
		assert.deepEqual(
			received[0],
			adapter.state.getState(),
			"masking delivers the full snapshot, not an empty value",
		);
		assert.equal(warnings.length, 1, "exactly one warning per unknown name");
		assert.match(warnings[0], new RegExp(name), "the warning names the masked subscription");
		assert.match(warnings[0], /delivering the full snapshot/);
	} finally {
		adapter.dispose();
	}
});

test("the same unknown name warns only once across repeated subscriptions", () => {
	const adapter = new LegacyStateAdapter();
	try {
		const name = unknownName("U3DedupeProbe");
		const received: unknown[] = [];
		const subscribe = (adapter.state as Record<string, SubscribeFn>)[name];

		const warnings = captureWarnings(() => {
			const first = subscribe((value) => received.push(value));
			const second = subscribe((value) => received.push(value));
			first.unsubscribe();
			second.unsubscribe();
		});

		assert.equal(received.length, 2, "both subscriptions still receive the snapshot");
		assert.ok(
			received.every((v) => v !== undefined),
			"deduping the warning must not change what is delivered",
		);
		assert.equal(warnings.length, 1, "the warning is once per name, not once per subscription");
	} finally {
		adapter.dispose();
	}
});

test("a known masking name delivers the snapshot without warning", () => {
	const adapter = new LegacyStateAdapter();
	try {
		const received: unknown[] = [];
		const subscribe = (adapter.state as Record<string, SubscribeFn>).subscribeToRender;

		const warnings = captureWarnings(() => {
			const sub = subscribe((value) => received.push(value));
			sub.unsubscribe();
		});

		assert.equal(received.length, 1);
		assert.deepEqual(received[0], adapter.state.getState());
		assert.equal(warnings.length, 0, "known names are intentional masks, not unknown-name leaks");
	} finally {
		adapter.dispose();
	}
});
