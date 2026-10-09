"use client";

import { useEffect, useRef, useState } from "react";
import { pushActivity } from "./activity-feed";
import { browserService } from "./browser-agent-client";
import { useEmbeddedBrowserSurface } from "./embedded-surface";
import {
	acceptHostView,
	applyHostState,
	readinessLabel,
	shouldReportSurface,
} from "./host-state";
import type { HostViewCursor } from "./host-state";
import type { BrowserObservation, BrowserStatus } from "./types";
import {
	closeBrowserWorkspace,
	isBrowserWorkspaceMinimized,
	isBrowserWorkspaceVisible,
	restoreBrowserWorkspace,
	setBrowserWorkspaceMinimized,
	useBrowserWorkspaceMinimized,
	useBrowserWorkspaceOpen,
} from "./workspace-visibility";

/**
 * Browser host region — raw native Chromium surface, nothing else.
 *
 * The real browser — a packaged Chromium process whose own window (tabs,
 * omnibox, back/forward/reload, menu, downloads) is hosted by native into
 * the surface below — is the SAME browser Agent X drives over CDP. This
 * component renders NO wrapper UI around it: no header, no tab mimics, no
 * address visuals, no takeover buttons, no status strips, no inspector, no
 * banners, no debug text. Agent X interaction and status belong in the
 * Agent X panel; takeover is automatic (native input hooks promote the
 * human) and agent-driven (browser_take_control / browser_resume tools).
 *
 * What stays: the surface contract (geometry reporting so native knows
 * where to paint), the open/close lifecycle, the host-state subscription,
 * and the manual open path. It never renders screenshots or a fake DOM.
 */
export function BrowserAgentWindow() {
	const [status, setStatus] = useState<BrowserStatus | null>(null);
	/**
	 * The authoritative browser view, straight from the host-state stream.
	 * Retained (not rendered) so the panel keeps tracking the view stream —
	 * stale snapshots dropped, never projected as browser chrome.
	 */
	const [view, setView] = useState<{
		activeTabId: string | null;
		url: string | null;
		title: string | null;
		/** First-open stage from the host stream. Gates the "starting" state. */
		readiness: import("./browser-agent-client").BrowserReadiness | null;
		/** A sensitive browser request is waiting for the human (Phase 5/6). */
		waitingForUser: boolean;
	} | null>(null);
	/** What the panel has already rendered — older snapshots are dropped. */
	const lastView = useRef<HostViewCursor | null>(null);
	/**
	 * Open/closed intent, shared with the navbar's **Window** menu.
	 *
	 * This is the manual path in: a person asks for a browser, and the browser
	 * appears. A store is what lets the menu express the same intent from
	 * another subtree; see `workspace-visibility.ts`.
	 */
	const workspaceOpen = useBrowserWorkspaceOpen();
	const minimized = useBrowserWorkspaceMinimized();
	/**
	 * The ONE value every control agrees on: menu tick, panel X, minimize,
	 * pill, Escape. Visible = open && !minimized. Closing or minimizing
	 * clears this (tick unchecks); restoring sets it (tick rechecks).
	 */
	const visible = workspaceOpen && !minimized;
	const booted = useRef(false);
	/**
	 * The rectangle native hosts the real Chromium browser window into. React
	 * only ever reports this element's geometry (see `embedded-surface.ts`); the
	 * browser's own window, its process, its profile, and its lifetime are all
	 * native-owned.
	 */
	const surfaceRef = useRef<HTMLDivElement | null>(null);
	const { session: embeddedSession } = useEmbeddedBrowserSurface(
		surfaceRef,
		shouldReportSurface({
			running: Boolean(status?.running),
			hidden: !visible,
			minimized: false,
		}),
	);
	/** Tracks native liveness across host events to detect session death. */
	const wasLive = useRef(false);

	useEffect(() => {
		if (booted.current) return;
		booted.current = true;
		void browserService
			.status()
			.then(async (s) => {
				setStatus(s);
				// Deliberately NO mount-time perception. A full Level-2 model is
				// a ~600KB AX tree plus an ~800KB DOM on one thread, and the
				// shell collecting one on every mount/reconnect is how it used
				// to compete with the agent it is meant to frame. Agent X owns
				// perception; the view below hydrates from the host-state view
				// stream, and the page arrives through the native window.
			})
			.catch(() => undefined);
		const unlisten = browserService.listen(
			(observation: BrowserObservation) => {
				setStatus((current) =>
					current ? { ...current, observation } : current,
				);
			},
		);
		const unlistenHost = browserService.listenHostState((host) => {
			// Stale snapshots are dropped, never rendered: an older view
			// arriving after a newer one would resurrect a dead URL or tab set.
			const cursor = acceptHostView(host, lastView.current);
			if (!cursor) return;
			lastView.current = cursor;
			// The panel learns that the browser exists from the host, not from a
			// snapshot it happened to take. `status()` on mount still hydrates,
			// so a reconnect or a hot reload reattaches correctly — but this
			// stream is what makes an agent-triggered `browser_open` visible
			// instead of leaving the panel rendering nothing for the rest of
			// the session.
			setStatus((current) => applyHostState(current, host));
			setView({
				activeTabId: host.activeTabId ?? null,
				url: host.url ?? null,
				title: host.title ?? null,
				readiness: host.readiness ?? null,
				waitingForUser: host.waitingForUser === true,
			});
			if (host.live) {
				// Rising edge only: a FRESH open (agent `browser_open`, first
				// ensure) reveals a workspace the user had closed. Steady-state
				// live events (navigation, tab updates) must NOT restore —
				// restoring on every one of them un-does a minimize or a
				// tick-off behind the user's back and makes the menu look dead.
				if (!wasLive.current) {
					restoreBrowserWorkspace();
				}
				wasLive.current = true;
				// Deliberately NO perception here. This event says the browser
				// exists; it says nothing about what is on the page. Agent X
				// owns perception — Waiting for Agent X: the page arrives with
				// its first perception through the native window.
			} else if (wasLive.current) {
				// The native session died under us (process exit, native close).
				// Clear the intent so the Window menu tick unchecks instead of
				// lying that a browser is on screen.
				wasLive.current = false;
				closeBrowserWorkspace();
			}
		});
		const unlistenTab = browserService.listenTabEvents((event) => {
			// The panel renders tabs from the view stream and NEVER from this
			// event — a created tab is already on its way. What this stream is for
			// is the failure: a refused create used to be silent, and silence is
			// indistinguishable from "still working".
			if (event.kind !== "create_failed") return;
			pushActivity("system", "Could not open a new tab. Try again.");
			void event.error;
		});
		return () => {
			unlisten?.();
			unlistenHost?.();
			unlistenTab?.();
		};
	}, []);

	// THE MANUAL PATH. Opening the browser is `BrowserHost::ensure` and nothing
	// else. There is no model call, no agent run and no research task anywhere
	// in it — a person can browse without ever opening the AI panel.
	//
	// Guarded by `running` so it cannot fight the host for the same creation, and
	// best-effort so a failure surfaces through the activity feed (there is no
	// wrapper UI left to show it in) rather than an unhandled rejection.
	// `ensure` is idempotent, so a re-open after a hide costs nothing and
	// returns the SAME session.
	useEffect(() => {
		if (!visible || status?.running) return;
		let cancelled = false;
		void browserService
			.ensureEmbedded({ entry: "manual-ui" })
			.then(() => {
				if (cancelled) return;
				pushActivity("system", "Browser opened");
			})
			.catch((error) => {
				if (cancelled) return;
				pushActivity(
					"system",
					error instanceof Error
						? `Could not start the browser: ${error.message}`
						: String(error),
				);
			});
		return () => {
			cancelled = true;
		};
	}, [visible, status?.running]);

	// Closing or minimizing the workspace hides the native child WITHOUT
	// destroying anything. hide ≠ cancel, hide ≠ destroy: the session, its
	// tabs and its page state all survive. Hiding stays an explicit UI intent
	// (the Window menu, the panel X, minimize), never a side effect of
	// unmounting — see `embedded-surface.ts`.
	//
	// The deferred re-hide is the tick-off-must-hide guarantee: the surface
	// loop's in-flight `setSurface(…, visible=true)` can land AFTER this
	// effect's hide and re-show the child. Re-hiding ~300ms later (only while
	// still not visible) collapses that race without touching the surface
	// hook's no-hide-on-unmount contract.
	const wasVisible = useRef(visible);
	useEffect(() => {
		const previously = wasVisible.current;
		wasVisible.current = visible;
		if (previously && !visible) {
			void browserService.pause().catch(() => undefined);
			void browserService.setEmbeddedVisible(false).catch(() => undefined);
			const timer = window.setTimeout(() => {
				// Guarded: a reopen inside the window cancels the re-hide, so a
				// fast tick-off/tick-on cannot hide a live restore.
				if (!isBrowserWorkspaceVisible()) {
					void browserService.setEmbeddedVisible(false).catch(() => undefined);
				}
			}, 300);
			pushActivity(
				"system",
				"Browser hidden — the browser session is still running",
			);
			return () => window.clearTimeout(timer);
		}
		if (!previously && visible) {
			// Restore shows the already-live child immediately; the surface
			// loop's `setSurface(…, true)` follows with exact placement.
			void browserService.setEmbeddedVisible(true).catch(() => undefined);
		}
		return undefined;
	}, [visible]);

	// Escape restores the workspace from the pill (closed or minimized).
	// Bound to the INTENT, not to a local flag, so the navbar menu's checkbox
	// and this key agree.
	useEffect(() => {
		if (visible) return;
		const onKey = (event: KeyboardEvent) => {
			if (event.key === "Escape") restoreBrowserWorkspace();
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	}, [visible]);

	// NATIVE-TO-REACT sync: the tick follows the real window. The user can
	// minimize or close the native Chromium window behind React's back
	// through its own title-bar buttons; without this the store keeps a
	// stale checked tick forever. Module functions (not state) are read
	// inside the interval so there is no stale closure to fight.
	// Only the external-minimize direction is followed into `minimized`;
	// a visible window while closed is left alone (the native hide hammer
	// re-hides strays) so this can never fight an intentional hide.
	useEffect(() => {
		let cancelled = false;
		const poll = async () => {
			if (cancelled || !wasLive.current) return;
			let s;
			try {
				s = await browserService.nativeWindowState();
			} catch {
				return;
			}
			if (cancelled || !s) return;
			if (!s.exists) {
				// Closed via the native ✕: drop the intent so the tick
				// unchecks instead of lying that a browser is on screen.
				wasLive.current = false;
				closeBrowserWorkspace();
				return;
			}
			if (s.minimized && isBrowserWorkspaceVisible()) {
				setBrowserWorkspaceMinimized(true);
			} else if (!s.minimized && s.visible && isBrowserWorkspaceMinimized()) {
				// Restored via the taskbar: follow it back so the tick
				// rechecks instead of lying that nothing is on screen.
				restoreBrowserWorkspace();
			}
		};
		const timer = window.setInterval(() => {
			void poll();
		}, 1000);
		return () => {
			cancelled = true;
			window.clearInterval(timer);
		};
	}, []);

	// HIDDEN (closed or minimized), by the user's own hand. With no native
	// session there is nothing to show — `null`. With a live session the
	// browser is still running, so a restore affordance is honest and useful:
	// minimized says "minimized · restore", closed says "session still
	// running · show". Both restore through the same intent the menu tick
	// reads, so all three agree. Reachable without Agent X.
	if (!visible) {
		if (!status?.running) return null;
		return (
			<button
				type="button"
				onClick={() => restoreBrowserWorkspace()}
				className="fixed bottom-5 left-1/2 z-50 -translate-x-1/2 rounded-full border border-white/15 bg-[#1c1b22]/95 px-4 py-2 text-xs text-white/80 shadow-2xl"
				aria-label={minimized ? "Restore the minimized browser" : "Show the browser"}
			>
				{minimized ? "Browser — minimized · restore" : "Browser — session still running · show"}
			</button>
		);
	}

	// A browser that is starting still reserves its rectangle: the user asked
	// for a browser, and showing nothing at all while native creates it is what
	// made the whole thing feel broken. The readiness machine already knows the
	// honest stages, so the hole shows a stage name — never a page mock, never
	// browser chrome. Once the host is live the placeholder is covered by the
	// real Chromium window.
	//
	// React renders the HOLE. It never renders the page, the tabs, the omnibox
	// or any control. The page is the native child window, and the surface
	// element below is an empty rectangle that native paints into.
	const starting = !status?.running;
	const readinessText = starting
		? "Starting the browser…"
		: readinessLabel({ live: true, readiness: view?.readiness ?? null });

	return (
		<section
			aria-label="Browser host region"
			// Invisible host: no frame, border, background or shadow. The native
			// Chromium window paints into the surface below; any React frame
			// would read as a second browser around it. The slim control bar is
			// the exception: panel window controls (minimize / close) that the
			// native child cannot provide for itself. It mimics no browser
			// chrome — no tabs, no omnibox, no navigation.
			//
			// `pointer-events-none`: the React layer must never eat clicks. The
			// surface div is only a measurement hole — the real window is a
			// separate native HWND that receives OS-level mouse events
			// directly, never through the DOM. A transparent fixed div at z-50
			// still hit-tests, so without this the React overlay itself becomes
			// an invisible click wall over the editor wherever the native
			// window isn't. There are deliberately NO React window controls:
			// the Window menu tick is the single close control and the pill
			// is the restore control — the browser itself is the UI.
			className="pointer-events-none fixed inset-x-3 top-14 bottom-24 z-50 flex flex-col bg-transparent md:left-16 xl:right-[390px]"
		>
			{/*
			 * The embedded browser surface. Native paints the real Chromium
			 * window into exactly this rectangle; React only reports its
			 * geometry (see `embedded-surface.ts`). When the host is live the
			 * placeholder below is covered by the real page.
			 */}
			<div
				ref={surfaceRef}
				data-testid="embedded-browser-surface"
				aria-label="Live browser page"
				// The page IS the browser: it grows to fill the region rather
				// than a fixed share, and sibling regions (not overlays) are
				// the only allowed composition over a real HWND.
				className="min-h-0 flex-1 bg-transparent"
			>
				{embeddedSession?.live ? null : (
					<div className="flex h-full flex-col items-center justify-center gap-1 px-4 text-center">
						<div className="text-[11px] text-white/55">
							{
								// Not a stand-in for the page. This rectangle is empty *because the native
								// page is being placed into it* — React never renders the web page, so the
								// honest thing here is a stage name, not a fake of one.
								readinessText ?? "Preparing…"
							}
						</div>
					</div>
				)}
			</div>
		</section>
	);
}
