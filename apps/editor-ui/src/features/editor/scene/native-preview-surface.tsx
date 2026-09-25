"use client";

/**
 * scene/native-preview-surface.tsx — Phase 3.
 *
 * The desktop Program Monitor's ONLY pixel surface. There is no Remotion
 * player underneath, no cached video element, no browser playback clock:
 * Rust owns playback, rendering and the playhead, and this component paints
 * the delivered frames through `NativePreviewOverlay` (persistent WebGL2
 * canvas on the shared path, PNG fallback otherwise).
 *
 * The non-`live` states are honest empty states, never a second renderer:
 * - `waiting`: the gate is open but no frame has delivered yet;
 * - `off`: the user closed the native gate;
 * - `no-shell`: the Next app runs outside Tauri (browser dev), where the
 *   native pipeline cannot run — the banner says so instead of pretending.
 *
 * Preview UI chrome (zoom, grid, guides, drawing overlay, interactions,
 * transport strip) lives around this surface in `scene.tsx`, unchanged.
 */

import React, { useEffect, useRef, useState, useSyncExternalStore } from "react";
import {
	type PreviewSurfaceState,
	getPreviewSurfaceState,
	nativePreviewStreamState,
	subscribeNativePreviewChange,
	getNativePreviewDeliveryStats,
	getNativePreviewImage,
	getSharedPreviewActive,
	getSharedPreviewEvidence,
	getSharedPreviewStats,
	subscribeNativePreview,
} from "../player/native-preview";
import {
	classifyPreviewRaster,
	recordExecution,
} from "../player/native-execution-proof";
import { diagnostics } from "../render/diagnostics";
import NativePreviewOverlay from "../player/native-preview-overlay";
import { nativeReadbackClient } from "../bridge/native-readback-client";

/**
 * Marks the program monitor surface in the DOM. Descriptive `data-*`
 * convention, matching the raster layer (`data-native-preview-overlay`).
 */
export const NATIVE_PREVIEW_SURFACE_ATTR =
	"data-native-preview-surface" as const;

function bannerFor(state: Exclude<PreviewSurfaceState, "live">): string {
	switch (state) {
		case "no-shell":
			return "Preview is available in the desktop app";
		case "off":
			return "Native preview is off";
		case "waiting":
			return nativePreviewStreamState() === "failed"
				? "Native preview stream failed — see the execution readout"
				: "Waiting for native preview…";
	}
}

/**
 * Ask the shell why there are no pixels, and say the actual reason.
 *
 * "Waiting for native preview…" is what the user saw while the timeline was
 * silently unplayable, and it is indistinguishable from a hang. The two causes
 * that matter are both knowable without guessing:
 *
 *  - the native store has no timeline, so `transport_play` refuses outright —
 *    the render worker never starts, so no frame is ever delivered;
 *  - clips exist but their `src` is a `blob:` the native resolver cannot open,
 *    so they are silently skipped (black video; and for the muted-video /
 *    extracted-audio split, no sound at all).
 *
 * A `blob:` src is the *stale-migration* case rather than a permanent fault —
 * the boot migration is supposed to have rewritten it — so it is reported as
 * something to re-import rather than as a renderer failure.
 */
function useBlockingReason(state: PreviewSurfaceState): string | null {
	const [reason, setReason] = useState<string | null>(null);
	useEffect(() => {
		if (state !== "waiting") {
			setReason(null);
			return;
		}
		let cancelled = false;
		// One probe, slightly delayed so a frame that is merely in flight is
		// not misreported as a fault.
		const timer = window.setTimeout(() => {
			void nativeReadbackClient
				.readPreviewDiagnostics()
				.then((d) => {
					if (cancelled || !d) return;
					if (d.blobSrcClips.length > 0) {
						setReason(
							`${d.blobSrcClips.length} clip(s) still point at browser blob media, which the native renderer cannot open — re-import the media.`,
						);
						return;
					}
					if (d.nativeClipCount === 0 || d.nativeDurationMs <= 0) {
						setReason(
							"The native project has no timeline yet, so playback cannot start.",
						);
						return;
					}
					if (!d.previewEnabled) {
						setReason("Native preview is disabled in the shell.");
					}
				})
				.catch(() => {
					/* diagnostics are best-effort; the generic banner remains */
				});
		}, 600);
		return () => {
			cancelled = true;
			window.clearTimeout(timer);
		};
	}, [state]);
	return reason;
}

/**
 * Reports which implementation owns the monitor's pixels.
 *
 * Moved here from the Remotion player in Phase 4: the surface is now the
 * composition site that decides what the monitor shows, so the record belongs
 * with it rather than with a player that no longer mounts.
 *
 * `NativePreviewOverlay` is a pure painter whose only runtime edge is the
 * preview mirror, so nothing below can change which pixels render — this is
 * observational only. The classifier names the degraded case (a delivered
 * frame that skips an unresolvable media clip) so a black monitor is
 * attributable rather than mysterious.
 */
function usePreviewExecutionProof(): void {
	const lastSummaryMsRef = useRef(0);
	useEffect(() => {
		const report = () => {
			// While the shared surface owns the monitor the fallback mirror is
			// empty by design, so the evidence comes from the shared descriptor.
			const { path, reason } = classifyPreviewRaster(
				getSharedPreviewActive()
					? getSharedPreviewEvidence()
					: getNativePreviewImage(),
			);
			recordExecution("player.preview-raster", path, reason);
			// 1-sec delivery summary: arrival rate vs paint rate vs coalesced
			// frames. Runs on the coalesced report path, adding no per-frame work.
			const nowMs = performance.now();
			if (nowMs - lastSummaryMsRef.current >= 1000) {
				lastSummaryMsRef.current = nowMs;
				const stats = getNativePreviewDeliveryStats();
				const shared = getSharedPreviewStats();
				diagnostics.emit("native-preview-delivery", {
					arrived: stats.arrived,
					delivered: stats.delivered,
					decoded: stats.decoded,
					decodeErrors: stats.decodeErrors,
					coalesced: stats.coalesced,
					sharedReceived: shared.received,
					sharedPresented: shared.presented,
					sharedCoalesced: shared.coalesced,
					sharedErrors: shared.errors,
				});
			}
		};
		report();
		return subscribeNativePreview(report);
	}, []);
}

const NativePreviewSurface: React.FC = () => {
	const state = useSyncExternalStore(
		subscribeNativePreviewChange,
		getPreviewSurfaceState,
		getPreviewSurfaceState,
	);
	usePreviewExecutionProof();
	const blockingReason = useBlockingReason(state);

	return (
		<div
			{...{ [NATIVE_PREVIEW_SURFACE_ATTR]: "" }}
			style={{
				position: "absolute",
				inset: 0,
				width: "100%",
				height: "100%",
				background: "#000000",
			}}
		>
			<NativePreviewOverlay />
			{state !== "live" && (
				<div
					style={{
						position: "absolute",
						inset: 0,
						display: "flex",
						alignItems: "flex-end",
						justifyContent: "center",
						paddingBottom: 12,
						pointerEvents: "none",
					}}
				>
					<span
						data-native-preview-reason={blockingReason ?? undefined}
						style={{
							fontSize: 12,
							fontFamily: "sans-serif",
							color: "rgba(255,255,255,0.65)",
							background: "rgba(0,0,0,0.55)",
							padding: "4px 10px",
							borderRadius: 6,
						}}
					>
						{blockingReason ?? bannerFor(state)}
					</span>
				</div>
			)}
		</div>
	);
};

export default NativePreviewSurface;
