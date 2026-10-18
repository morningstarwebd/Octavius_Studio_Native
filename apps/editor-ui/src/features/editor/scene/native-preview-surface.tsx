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
 * - `off`: unreachable while always-on holds (kept as a diagnostic only,
 *   never with an affordance — there is no switch anymore);
 * - `no-shell`: the Next app runs outside Tauri (browser dev), where the
 *   native pipeline cannot run — the banner says so instead of pretending.
 *
 * Preview UI chrome (zoom, grid, guides, drawing overlay, interactions,
 * transport strip) lives around this surface in `scene.tsx`, unchanged.
 */

import React, {
	useEffect,
	useRef,
	useState,
	useSyncExternalStore,
} from "react";
import { nativeReadbackClient } from "../bridge/native-readback-client";
import {
	classifyPreviewRaster,
	recordExecution,
} from "../player/native-execution-proof";
import {
	type PreviewSurfaceState,
	getNativePreviewDeliveryStats,
	getNativePreviewImage,
	getPreviewSurfaceState,
	getSharedPreviewActive,
	getSharedPreviewEvidence,
	getSharedPreviewRate,
	getSharedPreviewStats,
	nativePreviewStreamState,
	subscribeNativePreview,
	subscribeNativePreviewChange,
	subscribeSharedPreviewChange,
} from "../player/native-preview";
import { resizeNativePreview } from "../player/native-preview-driver";
import NativePreviewOverlay from "../player/native-preview-overlay";
import { diagnostics } from "../render/diagnostics";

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
		// Two probes. The STRUCTURAL causes are knowable now and are the ones
		// that make "Waiting for native preview…" indistinguishable from a hang
		// (no timeline at all; every clip still on an unresolvable `blob:`), so
		// they are asked at once instead of after a delay. The remaining cause
		// (`previewEnabled` false) needs a beat: a frame merely in flight is
		// not a fault, and misreporting it would cry wolf on every enable.
		const probe = (structuralOnly: boolean) => {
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
					if (!structuralOnly && !d.previewEnabled) {
						setReason("Native preview is disabled in the shell.");
					}
				})
				.catch(() => {
					/* diagnostics are best-effort; the generic banner remains */
				});
		};
		probe(true);
		const timer = window.setTimeout(() => probe(false), 600);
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
				// The cumulative `received`/`presented` counts above are
				// lifetime totals (and `presented` restates upload success), so
				// the RATE is what actually answers "is playback smooth". It is
				// also published into the perf probe for one-shot capture.
				const rate = getSharedPreviewRate();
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
					// Whether the `sharedbufferreceived` listener was ever
					// attached. `sharedReceived: 0` means "producer failed OR the
					// page was never listening"; this field separates the two in
					// a single reading, which is the whole producer-vs-
					// presentation question.
					sharedBridge: shared.bridge,
					sharedArrivalsPerSec: rate.arrivalsPerSec,
					sharedUploadsPerSec: rate.uploadsPerSec,
					sharedCoalescedPerSec: rate.coalescedPerSec,
					presentGapP50: rate.presentGapP50,
					presentGapP95: rate.presentGapP95,
					presentGapMaxMs: rate.presentGapMaxMs,
				});
				// Native-side execution chain, pulled alongside. The page-side
				// numbers above stop at the WebView2 boundary, so a single
				// `sharedReceived: 0` cannot say which of seven boundaries
				// broke. This snapshot separates all of them.
				void nativeReadbackClient
					.readPreviewDiag()
					.then((diag) => {
						if (!diag) return;
						const c = diag.counters ?? {};
						diagnostics.emit("native-preview-stage", {
							stage: String(c["diag.active_stage"] ?? "unknown"),
							stageMs: Number(c["diag.active_stage_ms"] ?? 0),
							frame: Number(c["diag.active_stage_frame"] ?? 0),
							sequence: Number(c["diag.active_stage_seq"] ?? 0),
							generation: Number(c["diag.active_stage_gen"] ?? 0),
							revision: Number(c["diag.active_stage_rev"] ?? 0),
							timeUs: Number(c["diag.active_stage_time_us"] ?? 0),
						});
						const lastSinkError = [...(diag.events ?? [])]
							.reverse()
							.find((event) => event.stage === "sink" && event.message);
						diagnostics.emit("native-preview-sink", {
							sharedOk: Number(c["diag.sink_shared_ok"] ?? 0),
							sharedErrors: Number(c["diag.sink_shared_err"] ?? 0),
							pngOk: Number(c["diag.sink_png_ok"] ?? 0),
							pngErrors: Number(c["diag.sink_png_err"] ?? 0),
							stickySkips: Number(c["diag.sink_sticky_skip"] ?? 0),
							lastFailure: lastSinkError?.message ?? "",
							lastFailureFrame: lastSinkError?.frame ?? 0,
						});
						diagnostics.emit("native-preview-perf", {
							// Worker lifecycle: parked vs panicked vs never spawned.
							workerState: c["diag.worker_state"] ?? "unknown",
							workerMsSinceProgress: Number(
								c["diag.worker_ms_since_progress"] ?? 0,
							),
							workerLoops: Number(c["diag.worker_loops"] ?? 0),
							workerWaits: Number(c["diag.worker_waits"] ?? 0),
							workerLastWaitUs: Number(
								c["diag.worker_last_wait_us"] ?? 0,
							),
							lastError: c["diag.last_error"] ?? "",
							// Clock / scheduler / wake protocol.
							clockTicks: Number(c["diag.clock_ticks"] ?? 0),
							schedPublished: Number(c["diag.sched_published"] ?? 0),
							workerDesiredSeen: Number(
								c["diag.worker_desired_seen"] ?? 0,
							),
							workerDesiredEmpty: Number(
								c["diag.worker_desired_empty"] ?? 0,
							),
							wakeNotify: Number(c["diag.wake_notify"] ?? 0),
							// Render / decode outcomes, kept distinct.
							renderRequest: Number(c["diag.render_requests"] ?? 0),
							renderCompleted: Number(c["diag.render_completed"] ?? 0),
							renderFastHold: Number(c["diag.render_fast_hold"] ?? 0),
							renderUnderrun: Number(
								c["diag.render_live_underrun"] ?? 0,
							),
							renderHardFetch: Number(
								c["diag.render_hard_fetch_failure"] ?? 0,
							),
							renderCancelled: Number(c["diag.render_cancelled"] ?? 0),
							renderError: Number(c["diag.render_errors"] ?? 0),
							renderSuperseded: Number(
								c["diag.render_superseded"] ?? 0,
							),
							decodeError: Number(c["diag.decode_error"] ?? 0),
							decodeCancelled: Number(c["diag.decode_cancelled"] ?? 0),
							lockPoisonRecovered: Number(
								c["diag.lock_poison_recovered"] ?? 0,
							),
							// Ring / delivery / sink.
							ringPublished: Number(c["diag.ring_published"] ?? 0),
							ringStaleGeneration: Number(
								c["diag.ring_reject_stale_generation"] ?? 0,
							),
							ringDepth: Number(c["diag.ring_depth"] ?? 0),
							deliveryTakes: Number(c["diag.delivery_takes"] ?? 0),
							sinkSharedOk: Number(c["diag.sink_shared_ok"] ?? 0),
							sinkSharedErr: Number(c["diag.sink_shared_err"] ?? 0),
							sinkPngOk: Number(c["diag.sink_png_ok"] ?? 0),
							// Latest correlated identity.
							lastPublishedFrame: Number(
								c["diag.last_published_frame"] ?? 0,
							),
							lastConsumedFrame: Number(
								c["diag.last_consumed_frame"] ?? 0,
							),
							// Bounded causal history, newest last.
							recentEvents: (diag.events ?? []).slice(-12),
						});
					})
					.catch(() => {
						/* diagnostics must never break the surface */
					});
			}
		};
		report();
		return subscribeNativePreview(report);
	}, []);
}

/**
 * Geometry the stage presents the surface at. The container is `canvasSize`
 * CSS px scaled by `zoom`, so the device-pixel target the shell should render
 * is `canvas × zoom × dpr` — capped where Rust caps, in the same units, with
 * the aspect ratio preserved before sending (Rust clamps each axis
 * independently at the boundary, which would distort the aspect).
 */
export interface NativePreviewSurfaceProps {
	/** Project canvas width in CSS px (layout size, before zoom). */
	canvasWidth: number;
	/** Project canvas height in CSS px (layout size, before zoom). */
	canvasHeight: number;
	/** Stage zoom the container is scaled by. */
	zoom: number;
}

/** Mirrors Rust `PreviewConfig::MAX_DIMENSION` — keep the two in step. */
const MAX_DEVICE_EDGE = 3840;
/** Mirrors Rust `PreviewConfig::MIN_DIMENSION`. */
const MIN_DEVICE_EDGE = 16;
/** Trailing debounce: zoom is dragged continuously; the shell only needs the settled geometry. */
const RESIZE_DEBOUNCE_MS = 150;

/** Join marker that cannot appear in a path; the snapshot is one string. */
const SKIPS_SEP = "\u0001";
const emptySkips = () => "";

function subscribeSkippedSources(notify: () => void): () => void {
	const offMirror = subscribeNativePreviewChange(notify);
	const offShared = subscribeSharedPreviewChange(notify);
	return () => {
		offMirror();
		offShared();
	};
}

/**
 * The active pipeline's skip list as one string. String snapshots compare by
 * value, so a per-frame notify with an unchanged list re-renders nothing —
 * the badge moves exactly when the list does, from either path.
 */
function skippedSourcesSnapshot(): string {
	const sources = getSharedPreviewActive()
		? getSharedPreviewEvidence()?.skipped_sources
		: getNativePreviewImage()?.skipped_sources;
	return sources?.join(SKIPS_SEP) ?? emptySkips();
}

const NativePreviewSurface: React.FC<NativePreviewSurfaceProps> = ({
	canvasWidth,
	canvasHeight,
	zoom,
}) => {
	const state = useSyncExternalStore(
		subscribeNativePreviewChange,
		getPreviewSurfaceState,
		getPreviewSurfaceState,
	);
	usePreviewExecutionProof();
	const blockingReason = useBlockingReason(state);

	// Issue 1 + 8: tell the shell the pixels the monitor will actually paint.
	// Without this the config stays on the preview-budget derivation and the
	// shell upscales — a soft, aspect-distorted picture no zoom level fixes.
	useEffect(() => {
		const dpr = Math.min(window.devicePixelRatio || 1, 2);
		let w = canvasWidth * zoom * dpr;
		let h = canvasHeight * zoom * dpr;
		const long = Math.max(w, h);
		if (long > MAX_DEVICE_EDGE) {
			const k = MAX_DEVICE_EDGE / long;
			w *= k;
			h *= k;
		}
		const short = Math.min(w, h);
		if (
			short > 0 &&
			short < MIN_DEVICE_EDGE &&
			long * (MIN_DEVICE_EDGE / short) <= MAX_DEVICE_EDGE
		) {
			const k = MIN_DEVICE_EDGE / short;
			w *= k;
			h *= k;
		}
		const width = Math.max(1, Math.round(w));
		const height = Math.max(1, Math.round(h));
		const timer = window.setTimeout(
			() => resizeNativePreview(width, height),
			RESIZE_DEBOUNCE_MS,
		);
		return () => window.clearTimeout(timer);
	}, [canvasWidth, canvasHeight, zoom]);

	const skippedKey = useSyncExternalStore(
		subscribeSkippedSources,
		skippedSourcesSnapshot,
		emptySkips,
	);
	const skippedSources = skippedKey === "" ? [] : skippedKey.split(SKIPS_SEP);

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
			{skippedSources.length > 0 && (
				<div
					data-native-preview-skipped={String(skippedSources.length)}
					title={skippedSources.join(", ")}
					style={{
						position: "absolute",
						top: 8,
						right: 8,
						maxWidth: "65%",
						fontSize: 11,
						fontFamily: "sans-serif",
						color: "rgba(255,220,160,0.95)",
						background: "rgba(30,20,0,0.75)",
						padding: "3px 8px",
						borderRadius: 5,
						pointerEvents: "none",
						whiteSpace: "nowrap",
						overflow: "hidden",
						textOverflow: "ellipsis",
					}}
				>
					{skippedSources.length} clip
					{skippedSources.length === 1 ? "" : "s"} not shown
				</div>
			)}
			{state !== "live" && (
				<div
					style={{
						position: "absolute",
						inset: 0,
						display: "flex",
						alignItems: "flex-end",
						justifyContent: "center",
						gap: 8,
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
