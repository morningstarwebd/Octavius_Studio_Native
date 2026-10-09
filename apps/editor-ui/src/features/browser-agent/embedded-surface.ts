import { useEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import { browserService, describeGeometryProof } from "./browser-agent-client";
import type { EmbeddedBounds, EmbeddedSession } from "./browser-agent-client";

/**
 * The contract between the React browser panel and the native child window.
 *
 * React owns layout: it measures the surface element and reports the rectangle
 * (CSS pixels, relative to the webview client area) to native. Native owns
 * lifetime: it hosts the real Chromium browser window in that rectangle,
 * converts the rectangle with the window's scale factor, clamps it into the
 * real viewport, positions the browser, and keeps the browser process alive
 * across React unmounts.
 *
 * ## Why this file is not a `ResizeObserver` and a `getBoundingClientRect`
 *
 * Both were here, and the browser still ended up clipped and offset. Three
 * separate reasons, each of which is enough on its own:
 *
 * 1. **A `ResizeObserver` observes SIZE, not POSITION.** The panel is a
 *    `fixed` card whose right edge moves at the `xl` breakpoint and whose whole
 *    box moves when the surrounding layout reflows. Every one of those changes
 *    the surface's origin while leaving its width and height untouched — so the
 *    observer never fires, and native keeps painting the child window at the
 *    old origin. This is the single most likely cause of "the page is cut off on
 *    the side", because a horizontal move is invisible to a size observer.
 *
 * 2. **Reports were DROPPED, not queued.** `if (reporting.current) return;`
 *    discarded a layout change that arrived while a report was in flight. A
 *    report is three IPC round trips (`ensure` → `set` → `session`), so during
 *    a window drag or a drawer animation almost every intermediate report was
 *    discarded — including, usually, the last one. The browser was left at
 *    whatever rectangle happened to be in flight. Coalescing is the correct
 *    behaviour here: remember that another pass is owed and run it when the
 *    current one settles.
 *
 * 3. **A bounds report and a visibility change were two separate commands.**
 *    Between them the child window could be shown against the previous
 *    rectangle. They now leave together in one dispatch, because the only way
 *    to make two commands atomic is to not send two commands.
 *
 * ## The steady-state cost
 *
 * Measuring every frame would force a layout flush per frame in a large editor,
 * for no benefit. So the loop measures when something said the layout might
 * have moved, and otherwise at most once per `IDLE_MEASURE_MS`. An unchanged
 * rectangle costs one IPC call per heartbeat and none in between.
 */
export interface EmbeddedSurfaceState {
	/** The last session info native reported. `null` before the first report. */
	session: EmbeddedSession | null;
	/** A human-readable failure, if reporting ever failed. */
	error: string | null;
	/**
	 * The last placement native confirmed: what React measured, what the
	 * geometry rules decided, and where the child window actually went.
	 *
	 * Exposed because "the browser is in the wrong place" was undiagnosable
	 * before this existed. React knew the rectangle it measured and native knew
	 * the rectangle it applied, and the two never travelled together, so a clamp
	 * and a stale report presented as the same symptom. When this and the
	 * rendered layout disagree, the disagreement is now a number.
	 */
	placement: SurfacePlacement | null;
	/**
	 * One line describing where the child window actually is, versus where the
	 * layout asked for it. `null` until a measurement exists.
	 *
	 * Surfaced on the hook's return rather than only to the console so a desktop
	 * acceptance run can read it off the component during a live session — which
	 * is the only situation it can be gathered in.
	 */
	geometry: string | null;
}

/** Native's answer to one surface report. */
export interface SurfacePlacement {
	requested: { x: number; y: number; width: number; height: number };
	scale: number;
	plan: { bounds: EmbeddedBounds; visible: boolean };
	applied: EmbeddedBounds;
	visible: boolean;
}

/** One rectangle, rounded to a device pixel so sub-pixel noise is not a change. */
interface Measured {
	x: number;
	y: number;
	width: number;
	height: number;
	dpr: number;
}

const EMPTY_MEASURED: Measured = {
	x: 0,
	y: 0,
	width: 0,
	height: 0,
	dpr: 0,
};

/**
 * `getBoundingClientRect` answers in fractions of a CSS pixel, and
 * `devicePixelRatio` is itself fractional. Two reports of one unchanging layout
 * can therefore differ in the last bit, and comparing them exactly would send a
 * pointless IPC round trip every heartbeat forever.
 */
function measured(rect: DOMRect | null, dpr: number): Measured | null {
	if (!rect) return null;
	return {
		x: Math.round(rect.left * 100) / 100,
		y: Math.round(rect.top * 100) / 100,
		width: Math.round(rect.width * 100) / 100,
		height: Math.round(rect.height * 100) / 100,
		// A DPI change invalidates every physical pixel of the placement, so it
		// is part of the identity of a measurement, not a separate concern.
		dpr: Math.round(dpr * 1000) / 1000,
	};
}

function same(a: Measured | null, b: Measured | null): boolean {
	if (!a || !b) return false;
	return (
		a.x === b.x &&
		a.y === b.y &&
		a.width === b.width &&
		a.height === b.height &&
		a.dpr === b.dpr
	);
}

/** How often the loop re-measures when nothing has announced a layout change. */
const IDLE_MEASURE_MS = 250;

export function useEmbeddedBrowserSurface(
	surfaceRef: RefObject<HTMLElement | null>,
	enabled: boolean,
): EmbeddedSurfaceState {
	const [session, setSession] = useState<EmbeddedSession | null>(null);
	const [error, setError] = useState<string | null>(null);
	const [placement, setPlacement] = useState<SurfacePlacement | null>(null);
	const [geometry, setGeometry] = useState<string | null>(null);

	// Mutable loop state. These are refs, not state, because nothing renders
	// from them: a `setState` per animation frame would itself be a repaint
	// storm.
	const inFlight = useRef(false);
	/** A layout change arrived mid-report; another pass is owed. */
	const owed = useRef(false);
	const lastSent = useRef<Measured | null>(null);
	const lastVisible = useRef<boolean | null>(null);
	const dirty = useRef(true);

	// Reports are suppressed entirely while the panel is not on screen, so a
	// hidden panel never talks to native about geometry it does not have.
	useEffect(() => {
		lastSent.current = null;
		lastVisible.current = null;
		dirty.current = true;
	}, [enabled]);

	useEffect(() => {
		if (!enabled) return;
		const element = surfaceRef.current;
		if (!element) return;

		let cancelled = false;
		let frame = 0;
		let lastMeasure = 0;

		const read = (): Measured | null =>
			measured(
				surfaceRef.current?.getBoundingClientRect() ?? null,
				typeof window === "undefined" ? 1 : window.devicePixelRatio || 1,
			);

		const run = async () => {
			// COALESCE, do not drop. Returning here without setting `owed` is the
			// bug that left the browser clipped: a layout change that arrived
			// while a report was in flight disappeared, and the in-flight report
			// usually carried a rectangle from before it.
			if (inFlight.current) {
				owed.current = true;
				return;
			}
			const next = read();
			if (!next) return;
			// Nothing moved and visibility is unchanged: no IPC, no `viewSeq`
			// bump, no relayout on the native side.
			if (same(next, lastSent.current) && lastVisible.current === true) {
				owed.current = false;
				return;
			}
			inFlight.current = true;
			try {
				await browserService.ensureEmbedded({ entry: "manual-ui" });
				// Re-read after the await: the await is a real round trip and the
				// layout may have moved during it. Reporting the pre-await
				// rectangle would be reporting history.
				const current = read();
				if (!current || cancelled) {
					owed.current = true;
					return;
				}
				const applied = await browserService.setSurface(
					current.x,
					current.y,
					current.width,
					current.height,
					true,
				);
				if (cancelled) return;
				lastSent.current = current;
				lastVisible.current = true;
				setPlacement(applied);
				setError(null);
				// Ask Windows where the child window actually ended up, and say
				// so out loud.
				//
				// `setSurface`'s reply is our own bookkeeping: it reports what we
				// asked for, not what the window manager did. This compares that
				// against `GetWindowRect` on the real HWND, in screen coordinates,
				// which is the only way to tell a placement fault from a paint or
				// input-routing fault. A zero delta beside a clipped screenshot is
				// a real result: it exonerates geometry.
				//
				// Best-effort and one line. It must never be able to break
				// placement — a diagnostic that can fail the thing it measures is
				// worse than no diagnostic.
				try {
					const proof = await browserService.geometryProof(
						current.x,
						current.y,
						current.width,
						current.height,
					);
					if (cancelled) return;
					const line = describeGeometryProof(proof);
					setGeometry(line);
					if (typeof console !== "undefined" && console.info) {
						console.info(line);
					}
				} catch {
					// No window to measure yet, or the host is not up. Say nothing:
					// "no proof" must not read as "geometry is wrong".
				}
				// The panel is up, so hydrate from the same snapshot the host is
				// publishing — no second `status()` that could disagree with it.
				const next2 = await browserService.embeddedSession();
				if (cancelled) return;
				setSession(next2);
			} catch (reason) {
				if (cancelled) return;
				setError(reason instanceof Error ? reason.message : String(reason));
			} finally {
				inFlight.current = false;
			}
		};

		const schedule = () => {
			dirty.current = true;
			void run();
		};

		void run();

		// Size changes: the obvious case.
		const observer = new ResizeObserver(schedule);
		observer.observe(element);

		// Position-only changes the observer cannot see: scrolling any ancestor,
		// the editor rail opening, a breakpoint reflow, a font swap that moves
		// the box, the panel being restored.
		const onWindowResize = () => schedule();
		window.addEventListener("resize", onWindowResize);
		window.addEventListener("scroll", schedule, {
			capture: true,
			passive: true,
		});
		window.visualViewport?.addEventListener("resize", onWindowResize);

		// DPI: a monitor change alters `devicePixelRatio` without altering the
		// CSS rectangle, so every physical pixel of the placement is now wrong
		// while the layout is byte-identical. `matchMedia` is the only browser
		// API that reports it.
		let dprQuery: MediaQueryList | null = null;
		const watchDpr = () => {
			dprQuery?.removeEventListener("change", onDprChange);
			const dpr =
				typeof window === "undefined" ? 1 : window.devicePixelRatio || 1;
			dprQuery = window.matchMedia(`(resolution: ${dpr}dppx)`);
			dprQuery.addEventListener("change", onDprChange);
		};
		function onDprChange() {
			watchDpr();
			schedule();
		}
		watchDpr();

		// The safety net. Everything above is an announcement; this is a
		// heartbeat that also catches the layouts nothing announces — a panel
		// restored from minimized, a rail that animated open, a class swapped by
		// something three components away. `beat` throttles itself, so a frame
		// loop costs one comparison per frame and one measurement per interval.
		const beat = () => {
			const now = Date.now();
			if (!dirty.current && now - lastMeasure < IDLE_MEASURE_MS) return;
			lastMeasure = now;
			void run();
		};
		const loop = () => {
			beat();
			frame = requestAnimationFrame(loop);
		};
		frame = requestAnimationFrame(loop);

		return () => {
			cancelled = true;
			observer.disconnect();
			window.removeEventListener("resize", onWindowResize);
			window.removeEventListener("scroll", schedule, true);
			window.visualViewport?.removeEventListener("resize", onWindowResize);
			dprQuery?.removeEventListener("change", onDprChange);
			if (frame) cancelAnimationFrame(frame);
			// No `setEmbeddedVisible(false)` here. Unmounting React chrome is not a
			// browser event: the native host owns the child window, and an unmount
			// must not issue a hide. Hiding is an explicit intent from the UI
			// (`hide`, Window menu close, minimise); lifetime is torn down only by
			// `destroyEmbedded`.
		};
	}, [surfaceRef, enabled]);

	return { session, error, placement, geometry };
}
