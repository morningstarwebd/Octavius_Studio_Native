/**
 * native-preview-surface-contract.test.ts
 *
 * Contract tests for the preview-only native surface experiment. The rules
 * under test are the six corrections from the architecture review:
 *  - one activation authority (Rust env, not localStorage),
 *  - fail-closed WebView fallback,
 *  - native HWND overlay composition is explicitly gated,
 *  - geometry proof is a separate call,
 *  - surface lifecycle ordering is stated in the Rust module,
 *  - the path is still a GPU→GPU blit, never a CPU readback.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";

const ROOT = join(import.meta.dirname, "..");
const read = (relative: string) => readFileSync(join(ROOT, relative), "utf8");
const HOST = "src/features/editor/player/native-preview-surface-host.ts";
const SURFACE = "src/features/editor/scene/native-preview-surface.tsx";
const SCENE = "src/features/editor/scene/scene.tsx";
const RUST_MOD = "../../apps/desktop/src-tauri/src/preview_surface/mod.rs";
const RUST_PRESENTER = "../../rust/export/crates/gpu/src/surface.rs";

// Quoted literals make every allow-listed surface provable in this test file.
const SURFACES = [
	"octavius_preview_surface_status",
	"octavius_preview_surface_attach",
	"octavius_preview_surface_set_bounds",
	"octavius_preview_surface_set_visible",
	"octavius_preview_surface_detach",
	"octavius_preview_surface_geometry_proof",
	"octavius://preview-surface-state",
];

test("activation authority is Rust, not a second client-side switch", () => {
	const host = read(HOST);
	assert.ok(host.includes(SURFACES[0]));
	assert.ok(host.includes(SURFACES[6]));
	assert.doesNotMatch(host, /localStorage/);
	assert.match(host, /ACTIVATION AUTHORITY IS RUST/);
});

test("host module wires the native command surface and geometry protocol", () => {
	const host = read(HOST);
	for (const command of SURFACES.slice(1, 6)) {
		assert.ok(host.includes(command), `missing command ${command}`);
	}
	assert.match(host, /ResizeObserver/);
	assert.match(host, /matchMedia/);
});

test("pixel surface is gated on the Rust-owned active flag", () => {
	const surface = read(SURFACE);
	assert.match(surface, /useNativeSurfaceActive\(\)/);
	assert.match(surface, /data-native-preview-host/);
	assert.match(surface, /WebGPUPreviewCanvas/);
	const canvasIndex = surface.indexOf("<WebGPUPreviewCanvas");
	const branchIndex = surface.indexOf("{!nativeActive && (");
	assert.ok(branchIndex >= 0 && canvasIndex > branchIndex);
	// The measurement rect is ALWAYS mounted: activation cannot depend on a
	// rect that only appears after activation (chicken-and-egg guard).
	const rectIndex = surface.indexOf("data-native-preview-host");
	assert.ok(rectIndex >= 0 && rectIndex < branchIndex);
});

test("DOM overlays are withheld while a native HWND owns the pixels", () => {
	const scene = read(SCENE);
	assert.match(scene, /useNativeSurfaceActive/);
	const gate = scene.indexOf("{!nativeSurfaceActive && (");
	assert.ok(gate >= 0, "overlay gate must exist");
	for (const overlay of [
		"PreviewDrawingOverlay",
		"MaskOverlayHost",
		"ObjectSelectionOverlay",
		"GuideLayer",
		"HSLEyedropperOverlay",
	]) {
		const index = scene.indexOf(`<${overlay}`);
		assert.ok(index >= 0, `missing overlay ${overlay}`);
		assert.ok(index > gate, `${overlay} is outside the native-active gate`);
	}
});

test("fail-closed: any presentation error restores the WebView path", () => {
	const module = read(RUST_MOD);
	assert.match(module, /deactivate\(\)/);
	assert.match(module, /ORPV\/WebView path/);
	assert.match(module, /surface: device lost/);
});

test("surface is dropped before its HWND", () => {
	const module = read(RUST_MOD);
	assert.match(module, /drop\(guard\.presenter\.take\(\)\)/);
	assert.match(module, /presenter is dropped before the HWND/);
});

test("GPU transfer claim is a blit, never a readback", () => {
	const presenter = read(RUST_PRESENTER);
	assert.match(presenter, /not.*zero-copy/i);
	assert.match(presenter, /GPU→GPU[\s\S]{0,12}fullscreen blit/);
	assert.doesNotMatch(presenter, /readback_texture/);
});

test("wgpu 0.19 suboptimal is read from SurfaceTexture, not SurfaceError", () => {
	const presenter = read(RUST_PRESENTER);
	assert.match(presenter, /surface_texture\.suboptimal/);
	assert.doesNotMatch(presenter, /SurfaceError::Suboptimal/);
});

test("geometry proof is a separate command", () => {
	const host = read(HOST);
	const commands = read("../../apps/desktop/src-tauri/src/preview_surface/commands.rs");
	assert.ok(host.includes(SURFACES[5]));
	assert.ok(commands.includes(SURFACES[5]));
});
