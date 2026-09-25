/**
 * player/native-preview-driver.ts
 *
 * GATE 1.3 / 1.4 — the WRITE half of the preview surface.
 *
 * `native-preview.ts` is the read-only mirror (the `octavius://preview-frame`
 * observer). This module is its counterpart: it issues the two commands the
 * native preview needs and hands back their results, so the toggle and the
 * on-demand frame request are reachable from React. The split is deliberate —
 * the mirror stays provably write-free, and everything that *changes* native
 * state lives here.
 *
 * The two commands cover the two halves of a preview:
 *   - `octavius_preview_config` — the **only** way `PreviewConfig.enabled`
 *     becomes true (GATE 1.4: there is no compiled-in "on"). It also derives
 *     the streamed size from the sequence canvas when given `0`, and clamps a
 *     hostile size at the boundary.
 *   - `octavius_render_frame` — one frame at a given time, for scrub/seek while
 *     paused. The event stream covers playback; this covers everything else.
 *
 * WHY THERE IS NO UI CONTROL HERE
 * -------------------------------
 * The ledger fixes that the toggle must exist, not *where it lives*. Adding a
 * visible control means changing the frozen web UI, so that placement is a
 * separate, explicit decision (I.6) rather than something this module guesses.
 * This module only makes the capability reachable and tested.
 *
 * ARGUMENT NAMING (easy to get wrong)
 * -----------------------------------
 * Tauri 2 renames command arguments to **camelCase** by default
 * (`tauri-macros` `ArgumentCase::Camel`), so Rust's `time_ms: f64` must be sent
 * as `{ timeMs }` — not `{ time_ms }`. Sending the snake_case name fails at the
 * boundary. `enabled` / `width` / `height` are single words and are unaffected.
 */

import { invokeNative, isNativeShell } from "../bridge/native-event-bridge";

/** Mirror of the shell's `PreviewConfig` (serialized with no rename attribute). */
export interface NativePreviewConfig {
	/** Whether the native render loop streams while the transport plays. */
	enabled: boolean;
	/** Streamed frame width in pixels, after canvas-derivation and clamping. */
	width: number;
	/** Streamed frame height in pixels, after canvas-derivation and clamping. */
	height: number;
}

/** Mirror of the shell's `RenderedFrameView` — the scrub/seek payload. */
export interface NativeRenderedFrame {
	width: number;
	height: number;
	/** PNG bytes, standard base64, with NO data-url prefix. */
	png_base64: string;
	/**
	 * `details.src` of every clip the renderer had to skip, because Rust could
	 * not resolve the source to a decodable file. Empty in the normal case.
	 *
	 * This is the difference between "a native frame was produced" and "your clip
	 * is in that frame". Without it a `blob:`-sourced clip renders black while the
	 * diagnostic reports `native` — the monitor and the readout disagreeing, with
	 * the readout confidently wrong.
	 *
	 * Optional on the TS side so a payload from an older shell still type-checks;
	 * the field manifests below still pin it as part of the contract.
	 */
	skipped_sources?: string[];
}

/** The three wire fields of `NativePreviewConfig`, for the contract test. */
export const NATIVE_PREVIEW_CONFIG_FIELDS = [
	"enabled",
	"width",
	"height",
] as const satisfies readonly (keyof NativePreviewConfig)[];

/** The four wire fields of `NativeRenderedFrame`, for the contract test. */
export const NATIVE_RENDERED_FRAME_FIELDS = [
	"width",
	"height",
	"png_base64",
	"skipped_sources",
] as const satisfies readonly (keyof NativeRenderedFrame)[];

/** The injectable IPC entry point, so the router is testable without Tauri. */
export type NativePreviewInvoke = <T>(
	command: string,
	args?: Record<string, unknown>,
) => Promise<T> | null;

export interface NativePreviewRouter {
	/** Enable/disable the native render loop. `0` size means "use the preview budget". */
	configure(
		enabled: boolean,
		width?: number,
		height?: number,
	): Promise<NativePreviewConfig | null>;
	/** Render one frame at `timeMs`. `0` size means "use the active preview size". */
	renderFrame(
		timeMs: number,
		width?: number,
		height?: number,
	): Promise<NativeRenderedFrame | null>;
}

/**
 * Build the router over an injectable `invoke`.
 *
 * Every method resolves to `null` when `invoke` returns `null` (i.e. not in the
 * native shell), which is the caller's signal to leave the web path in charge.
 *
 * The command strings are written as **literals** on purpose: the bridge-wiring
 * gate scans source text for `invoke("<command>")`, so routing them through a
 * constants map would make the tripwire blind to this surface.
 */
export function createNativePreviewRouter(invoke: NativePreviewInvoke): NativePreviewRouter {
	const settle = <T>(pending: Promise<T> | null): Promise<T | null> =>
		pending ?? Promise.resolve(null);

	return {
		// D1: shell-only console trace (proof or not) — shows whether the
		// command was even issued and with what args. No rev here: this
		// module is pinned to bridge-only imports, and the toggle/scrub/
		// mirror lines already carry it.
		configure: (enabled: boolean, width = 0, height = 0) => {
			if (isNativeShell()) {
				console.log(
					`[octavius-diag] preview_config enabled=${enabled} ${width}x${height}`,
				);
			}
			return settle(
				invoke<NativePreviewConfig>("octavius_preview_config", {
					enabled,
					width,
					height,
				}),
			);
		},

		// `time_ms` on the Rust side; Tauri expects camelCase from JS.
		renderFrame: (timeMs: number, width = 0, height = 0) => {
			if (isNativeShell()) {
				console.log(`[octavius-diag] render_frame timeMs=${timeMs} ${width}x${height}`);
			}
			return settle(
				invoke<NativeRenderedFrame>("octavius_render_frame", {
					timeMs,
					width,
					height,
				}),
			);
		},
	};
}

/** The production router. Every method resolves to `null` outside the shell. */
export const nativePreviewRouter = createNativePreviewRouter(invokeNative);

/**
 * Whether the shell's render loop is streaming, as last confirmed by the shell.
 *
 * Mirrored here because this module is the only thing that changes it, so on the
 * UI side this is the single source of truth. The on-demand scrub path reads it
 * so it does not render frames the user switched off — and, more importantly,
 * does not *publish* them, which would paint native pixels over a monitor the
 * user asked to show the web renderer.
 */
let previewEnabled = false;

/** True once `octavius_preview_config` has confirmed `enabled: true`. */
export function isNativePreviewEnabled(): boolean {
	return previewEnabled;
}

/**
 * Adopt the shell's preview state WITHOUT changing it.
 *
 * Lock 6: the shell's `PreviewConfig.enabled` default is owned by Rust
 * (`rust/engine/crates/octavius-app/src/preview_default.rs`) — it was off during
 * the migration and is ON now that the browser preview is removed, with the
 * GATE 2 parity proof still outstanding. The UI must therefore learn the default
 * from the shell rather than assume a value, or the toggle would paint a state
 * the shell is not in.
 *
 * Called once on mount when the shell is present. Never issues a mutation: the
 * probe re-sends the state we already believe, so the shell answers with what it
 * holds and nothing changes on its side. `probe` is injectable so the adoption
 * rule is testable without Tauri.
 *
 * Resolves to the state now believed. A probe failure keeps the previous belief
 * (never light up from an error).
 */
export async function adoptNativePreviewDefault(
	probe: (
		enabled: boolean,
	) => Promise<NativePreviewConfig | null> = (enabled) =>
		nativePreviewRouter.configure(enabled),
): Promise<boolean> {
	const config = await probe(isNativePreviewEnabled()).catch(() => null);
	// The shell answers with whatever it actually holds; mirror that, never the
	// argument we probed with.
	previewEnabled = config?.enabled ?? previewEnabled;
	return previewEnabled;
}

/**
 * Turn the native render loop on or off.
 *
 * Resolves to the shell's resulting config (with the derived/clamped size), or
 * `null` outside the shell. The loop is idle while `enabled` is false, so this
 * is the only thing that makes the shell stream at all.
 */
export async function setNativePreviewEnabled(
	enabled: boolean,
	width = 0,
	height = 0,
): Promise<NativePreviewConfig | null> {
	const config = await nativePreviewRouter.configure(enabled, width, height);
	// Mirror the shell's answer, never the request: a command that resolved with
	// `enabled: false` — or `null`, outside the shell — must leave this off.
	previewEnabled = config?.enabled ?? false;
	return config;
}

/**
 * Request one frame at `timeMs` — the scrub/seek path, for when the transport is
 * not playing and the event stream is therefore silent.
 */
export function requestNativeFrame(
	timeMs: number,
	width = 0,
	height = 0,
): Promise<NativeRenderedFrame | null> {
	return nativePreviewRouter.renderFrame(timeMs, width, height);
}
