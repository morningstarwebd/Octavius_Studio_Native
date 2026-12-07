"use client";

/**
 * Caption file import (SRT / WebVTT) into the existing caption workflow.
 *
 * Pipeline: file text → parser → cue adapter → command plan → one
 * dispatchEditorCommands batch (one transaction, one undo step). Reuses the
 * subtitle track when one exists; never creates a parallel caption store.
 */

import { useCallback, useState } from "react";
import { parseCaptionFile } from "../captions/caption-file-import";
import { cuesToCaptionImport, type CaptionImportSpec } from "../captions/caption-import-adapter";
import { planCaptionImport } from "../captions/caption-import-command";
import { DEFAULT_CAPTION_SCALE } from "../constants/constants";
import { dispatchEditorCommand, dispatchEditorCommands } from "../bridge/dispatch-facade";
import { setSelection } from "../engine/commands";
import { selectTracksByGroup } from "../engine/selectors";
import { engineStore, nanoid } from "../engine/engine-core";
import { isNativeShell } from "../bridge/native-event-bridge";

/** Caption look for imported subtitles (matches generated captions). */
const IMPORT_STYLE = {
	fontFamily: "Inter-Bold",
	fontUrl: "https://fonts.gstatic.com/s/inter/v13/UcCO3FwrK3iLTeHuS_fvQtMwCp50KnMw2boKoduKmMEVuFuYAZ9hiA.woff2",
	fontSize: 32,
};

export interface PendingCaptionImport {
	fileName: string;
	format: "srt" | "vtt";
	specs: CaptionImportSpec[];
	warnings: string[];
}

export function useCaptionImport() {
	const [pending, setPending] = useState<PendingCaptionImport | null>(null);
	const [isImporting, setIsImporting] = useState(false);
	const [error, setError] = useState<string | null>(null);

	/** Parse and validate a chosen file; opens the preview, never mutates. */
	const prepareImport = useCallback(async (file: File): Promise<string | null> => {
		setError(null);
		const fail = (message: string): string => {
			setError(message);
			return message;
		};
		try {
			const parsed = parseCaptionFile(await file.text());
			if (parsed.cues.length === 0) return fail("No captions found in this file.");
			const specs = cuesToCaptionImport(parsed.cues);
			if (specs.length === 0) return fail("No usable captions found in this file.");
			const warnings = [...parsed.warnings];
			if (specs.length < parsed.cues.length) {
				warnings.push(`${parsed.cues.length - specs.length} cue(s) skipped (empty text or invalid timing).`);
			}
			if (parsed.cues.some((c) => /<[^>]+>/.test(c.text))) {
				warnings.push("Markup tags are kept as literal text; styling markup is not interpreted yet.");
			}
			setPending({ fileName: file.name, format: parsed.format, specs, warnings });
			return null;
		} catch (e) {
			return fail(e instanceof Error ? e.message : String(e));
		}
	}, []);

	/** Apply the previewed import as a single facade batch. */
	const applyImport = useCallback(async () => {
		if (!pending) return;
		setIsImporting(true);
		setError(null);
		try {
			const track = selectTracksByGroup("subtitle")(engineStore.getState())[0];
			const plan = planCaptionImport({
				specs: pending.specs,
				...(track ? { existingTrack: track } : {}),
				style: IMPORT_STYLE,
				scale: DEFAULT_CAPTION_SCALE,
				sourceName: pending.fileName,
				format: pending.format,
				makeId: nanoid,
			});
			if (plan.commands.length === 0) throw new Error("Nothing to import.");
			const applied = await dispatchEditorCommands(plan.commands);
			if (applied !== true && isNativeShell()) {
				throw new Error("The editor rejected the caption import.");
			}
			await dispatchEditorCommand(setSelection(plan.clipIds));
			setPending(null);
		} catch (e) {
			setError(e instanceof Error ? e.message : String(e));
		} finally {
			setIsImporting(false);
		}
	}, [pending]);

	const cancelImport = useCallback(() => {
		setPending(null);
		setError(null);
	}, []);

	return { pending, isImporting, error, prepareImport, applyImport, cancelImport };
}
