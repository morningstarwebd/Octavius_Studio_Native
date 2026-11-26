import { DEFAULT_CAPTION_SCALE } from "@/features/editor/constants/constants";
import {
	generateCaptionsNative,
	isProfileInstalled,
	probeCaptions,
} from "@/features/editor/bridge/native-captions-client";
import {
	type Clip,
	createTrack,
	engineStore,
	nanoid,
} from "@/features/editor/engine";
import {
	addClip,
	addTrack,
	setSelection,
} from "@/features/editor/engine/commands";
import type { EditorCommand } from "@/features/editor/engine/engine-core";
import { dispatchEditorCommand, dispatchEditorCommands } from "@/features/editor/bridge/dispatch-facade";
import { selectTracksByGroup } from "@/features/editor/engine/selectors";
import { generateCaptions } from "@/features/editor/utils/captions";
import { loadFonts } from "@/features/editor/utils/fonts";
import { safeError } from "../security/credentials";

export interface TranscribeOptions {
	wordsPerLine?: number;
	intensity?: "light" | "medium" | "aggressive";
	language?: "hi" | "en" | "hinglish";
	applyToTimeline?: boolean;
	displayFrom?: number;
}

export interface TranscribeResult {
	ok: boolean;
	wordCount?: number;
	captionCount?: number;
	error?: string;
	/** Which engine produced the words. Only the local whisper.cpp engine is supported. */
	via?: "native-whisper";
	note?: string;
}

/**
 * Transcribe a media File with the native, offline whisper.cpp engine and
 * (optionally) write the resulting captions onto the timeline. No Python
 * service, no API key, no cloud provider and no network call at inference.
 */
export async function runTranscription(
	file: File,
	parentClipId: string | null,
	opts: TranscribeOptions = {},
): Promise<TranscribeResult> {
	try {
		const wordsPerLine = opts.wordsPerLine ?? 1;
		const intensity = opts.intensity ?? "medium";
		const language = opts.language ?? "en";
		const displayFrom = opts.displayFrom ?? 0;

		const probe = await probeCaptions();
		if (!probe) {
			return {
				ok: false,
				error: "Offline transcription needs the Octavius desktop app. The browser build cannot run whisper.cpp.",
			};
		}
		const ready = probe.profiles.find((p) => isProfileInstalled(p));
		if (!ready) {
			return {
				ok: false,
				error: "No verified whisper model is installed. Use the model setup from the caption button first.",
			};
		}
		const sourcePath = (file as any).nativePath || (file as any).path;
		if (!sourcePath) {
			return {
				ok: false,
				error: "This media has no stored native path. Re-import it in the desktop app, then try again.",
			};
		}

		const result = await generateCaptionsNative({
			sourcePath, language, intensity, profile: ready.id, wordsPerLine,
		});
		if (!result) {
			return { ok: false, error: "Native caption engine is unavailable." };
		}
		const allWords = result.layers.flatMap((layer) => layer.words.map((w) => ({
			word: w.text,
			start: w.startMs / 1000,
			end: w.endMs / 1000,
			confidence: w.score,
			is_keyword: w.bold,
			is_power: w.bold,
		})));
		if (!allWords.length) {
			return { ok: false, error: "No words transcribed from the media file." };
		}
		const via: TranscribeResult["via"] = "native-whisper";

		const captionsInput = {
			sourceUrl: file.name,
			results: {
				main: {
					words: allWords.map((w) => ({
						word: w.word,
						start: w.start,
						end: w.end,
						confidence: w.confidence ?? 1.0,
						is_keyword: w.is_keyword || w.is_power || false,
						is_power: w.is_power || false,
					})),
				},
			},
		};

		const fontInfo = {
			fontFamily: "Inter-Bold",
			fontUrl:
				"https://fonts.gstatic.com/s/inter/v13/UcCO3FwrK3iLTeHuS_fvQtMwCp50KnMw2boKoduKmMEVuFuYAZ9hiA.woff2",
			fontSize: 32,
		};

		const generateOptions = {
			containerWidth: 800,
			linesPerCaption: wordsPerLine,
			parentId: parentClipId ?? "",
			displayFrom,
		};

		await loadFonts([{ family: fontInfo.fontFamily, url: fontInfo.fontUrl }]);
		const captions = generateCaptions(captionsInput, fontInfo, generateOptions);

		let captionCount = 0;
		if (opts.applyToTimeline) {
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
				const displayStart =
					typeof captionItem.display?.from === "number"
						? captionItem.display.from
						: displayFrom;
				const displayEnd =
					typeof captionItem.display?.to === "number"
						? captionItem.display.to
						: displayStart + 2000;
				const clip: Clip = {
					id,
					type: "caption",
					trackId: track.id,
					name: captionItem.name || "Caption",
					display: { from: displayStart, to: displayEnd },
					trim: { from: 0, to: displayEnd - displayStart },
					transform: {
						x: 0,
						y: 0,
						scaleX: DEFAULT_CAPTION_SCALE,
						scaleY: DEFAULT_CAPTION_SCALE,
						rotate: 0,
						opacity: 1,
						flipX: false,
						flipY: false,
						anchorX: 0.5,
						anchorY: 0.5,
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
					metadata: {
						...captionItem.metadata,
						words: captionItem.details.words,
					},
				};
				createCmds.push(addClip(clip, track.id));
				clipIds.push(id);
			}
			// One transcription gesture, one ordered native batch: the Rust
			// reducer declines an ADD_CLIP whose lane does not exist yet, and a
			// direct engineStore write never reached Rust at all (native preview
			// rendered no captions while the timeline showed them).
			void dispatchEditorCommands(createCmds);
			void dispatchEditorCommand(setSelection(clipIds));
			captionCount = clipIds.length;
		}

		return {
			ok: true,
			wordCount: allWords.length,
			captionCount,
			via,
			note: "Transcribed locally with whisper.cpp; no network call was made.",
		};
	} catch (err) {
		safeError("transcription", err);
		return {
			ok: false,
			error: err instanceof Error ? err.message : String(err),
		};
	}
}
