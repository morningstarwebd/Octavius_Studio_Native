"use client";

/**
 * player/native-preview-overlay.tsx
 *
 * GATE 1.3 — the CONSUMER for the `octavius://preview-frame` surface.
 *
 * THE MISSING HALF
 * ----------------
 * `native-preview.ts` makes the native render loop's pixels *available*; this
 * file is the only thing that *paints* them. Until it existed the shell streamed
 * frames that nothing read, so the program monitor always drew the local React
 * composition even in the shell.
 *
 * WHY AN OVERLAY AND NOT A REPLACEMENT
 * ------------------------------------
 * `player.tsx` already solves exactly this problem one level down: the live
 * Remotion tree is ALWAYS mounted (so audio, overlays and transition logic stay
 * alive) and the cached `<video>` raster is painted ON TOP when it is valid.
 * The native frame is the same shape of thing — a raster of the same frame from
 * a more authoritative pipeline — so it takes the same treatment, one layer
 * higher: the native PNG is the topmost raster, and when it is absent the two
 * existing paths below are untouched.
 *
 * That is what makes the change I.6-safe. This component renders **`null`**
 * whenever there are no native pixels, and outside the Tauri shell there never
 * are: `installNativePreview` subscribes to nothing, the mirror stays `null`,
 * and the store never notifies. So the browser DOM is byte-identical to before
 * — not asserted in prose, but proven by a test that renders this component
 * with no `window` at all and asserts empty output.
 *
 * WHY THE PREFIX IS NOT HERE
 * --------------------------
 * `nativePreviewDataUrl` owns the `data:image/png;base64,` prefix, and the Rust
 * side asserts its body carries none. Adding it here too would double it and
 * paint nothing.
 *
 * SHARED SURFACE (the live path)
 * ------------------------------
 * When the WebView2 shared bridge is active, this renders ONE persistent
 * `<canvas>` and registers it with the bridge. Frames upload into its WebGL2
 * texture imperatively — no React state per frame, no `<img>` swaps. The PNG
 * `<img>` below remains the compatibility fallback for non-Windows shells,
 * bridge failures, and pre-bridge frames.
 *
 * KNOWN COST (recorded, not hidden)
 * ---------------------------------
 * The shell streams at a 640px longest edge (`PREVIEW_LONGEST_EDGE`), so this
 * raster is upscaled to the monitor's CSS size and is deliberately softer than
 * the live tree. That is the streaming budget, not a bug here; raising it is a
 * quality decision now that base64-over-IPC is no longer the live transport.
 */

import React, { useCallback, useEffect, useRef, useSyncExternalStore } from "react";
import {
	deactivateSharedPreview,
	getVisibleNativePreviewImage,
	getVisibleSharedPreviewActive,
	isNativePreviewGateOpen,
	nativePreviewDataUrl,
	noteSharedPreviewFallback,
	registerSharedPreviewCanvas,
	reportNativePreviewDecodeError,
	reportNativePreviewDecoded,
	subscribeNativePreviewChange,
	unregisterSharedPreviewCanvas,
} from "./native-preview";

/**
 * Marks the raster layer in the DOM. Follows the codebase's descriptive
 * `data-*` convention (cf. `data-mask-overlay`) rather than `data-testid`.
 */
export const NATIVE_PREVIEW_OVERLAY_ATTR =
	"data-native-preview-overlay" as const;

/**
 * Marks the persistent shared canvas in the DOM. Descriptive `data-*`
 * convention, matching the raster layer above.
 */
export const NATIVE_SHARED_PREVIEW_CANVAS_ATTR =
	"data-native-shared-preview" as const;

const NativePreviewOverlay: React.FC = () => {
	// `useSyncExternalStore` is the right primitive here: `native-preview.ts`
	// is an external store, and this avoids a torn read if a frame lands
	// mid-render. The snapshot is the GATE-filtered read: Native OFF is
	// `null` even when a stale frame is still stored, so a disabled preview
	// can never cover the web renderer. The third argument is the SSR
	// snapshot, which is also `null`, so server rendering and the browser
	// agree.
	const frame = useSyncExternalStore(
		subscribeNativePreviewChange,
		getVisibleNativePreviewImage,
		getVisibleNativePreviewImage,
	);
	// Shared-surface ownership flips at most once per bridge activation —
	// never per frame — so this subscription cannot re-render video.
	const shared = useSyncExternalStore(
		subscribeNativePreviewChange,
		getVisibleSharedPreviewActive,
		getVisibleSharedPreviewActive,
	);
	const gateOpen = useSyncExternalStore(
		subscribeNativePreviewChange,
		isNativePreviewGateOpen,
		isNativePreviewGateOpen,
	);

	// A fallback frame while the shared surface owns the monitor means the
	// bridge failed: clear the canvas so the fallback paints, not a stale
	// shared frame. Fallback frames are rare by design.
	useEffect(() => {
		if (frame) noteSharedPreviewFallback();
	}, [frame]);
	// Gate close must release the canvas even with no fallback arriving.
	useEffect(() => {
		if (!gateOpen) deactivateSharedPreview();
	}, [gateOpen]);

	// The shared canvas registry holds MORE THAN ONE canvas (a compare view
	// mounts an original surface and a graded surface), so this component
	// must deregister ITS OWN canvas on unmount. React's ref callback only
	// reports `null` on unmount, which does not say which canvas went away —
	// hence the element captured here.
	const canvasElRef = useRef<HTMLCanvasElement | null>(null);
	const registerCanvas = useCallback((el: HTMLCanvasElement | null) => {
		const previous = canvasElRef.current;
		if (previous && previous !== el) {
			unregisterSharedPreviewCanvas(previous);
		}
		canvasElRef.current = el;
		registerSharedPreviewCanvas(el);
	}, []);

	// No VISIBLE native pixels → paint nothing and let the layers below show.
	// This is the normal state in the browser, in the shell until the user
	// enables preview, and — since P1 — at all times while preview is OFF,
	// even if a stale frame is still cached in the mirror.
	if (!gateOpen) return null;

	// Live path: one persistent canvas, updated imperatively by the bridge.
	if (shared) {
		return (
			<canvas
				{...{ [NATIVE_SHARED_PREVIEW_CANVAS_ATTR]: "" }}
				ref={registerCanvas}
				style={{
					position: "absolute",
					inset: 0,
					width: "100%",
					height: "100%",
					objectFit: "contain",
					pointerEvents: "none",
				}}
			/>
		);
	}

	if (!frame) return null;

	return (
		<img
			{...{ [NATIVE_PREVIEW_OVERLAY_ATTR]: "" }}
			alt=""
			draggable={false}
			onLoad={() => reportNativePreviewDecoded(frame)}
			onError={() => reportNativePreviewDecodeError()}
			// Async decode: the browser may decode the PNG off the critical
			// paint path instead of blocking compositing on it. Combined with
			// the mirror's newest-wins coalescing (at most one src swap per
			// frame) and the memoized data URL (no string rebuild per render),
			// each painted frame costs a single decode, never a backlog.
			decoding="async"
			src={nativePreviewDataUrl(frame)}
			style={{
				position: "absolute",
				inset: 0,
				width: "100%",
				height: "100%",
				// The streamed size is derived from the sequence canvas aspect, so
				// it matches this container; `contain` guarantees a 1px rounding
				// difference letterboxes rather than crops.
				objectFit: "contain",
				// Purely visual: never intercept scrubbing or selection.
				pointerEvents: "none",
			}}
		/>
	);
};

export default NativePreviewOverlay;
