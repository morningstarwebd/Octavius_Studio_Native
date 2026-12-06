/**
 * U4 (AI Voice false-success): the panel toasted "Voice generated
 * successfully!" and discarded the audio (`// TODO: Add the generated
 * audio to the editor timeline`). The shared core must report success
 * only after confirmed timeline placement, and every pre-placement
 * failure must surface its real reason.
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import { generateAndAddAiVoice } from "../src/features/editor/menu-item/ai-voice-add";
import { expect } from "./helpers/expect";

describe("generateAndAddAiVoice honesty contract", () => {
	it("reports success only after generation AND confirmed placement", async () => {
		let generatedWith: [string, string] | undefined;
		let addedPayload: unknown;
		const result = await generateAndAddAiVoice(
			{ voiceId: "voice-9", text: "  Hello from the timeline  " },
			{
				generate: async (voiceId, text) => {
					generatedWith = [voiceId, text];
					return { url: "https://cdn.example.com/ai-voice.mp3", duration: 2.5 };
				},
				addAudio: async (payload) => {
					addedPayload = payload;
					return { ok: true };
				},
			},
		);
		expect(result.ok).toBe(true);
		expect(generatedWith).toEqual(["voice-9", "Hello from the timeline"]);
		expect(addedPayload).toEqual({
			name: "AI voice",
			details: { src: "https://cdn.example.com/ai-voice.mp3" },
			metadata: { duration: 2.5 },
		});
	});

	it("validation failures happen before any generation attempt", async () => {
		let generateCalled = false;
		const deps = {
			generate: async () => {
				generateCalled = true;
				return { url: "https://cdn.example.com/x.mp3" };
			},
			addAudio: async () => ({ ok: true }),
		};
		const noVoice = await generateAndAddAiVoice(
			{ voiceId: "", text: "hello" },
			deps,
		);
		expect(noVoice.ok).toBe(false);
		if (!noVoice.ok) expect(noVoice.error).toContain("select a voice");

		const noText = await generateAndAddAiVoice(
			{ voiceId: "voice-9", text: "   " },
			deps,
		);
		expect(noText.ok).toBe(false);
		if (!noText.ok) expect(noText.error).toContain("script text");
		expect(generateCalled).toBe(false);
	});

	it("generation failure (missing backend) propagates its named reason", async () => {
		let addCalled = false;
		const result = await generateAndAddAiVoice(
			{ voiceId: "voice-9", text: "hello" },
			{
				generate: async () => {
					throw new Error(
						"Voice generation service is not available in this build (HTTP 404).",
					);
				},
				addAudio: async () => {
					addCalled = true;
					return { ok: true };
				},
			},
		);
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toContain("not available in this build");
		expect(addCalled).toBe(false);
	});

	it("generation completing without a URL is an explicit failure", async () => {
		const result = await generateAndAddAiVoice(
			{ voiceId: "voice-9", text: "hello" },
			{
				generate: async () => ({ url: "" }),
				addAudio: async () => ({ ok: true }),
			},
		);
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toContain("no audio URL");
	});

	it("declined placement propagates and never reports success", async () => {
		const result = await generateAndAddAiVoice(
			{ voiceId: "voice-9", text: "hello" },
			{
				generate: async () => ({ url: "https://cdn.example.com/ai.mp3" }),
				addAudio: async () => ({
					ok: false,
					error: "Media duration is unknown",
				}),
			},
		);
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toBe("Media duration is unknown");
	});

	it("a throwing placement surfaces its message", async () => {
		const result = await generateAndAddAiVoice(
			{ voiceId: "voice-9", text: "hello" },
			{
				generate: async () => ({ url: "https://cdn.example.com/ai.mp3" }),
				addAudio: async () => {
					throw new Error("timeline dispatch exploded");
				},
			},
		);
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toBe("timeline dispatch exploded");
	});
});
