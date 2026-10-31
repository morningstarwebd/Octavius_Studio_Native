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

import { nanoid, type Clip, type EditorCommand, type Project } from "../engine/engine-core";
import { addClip, deleteClips, updateClipProperties } from "../engine/commands";

const EPSILON_MS = 0.5;

type TrimRange = { from: number; to: number };

function trimOf(clip: Clip): TrimRange {
	return clip.trim ?? { from: 0, to: clip.display.to - clip.display.from };
}

/** Source offset of display time `t` for a clip. */
function sourceAt(clip: Clip, t: number): number {
	return trimOf(clip).from + (t - clip.display.from);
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
					if (laneStart - member.display.from > EPSILON_MS) {
						commands.push(trimCommand(member, { from: member.display.from, to: laneStart }));
					} else {
						commands.push(deleteClips([member.id]));
					}
					if (member.display.to - laneEnd > EPSILON_MS) {
						const link = member.linkGroupId ? rightGroupId : undefined;
						commands.push(addClip(tailPiece(member, laneEnd, link), member.trackId));
					}
				}
				continue;
			}

			if (coversHead) {
				for (const member of group) {
					commands.push(trimCommand(member, { from: member.display.from, to: laneStart }));
				}
				continue;
			}

			if (coversTail) {
				for (const member of group) {
					commands.push(trimCommand(member, { from: laneEnd, to: member.display.to }));
				}
			}
		}
	}

	return commands;
}
