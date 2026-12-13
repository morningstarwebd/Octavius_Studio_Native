import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * FX-2: built-in presets must speak the SAME param schema their renderers
 * read. The old Lumetri presets used flat keys (`saturation: 110`) that
 * matched nothing — sliders showed defaults, preview no-opped, and Rust
 * export multiplied saturation by 110 instead of 1.10. Color Balance
 * presets used `*Balance` keys no renderer reads.
 */
import { VIDEO_EFFECTS } from "../src/features/editor/data/video-effects";
import { isLumetriColorParams } from "../src/features/editor/engine/lumetri-types";
import { DEFAULT_PRESETS } from "../src/features/editor/store/use-preset-store/part_01";
import { processLumetriColor } from "../src/features/editor/utils/video-effects-utils";

test("FX-2: every built-in Lumetri preset carries the full nested param tree", () => {
	const lumetri = DEFAULT_PRESETS.filter((p) => p.effectKind === "ocx-color-grade");
	assert.ok(lumetri.length >= 5, "expected the five built-in Lumetri presets");
	for (const preset of lumetri) {
		assert.ok(
			isLumetriColorParams(preset.params),
			`${preset.id}: params must satisfy the Lumetri guard (all sections present)`,
		);
		assert.equal(
			"saturation" in preset.params,
			false,
			`${preset.id}: flat legacy keys must not leak (no top-level saturation)`,
		);
	}
});

test("FX-2: Warm Sunset grades at saturation 110 percent (factor 1.10), not 110x", () => {
	const warm = DEFAULT_PRESETS.find((p) => p.id === "builtin-warm-sunset");
	assert.ok(warm);
	const params = warm.params as {
		basicCorrection: {
			whiteBalance: { temperature: number; tint: number; saturation: number };
			light: { highlights: number };
		};
	};
	assert.equal(params.basicCorrection.whiteBalance.saturation, 110);
	assert.equal(params.basicCorrection.whiteBalance.temperature, 20);
	assert.equal(params.basicCorrection.whiteBalance.tint, 10);
	assert.equal(params.basicCorrection.light.highlights, 5);

	// The TS preview path must accept the preset (guard previously rejected
	// the flat shape and returned empty) and emit saturate(1.1).
	const out = processLumetriColor(warm.params);
	assert.ok(out.params, "preview processor must accept the preset shape");
	assert.match(out.cssFilter, /saturate\(1\.1\)/);
});

test("FX-2: Color Balance presets use the per-tonal-band keys the renderer reads", () => {
	const def = VIDEO_EFFECTS.find((e) => e.kind === "color-balance");
	assert.ok(def?.buildFilter, "color-balance def with buildFilter expected");
	for (const id of ["builtin-warm-highlight", "builtin-cool-shadows"]) {
		const preset = DEFAULT_PRESETS.find((p) => p.id === id);
		assert.ok(preset, `${id} exists`);
		for (const band of ["shadow", "midtone", "highlight"]) {
			for (const channel of ["Red", "Green", "Blue"]) {
				const key = `${band}${channel}`;
				assert.equal(
					typeof preset.params[key],
					"number",
					`${id}: missing ${key}`,
				);
			}
		}
		const filter = def.buildFilter(preset.params as Record<string, never>).filter;
		assert.notEqual(filter, "", `${id}: buildFilter must produce a real filter`);
	}
});
