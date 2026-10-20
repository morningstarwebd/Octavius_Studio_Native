import { CAPTION_BACKEND } from "@/constants/api";
import { DEFAULT_CAPTION_SCALE } from "@/features/editor/constants/constants";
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
import { ensureBackendRunning } from "@/features/editor/utils/caption-backend";
import { generateCaptions } from "@/features/editor/utils/captions";
import { loadFonts } from "@/features/editor/utils/fonts";
import { safeError } from "../security/credentials";
import { getAIConnection } from "../store/ai-store";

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
	/** Which engine produced the words: the user's agent provider or the caption backend. */
	via?: "agent-provider" | "caption-backend";
	note?: string;
}

/**
 * Run the existing local caption/transcription backend on a media File and
 * (optionally) write the resulting captions onto the timeline.
 *
 * This intentionally reuses the existing captioning pipeline (use-auto-caption.ts)
 * without rewriting it. The backend is isolated here so it can later be replaced
 * with a browser-side transcription provider without touching the rest of the
 * agent layer.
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

		let allWords: {
			word: string;
			start: number;
			end: number;
			confidence?: number;
			is_power?: boolean;
			is_keyword?: boolean;
		}[] = [];
		let via: TranscribeResult["via"];
		let fallbackNote: string | undefined;

		// ── Route 1 (retired in Phase 5): the user's agent provider can no longer
		// transcribe — its credential lives in the Rust vault and cannot leave it
		// for a browser-side audio request. Transcription always uses the caption
		// backend's own AI pipeline below.
		const connection = getAIConnection();
		if (connection?.baseUrl) {
			fallbackNote =
				"agent-provider transcription retired (vault credential cannot leave Rust)";
		} else {
			fallbackNote = "no agent provider configured";
		}

		// ── Route 2 (fallback): the caption backend's own AI pipeline ──────────
		// (power-word backend keeps its Groq key as the safety net; also used
		// when the user's provider has no audio endpoint).
		if (!via) {
			const backend = await ensureBackendRunning();
			if (!backend.ready) {
				return {
					ok: false,
					error: `Caption generation is unavailable. Last route tried: ${fallbackNote}. The caption backend is also not reachable (${backend.message || CAPTION_BACKEND.BASE_URL}). Connect a transcription-capable provider in agent settings, or start the caption backend.`,
				};
			}

			const formData = new FormData();
			formData.append("file", file);
			formData.append("words_per_line", wordsPerLine.toString());
			formData.append("intensity", intensity);
			formData.append("target_lang", language);

			const response = await fetch(
				`${CAPTION_BACKEND.BASE_URL}${CAPTION_BACKEND.JOBS}`,
				{ method: "POST", body: formData },
			);
			if (!response.ok) {
				const errorData = await response.json().catch(() => ({}));
				return {
					ok: false,
					error: errorData.detail || "Failed to start captioning job.",
				};
			}

			const jobData = await response.json();
			const jobId = jobData.id;
			const pollUrl = `${CAPTION_BACKEND.BASE_URL}/api/jobs/${jobId}`;

			// Poll until completed (bounded to avoid infinite loops).
			let completed = false;
			for (let i = 0; i < 200; i++) {
				await new Promise((r) => setTimeout(r, 1500));
				const statusResponse = await fetch(pollUrl);
				if (!statusResponse.ok) {
					return { ok: false, error: "Failed to check job progress." };
				}
				const statusData = await statusResponse.json();
				if (statusData.status === "completed") {
					completed = true;
					break;
				}
				if (statusData.status === "failed") {
					return {
						ok: false,
						error: statusData.error || "Captioning job failed.",
					};
				}
			}
			if (!completed) {
				return { ok: false, error: "Captioning job timed out." };
			}

			const segmentsResponse = await fetch(
				`${CAPTION_BACKEND.BASE_URL}/api/jobs/${jobId}/segments`,
			);
			if (!segmentsResponse.ok) {
				return { ok: false, error: "Failed to retrieve captions segments." };
			}
			const segmentsData = await segmentsResponse.json();
			allWords = (segmentsData.segments || []).flatMap(
				(seg: any) => seg.words || [],
			);
			if (!allWords.length) {
				return {
					ok: false,
					error: "No words transcribed from the media file.",
				};
			}
			via = "caption-backend";
		}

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
			note:
				via === "agent-provider"
					? undefined
					: fallbackNote
						? `Transcribed via the caption backend (agent provider unavailable: ${fallbackNote}).`
						: undefined,
		};
	} catch (err) {
		safeError("transcription", err);
		return {
			ok: false,
			error: err instanceof Error ? err.message : String(err),
		};
	}
}
