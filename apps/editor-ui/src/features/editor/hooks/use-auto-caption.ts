"use client";

import { useState, useCallback } from "react";
import {
	buildCaptionClips,
	captionPlacementFromClip,
} from "@/features/editor/captions/caption-timeline";
import { CAPTION_COPY, friendlyCaptionError } from "@/features/editor/captions/caption-copy";
import { isNativeShell } from "@/features/editor/bridge/native-event-bridge";
import { DEFAULT_CAPTION_SCALE } from "@/features/editor/constants/constants";
import { loadFonts } from "@/features/editor/utils/fonts";
import { engineStore, createTrack, nanoid, type Clip, type EditorCommand } from "@/features/editor/engine/engine-core";
import { dispatchEditorCommand, dispatchEditorCommands } from "@/features/editor/bridge/dispatch-facade";
import { addTrack, addClip, setSelection } from "@/features/editor/engine/commands";
import { selectTracksByGroup } from "@/features/editor/engine/selectors";
import {
	generateCaptionsNative,
	isProfileInstalled,
	listenCaptionProgress,
	probeCaptions,
	type CaptionProfileId,
} from "@/features/editor/bridge/native-captions-client";

export interface AutoCaptionOptions {
	file: File;
	/** Native filesystem path. Required by the offline whisper.cpp engine. */
	sourcePath?: string;
	profile?: CaptionProfileId;
	wordsPerLine: number;
	intensity: "light" | "medium" | "aggressive";
	language: "hi" | "en" | "hinglish";
	parentClipId: string;
	displayFrom: number;
}

export function useAutoCaption() {
	const [isGenerating, setIsGenerating] = useState(false);
	const [progress, setProgress] = useState(0);
	const [statusText, setStatusText] = useState("");
	const [error, setError] = useState<string | null>(null);

	const generateAutoCaption = useCallback(async (options: AutoCaptionOptions) => {
		const { file, wordsPerLine, intensity, language, parentClipId, displayFrom } = options;

		setIsGenerating(true);
		setProgress(0);
		setStatusText("Checking caption model...");
		setError(null);

		const probe = await probeCaptions();
		if (!probe) {
			setError("Offline captions need the Octavius desktop app. The browser build cannot run whisper.cpp.");
			setIsGenerating(false);
			return;
		}
		const ready = probe.profiles.find((p) => isProfileInstalled(p));
		if (!ready) {
			setError("No verified caption model is installed. Open the model setup from the caption button first.");
			setIsGenerating(false);
			return;
		}
		const sourcePath = options.sourcePath
			|| (file as any).nativePath
			|| (file as any).path;
		if (!sourcePath) {
			setError("This media has no stored native path. Re-import it in the desktop app, then try again.");
			setIsGenerating(false);
			return;
		}
		const profile: CaptionProfileId = options.profile ?? ready.id;

		setStatusText("Transcribing with whisper.cpp (offline)...");
		const unlisten = listenCaptionProgress((ev) => {
			setStatusText(ev.stage);
			setProgress(Math.max(0, Math.min(100, ev.percent)));
		});

		if (!Number.isFinite(wordsPerLine) || !Number.isFinite(displayFrom)) {
			setError(CAPTION_COPY.failure);
			setIsGenerating(false);
			return;
		}

		try {
			const result = await generateCaptionsNative({
				sourcePath, language, intensity, profile, wordsPerLine,
			});
			unlisten?.();
			if (!result) throw new Error("Native caption engine is unavailable.");
			const wordCount = result.layers.reduce(
				(count, layer) => count + layer.words.filter((w) => w.text.trim()).length,
				0,
			);
			if (wordCount === 0) throw new Error("No words transcribed from the media file.");

			setStatusText("Generating captions timeline...");

			const fontInfo = {
				fontFamily: "Inter-Bold",
				fontUrl: "https://fonts.gstatic.com/s/inter/v13/UcCO3FwrK3iLTeHuS_fvQtMwCp50KnMw2boKoduKmMEVuFuYAZ9hiA.woff2",
				fontSize: 32,
			};

			// CP-1: the same layer-preserving builder as the timeline header
			// (no flattening, no count-only regrouping; the caller's
			// wordsPerLine is honoured instead of a hardcoded 1). CP-4: the
			// parent clip's trim/speed define placement when it is known.
			const parentClip = engineStore.getState().clips[parentClipId];
			const placement = parentClip ? captionPlacementFromClip(parentClip) : undefined;

			await loadFonts([{ family: fontInfo.fontFamily, url: fontInfo.fontUrl }]);
			const captions = buildCaptionClips({
				layers: result.layers,
				wordsPerLine,
				timelineOffsetMs: placement?.timelineOffsetMs ?? displayFrom,
				sourceMapping: placement?.sourceMapping,
				makeId: nanoid,
			});
			if (captions.length === 0) throw new Error("No words transcribed from the media file.");

			const state = engineStore.getState();
			const subtitleTracks = selectTracksByGroup("subtitle")(state);
			let track = subtitleTracks[0];
			const createCmds: EditorCommand[] = [];
			if (!track) {
				track = createTrack("caption", { name: "S1", order: 0 });
				createCmds.push(addTrack(track));
			}

			const clipIds: string[] = [];
			for (const captionItem of captions) {
				const id = captionItem.id || nanoid();
				const displayStart = captionItem.from;
				const displayEnd = captionItem.to;
				const words = captionItem.words.map((w) => ({
					word: w.word,
					start: w.startMs,
					end: w.endMs,
					is_keyword: w.isKeyword ?? w.isPower,
					is_power: w.isPower,
					alignment: w.alignment,
					timingConfidence: w.timingConfidence,
				}));

				const clip: Clip = {
					id,
					type: "caption",
					trackId: track.id,
					name: "Caption",
					display: { from: displayStart, to: displayEnd },
					trim: { from: 0, to: displayEnd - displayStart },
					transform: {
						x: 0, y: 0, scaleX: DEFAULT_CAPTION_SCALE, scaleY: DEFAULT_CAPTION_SCALE,
						rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
					},
					details: {
						text: captionItem.text,
						fontSize: fontInfo.fontSize,
						fontFamily: fontInfo.fontFamily,
						fontUrl: fontInfo.fontUrl,
						textAlign: "center",
						words,
						appearedColor: "#FFFFFF",
						activeColor: "#A0D83E",
						activeFillColor: "transparent",
						color: "#FFFFFF",
						borderColor: "#000000",
						borderWidth: 2,
					},
					appliedEffects: [],
					effectIds: [],
					keyframeIds: [],
					metadata: {
						sourceUrl: file.name,
						parentId: parentClipId,
						words,
						generatedCaptionFor: { sourceName: file.name },
					},
				};
				createCmds.push(addClip(clip, track.id));
				clipIds.push(id);
			}

			// CP-2: success is reported only after the native batch accepts
			// (in the shell); a declined/rejected dispatch is an error.
			const applied = await dispatchEditorCommands(createCmds);
			if (applied !== true && isNativeShell()) {
				throw new Error(CAPTION_COPY.failure);
			}
			await dispatchEditorCommand(setSelection(clipIds));
			setStatusText(CAPTION_COPY.success);
		} catch (err: any) {
			console.error("Auto Caption failed:", err);
			setError(friendlyCaptionError(err));
		} finally {
			unlisten?.();
			setIsGenerating(false);
		}
	}, []);

	return { generateAutoCaption, isGenerating, progress, statusText, error };
}
