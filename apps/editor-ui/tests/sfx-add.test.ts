/**
 * U2 (SFX false-success): the SFX panel's add handler used to dispatch to
 * a console.log-only stub — clicking did nothing. The shared core must
 * ingest through the timeline path and report honestly: success only on
 * confirmed placement, explicit errors otherwise.
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import { addSoundEffect } from "../src/features/editor/menu-item/sfx-add";
import { expect } from "./helpers/expect";

const payload = {
	name: "Whoosh",
	details: { src: "https://cdn.example.com/whoosh.mp3" },
	metadata: { author: "sfxlib" },
};

describe("addSoundEffect honesty contract", () => {
	it("places the clip and reports success on confirmed ingest", async () => {
		let seen: Record<string, unknown> | undefined;
		const result = await addSoundEffect(payload, {
			addToTimeline: async (upload) => {
				seen = upload as unknown as Record<string, unknown>;
				return { success: true, error: null };
			},
			probeDuration: async () => 1.8,
			newId: () => "fixed-id",
			now: () => 1234,
		});
		expect(result.ok).toBe(true);
		if (result.ok) expect(result.name).toBe("Whoosh");
		expect(seen?.fileName).toBe("Whoosh");
		expect(seen?.filePath).toBe("https://cdn.example.com/whoosh.mp3");
		expect(seen?.objectUrl).toBe("https://cdn.example.com/whoosh.mp3");
		expect(seen?.type).toBe("audio");
		expect(seen?.duration).toBe(1.8);
	});

	it("missing source fails before any ingest attempt", async () => {
		let called = false;
		const result = await addSoundEffect(
			{ name: "Broken", details: {} },
			{
				addToTimeline: async () => {
					called = true;
					return { success: true, error: null };
				},
				probeDuration: async () => 1,
			},
		);
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toContain("no audio source");
		expect(called).toBe(false);
	});

	it("declined placement propagates its reason", async () => {
		const result = await addSoundEffect(payload, {
			addToTimeline: async () => ({
				success: false,
				error: "Media duration is unknown",
			}),
			probeDuration: async () => undefined,
		});
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toBe("Media duration is unknown");
	});

	it("a throwing ingest surfaces its message", async () => {
		const result = await addSoundEffect(payload, {
			addToTimeline: async () => {
				throw new Error("native importer unavailable");
			},
			probeDuration: async () => 2,
		});
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toBe("native importer unavailable");
	});

	it("metadata duration wins over probing; probe fills the gap otherwise", async () => {
		let probedDuration: unknown;
		const withMeta = await addSoundEffect(
			{ ...payload, metadata: { duration: 3.25 } },
			{
				addToTimeline: async (upload) => {
					probedDuration = (upload as { duration?: unknown }).duration;
					return { success: true, error: null };
				},
				probeDuration: async () => 9.9,
			},
		);
		expect(withMeta.ok).toBe(true);
		expect(probedDuration).toBe(3.25);

		const withoutMeta = await addSoundEffect(payload, {
			addToTimeline: async (upload) => {
				probedDuration = (upload as { duration?: unknown }).duration;
				return { success: true, error: null };
			},
			probeDuration: async () => 0.7,
		});
		expect(withoutMeta.ok).toBe(true);
		expect(probedDuration).toBe(0.7);
	});
});
