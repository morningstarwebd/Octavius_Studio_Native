/**
 * AI Voice generation + timeline placement (U4). Previously the panel
 * toasted "Voice generated successfully!" and then discarded the audio
 * (`// TODO: Add the generated audio to the editor timeline`) — a false
 * success on the exact path users care about. This core reports success
 * only after the generated audio is confirmed placed on the timeline.
 *
 * Backend reality: there is NO `/api/generate-voice` route in this build
 * (and no native TTS command), so generation currently fails honestly
 * with the HTTP status instead of a misleading parse error. When/if a
 * generation backend lands, this same path completes end-to-end.
 */

export interface AiVoiceDeps {
	generate: (
		voiceId: string,
		text: string,
	) => Promise<{ url: string; duration?: number }>;
	addAudio: (payload: {
		name: string;
		details: { src: string };
		metadata?: { duration?: number };
	}) => Promise<{ ok: boolean; error?: string }>;
}

export type AiVoiceResult =
	| { ok: true }
	| { ok: false; error: string };

export async function generateAndAddAiVoice(
	input: { voiceId: string; text: string },
	deps: AiVoiceDeps,
): Promise<AiVoiceResult> {
	const text = input.text.trim();
	if (!input.voiceId) {
		return { ok: false, error: "select a voice first" };
	}
	if (!text) {
		return { ok: false, error: "enter the script text first" };
	}
	let generated: { url: string; duration?: number };
	try {
		generated = await deps.generate(input.voiceId, text);
	} catch (error) {
		return {
			ok: false,
			error: error instanceof Error ? error.message : String(error),
		};
	}
	if (!generated.url) {
		return {
			ok: false,
			error: "generation completed but returned no audio URL",
		};
	}
	let added: { ok: boolean; error?: string };
	try {
		added = await deps.addAudio({
			name: "AI voice",
			details: { src: generated.url },
			...(generated.duration !== undefined
				? { metadata: { duration: generated.duration } }
				: {}),
		});
	} catch (error) {
		return {
			ok: false,
			error: error instanceof Error ? error.message : String(error),
		};
	}
	if (!added.ok) {
		return { ok: false, error: added.error ?? "timeline placement failed" };
	}
	return { ok: true };
}

/**
 * Real generation call. The route does not exist in this build yet, so
 * today this fails with an explicit HTTP-status message (never a fake
 * success, never a raw JSON parse error from an HTML 404 page).
 */
export async function generateAiVoiceAudio(
	voiceId: string,
	text: string,
): Promise<{ url: string; duration?: number }> {
	const response = await fetch("/api/generate-voice", {
		method: "POST",
		headers: {
			"Content-Type": "application/json",
		},
		body: JSON.stringify({
			text,
			voiceId,
			folder: "ai-voice-generations",
		}),
	});

	if (!response.ok) {
		let detail = `HTTP ${response.status}`;
		try {
			const errorData = await response.json();
			if (typeof errorData?.error === "string" && errorData.error) {
				detail = errorData.error;
			}
		} catch {
			// Non-JSON error body (e.g. framework HTML 404): keep the status.
		}
		throw new Error(
			response.status === 404
				? `Voice generation service is not available in this build (${detail}).`
				: `Voice generation failed (${detail}).`,
		);
	}

	const data = await response.json();
	const url = data?.agent?.url;
	const duration =
		typeof data?.agent?.duration === "number" ? data.agent.duration : undefined;
	return { url: typeof url === "string" ? url : "", duration };
}
