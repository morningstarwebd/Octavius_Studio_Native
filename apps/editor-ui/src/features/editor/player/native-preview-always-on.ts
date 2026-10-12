/**
 * player/native-preview-always-on.ts — native preview is always on.
 *
 * Replaces `scene/native-preview-toggle.tsx` (deleted): there is no switch
 * anymore, so the shell's render loop is enabled once on mount and never
 * offered a way back off. Mirrors the shell's answer, never the request —
 * a rejected enable leaves the gate closed rather than painting optimistically.
 *
 * Retry (late shell): a probe no shell answered is not an answer. Keeps
 * asking with bounded backoff for as long as the editor is mounted.
 */

import { isNativeShell } from "../bridge/native-event-bridge";
import { pvLog } from "../bridge/preview-diag";
import {
	NATIVE_BUILD_REV,
	clearNativePreviewImage,
	setNativePreviewGate,
} from "./native-preview";
import { setNativePreviewEnabled } from "./native-preview-driver";
import { refreshNativePreviewNow } from "./native-preview-scrub";
import { getNativeTransport } from "./native-transport";

const RETRY_BASE_MS = 1_000;
const RETRY_MAX_MS = 15_000;

/** Start the always-on enable loop. Returns a cleanup to stop retries. */
export function startNativePreviewAlwaysOn(): () => void {
	if (!isNativeShell()) return () => {};
	let cancelled = false;
	let attempt = 0;
	let timer: ReturnType<typeof setTimeout> | undefined;

	const enable = (): void => {
		if (isNativeShell()) {
			pvLog(
				`preview always-on enable=true rev=${NATIVE_BUILD_REV} attempt=${attempt} (repeat until shell confirms)`,
			);
		}
		void setNativePreviewEnabled(true)
			.then((config) => {
				if (cancelled) return;
				if (config === null) {
					// No shell answered — retry, don't park on an unconfirmed state.
					timer = setTimeout(
						enable,
						Math.min(RETRY_BASE_MS * 2 ** attempt, RETRY_MAX_MS),
					);
					attempt += 1;
					return;
				}
				const enabled = config.enabled;
				setNativePreviewGate(enabled);
				if (!enabled) {
					clearNativePreviewImage();
					return;
				}
				if ((getNativeTransport()?.playing ?? false) === false) {
					// The render worker only streams while playing; on a fresh
					// launch (enabled, paused, nothing played) one on-demand
					// frame settles the surface instead of "Waiting…" forever.
					refreshNativePreviewNow();
				}
			})
			.catch(() => {
				if (cancelled) return;
				timer = setTimeout(
					enable,
					Math.min(RETRY_BASE_MS * 2 ** attempt, RETRY_MAX_MS),
				);
				attempt += 1;
			});
	};

	enable();
	return () => {
		cancelled = true;
		if (timer !== undefined) clearTimeout(timer);
	};
}
