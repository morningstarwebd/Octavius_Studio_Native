/**
 * U3 (VoiceOver false-success): the panel generated audio, logged the URL
 * and discarded it; the voice selector didn't exist so generation could
 * never start; failures were unhandled rejections. The shared core must
 * validate first, generate, and report success ONLY after the generated
 * audio is confirmed placed on the timeline.
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import { generateAndAddVoiceOver } from "../src/features/editor/menu-item/voice-over-add";
import { expect } from "./helpers/expect";

describe("generateAndAddVoiceOver honesty contract", () => {
	it("reports success only after generation AND confirmed placement", async () => {
		let generatedWith: [string, string] | undefined;
		let addedSrc: string | undefined;
		const result = await generateAndAddVoiceOver(
			{ voiceId: "voice-1", text: "  Hello world  " },
			{
				generate: async (voiceId, text) => {
					generatedWith = [voiceId, text];
					return { url: "https://cdn.example.com/vo.mp3" };
				},
				addAudio: async (payload) => {
					addedSrc = payload.details.src;
					return { ok: true };
				},
			},
		);
		expect(result.ok).toBe(true);
		expect(generatedWith).toEqual(["voice-1", "Hello world"]);
		expect(addedSrc).toBe("https://cdn.example.com/vo.mp3");
	});

	it("validation: no voice selected fails before any generation attempt", async () => {
		let generateCalled = false;
		const result = await generateAndAddVoiceOver(
			{ voiceId: "", text: "hello" },
			{
				generate: async () => {
					generateCalled = true;
					return { url: "https://cdn.example.com/x.mp3" };
				},
				addAudio: async () => ({ ok: true }),
			},
		);
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toContain("select a voice");
		expect(generateCalled).toBe(false);
	});

	it("validation: empty script fails before any generation attempt", async () => {
		let generateCalled = false;
		const result = await generateAndAddVoiceOver(
			{ voiceId: "voice-1", text: "   " },
			{
				generate: async () => {
					generateCalled = true;
					return { url: "https://cdn.example.com/x.mp3" };
				},
				addAudio: async () => ({ ok: true }),
			},
		);
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toContain("script text");
		expect(generateCalled).toBe(false);
	});

	it("generation failure propagates its message (no placement attempted)", async () => {
		let addCalled = false;
		const result = await generateAndAddVoiceOver(
			{ voiceId: "voice-1", text: "hello" },
			{
				generate: async () => {
					throw new Error(
						"Failed to start voice-over generation (HTTP 404).",
					);
				},
				addAudio: async () => {
					addCalled = true;
					return { ok: true };
				},
			},
		);
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toContain("HTTP 404");
		expect(addCalled).toBe(false);
	});

	it("generation completing without a URL is an explicit failure", async () => {
		const result = await generateAndAddVoiceOver(
			{ voiceId: "voice-1", text: "hello" },
			{
				generate: async () => ({ url: "" }),
				addAudio: async () => ({ ok: true }),
			},
		);
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toContain("no audio URL");
	});

	it("declined placement propagates and never reports success", async () => {
		const result = await generateAndAddVoiceOver(
			{ voiceId: "voice-1", text: "hello" },
			{
				generate: async () => ({ url: "https://cdn.example.com/vo.mp3" }),
				addAudio: async () => ({
					ok: false,
					error: "Media duration is unknown",
				}),
			},
		);
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toBe("Media duration is unknown");
	});
});
