/**
 * audio-range-replay.ts
 *
 * Replay-time id translation for recorded command batches (audio range ops).
 *
 * SPLIT_CLIP mints fresh segment ids inside each reducer, so a locally minted
 * id does not exist in the native store. Replaying later commands verbatim
 * (delete the mid segment, silence it, ...) therefore hits unknown ids
 * natively — and Rust's DELETE_CLIP answers `true` for unknown ids, turning
 * the miss into a SILENT divergence (the segment resurrects at the next
 * hydrate). Hydration is the identity reconciliation boundary, but range ops
 * must be correct before it.
 *
 * This module translates: during replay, after each SPLIT_CLIP the native
 * minted ids are diffed out of the native project and matched to the locally
 * minted ones by (track, display range, trim range) — the same matching the
 * D21 fix uses locally. Subsequent recorded commands are rewritten through
 * the accumulated local→native map before dispatch.
 */

import type { Clip, EditorCommand } from "./engine-core";

export interface ClipDescriptor {
	trackId: string;
	from: number;
	to: number;
	trimFrom: number;
	trimTo: number;
}

export function clipDescriptors(
	clips: Record<string, Clip>,
): Map<string, ClipDescriptor> {
	const out = new Map<string, ClipDescriptor>();
	for (const [id, c] of Object.entries(clips)) {
		out.set(id, {
			trackId: c.trackId,
			from: c.display.from,
			to: c.display.to,
			trimFrom: c.trim.from,
			trimTo: c.trim.to,
		});
	}
	return out;
}

export interface MintedClip {
	id: string;
	desc: ClipDescriptor;
}

/** Clips present in `after` but not `before`, with their descriptors. */
export function mintedSince(
	before: Map<string, ClipDescriptor>,
	after: Map<string, ClipDescriptor>,
): MintedClip[] {
	const out: MintedClip[] = [];
	for (const [id, desc] of after) {
		if (!before.has(id)) out.push({ id, desc });
	}
	return out;
}

function descKey(d: ClipDescriptor): string {
	const r = (n: number) => Math.round(n * 1000) / 1000;
	return `${d.trackId}|${r(d.from)}|${r(d.to)}|${r(d.trimFrom)}|${r(d.trimTo)}`;
}

/**
 * Match locally minted clips to natively minted ones by descriptor.
 * Throws when a local mint has no native counterpart: replaying further
 * would diverge silently, so the caller must fail the batch instead.
 */
export function matchMinted(
	localMinted: readonly MintedClip[],
	nativeMinted: readonly MintedClip[],
): Map<string, string> {
	const byKey = new Map<string, string[]>();
	for (const m of nativeMinted) {
		const k = descKey(m.desc);
		const arr = byKey.get(k);
		if (arr) arr.push(m.id);
		else byKey.set(k, [m.id]);
	}
	const out = new Map<string, string>();
	for (const local of localMinted) {
		const candidates = byKey.get(descKey(local.desc));
		if (!candidates || candidates.length === 0) {
			throw new Error(
				`native replay minted no clip matching local ${local.id} (${descKey(local.desc)})`,
			);
		}
		out.set(local.id, candidates.shift() as string);
	}
	return out;
}

/**
 * Deep-rewrite payload string values equal to a translated local id.
 * Ids are uuids; exact-match replacement cannot hit unrelated data in
 * practice, and `type` (the command verb) is never rewritten.
 */
export function rewriteCommandIds(
	command: EditorCommand,
	translation: ReadonlyMap<string, string>,
): EditorCommand {
	if (translation.size === 0) return command;
	const walk = (value: unknown): unknown => {
		if (typeof value === "string") return translation.get(value) ?? value;
		if (Array.isArray(value)) return value.map(walk);
		if (value && typeof value === "object") {
			return Object.fromEntries(
				Object.entries(value as Record<string, unknown>).map(([k, v]) => [k, walk(v)]),
			);
		}
		return value;
	};
	const cloned = walk(command) as EditorCommand;
	return cloned;
}

export interface ReplayDeps {
	beginBatch: () => Promise<unknown>;
	endBatch: () => Promise<unknown>;
	cancelBatch: (restore: boolean) => Promise<unknown>;
	dispatchNative: (command: EditorCommand) => Promise<boolean | null>;
	fetchNativeClips: () => Promise<Record<string, Clip>>;
}

/**
 * Replay recorded commands inside one native batch, translating
 * split-minted ids as they are minted. `mintedByIndex` maps a command index
 * (a SPLIT_CLIP) to the clips the LOCAL leg minted for it.
 * On any decline or unmatched mint the batch is cancelled with restore and
 * the error propagates — never a silent partial replay.
 */
export async function replayRecordedBatch(
	commands: readonly EditorCommand[],
	mintedByIndex: ReadonlyMap<number, readonly MintedClip[]>,
	deps: ReplayDeps,
): Promise<void> {
	const translation = new Map<string, string>();
	let prevNative = clipDescriptors(await deps.fetchNativeClips());
	await deps.beginBatch();
	try {
		for (let i = 0; i < commands.length; i++) {
			const command = commands[i];
			const applied = await deps.dispatchNative(rewriteCommandIds(command, translation));
			if (applied === false) {
				throw new Error(
					`native declined ${(command as { type?: unknown }).type ?? "command"}`,
				);
			}
			const localMinted = mintedByIndex.get(i);
			if (localMinted && localMinted.length > 0) {
				const nowNative = clipDescriptors(await deps.fetchNativeClips());
				const nativeMinted = mintedSince(prevNative, nowNative);
				for (const [l, n] of matchMinted(localMinted, nativeMinted)) {
					translation.set(l, n);
				}
				prevNative = nowNative;
			}
		}
		await deps.endBatch();
	} catch (err) {
		try {
			await deps.cancelBatch(true);
		} catch {
			/* the original error is the reportable one */
		}
		throw err;
	}
}
