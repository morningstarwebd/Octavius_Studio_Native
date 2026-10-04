import { useEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import { browserService } from "./browser-agent-client";
import type { EmbeddedSession } from "./browser-agent-client";

/**
 * The contract between the React browser panel and the native child window,
 * kept in one place so the panel itself never has to think about it.
 *
 * React owns layout: it measures the surface element and reports the rectangle
 * (CSS pixels, relative to the webview client area) to native. Native owns
 * lifetime: it creates the `WS_CHILD` window, clamps the rectangle into the
 * real viewport, positions the child, and keeps the session alive.
 *
 * Two rules the hook enforces, because getting either wrong silently breaks the
 * architecture:
 *
 * 1. **Report on every layout change, not just on mount.** A `ResizeObserver`
 *    plus a window-`resize` listener keeps the child glued to the surface while
 *    the drawer animates, the window resizes, or the panel reflows. A stale
 *    rectangle is a browser painted over the editor — the one failure mode the
 *    confinement clamp exists to prevent.
 *
 * 2. **Unmount hides; it never destroys.** Cookies, auth state, tabs and a
 *    paused human takeover all live in the controller, so tearing the host down
 *    here would throw away exactly the state the user is meant to keep. The
 *    `octavius_browser_host_destroy` command exists, but it is a deliberate user
 *    action, not a lifecycle side effect.
 */
export interface EmbeddedSurfaceState {
	/** The last session info native reported. `null` before the first report. */
	session: EmbeddedSession | null;
	/** A human-readable failure, if reporting ever failed. */
	error: string | null;
}

export function useEmbeddedBrowserSurface(
	surfaceRef: RefObject<HTMLElement | null>,
	enabled: boolean,
): EmbeddedSurfaceState {
	const [session, setSession] = useState<EmbeddedSession | null>(null);
	const [error, setError] = useState<string | null>(null);
	const reporting = useRef(false);

	useEffect(() => {
		if (!enabled) return;
		const element = surfaceRef.current;
		if (!element) return;

		let cancelled = false;

		const report = async () => {
			// A report already in flight covers this one: two overlapping
			// `setEmbeddedBounds` calls would race the clamp, and the older
			// rectangle would win unpredictably.
			if (reporting.current) return;
			reporting.current = true;
			try {
				await browserService.ensureEmbedded();
				const rect = surfaceRef.current?.getBoundingClientRect();
				if (!rect) return;
				await browserService.setEmbeddedBounds(
					rect.left,
					rect.top,
					rect.width,
					rect.height,
				);
				if (cancelled) return;
				const next = await browserService.embeddedSession();
				if (cancelled) return;
				setSession(next);
				setError(null);
			} catch (reason) {
				if (cancelled) return;
				setError(reason instanceof Error ? reason.message : String(reason));
			} finally {
				reporting.current = false;
			}
		};

		void report();
		const observer = new ResizeObserver(() => void report());
		observer.observe(element);
		window.addEventListener("resize", report);

		return () => {
			cancelled = true;
			observer.disconnect();
			window.removeEventListener("resize", report);
			// Hide, not destroy: the session must survive the panel unmounting.
			// Best-effort — there is nothing sensible to surface if the shell is
			// already gone.
			void browserService.setEmbeddedVisible(false).catch(() => undefined);
		};
	}, [surfaceRef, enabled]);

	return { session, error };
}
