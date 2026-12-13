/**
 * data/effect-capability-manifest.ts
 *
 * WHAT ACTUALLY EXECUTES — the per-effect capability manifest.
 *
 * `data/video-effects.ts` carries an `executionProfile` (css / webgl /
 * webgpu / canvas2d). That is METADATA ONLY: it describes how the BROWSER
 * preview would like to draw an effect, never what the native pipeline can
 * actually execute. Three unrelated lists used to sit side by side without
 * anything comparing them:
 *
 *   - the catalogue                (122 kinds, the Effects panel),
 *   - RUST_ADOPTED_EFFECT_KINDS    (105 kinds, the "donor kernel" badge),
 *   - GPU_CAPABLE_EFFECTS          (23 kinds, the browser WebGL shaders),
 *   - the native renderer's own dispatch list (128 kinds) and the native
 *     GPU executor's shader arms (52 kinds).
 *
 * This module is the ONE place that says, per kind, what the native
 * pipeline can do:
 *
 *   nativeCpu  the native Rust CPU renderer dispatches this kind
 *              (`ner_renderer::CPU_EFFECT_KINDS`).
 *   nativeGpu  the native GPU executor has a WGSL arm for this kind.
 *   keyframes  the kind's parameters can be keyframed AND the keyframes
 *              resolve natively (the effect declares at least one animatable
 *              control and the kind is executed natively).
 *   mask       the kind accepts the canonical per-effect mask system
 *              (`effect.params.effectMasks`). The native renderer applies
 *              the mask bag for every effect it dispatches, so the flag
 *              follows the native dispatch set.
 *   audioOnly  the kind is an AUDIO-domain operation: it must reach the
 *              audio rack and NEVER the pixel renderer.
 *
 * The policy for an unsupported kind is explicit: an unimplemented effect
 * produces an UNSUPPORTED result. The declared CSS / WebGL fallback chain is
 * NEVER auto-enabled — wrong pixels are worse than a reported gap.
 *
 * The Rust counterpart of this manifest lives in the native sources; the
 * contract test (`tests/effect-capability-manifest.test.ts`) compares them
 * flag by flag so the two can never drift apart silently.
 */

import { AUDIO_EFFECTS } from "./audio-effects";
import { VIDEO_EFFECTS } from "./video-effects";

/** Per-kind capability record. */
export interface EffectCapability {
	/** The effect kind this record describes. */
	kind: string;
	/** Dispatched by the native Rust CPU renderer. */
	nativeCpu: boolean;
	/** Has a native WGSL shader arm. */
	nativeGpu: boolean;
	/** Parameters can be keyframed and the keyframes resolve natively. */
	keyframes: boolean;
	/** Accepts the canonical per-effect mask system. */
	mask: boolean;
	/** Audio-domain operation (never a pixel operation). */
	audioOnly: boolean;
}

// ─── The explicit flag lists ─────────────────────────────────────────────────

/**
 * Kinds the native Rust CPU renderer dispatches.
 * Source of truth: `ner_renderer::CPU_EFFECT_KINDS`
 * (rust/export/crates/renderer/src/lib.rs).
 */
export const NATIVE_CPU_EFFECT_KINDS: readonly string[] = [
	"blur",
	"gaussian-blur",
	"brightness",
	"contrast",
	"saturate",
	"saturation",
	"hue-rotate",
	"sepia",
	"grayscale",
	"invert",
	"sharpen",
	"tint",
	"color-balance",
	"extract",
	"ocx-color-grade",
	"asc-cdl",
	"brightness-contrast",
	"levels",
	"procamp",
	"posterize",
	"video-limiter",
	"lighting-effects",
	"glow",
	"camera-blur",
	"directional-blur",
	"unsharp-mask",
	"reduce-interlace-flicker",
	"bokeh-blur",
	"channel-blur",
	"compound-blur",
	"focus-blur",
	"ultra-key",
	"color-key",
	"luma-key",
	"black-white",
	"color-pass",
	"gamma-correction",
	"channel-mix",
	"color-replace",
	"alpha-adjust",
	"horizontal-flip",
	"vertical-flip",
	"logo-cutout",
	"vignette",
	"cineon-converter",
	"noise",
	"rounded-crop",
	"clone",
	"auto-align",
	"grid",
	"circle",
	"replicate",
	"median",
	"ramp",
	"crop",
	"edge-feather",
	"leave-color",
	"change-to-color",
	"transform",
	"ellipse",
	"checkerboard",
	"cell-pattern",
	"paint-bucket",
	"bevel-alpha",
	"alpha-glow",
	"block-dissolve",
	"simple-text",
	"timecode",
	"clip-name",
	"metadata-burnin",
	"lightning",
	"posterize-time",
	"echo",
	"linear-wipe",
	"brush-strokes",
	"color-emboss",
	"roughen-edges",
	"mosaic",
	"find-edges",
	"strobe",
	"stroke",
	"echo-glow",
	"edge-glow",
	"glint",
	"light-leaks",
	"rgb-split",
	"volumetric-rays",
	"wonder-glow",
	"lens-flare",
	"gradient",
	"four-color-gradient",
	"long-shadow",
	"drop-shadow",
	"basic-3d",
	"grow",
	"shrink",
	"move",
	"spin",
	"wiggle",
	"camera-shake",
	"rotate-3d",
	"spacer",
	"twirl",
	"lens-distortion",
	"magnify",
	"mirror",
	"offset",
	"spherize",
	"turbulent-displace",
	"wave-warp",
	"corner-pin",
	"ocx-fx-tempest-shake",
	"ocx-fx-alpha-regal",
	"ocx-fx-velvet-blur",
	"ocx-fx-noir-vignette",
	"ocx-fx-marble-mosaic",
	"ocx-fx-arched-crop",
	"ocx-fx-gilded-stroke",
	"ocx-fx-regal-shadow",
	"ocx-fx-echo-halo",
	"ocx-fx-halo-edge",
	"ocx-fx-prism-split",
	"ocx-fx-bokeh-velvet",
	"ocx-fx-velvet-focus",
	"ocx-fx-diamond-glint",
	"ocx-fx-aurora-leaks",
	"ocx-fx-celestial-rays",
	"ocx-fx-stardust-glow",
];

/**
 * Kinds the native GPU executor has a WGSL arm for.
 * Source of truth: the `ALL_EFFECT_KINDS` table of the native GPU executor
 * (rust/export/crates/gpu/src/executor.rs), which lists every kind the
 * shader generator can emit.
 */
export const NATIVE_GPU_EFFECT_KINDS: readonly string[] = [
	"brightness",
	"contrast",
	"saturate",
	"saturation",
	"hue-rotate",
	"sepia",
	"grayscale",
	"invert",
	"tint",
	"blur",
	"gaussian-blur",
	"sharpen",
	"color-balance",
	"extract",
	"ocx-color-grade",
	"asc-cdl",
	"brightness-contrast",
	"levels",
	"procamp",
	"posterize",
	"video-limiter",
	"lighting-effects",
	"glow",
	"camera-blur",
	"directional-blur",
	"unsharp-mask",
	"reduce-interlace-flicker",
	"lens-distortion",
	"magnify",
	"mirror",
	"offset",
	"spherize",
	"turbulent-displace",
	"twirl",
	"wave-warp",
	"ocx-fx-tempest-shake",
	"ocx-fx-alpha-regal",
	"ocx-fx-velvet-blur",
	"ocx-fx-noir-vignette",
	"ocx-fx-marble-mosaic",
	"ocx-fx-arched-crop",
	"ocx-fx-gilded-stroke",
	"ocx-fx-regal-shadow",
	"ocx-fx-echo-halo",
	"ocx-fx-halo-edge",
	"ocx-fx-prism-split",
	"ocx-fx-bokeh-velvet",
	"ocx-fx-velvet-focus",
	"ocx-fx-diamond-glint",
	"ocx-fx-aurora-leaks",
	"ocx-fx-celestial-rays",
	"ocx-fx-stardust-glow",
];

/**
 * Audio-domain kinds: they belong to the audio rack, never to the pixel
 * renderer.
 * Source of truth: `AUDIO_DSP_KINDS`
 * (rust/export/crates/evaluation/src/effect_domain.rs).
 */
export const AUDIO_ONLY_EFFECT_KINDS: readonly string[] = [
	"amplify-gain",
	"normalize",
	"loudness-normalize",
	"bass-treble",
	"parametric-eq",
	"compressor",
	"limiter",
	"noise-gate",
	"expander",
	"gate-expander",
	"de-esser",
	"de-hum",
	"noise-reduction",
	"pitch-shift",
	"de-click",
	"delay",
	"reverb",
	"stereo-tools",
	"speech-focus",
	"audio-saturation",
	"chorus",
	"flanger",
	"phaser",
	"graphic-eq",
	"multitap-delay",
	"analog-delay",
	"tube-compressor",
	"channel-mixer",
];

/**
 * Kinds the native pipeline still dispatches although the Effects panel has
 * no definition for them (legacy dispatches). They are part of the native
 * capability set and of no catalogue.
 */
export const LEGACY_NATIVE_EFFECT_KINDS: readonly string[] = [
	"blur",
	"saturate",
	"hue-rotate",
	"grayscale",
	"video-limiter",
	"reduce-interlace-flicker",
];

/**
 * Kinds of the native Rust engine registry (rust/engine) that the generated
 * registry does not carry yet. The registry is generated from an older
 * snapshot of the catalogue, so it lags behind by these two kinds. The
 * contract test pins the list, so regenerating the registry fails loudly
 * instead of drifting silently.
 */
// `posterize-time` and `echo` are TEMPORAL effects (donor `temporal.rs`); the
// engine registry is the per-pixel table, so they are pinned as the known lag
// rather than silently dropped.
export const RUST_ENGINE_REGISTRY_PENDING_KINDS: readonly string[] = [
	"posterize-time",
	"echo",
];

// ─── The manifest ────────────────────────────────────────────────────────────

const NATIVE_CPU_SET: ReadonlySet<string> = new Set(NATIVE_CPU_EFFECT_KINDS);
const NATIVE_GPU_SET: ReadonlySet<string> = new Set(NATIVE_GPU_EFFECT_KINDS);
const AUDIO_ONLY_SET: ReadonlySet<string> = new Set(AUDIO_ONLY_EFFECT_KINDS);

/** Does the definition declare at least one animatable control? */
function hasAnimatableControl(
	controls: ReadonlyArray<{ animatable?: boolean }> | undefined,
): boolean {
	if (!controls || controls.length === 0) return false;
	return controls.some((c) => c.animatable !== false);
}

function capabilityFor(kind: string, animatable: boolean): EffectCapability {
	const nativeCpu = NATIVE_CPU_SET.has(kind);
	const nativeGpu = NATIVE_GPU_SET.has(kind);
	const audioOnly = AUDIO_ONLY_SET.has(kind);
	return {
		kind,
		nativeCpu,
		nativeGpu,
		// A parameter can only be keyframed when the native pipeline resolves
		// the track AND the effect exposes an animatable control.
		keyframes: (nativeCpu || audioOnly) && animatable,
		// The native renderer applies the canonical per-effect mask bag for
		// every effect it dispatches.
		mask: nativeCpu,
		audioOnly,
	};
}

function buildManifest(): Record<string, EffectCapability> {
	const manifest: Record<string, EffectCapability> = {};
	for (const def of VIDEO_EFFECTS) {
		manifest[def.kind] = capabilityFor(
			def.kind,
			hasAnimatableControl(def.controls),
		);
	}
	for (const def of AUDIO_EFFECTS) {
		if (manifest[def.kind]) continue;
		manifest[def.kind] = capabilityFor(
			def.kind,
			hasAnimatableControl(def.controls),
		);
	}
	for (const kind of LEGACY_NATIVE_EFFECT_KINDS) {
		if (manifest[kind]) continue;
		manifest[kind] = capabilityFor(kind, true);
	}
	for (const kind of AUDIO_ONLY_EFFECT_KINDS) {
		if (manifest[kind]) continue;
		manifest[kind] = capabilityFor(kind, true);
	}
	return manifest;
}

/** The manifest: one capability record per known effect kind. */
export const EFFECT_CAPABILITY_MANIFEST: Readonly<
	Record<string, EffectCapability>
> = buildManifest();

/** Every kind the manifest knows about. */
export function manifestKinds(): string[] {
	return Object.keys(EFFECT_CAPABILITY_MANIFEST).sort();
}

/** The capability record of one kind, or null for an unknown kind. */
export function getEffectCapability(kind: string): EffectCapability | null {
	return EFFECT_CAPABILITY_MANIFEST[kind] ?? null;
}

// ─── The unsupported-kind policy ─────────────────────────────────────────────

/**
 * What happens to an effect kind the native pipeline cannot execute.
 *
 * The declared CSS / WebGL fallback chain is NEVER auto-enabled: a fallback
 * that is not implemented would render WRONG PIXELS, which is strictly worse
 * than an explicit "this effect is not supported here".
 */
export const UNSUPPORTED_EFFECT_POLICY = {
	/** Never auto-enable a declared fallback chain. */
	autoFallback: false,
	/** The outcome for an unsupported kind. */
	outcome: "unsupported" as const,
	/** Machine-readable code. */
	code: "unsupported-effect-kind" as const,
	/** Human-readable reason. */
	reason:
		"No native implementation for this effect kind — reported as unsupported instead of rendering a fallback.",
};

/** Where an effect kind executes. */
export type EffectExecutionPath =
	| "native-cpu"
	| "native-gpu"
	| "audio"
	| "unsupported";

/** The result of asking for the capability of one kind. */
export interface EffectSupportResolution {
	kind: string;
	/** True when the native pipeline can execute the kind. */
	supported: boolean;
	/** Where it executes (or "unsupported"). */
	path: EffectExecutionPath;
	/** The capability record, null for an unsupported kind. */
	capability: EffectCapability | null;
	/** Machine-readable code (unsupported kinds only). */
	code?: string;
	/** Human-readable reason (unsupported kinds only). */
	reason?: string;
}

/**
 * Resolve one effect kind against the manifest.
 *
 * An unsupported kind NEVER resolves to a fallback path: it resolves to an
 * explicit unsupported result.
 */
export function resolveEffectCapability(kind: string): EffectSupportResolution {
	const capability = getEffectCapability(kind);
	if (!capability) {
		return {
			kind,
			supported: false,
			path: "unsupported",
			capability: null,
			code: UNSUPPORTED_EFFECT_POLICY.code,
			reason: UNSUPPORTED_EFFECT_POLICY.reason,
		};
	}
	if (capability.audioOnly) {
		return { kind, supported: true, path: "audio", capability };
	}
	if (capability.nativeGpu) {
		return { kind, supported: true, path: "native-gpu", capability };
	}
	if (capability.nativeCpu) {
		return { kind, supported: true, path: "native-cpu", capability };
	}
	return {
		kind,
		supported: false,
		path: "unsupported",
		capability,
		code: UNSUPPORTED_EFFECT_POLICY.code,
		reason: UNSUPPORTED_EFFECT_POLICY.reason,
	};
}
