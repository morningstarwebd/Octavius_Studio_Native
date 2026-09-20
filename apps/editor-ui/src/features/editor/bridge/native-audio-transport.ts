/**
 * bridge/native-audio-transport.ts
 *
 * Native audio-transport surface (plan V2 Phase 9 shell).
 *
 * WHAT THIS IS
 * ------------
 * Injectable client over the EXISTING audio-transport endpoints
 * (`octavius_audio_load/play/pause/seek/set_volume/playhead/is_active` in
 * apps/desktop/src-tauri/src/lib.rs): cpal sink control + playhead reads.
 * Rack DSP stays parked (E2); this module never touches effect math.
 *
 * SCOPE NOTE: output routing is now WIRED (driveNativeAudio alongside the
 * video transport with explicit WebAudio mute arbitration — see
 * player/native-audio-driver.ts). Rack DSP stays parked (E2); this module
 * never touches effect math.
 *
 * CONVENTIONS: gate-visible literals, off-shell nulls, rejections propagate.
 */

import { invokeNative } from "./native-event-bridge";

/** The injectable IPC entry point, so the client is testable without Tauri. */
export type NativeInvoke = <T>(
	command: string,
	args?: Record<string, unknown>,
) => Promise<T> | null;

/**
 * Routes audio-transport intents to the native engine.
 *
 * Pure with respect to app state — output routing decisions belong to the
 * future routing slice, not to this client.
 */
export interface NativeAudioTransport {
	/** Point the sink at an assets directory. */
	load(assetsDir: string): Promise<null>;
	/** Start the sink. */
	play(): Promise<null>;
	/** Pause the sink. */
	pause(): Promise<null>;
	/** Seek the sink (ms). */
	seek(timeMs: number): Promise<null>;
	/** Master sink volume 0–1. */
	setVolume(volume01: number): Promise<null>;
	/**
	 * Transport-gain fade ramps (ms). Linear in/out on the native pull —
	 * the native side of the TS export `linearRamp` preview fades.
	 * Per-clip fade-curve mapping is follow-up (no commit path exists yet);
	 * this leg is API-complete for the routing slice.
	 */
	setFade(fadeInMs: number, fadeOutMs: number): Promise<null>;
	/** Current sink playhead (ms). */
	playhead(): Promise<number | null>;
	/** Whether the sink is active. */
	isActive(): Promise<boolean | null>;
}

/**
 * Build the client over an injectable `invoke`.
 *
 * Literals stay directly inside the invoke calls: the bridge-wiring gate
 * scans source text for `invoke("<command>")`.
 */
export function createNativeAudioTransport(invoke: NativeInvoke): NativeAudioTransport {
	const settle = <T>(pending: Promise<T> | null): Promise<T | null> =>
		pending ?? Promise.resolve(null);

	return {
		// `assets_dir` on Rust; camelCase from JS.
		load: (assetsDir: string) =>
			settle(invoke<null>("octavius_audio_load", { assetsDir })),

		play: () => settle(invoke<null>("octavius_audio_play")),

		pause: () => settle(invoke<null>("octavius_audio_pause")),

		// `time_ms` on Rust; camelCase from JS.
		seek: (timeMs: number) =>
			settle(invoke<null>("octavius_audio_seek", { timeMs })),

		// `volume_0_1: f32` on Rust; Tauri camelCase gives `volume01`.
		setVolume: (volume01: number) =>
			settle(invoke<null>("octavius_audio_set_volume", { volume01 })),

		// `fade_in_ms`/`fade_out_ms` on Rust; camelCase from JS.
		setFade: (fadeInMs: number, fadeOutMs: number) =>
			settle(invoke<null>("octavius_audio_set_fade", { fadeInMs, fadeOutMs })),

		playhead: () => settle(invoke<number>("octavius_audio_playhead")),

		isActive: () => settle(invoke<boolean>("octavius_audio_is_active")),
	};
}

/** The client bound to the real IPC entry point. */
export const nativeAudioTransport: NativeAudioTransport =
	createNativeAudioTransport(invokeNative);
