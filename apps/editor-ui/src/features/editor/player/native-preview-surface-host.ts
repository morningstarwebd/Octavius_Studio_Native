/**
 * player/native-preview-surface-host.ts
 *
 * Client half of the preview-only native surface experiment.
 *
 * ACTIVATION AUTHORITY IS RUST. The only switch is the environment variable
 * `OCTAVIUS_NATIVE_PREVIEW_SURFACE` read by the shell. React queries
 * `octavius_preview_surface_status` and follows the
 * `octavius://preview-surface-state` event; there is deliberately no
 * second client-side flag (review P0-3 — two switches can disagree).
 *
 * The hook also reports the monitor rectangle to native, mirroring the
 * browser-agent's `embedded-surface.ts` geometry protocol.
 */

import { useEffect, useRef, useSyncExternalStore } from "react";
import { listenNativeEvent } from "../bridge/native-event-bridge";
import { invokeNative } from "../bridge/native-invoke";

/** Mirrors Rust `PreviewSurfaceStatus` (serde camelCase). */
export interface NativeSurfaceStatus {
	optedIn: boolean;
	active: boolean;
	detail: string | null;
}

const OFF: NativeSurfaceStatus = { optedIn: false, active: false, detail: null };
const STATE_EVENT = "octavius://preview-surface-state";

let current: NativeSurfaceStatus = OFF;
let started = false;
const listeners = new Set<() => void>();

function publish(next: NativeSurfaceStatus): void {
	if (
		next.optedIn === current.optedIn &&
		next.active === current.active &&
		next.detail === current.detail
	) {
		return;
	}
	current = next;
	for (const listener of listeners) listener();
}

function bootstrap(): void {
	if (started || typeof window === "undefined") return;
	started = true;
	listenNativeEvent<NativeSurfaceStatus>(STATE_EVENT, (payload) => {
		if (payload && typeof payload.optedIn === "boolean") publish(payload);
	});
	const pending = invokeNative<NativeSurfaceStatus>("octavius_preview_surface_status");
	if (pending) {
		void pending.then(
			(status) => {
				if (status) publish(status);
			},
			() => {
				/* status is best-effort; the WebView path remains authoritative */
			},
		);
	}
}

function subscribe(listener: () => void): () => void {
	listeners.add(listener);
	bootstrap();
	return () => {
		listeners.delete(listener);
	};
}

const snapshot = (): NativeSurfaceStatus => current;

/** Read the one authoritative Rust-owned activation record. */
export function useNativeSurfaceStatus(): NativeSurfaceStatus {
	return useSyncExternalStore(subscribe, snapshot, snapshot);
}

/** True when a native swapchain is actually presenting the monitor. */
export function useNativeSurfaceActive(): boolean {
	return useSyncExternalStore(subscribe, snapshot, snapshot).active;
}

/** Test-only snapshot getter. */
export function nativeSurfaceStatusSnapshot(): NativeSurfaceStatus {
	return current;
}

/**
 * Attach the child window when opted in, then report its rectangle on every
 * layout/DPI change. Detaches on unmount so a reload never leaves an orphan
 * HWND above the editor.
 */
export function useNativeSurfaceGeometry(
	hostRef: React.RefObject<HTMLElement | null>,
	enabled: boolean,
): void {
	const lastRef = useRef<string>("");

	useEffect(() => {
		if (!enabled || typeof window === "undefined") return;
		let disposed = false;

		const proofDone = { value: false };

		const report = (force: boolean) => {
			const element = hostRef.current;
			if (!element) return;
			const rect = element.getBoundingClientRect();
			const dpr = Math.min(window.devicePixelRatio || 1, 2);
			const values = [
				Math.round(rect.x * 100) / 100,
				Math.round(rect.y * 100) / 100,
				Math.round(rect.width * 100) / 100,
				Math.round(rect.height * 100) / 100,
				Math.round(dpr * 100) / 100,
			];
			const key = values.join(":");
			if (!force && key === lastRef.current) return;
			lastRef.current = key;
			const bounds = invokeNative<unknown>("octavius_preview_surface_set_bounds", {
				x: values[0],
				y: values[1],
				width: values[2],
				height: values[3],
			});
			if (bounds && !proofDone.value) {
				proofDone.value = true;
				void bounds.then(() => {
					if (disposed) return;
					// Geometry proof is deliberately separate from placement: it
					// asks Windows where the child actually went.
					void invokeNative<unknown>("octavius_preview_surface_geometry_proof", {
						x: values[0],
						y: values[1],
						width: values[2],
						height: values[3],
					})?.catch(() => {});
				});
			}
		};

		const attached = invokeNative<unknown>("octavius_preview_surface_attach");
		if (attached) {
			void attached
				.then(() => {
					if (disposed) return;
					const visible = invokeNative<unknown>(
						"octavius_preview_surface_set_visible",
						{ visible: true },
					);
					if (visible) void visible.then(() => report(true));
				})
				.catch(() => {
					/* fail-closed: Rust stays on the WebView path */
				});
		}

		const observer = new ResizeObserver(() => report(false));
		if (hostRef.current) observer.observe(hostRef.current);
		const onWindowChange = () => report(false);
		window.addEventListener("resize", onWindowChange);
		window.addEventListener("scroll", onWindowChange, true);
		const dpi = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
		dpi.addEventListener("change", onWindowChange);
		// A heartbeat catches geometry changes the observers cannot see (e.g. a
		// flex sibling resizing without changing this element's content box).
		const heartbeat = window.setInterval(() => report(false), 500);

		return () => {
			disposed = true;
			window.clearInterval(heartbeat);
			observer.disconnect();
			window.removeEventListener("resize", onWindowChange);
			window.removeEventListener("scroll", onWindowChange, true);
			dpi.removeEventListener("change", onWindowChange);
			const hidden = invokeNative<unknown>("octavius_preview_surface_set_visible", {
				visible: false,
			});
			if (hidden) {
				void hidden.then(() => {
					void invokeNative<unknown>("octavius_preview_surface_detach");
				});
			} else {
				void invokeNative<unknown>("octavius_preview_surface_detach");
			}
		};
	}, [enabled, hostRef]);
}
