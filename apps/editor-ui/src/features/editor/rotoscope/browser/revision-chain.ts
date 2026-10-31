// Immutable matte content revisions.
//
// A matte set keeps ONE identity (`setId`) while its pixels change. Every
// committed change (a finished brush stroke, a re-run of auto-mask) publishes a
// new revision that stores only the frames it changed and points at the
// revision it was derived from. Nothing that was ever published is rewritten
// or deleted, so a clip that references v2 keeps reading v2 byte-for-byte even
// after v3 exists — exactly what an in-flight export needs.
//
// Resolution walks the chain newest → oldest and takes the first layer that
// has the requested frame. `version 1` is the base generation written at
// creation time and is the terminal link.

export type MatteRevisionKind = "auto" | "brush";

export interface MatteRevisionRecord {
	setId: string;
	version: number;
	/** Revision this one was derived from (1 = the base generation). */
	baseVersion: number;
	/** Frame indices this revision wrote; everything else falls through. */
	changedFrames: number[];
	kind: MatteRevisionKind;
	createdAt: number;
}

/**
 * Versions to consult for `version`, newest first, always ending at 1.
 *
 * `baseOf` returns the recorded parent, or `undefined` when the record is
 * missing/corrupt. A missing parent degrades to the base generation rather
 * than looping, and a non-decreasing parent is rejected for the same reason.
 */
export function revisionChain(
	version: number,
	baseOf: (version: number) => number | undefined,
): number[] {
	const chain: number[] = [];
	const seen = new Set<number>();
	let v = Math.floor(version);
	while (v >= 1 && !seen.has(v) && chain.length < 1024) {
		seen.add(v);
		chain.push(v);
		if (v === 1) break;
		const base = baseOf(v);
		v = typeof base === "number" && base >= 1 && base < v ? base : 1;
	}
	if (chain.length > 0 && chain[chain.length - 1] !== 1) chain.push(1);
	return chain;
}
