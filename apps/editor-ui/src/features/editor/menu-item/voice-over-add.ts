/**
 * Voice-over generation + timeline placement (U3). Previously the panel
 * generated audio, logged the URL, and discarded it — while the voice
 * selector didn't exist, so generation could never even start, and every
 * failure was an unhandled rejection with no user feedback.
 *
 * Honesty contract: success is reported only after the generated audio
 * is confirmed placed on the timeline. Validation errors, generation
 * failures, empty results, and placement declines all surface as named
 * errors. (The generation backend route `/api/voice-over` does not exist
 * in this build yet — failures there are reported explicitly with the
 * HTTP status instead of pretending to work.)
 */

export interface VoiceOverDeps {
	generate: (voiceId: string, text: string) => Promise<{ url: string }>;
	addAudio: (payload: {
		name: string;
		details: { src: string };
	}) => Promise<{ ok: boolean; error?: string }>;
}

export type VoiceOverResult =
	| { ok: true }
	| { ok: false; error: string };

export async function generateAndAddVoiceOver(
	input: { voiceId: string; text: string },
	deps: VoiceOverDeps,
): Promise<VoiceOverResult> {
	const text = input.text.trim();
	if (!input.voiceId) {
		return { ok: false, error: "select a voice first" };
	}
	if (!text) {
		return { ok: false, error: "enter the script text first" };
	}
	let url: string;
	try {
		url = (await deps.generate(input.voiceId, text)).url;
	} catch (error) {
		return {
			ok: false,
			error: error instanceof Error ? error.message : String(error),
		};
	}
	if (!url) {
		return {
			ok: false,
			error: "generation completed but returned no audio URL",
		};
	}
	const added = await deps.addAudio({
		name: "Voice over",
		details: { src: url },
	});
	if (!added.ok) {
		return { ok: false, error: added.error ?? "timeline placement failed" };
	}
	return { ok: true };
}
