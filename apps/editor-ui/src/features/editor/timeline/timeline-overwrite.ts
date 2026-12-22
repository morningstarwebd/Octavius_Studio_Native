/**
 * timeline-overwrite.ts
 *
 * Resolve same-lane overlaps when a clip drag is released.
 *
 * The live drag deliberately ignores collision walls (a full track would
 * otherwise clamp the clip back to its origin and read as a dead drag — see
 * `snap-engine.magneticSnap({ allowOverlap })`). That means the committed
 * position can overlap neighbours, and the drop has to decide what happens to
 * them. The policy is the standard overwrite one:
 *
 *   - neighbour fully covered by the dropped clip   → delete it
 *   - overlap on the neighbour's head               → shorten its start
 *   - overlap on the neighbour's tail               → shorten its end
 *   - dropped clip sits inside a longer neighbour   → split it in two
 *
 * Trim values are derived with the same source mapping the engine's own
 * `SPLIT_CLIP` uses: a display time `t` maps to `trim.from + (t - display.from)`.
 *
 * Linked companions (extracted audio) that share the neighbour's display range
 * are edited with it — head/tail trims repeat on them and an inside split
 * carves their tails too — so a video/audio pair never desyncs. A companion
 * with a different range is left alone.
 *
 * Pure planner: it reads the project and returns commands. The caller applies
 * them to the local store and mirrors the same list to Rust in one batch, so
 * both stores resolve the drop identically.
 */

import {
	nanoid,
	type Clip,
	type EditorCommand,
	type KeyframeTrack,
	type Project,
} from "../engine/engine-core";
import {
	addClip,
	clearKeyframesForClip,
	deleteClips,
	setKeyframeTracks,
	updateClipProperties,
} from "../engine/commands";

const EPSILON_MS = 0.5;

type TrimRange = { from: number; to: number };
type KeyframeBag = Record<string, KeyframeTrack>;

/**
 * Single TS mirror of Rust `partition_keyframes_around_overwrite` (A-01).
 * Keyframe times are clip-local ms from `display.from` (ADR D-001): keys at or
 * before `headEnd` stay put, keys at or after `tailStart` are rebased by
 * `-tailStart`, and keys strictly inside the overwritten interval are dropped.
 * Malformed authored data rejects the gesture instead of silently discarding it.
 */
function partitionKeyframeBag(
	bag: KeyframeBag | undefined,
	headEnd: number,
	tailStart: number,
): { head: KeyframeBag; tail: KeyframeBag } {
	const head: KeyframeBag = {};
	const tail: KeyframeBag = {};
	if (!bag) return { head, tail };
	for (const [property, track] of Object.entries(bag)) {
		const keys = (track as { keyframes?: unknown })?.keyframes;
		if (!Array.isArray(keys)) {
			throw new Error(`Malformed keyframe track '${property}': keyframes is not an array; edit rejected`);
		}
		const left: KeyframeTrack["keyframes"] = [];
		const right: KeyframeTrack["keyframes"] = [];
		for (const key of keys as KeyframeTrack["keyframes"]) {
			if (typeof key?.time !== "number" || !Number.isFinite(key.time)) {
				throw new Error(`Malformed keyframe in track '${property}': time is not finite; edit rejected`);
			}
			if (key.time <= headEnd) left.push(key);
			else if (key.time >= tailStart) right.push({ ...key, time: key.time - tailStart });
		}
		if (left.length === 0 && right.length === 0) {
			// Preserve track metadata on both possible survivors.
			head[property] = track;
			tail[property] = track;
			continue;
		}
		if (left.length) head[property] = { ...track, keyframes: left };
		if (right.length) tail[property] = { ...track, keyframes: right };
	}
	return { head, tail };
}

/** Legacy keyframeIds projection must name only the keys this piece owns. */
function idsOfBag(bag: KeyframeBag): string[] {
	const ids: string[] = [];
	for (const track of Object.values(bag)) {
		for (const key of track.keyframes ?? []) {
			if (typeof key?.id === "string") ids.push(key.id);
		}
	}
	return ids;
}

/** Replace a clip's whole bag with the partitioned one (SET merges, so clear first). */
function bagCommands(clipId: string, bag: KeyframeBag): EditorCommand[] {
	const commands: EditorCommand[] = [clearKeyframesForClip(clipId)];
	if (Object.keys(bag).length) commands.push(setKeyframeTracks(clipId, bag));
	return commands;
}

function trimOf(clip: Clip): TrimRange {
	return clip.trim ?? { from: 0, to: clip.display.to - clip.display.from };
}

/** Source offset of display time `t` for a clip (D-07: honors speed & reverse). */
function sourceAt(clip: Clip, t: number): number {
	const trim = trimOf(clip);
	const speed = Math.abs(Number((clip.details as Record<string, unknown> | undefined)?.speed ?? 1));
	const reverse = (clip.details as Record<string, unknown> | undefined)?.reverse === true;
	const rel = Math.max(0, t - clip.display.from) * (Number.isFinite(speed) ? speed : 1);
	return reverse ? trim.to - rel : trim.from + rel;
}

/** Linked clips covering exactly the same display range (audio companions). */
function linkedPeers(state: Project, clip: Clip): Clip[] {
	if (!clip.linkGroupId) return [];
	return (Object.values(state.clips) as Clip[]).filter(
		(peer) =>
			peer.id !== clip.id &&
			peer.linkGroupId === clip.linkGroupId &&
			peer.display.from === clip.display.from &&
			peer.display.to === clip.display.to,
	);
}

function trimCommand(clip: Clip, display: { from: number; to: number }): EditorCommand {
	return updateClipProperties(clip.id, {
		display,
		trim: { from: sourceAt(clip, display.from), to: sourceAt(clip, display.to) },
	});
}

function tailPiece(clip: Clip, from: number, linkGroupId: string | undefined): Clip {
	const trim = trimOf(clip);
	return {
		...clip,
		id: nanoid(),
		display: { from, to: clip.display.to },
		trim: { from: sourceAt(clip, from), to: trim.to },
		linkGroupId,
	};
}

/**
 * Plan the overwrite commands for every moved clip against its own lane.
 *
 * `movedIds` is the drag's whole link group: those clips are excluded from
 * neighbour resolution (they are being placed, not overwritten). Clips on
 * other lanes are untouched — a vertical drag only rewrites the lane it lands
 * on, matching per-track overwrite.
 */
export function planOverwriteCommands(
	state: Project,
	movedIds: Iterable<string>,
): EditorCommand[] {
	const moved = new Set(movedIds);
	const commands: EditorCommand[] = [];
	const handled = new Set<string>();

	for (const movedId of moved) {
		const moving = state.clips[movedId];
		if (!moving) continue;
		// A locked lane is the editor's promise its contents do not move.
		if (state.tracks[moving.trackId]?.locked === true) continue;
		const laneStart = moving.display.from;
		const laneEnd = moving.display.to;
		if (!(laneEnd - laneStart > EPSILON_MS)) continue;

		for (const neighbor of Object.values(state.clips) as Clip[]) {
			if (neighbor.trackId !== moving.trackId) continue;
			if (moved.has(neighbor.id) || handled.has(neighbor.id)) continue;
			const overlapStart = Math.max(laneStart, neighbor.display.from);
			const overlapEnd = Math.min(laneEnd, neighbor.display.to);
			if (overlapEnd - overlapStart <= EPSILON_MS) continue;

			const group = [neighbor, ...linkedPeers(state, neighbor)];
			// A link group is rewritten as a unit; never partially rewrite one
			// because a companion sits on a locked track.
			if (group.some((member) => state.tracks[member.trackId]?.locked === true)) continue;
			for (const member of group) handled.add(member.id);

			const coversWhole =
				neighbor.display.from >= laneStart - EPSILON_MS &&
				neighbor.display.to <= laneEnd + EPSILON_MS;
			if (coversWhole) {
				// DELETE cascades through the link group on both sides.
				commands.push(deleteClips([neighbor.id]));
				continue;
			}

			const coversHead = neighbor.display.from < laneStart;
			const coversTail = neighbor.display.to > laneEnd;

			if (coversHead && coversTail) {
				// Dropped clip sits inside the neighbour: carve the tail out as
				// new clips so the remainder stays linked as a pair.
				const rightGroupId = nanoid();
				for (const member of group) {
					const { head, tail } = partitionKeyframeBag(
						state.keyframesByClip?.[member.id],
						laneStart - member.display.from,
						laneEnd - member.display.from,
					);
					if (laneStart - member.display.from > EPSILON_MS) {
						commands.push(trimCommand(member, { from: member.display.from, to: laneStart }));
						commands.push(updateClipProperties(member.id, { keyframeIds: idsOfBag(head) }));
						commands.push(...bagCommands(member.id, head));
					} else {
						commands.push(deleteClips([member.id]));
					}
					if (member.display.to - laneEnd > EPSILON_MS) {
						const link = member.linkGroupId ? rightGroupId : undefined;
						const piece = tailPiece(member, laneEnd, link);
						piece.keyframeIds = idsOfBag(tail);
						commands.push(addClip(piece, member.trackId));
						commands.push(...bagCommands(piece.id, tail));
					}
				}
				continue;
			}

			if (coversHead) {
				for (const member of group) {
					const { head } = partitionKeyframeBag(
						state.keyframesByClip?.[member.id],
						laneStart - member.display.from,
						Number.POSITIVE_INFINITY,
					);
					commands.push(trimCommand(member, { from: member.display.from, to: laneStart }));
					commands.push(updateClipProperties(member.id, { keyframeIds: idsOfBag(head) }));
					commands.push(...bagCommands(member.id, head));
				}
				continue;
			}

			if (coversTail) {
				for (const member of group) {
					const { tail } = partitionKeyframeBag(
						state.keyframesByClip?.[member.id],
						Number.NEGATIVE_INFINITY,
						laneEnd - member.display.from,
					);
					commands.push(trimCommand(member, { from: laneEnd, to: member.display.to }));
					commands.push(updateClipProperties(member.id, { keyframeIds: idsOfBag(tail) }));
					commands.push(...bagCommands(member.id, tail));
				}
			}
		}
	}

	return commands;
}
