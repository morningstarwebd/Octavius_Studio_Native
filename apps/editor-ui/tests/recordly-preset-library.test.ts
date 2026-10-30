/**
 * recordly-preset-library.test.ts — the stored "look" preset contract.
 *
 * The library is read from `localStorage` on every panel mount, so it must
 * repair rather than reject: one corrupt entry must never hide the others, and
 * a hostile number inside a snapshot must fall back to the default look instead
 * of reaching the camera.
 */
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { createDefaultRecordlyData } from "../src/features/editor/recordly/commands";
import {
	MAX_PRESETS,
	PRESET_STORAGE_KEY,
	parsePresetLibrary,
	readPresetLibrary,
	upsertPreset,
	writePresetLibrary,
} from "../src/features/editor/recordly/model/preset-library";
import {
	capturePresetSnapshot,
	createPreset,
} from "../src/features/editor/recordly/presets";

const snapshot = () => capturePresetSnapshot(createDefaultRecordlyData());

function memoryStorage(initial: string | null = null) {
	let value = initial;
	return {
		getItem: () => value,
		setItem: (_key: string, next: string) => {
			value = next;
		},
		peek: () => value,
	};
}

describe("preset library storage", () => {
	it("round-trips a preset through the versioned envelope", () => {
		const storage = memoryStorage();
		const preset = createPreset("Clean", snapshot(), "p1");
		writePresetLibrary([preset], storage);
		assert.equal(
			JSON.parse(storage.peek() ?? "{}").version !== undefined,
			true,
		);
		const restored = readPresetLibrary(storage);
		assert.equal(restored.length, 1);
		assert.equal(restored[0].name, "Clean");
		assert.deepEqual(restored[0].snapshot, snapshot());
	});

	it("returns an empty library for corrupt JSON or a missing key", () => {
		assert.deepEqual(readPresetLibrary(memoryStorage("{nope")), []);
		assert.deepEqual(readPresetLibrary(memoryStorage(null)), []);
		assert.deepEqual(readPresetLibrary(null), []);
	});

	it("accepts a bare array as well as the envelope", () => {
		const preset = createPreset("Bare", snapshot(), "p1");
		const parsed = parsePresetLibrary([preset]);
		assert.equal(parsed.length, 1);
		assert.equal(parsed[0].id, "p1");
	});
});

describe("preset library repair", () => {
	it("drops entries without a usable id or snapshot but keeps the rest", () => {
		const good = createPreset("Good", snapshot(), "ok");
		const parsed = parsePresetLibrary({
			presets: [
				{ name: "No id", snapshot: snapshot() },
				{ id: "bad-snapshot", name: "Bad", snapshot: 42 },
				{ id: "", name: "Empty", snapshot: snapshot() },
				good,
			],
		});
		assert.deepEqual(
			parsed.map((preset) => preset.id),
			["ok"],
		);
	});

	it("repairs hostile numbers and foreign keys inside a snapshot", () => {
		const raw = snapshot() as unknown as Record<string, unknown>;
		raw.borderRadius = Number.NaN;
		raw.shadowIntensity = "lots";
		raw.padding = { top: Infinity, right: 10 };
		raw.notAField = true;
		const [preset] = parsePresetLibrary([
			{ id: "p1", name: "Hostile", snapshot: raw },
		]);
		const repaired = preset.snapshot as unknown as Record<string, unknown>;
		assert.equal(repaired.borderRadius, snapshot().borderRadius);
		assert.equal(repaired.shadowIntensity, snapshot().shadowIntensity);
		assert.deepEqual(repaired.padding, {
			...snapshot().padding,
			right: 10,
		});
		assert.equal("notAField" in repaired, false);
	});

	it("de-duplicates ids and caps the library", () => {
		const many = Array.from({ length: MAX_PRESETS + 5 }, (_, index) =>
			createPreset(`Preset ${index}`, snapshot(), `p${index}`),
		);
		const parsed = parsePresetLibrary([...many, many[0]]);
		assert.equal(parsed.length, MAX_PRESETS);
		assert.equal(new Set(parsed.map((preset) => preset.id)).size, MAX_PRESETS);
	});
});

describe("upsertPreset", () => {
	it("puts the newest first and replaces an existing id", () => {
		const first = createPreset("First", snapshot(), "p1");
		const second = createPreset("Second", snapshot(), "p2");
		const replaced = createPreset("First again", snapshot(), "p1");
		const next = upsertPreset(upsertPreset([first], second), replaced);
		assert.deepEqual(
			next.map((preset) => [preset.id, preset.name]),
			[
				["p1", "First again"],
				["p2", "Second"],
			],
		);
	});
});

describe("preset storage key", () => {
	it("is app-level and independent of the project", () => {
		assert.equal(PRESET_STORAGE_KEY, "octavius-recordly-presets");
	});
});
