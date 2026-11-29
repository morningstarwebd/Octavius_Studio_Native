import { useState, useRef, useCallback, useEffect, useLayoutEffect } from "react";
import { useFullscreen, usePanelSelection, FLOATING_PANEL_IDS, type SidePanelPhase } from "./editor-context";
import { usePanelVisibility } from "../panel-visibility-context";
import {
	settleLayoutNow,
	sweepGenieTransientStyles,
	restoreGenieTransientStyles,
	waitForGeometryStable,
} from "../panels/panel-animation-layer";
import {
	computeExpandedRect,
	runShellExpand,
	PANEL_CONTENT_REVEAL_AT_MS,
	prefersReducedMotion as prefersReducedMotionExpand,
} from "../panels/panel-expand-animation";

const COLLAPSE_GRACE_MS = 400;

export function usePanelFullscreenAnimation(id: string) {
	const { fullscreenPanel, setFullscreenPanel } = useFullscreen();
	const { selectedPanel, setSelectedPanel } = usePanelSelection();
	const isFullscreen = fullscreenPanel === id;
	const isAnyFullscreen = fullscreenPanel !== null;
	const isSelected = selectedPanel === id;
	const isFloating = FLOATING_PANEL_IDS.has(id);
	const isMonitor = id === "scene" || id === "source";

	const wrapperRef = useRef<HTMLDivElement>(null);
	const placeholderRef = useRef<HTMLDivElement>(null);
	const animRef = useRef<Animation | null>(null);
	const compactRectRef = useRef<DOMRect | null>(null);
	const flightOriginRef = useRef<DOMRect | null>(null);
	const timeoutsRef = useRef<number[]>([]);
	const lastCollapseAtRef = useRef<number>(0);
	const sweepRestoreRef = useRef<(() => void) | null>(null);
	const [phase, setPhase] = useState<SidePanelPhase>("idle");
	const phaseRef = useRef<SidePanelPhase>("idle");
	const isTogglingRef = useRef(false);
	const [contentHidden, setContentHidden] = useState(false);
	const [scrimVisible, setScrimVisible] = useState(false);

	const setPhaseSync = useCallback((next: SidePanelPhase) => {
		phaseRef.current = next;
		setPhase(next);
	}, []);

	const clearTimeouts = useCallback(() => {
		for (const t of timeoutsRef.current) window.clearTimeout(t);
		timeoutsRef.current = [];
	}, []);

	const queueTimeout = useCallback((fn: () => void, ms: number) => {
		const t = window.setTimeout(fn, ms);
		timeoutsRef.current.push(t);
		return t;
	}, []);

	useEffect(() => () => {
		clearTimeouts();
		try { animRef.current?.cancel(); } catch { /* ignore */ }
		try { sweepRestoreRef.current?.(); } catch { /* ignore */ }
		sweepRestoreRef.current = null;
		flightOriginRef.current = null;
		if (wrapperRef.current) {
			try { restoreGenieTransientStyles(wrapperRef.current); } catch { /* ignore */ }
		}
	}, [clearTimeouts]);

	const handleClick = useCallback(
		(e: React.MouseEvent) => {
			e.stopPropagation();
			setSelectedPanel(id);
		},
		[id, setSelectedPanel]
	);

	const { panelVisibility: _panelVisibility } = usePanelVisibility();
	useEffect(() => {
		if (phaseRef.current !== "idle") return;
		compactRectRef.current = null;
	}, [_panelVisibility]);

	useEffect(() => {
		const h = () => {
			if (phaseRef.current !== "idle") return;
			compactRectRef.current = null;
		};
		window.addEventListener("editor-panel-layout", h);
		window.addEventListener("resize", h);
		return () => {
			window.removeEventListener("editor-panel-layout", h);
			window.removeEventListener("resize", h);
		};
	}, []);

	const toggle = useCallback(async (e?: React.MouseEvent) => {
		if (isTogglingRef.current) return;
		if (e) {
			const target = e.target as HTMLElement;
			// Double-clicking transport buttons, sliders or a scrub bar is an
			// editing gesture, never a request to expand the panel.
			if (target.closest('[data-no-panel-toggle], button, input, select, textarea, a, canvas, [role="slider"], [role="menuitem"]')) return;
		}
		if (Date.now() - lastCollapseAtRef.current < COLLAPSE_GRACE_MS) return;
		if (!isFloating || isMonitor) {
			setFullscreenPanel(isFullscreen ? null : id);
			return;
		}
		const curPhase = phaseRef.current;
		if (curPhase === "expanding" || curPhase === "collapsing") return;
		if (curPhase === "idle") {
			const el = wrapperRef.current;
			if (!el) { setFullscreenPanel(id); return; }
			if (prefersReducedMotionExpand()) { setFullscreenPanel(id); setPhaseSync("expanded"); return; }
			isTogglingRef.current = true;
			phaseRef.current = "expanding";
			await waitForGeometryStable(el);
			if (phaseRef.current !== "expanding") { isTogglingRef.current = false; return; }
			if (!wrapperRef.current) { isTogglingRef.current = false; phaseRef.current = "idle"; return; }
			try {
				sweepRestoreRef.current?.();
				sweepRestoreRef.current = null;
				const restore = sweepGenieTransientStyles(el);
				sweepRestoreRef.current = restore;
			} catch { /* ignore */ }
			void el.offsetWidth;
			const r = el.getBoundingClientRect();
			if (r.width < 8 || r.height < 8) {
				phaseRef.current = "expanded";
				isTogglingRef.current = false;
				setFullscreenPanel(id);
				setPhase("expanded");
				return;
			}
			compactRectRef.current = r;
			flightOriginRef.current = new DOMRect(r.x, r.y, r.width, r.height);
			setContentHidden(true);
			setFullscreenPanel(id);
			setPhase("expanding");
			queueMicrotask(() => { isTogglingRef.current = false; });
		} else if (curPhase === "expanded") {
			setFullscreenPanel(null);
		}
	}, [id, isFloating, isFullscreen, isMonitor, setFullscreenPanel, setPhaseSync]);

	useEffect(() => {
		phaseRef.current = phase;
		if (phase !== "expanding") isTogglingRef.current = false;
	}, [phase]);

	useEffect(() => {
		if (!isFloating || isMonitor) return;
		if (prefersReducedMotionExpand()) {
			if (isFullscreen && phase === "idle") { setPhaseSync("expanded"); setContentHidden(false); setScrimVisible(true); }
			if (!isFullscreen && phase === "expanded") { setPhaseSync("idle"); setContentHidden(false); setScrimVisible(false); }
		}
	}, [isFloating, isFullscreen, isMonitor, phase, setPhaseSync]);

	useLayoutEffect(() => {
		if (!isFloating || phase !== "expanding") return;
		const el = wrapperRef.current;
		if (!el) { setPhaseSync("expanded"); setContentHidden(false); return; }
		let cancelled = false;
		let scrimTimer: number | null = null;
		(async () => {
			const phForWait = placeholderRef.current;
			if (phForWait) {
				try { await waitForGeometryStable(phForWait); } catch {}
			} else {
				try { await waitForGeometryStable(el); } catch {}
			}
			if (cancelled || phaseRef.current !== "expanding") return;
			let fromRect: DOMRect;
			const phLive = placeholderRef.current;
			if (phLive) {
				const st = await waitForGeometryStable(phLive);
				const phRectLive = st ?? phLive.getBoundingClientRect();
				if (phRectLive.width >= 8 && phRectLive.height >= 8) {
					fromRect = new DOMRect(phRectLive.x, phRectLive.y, phRectLive.width, phRectLive.height);
					compactRectRef.current = fromRect;
					flightOriginRef.current = fromRect;
				} else {
					fromRect = flightOriginRef.current ?? compactRectRef.current ?? el.getBoundingClientRect();
				}
			} else {
				fromRect = flightOriginRef.current ?? compactRectRef.current ?? el.getBoundingClientRect();
			}
			if (fromRect.width < 8 || fromRect.height < 8) { setPhaseSync("expanded"); setContentHidden(false); return; }
			scrimTimer = window.setTimeout(() => setScrimVisible(true), 20);
			timeoutsRef.current.push(scrimTimer);
			const toRect = computeExpandedRect(id);
			try { settleLayoutNow(); } catch { /* ignore */ }
			el.style.left = `${fromRect.left}px`;
			el.style.top = `${fromRect.top}px`;
			el.style.width = `${fromRect.width}px`;
			el.style.height = `${fromRect.height}px`;
			el.getBoundingClientRect();
			el.style.willChange = "left, top, width, height";
			const anim = runShellExpand(el, fromRect, toRect);
			if (anim) {
				animRef.current = anim;
				anim.addEventListener("finish", () => { animRef.current = null; }, { once: true });
				anim.addEventListener("cancel", () => { animRef.current = null; }, { once: true });
				anim.finished.then(() => {
					el.style.willChange = "";
					el.style.left = `${toRect.left}px`;
					el.style.top = `${toRect.top}px`;
					el.style.width = `${toRect.width}px`;
					el.style.height = `${toRect.height}px`;
					try { anim.cancel(); } catch { /* ignore */ }
					setPhaseSync("expanded");
				}).catch(() => { el.style.willChange = ""; });
			} else {
				el.style.left = `${toRect.left}px`;
				el.style.top = `${toRect.top}px`;
				el.style.width = `${toRect.width}px`;
				el.style.height = `${toRect.height}px`;
				setPhaseSync("expanded");
			}
			queueTimeout(() => setContentHidden(false), PANEL_CONTENT_REVEAL_AT_MS);
		})();
		return () => {
			cancelled = true;
			if (scrimTimer) window.clearTimeout(scrimTimer);
			try { animRef.current?.cancel(); } catch { /* ignore */ }
			animRef.current = null;
		};
	}, [id, isFloating, phase, queueTimeout, setPhaseSync]);

	useEffect(() => {
		if (!isFloating) return;
		if (!isFullscreen && (phase === "expanded" || phase === "expanding")) {
			clearTimeouts();
			try { animRef.current?.cancel(); } catch { /* ignore */ }
			animRef.current = null;
			const el = wrapperRef.current;
			if (el) {
				el.style.willChange = "";
				el.style.left = "";
				el.style.top = "";
				el.style.width = "";
				el.style.height = "";
				try { sweepRestoreRef.current?.(); } catch { /* ignore */ }
				sweepRestoreRef.current = null;
				try { restoreGenieTransientStyles(el); } catch { /* ignore */ }
			} else {
				try { sweepRestoreRef.current?.(); } catch { /* ignore */ }
				sweepRestoreRef.current = null;
			}
			setScrimVisible(false);
			setContentHidden(false);
			lastCollapseAtRef.current = Date.now();
			flightOriginRef.current = null;
			compactRectRef.current = null;
			setPhaseSync("idle");
		}
	}, [isFloating, isFullscreen, phase, clearTimeouts, setPhaseSync]);

	useEffect(() => {
		if (!isFloating || phase === "expanding" || phase === "collapsing") return;
		if (prefersReducedMotionExpand()) {
			if (phase === "expanded") setScrimVisible(true);
			if (phase === "idle") setScrimVisible(false);
		}
	}, [isFloating, phase]);

	return {
		isFullscreen,
		isAnyFullscreen,
		isSelected,
		isFloating,
		isMonitor,
		phase,
		contentHidden,
		scrimVisible,
		wrapperRef,
		placeholderRef,
		flightOriginRef,
		compactRectRef,
		handleClick,
		toggle,
		setFullscreenPanel,
	};
}
