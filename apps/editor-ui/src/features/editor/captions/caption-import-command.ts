/**
 * Caption import → editor commands.
 *
 * Maps parsed/adapted caption specs onto the existing caption clip and command
 * contracts: at most one subtitle track is created, every caption becomes one
 * ADD_CLIP, and the whole import is returned as a single command batch for the
 * existing dispatch facade (one transaction, one undo step).
 *
 * Pure planning: the caller dispatches `commands` through
 * `dispatchEditorCommands` and selects `clipIds` afterwards.
 */

import type { EditorCommand, Track } from "../engine/engine-core";
import { createTrack } from "../engine/engine-core";
import { addClip, addTrack } from "../engine/commands";
import type { CaptionImportSpec } from "./caption-import-adapter";
import { createCaptionClip, type CaptionClipStyle } from "./caption-clip-factory";

export interface CaptionImportPlanArgs {
	specs: readonly CaptionImportSpec[];
	/** Existing subtitle track to reuse; a new S1 track is planned when absent. */
	existingTrack?: Track;
	style: CaptionClipStyle;
	scale: number;
	/** File name, kept in clip metadata for provenance. */
	sourceName: string;
	format: "srt" | "vtt";
	makeId: () => string;
}

export interface CaptionImportPlan {
	commands: EditorCommand[];
	clipIds: string[];
	trackId: string | null;
}

export function planCaptionImport(args: CaptionImportPlanArgs): CaptionImportPlan {
	if (args.specs.length === 0) {
		return { commands: [], clipIds: [], trackId: args.existingTrack?.id ?? null };
	}

	const track = args.existingTrack ?? createTrack("caption", { name: "S1", order: 0 });
	const commands: EditorCommand[] = [];
	if (!args.existingTrack) commands.push(addTrack(track));

	const clipIds: string[] = [];
	for (const spec of args.specs) {
		const id = args.makeId();
		const words = spec.words.map((w) => ({
			word: w.word,
			start: w.start,
			end: w.end,
			is_keyword: false,
			is_power: false,
		}));
		const clip = createCaptionClip({
			id,
			trackId: track.id,
			name: "Caption",
			from: spec.from,
			to: spec.to,
			text: spec.text,
			words,
			style: args.style,
			scale: args.scale,
			metadata: {
				sourceUrl: args.sourceName,
				importedCaptionFile: { format: args.format },
				words,
			},
			// Imported files carry no word timings; the adapter derived them.
			extraDetails: { wordTimingSource: spec.wordTimingSource },
		});
		commands.push(addClip(clip, track.id));
		clipIds.push(id);
	}
	return { commands, clipIds, trackId: track.id };
}
