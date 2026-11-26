"use client";

import { useState, useCallback } from "react";
import { generateCaptions } from "@/features/editor/utils/captions";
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

		try {
			const result = await generateCaptionsNative({
				sourcePath, language, intensity, profile, wordsPerLine,
			});
			unlisten?.();
			if (!result) throw new Error("Native caption engine is unavailable.");
			const allWords = result.layers.flatMap((layer) => layer.words.map((w) => ({
				word: w.text,
				start: w.startMs / 1000,
				end: w.endMs / 1000,
				confidence: w.score,
				is_keyword: w.bold,
				is_power: w.bold,
			})));
			if (allWords.length === 0) throw new Error("No words transcribed from the media file.");

			setStatusText("Generating captions timeline...");
			const captionsInput = {
				sourceUrl: file.name,
				results: { main: { words: allWords } },
			};

			const fontInfo = {
				fontFamily: "Inter-Bold",
				fontUrl: "https://fonts.gstatic.com/s/inter/v13/UcCO3FwrK3iLTeHuS_fvQtMwCp50KnMw2boKoduKmMEVuFuYAZ9hiA.woff2",
				fontSize: 32,
			};
			const generateOptions = {
				containerWidth: 800,
				linesPerCaption: 1,
				parentId: parentClipId,
				displayFrom: displayFrom,
			};

			await loadFonts([{ family: fontInfo.fontFamily, url: fontInfo.fontUrl }]);
			const captions = generateCaptions(captionsInput, fontInfo, generateOptions);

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
				const displayStart = typeof captionItem.display?.from === "number"
					? captionItem.display.from : displayFrom;
				const displayEnd = typeof captionItem.display?.to === "number"
					? captionItem.display.to : displayStart + 2000;

				const clip: Clip = {
					id,
					type: "caption",
					trackId: track.id,
					name: captionItem.name || "Caption",
					display: { from: displayStart, to: displayEnd },
					trim: { from: 0, to: displayEnd - displayStart },
					transform: {
						x: 0, y: 0, scaleX: DEFAULT_CAPTION_SCALE, scaleY: DEFAULT_CAPTION_SCALE,
						rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
					},
					details: {
						...captionItem.details,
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
					metadata: { ...captionItem.metadata, words: captionItem.details.words },
				};
				createCmds.push(addClip(clip, track.id));
				clipIds.push(id);
			}

			void dispatchEditorCommands(createCmds);
			void dispatchEditorCommand(setSelection(clipIds));
			setStatusText("Captions added successfully!");
		} catch (err: any) {
			console.error("Auto Caption failed:", err);
			setError(err.message || "An unexpected error occurred during captioning.");
		} finally {
			unlisten?.();
			setIsGenerating(false);
		}
	}, []);

	return { generateAutoCaption, isGenerating, progress, statusText, error };
}
