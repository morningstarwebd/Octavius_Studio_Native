/**
 * player/native-preview.ts
 *
 * GATE 1.3 — the `octavius://preview-frame` program-monitor surface.
 *
 * A MIRROR, WITH ONE WRITER
 * -------------------------
 * This is the second half of the GATE 1 exit criterion ("transport + scene
 * wired") and it follows the same shape the transport surface landed under
 * (GATE 1.2): an **observer**, not a driver. It mirrors the native pixels the
 * shell produces and notifies in-process subscribers. It writes nothing outside
 * itself — not the playhead, not the store, not the project, not the cache.
 *
 * There are **two** sources of those pixels and this module is the only place
 * they meet:
 *   - the `octavius://preview-frame` stream, which runs while the transport is
 *     playing (push, no polling);
 *   - `octavius_render_frame`, requested on demand by
 *     `native-preview-scrub.ts` when the transport is *not* playing, because the
 *     stream is silent then and the monitor would otherwise sit on a stale frame.
 * Both call {@link publishNativePreviewImage}, so there is exactly one stored
 * value and one notification path — a second slot for "the scrub frame" would be
 * duplicate state, and a consumer choosing between them could show a stale scrub
 * frame over live playback.
 *
 * WHY THE PIXELS ARE STILL LOCAL TODAY
 * ------------------------------------
 * The web program monitor paints the React `Composition` tree into a canvas.
 * The native loop streams a PNG of the same frame rendered by the *Rust*
 * pipeline (`render_monitor`). This module only makes those pixels *available*;
 * deciding when to paint them instead of the local tree is the consumer's job
 * and lands separately. Keeping that decision out of here is what keeps the
 * blast radius to new files (I.6: do not redesign the frozen UI).
 *
 * THE PAYLOAD CONTRACT
 * --------------------
 * Field-for-field mirror of `PreviewFrame` in
 * `apps/desktop/src-tauri/src/lib.rs`, which serializes with **no** rename
 * attribute — so the wire keys are the Rust field names exactly, and the
 * nested `transport` object is byte-identical to the `playback-tick` payload.
 * Both shapes are pinned by Rust tests (`preview_frame_payload_matches_the_ui_contract`)
 * and by this module's contract test, so a rename on either side fails loudly
 * rather than silently blanking the monitor.
 *
 * NO POLLING, NO SERIALIZATION
 * ----------------------------
 * Delivery is push-only via `native-event-bridge`: the shell emits only while
 * `preview.enabled` AND the transport is playing, so there is no interval here
 * and no re-request loop. The payload is a PNG plus six scalars — the shell
 * never serializes the project per frame (I.2), and this module never asks it
 * to. (I.4's "low-copy path" is still outstanding: the transport is base64 over
 * IPC. That is a known, recorded gap, not something this module hides.)
 */

import {
	isNativeShell,
	listenNativeEvent,
	type UnlistenFn,
} from "../bridge/native-event-bridge";
import type { NativePlaybackTransport } from "./native-transport";

/**
 * The native event name. Kept as a named constant so the surface is declared
 * once; the string literal is also what the bridge-wiring gate allow-lists.
 */
export const NATIVE_PREVIEW_FRAME_EVENT = "octavius://preview-frame";

/**
 * The paintable part of a native frame.
 *
 * The mirror stores **this**, not the full stream payload, because there are two
 * sources of native pixels and only one of them carries transport metadata:
 *   - the `octavius://preview-frame` stream, which rides a playback tick and so
 *     includes `transport`;
 *   - `octavius_render_frame`, the on-demand scrub/seek path, whose
 *     `RenderedFrameView` is `{ width, height, png_base64 }` and **no transport**.
 * Narrowing to the common part is what lets both write into one mirror instead
 * of two half-truths the consumer would have to choose between. Nothing consumes
 * `transport` — it is metadata about *why* a frame exists, not about its pixels.
 */
export interface NativePreviewImage {
	/** Streamed/rendered frame width in pixels. */
	width: number;
	/** Streamed/rendered frame height in pixels. */
	height: number;
	/** PNG bytes, standard base64, with NO data-url prefix. */
	png_base64: string;
}

/**
 * Mirror of the shell's serialized `PreviewFrame` — the **wire** type for the
 * event stream, which is {@link NativePreviewImage} plus the transport the tick
 * carried.
 *
 * `width` / `height` are the size the shell chose (it derives it from the
 * sequence canvas aspect, so a portrait project is not letterboxed into 16:9).
 * `png_base64` is the **bare** base64 body — no `data:` prefix; use
 * {@link nativePreviewDataUrl} to get something an `<img>` can paint.
 */
export interface NativePreviewFrame extends NativePreviewImage {
	/** The native transport at the moment this frame was rendered. */
	transport: NativePlaybackTransport;
}

/** The four wire fields, used by the contract test to detect drift. */
export const NATIVE_PREVIEW_FRAME_FIELDS = [
	"transport",
	"width",
	"height",
	"png_base64",
] as const satisfies readonly (keyof NativePreviewFrame)[];

/** The three paintable fields — the mirror's contract, from either source. */
export const NATIVE_PREVIEW_IMAGE_FIELDS = [
	"width",
	"height",
	"png_base64",
] as const satisfies readonly (keyof NativePreviewImage)[];

export type NativePreviewListener = (image: NativePreviewImage) => void;

/** Latest native pixels, or `null` before any frame has arrived. */
let latest: NativePreviewImage | null = null;

/** In-process subscribers. A `Set` so subscribe/unsubscribe is O(1) and safe. */
const listeners = new Set<NativePreviewListener>();

/** The active unsubscribe handle, or `null` when not installed. */
let unlisten: UnlistenFn | null = null;

/**
 * Whether the surface is currently installed.
 *
 * Distinct from `unlisten !== null` because the Rust-side unsubscribe is
 * asynchronous: a frame can still arrive for a moment after teardown, and a
 * torn-down surface must not resurrect.
 */
let installed = false;

/**
 * Lifetime counter. Every install captures its own generation and the handler
 * ignores frames stamped with any other one.
 *
 * The Rust-side unlisten is asynchronous, so a callback from a previous
 * lifetime can still be registered when the next one starts — and `app.emit`
 * broadcasts to **every** listener of an event, so that stale callback would
 * deliver a second copy of each frame. Bumping this on teardown retires it.
 */
let generation = 0;

/**
 * Build the `data:` URL an `<img>` can paint.
 *
 * The prefix is added **here and only here**: the Rust side asserts the body
 * carries no prefix (`preview_frame_png_is_a_paintable_data_url_body`), because
 * a prefix on both sides would double up and paint nothing.
 */
export function nativePreviewDataUrl(image: NativePreviewImage): string {
	return `data:image/png;base64,${image.png_base64}`;
}

/**
 * The most recent native pixels, or `null` if none have arrived yet.
 *
 * `null` is a meaningful state — "no native pixels are available" — and callers
 * must not read it as "a black frame". It is the normal state on the web build,
 * and in the shell until the user enables preview.
 */
export function getNativePreviewImage(): NativePreviewImage | null {
	return latest;
}

/**
 * The single writer for the mirror. **Both** sources of native pixels go through
 * here — the `octavius://preview-frame` stream and the on-demand
 * `octavius_render_frame` scrub path — so there is exactly one place the latest
 * pixels are stored and exactly one notification path.
 *
 * Dropped when the surface is not installed, which is what stops a scrub request
 * that was in flight across a teardown from repainting a preview the user has
 * switched off. (The stream needs a *second* guard as well — see the generation
 * check in {@link installNativePreview} — because its stale callback can outlive
 * a teardown and land in a later lifetime where `installed` is true again.)
 */
export function publishNativePreviewImage(image: NativePreviewImage): void {
	if (!installed) return;
	latest = image;
	// Copy before iterating: a listener may unsubscribe itself.
	for (const listener of [...listeners]) listener(image);
}

/**
 * Observe native pixels. Fires immediately with the latest snapshot when one
 * already exists, so a subscriber that mounts mid-playback is not left blank
 * until the next frame arrives.
 */
export function subscribeNativePreview(listener: NativePreviewListener): () => void {
	listeners.add(listener);
	if (latest) listener(latest);
	return () => {
		listeners.delete(listener);
	};
}

/**
 * Subscribe to the shell's preview stream. Idempotent — calling it twice does
 * not create a second listener.
 *
 * Outside the native shell this is a no-op: nothing is subscribed and the
 * mirror stays `null`, so the web editor behaves exactly as before.
 */
export function installNativePreview(): UnlistenFn {
	if (installed) return uninstallNativePreview;
	installed = true;
	const myGeneration = ++generation;

	const stop = listenNativeEvent<NativePreviewFrame>(
		NATIVE_PREVIEW_FRAME_EVENT,
		(frame) => {
			// Ignore frames addressed to a retired lifetime. This covers both the
			// window between teardown and the Rust-side unlisten settling, and a
			// stale callback still registered after a re-install.
			if (generation !== myGeneration) return;
			// Narrow the wire payload to what is paintable; `transport` describes
			// why the frame exists, not what to draw.
			publishNativePreviewImage({
				width: frame.width,
				height: frame.height,
				png_base64: frame.png_base64,
			});
		},
	);

	unlisten = stop ?? (() => {});
	return uninstallNativePreview;
}

/**
 * Tear the surface down: release the Rust listener, retire its generation, drop
 * the cached pixels and drop every in-process subscriber.
 *
 * The handle returned by {@link installNativePreview} **is** this function, so a
 * caller that uses the handle and one that calls this by name get identical
 * behaviour. An "uninstall" handle that only released the Rust listener would
 * leave `installed` true and make the next `install` a silent no-op — which is
 * exactly the bug this shape removes.
 *
 * Safe to call twice, and safe to call when the surface was never installed.
 */
export function uninstallNativePreview(): void {
	if (!installed && unlisten === null) return;
	installed = false;
	generation += 1;
	unlisten?.();
	unlisten = null;
	latest = null;
	listeners.clear();
}

/** True while the surface is installed. Used by the on-demand refresh path. */
export function isNativePreviewInstalled(): boolean {
	return installed;
}

/**
 * True when a native shell is present. Distinct from
 * `getNativePreviewImage() !== null`: the shell can be present with no pixels
 * available (preview disabled, or paused with no scrub yet), which is the normal
 * idle state.
 */
export function isNativePreviewAvailable(): boolean {
	return isNativeShell();
}
