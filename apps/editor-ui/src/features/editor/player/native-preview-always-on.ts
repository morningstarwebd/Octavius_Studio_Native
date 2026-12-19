/**
 * player/native-preview-always-on.ts — native preview is always on.
 *
 * Replaces `scene/native-preview-toggle.tsx` (deleted): there is no switch
 * anymore, so the shell's render loop is enabled once on mount and never
 * offered a way back off. Mirrors the shell's answer, never the request —
 * a rejected enable leaves the gate closed rather than painting optimistically.
 *
 * Retry (late shell, rejected/raced enable): a probe no shell answered is not
 * an answer, and an `enabled=false` answer is never a user decision here (there
 * is no off switch). Both are retried with bounded backoff for as long as the
 * editor is mounted, because a single stale write that disables the shell parks
 * the render worker while audio keeps playing — a frozen picture that looks
 * exactly like a decoder stall.
 */

import { isNativeShell } from "../bridge/native-event-bridge";
import { pvLog } from "../bridge/preview-diag";
import {
	NATIVE_BUILD_REV,
	clearNativePreviewImage,
	setNativePreviewGate,
} from "./native-preview";
import { getRenderingProfile } from "../settings/app-preferences";
import {
	setNativePreviewEnabled,
	setNativePreviewRenderingProfile,
} from "./native-preview-driver";
import { refreshNativePreviewNow } from "./native-preview-scrub";
import { getNativeTransport } from "./native-transport";

const RETRY_BASE_MS = 1_000;
const RETRY_MAX_MS = 15_000;

/** Start the always-on enable loop. Returns a cleanup to stop retries. */
export function startNativePreviewAlwaysOn(): () => void {
	if (!isNativeShell()) return () => {};
	// Apply the persisted application profile before the first enable so the
	// shell never starts the render worker on the default profile and then
	// swaps pipelines/cache on the second write.
	setNativePreviewRenderingProfile(getRenderingProfile());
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
					// The shell answered OFF. With no toggle in the product this
					// is never a user decision: it is a stale/racing write (or a
					// rejection) that would park the render worker while the
					// transport keeps playing — the frozen-picture, moving-audio
					// signature. Do NOT give up; re-assert the always-on intent
					// with backoff so the pipeline heals itself.
					clearNativePreviewImage();
					pvLog(
						`preview always-on NOT confirmed (shell enabled=false) attempt=${attempt} — retrying`,
					);
					timer = setTimeout(
						enable,
						Math.min(RETRY_BASE_MS * 2 ** attempt, RETRY_MAX_MS),
					);
					attempt += 1;
					return;
				}
				attempt = 0;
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
