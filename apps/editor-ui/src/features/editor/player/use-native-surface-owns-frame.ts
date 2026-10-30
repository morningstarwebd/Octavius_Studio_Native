/**
 * Whether the native (Tauri) surface is the one painting the monitor frame.
 *
 * In the desktop shell the Rust renderer produces the whole composited frame —
 * including the screen-recording camera, cursor, webcam and captions (owned on
 * the Rust side) — and `NativePreviewOverlay` paints that raster over the
 * monitor. The web composition must NOT also apply those overlays there, or the
 * effect is applied twice in any region the raster does not fully cover.
 *
 * This mirrors exactly the paint decision in `player/native-preview-overlay.tsx`
 * (gate open AND (shared surface active OR a delivered frame)). Outside the
 * shell the gate stays closed, so this is `false` and the web layer paints — the
 * browser DOM is byte-identical to a version without this hook.
 */

import { useSyncExternalStore } from "react";
import {
	getVisibleNativePreviewImage,
	getVisibleSharedPreviewActive,
	isNativePreviewGateOpen,
	subscribeNativePreviewChange,
} from "./native-preview";

function snapshotNativeOwnsFrame(): boolean {
	const gateOpen = isNativePreviewGateOpen();
	if (!gateOpen) return false;
	if (getVisibleSharedPreviewActive()) return true;
	return getVisibleNativePreviewImage() !== null;
}

/** `true` while the native raster owns the monitor's pixels. */
export function useNativeSurfaceOwnsFrame(): boolean {
	return useSyncExternalStore(
		subscribeNativePreviewChange,
		snapshotNativeOwnsFrame,
		snapshotNativeOwnsFrame,
	);
}
