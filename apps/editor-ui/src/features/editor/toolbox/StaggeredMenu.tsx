"use client";

/**
 * StaggeredMenu — adapted from React Bits (JavaScript + CSS variant, GSAP),
 * reshaped from a full-height marketing nav panel into a compact toolbox
 * popover that can live inside the Octavius timeline chrome.
 *
 * What is preserved from the original:
 *   - layered pre-panel underlays sweeping in with 0.07s stagger
 *   - panel following the underlays, items rising/rotating in with stagger
 *   - item numbering, accent-driven hover, plus-icon spinning to an X,
 *     click-away close, Menu/Close label cycle on the toggle
 *
 * What changed for the editor:
 *   - the panel is portaled to <body> and anchored with fixed positioning to
 *     the trigger (the timeline hosts clip their children with
 *     `overflow: hidden`, so a plain absolute panel would be cut off);
 *     `dockToLeftEdge` overrides only the final x: the panel rests flush to
 *     the viewport's left edge and the unchanged slide-in stops there
 *   - items are tool rows (icon tile, label, description, shortcut kbd,
 *     active state) grouped into numbered sections, selectable via
 *     `onSelect` instead of navigating via `link`
 *   - dark Octavius surfaces/accent (#8B78D6 family) instead of the
 *     white-on-purple marketing palette; panel is 320px, not full height
 */

import { gsap } from "gsap";
import { Check } from "lucide-react";
import React, {
	useCallback,
	useEffect,
	useLayoutEffect,
	useRef,
	useState,
} from "react";
import { createPortal } from "react-dom";
import "./StaggeredMenu.css";

export interface StaggeredMenuItem {
	id?: string;
	label: string;
	ariaLabel?: string;
	/** Legacy anchor navigation (React Bits API). Ignored when onSelect is set. */
	link?: string;
	icon?: React.ReactNode;
	description?: string;
	shortcut?: string;
	active?: boolean;
}

export interface StaggeredMenuSection {
	title?: string;
	items: StaggeredMenuItem[];
}

interface StaggeredMenuProps {
	/** Slide origin of the staggered layers ("left" sweeps in from the left). */
	position?: "left" | "right";
	/** Where the anchored panel opens relative to the trigger. */
	placement?: "bottom" | "right";
	/**
	 * Dock the panel's final resting position flush to the viewport's left
	 * edge (top still follows `placement`). The slide animation is unchanged:
	 * it sweeps in from the left and stops at xPercent 0, now at the edge.
	 */
	dockToLeftEdge?: boolean;
	/** Colors used for staggered underlay layers. */
	colors?: string[];
	/** Flat item list (React Bits API). Prefer `sections` for grouped tools. */
	items?: StaggeredMenuItem[];
	/** Grouped sections, rendered with numbered headings. */
	sections?: StaggeredMenuSection[];
	/** Called with the picked item (click / Enter / Space). Menu then closes. */
	onSelect?: (item: StaggeredMenuItem) => void;
	/** Id of the currently active item (mirrors each item's `active` flag). */
	activeId?: string;
	displayItemNumbering?: boolean;
	className?: string;
	panelClassName?: string;
	/** Panel heading. */
	title?: string;
	/** Panel subheading / live readout under the title. */
	subtitle?: string;
	/** Footer strip rendered under the sections (shortcut hints, etc.). */
	footer?: React.ReactNode;
	/** Icon shown on the launcher button (e.g. the active tool's icon). */
	triggerIcon?: React.ReactNode;
	/** Label shown on the launcher button. */
	triggerLabel?: React.ReactNode;
	/** Extra trailing slot on the launcher (e.g. the active shortcut kbd). */
	triggerMeta?: React.ReactNode;
	menuButtonColor?: string;
	openMenuButtonColor?: string;
	accentColor?: string;
	changeMenuColorOnOpen?: boolean;
	closeOnClickAway?: boolean;
	/** Controlled open state. Omit for internal state. */
	open?: boolean;
	onOpenChange?: (open: boolean) => void;
	onMenuOpen?: () => void;
	onMenuClose?: () => void;
}

const PANEL_WIDTH = 320;
const PANEL_GAP = 8;
const VIEWPORT_PAD = 8;

export const StaggeredMenu = ({
	position = "left",
	placement = "bottom",
	dockToLeftEdge = false,
	colors = ["#6C6198", "#292438"],
	items = [],
	sections,
	onSelect,
	activeId,
	displayItemNumbering = true,
	className,
	panelClassName,
	title = "Toolbox",
	subtitle,
	footer,
	triggerIcon,
	triggerLabel,
	triggerMeta,
	menuButtonColor = "#E6E8ED",
	openMenuButtonColor = "#E6E8ED",
	accentColor = "#8B78D6",
	changeMenuColorOnOpen = true,
	closeOnClickAway = true,
	open: controlledOpen,
	onOpenChange,
	onMenuOpen,
	onMenuClose,
}: StaggeredMenuProps) => {
	const isControlled = controlledOpen !== undefined;
	const [internalOpen, setInternalOpen] = useState(false);
	const open = isControlled ? controlledOpen : internalOpen;
	// The portal stays mounted through the close tween, then unmounts.
	const [rendered, setRendered] = useState(false);
	const [anchor, setAnchor] = useState<{ top: number; left: number } | null>(
		null,
	);

	const openRef = useRef(false);
	const panelRef = useRef<HTMLDivElement | null>(null);
	const preLayersRef = useRef<HTMLDivElement | null>(null);
	const preLayerElsRef = useRef<HTMLElement[]>([]);
	const plusHRef = useRef<HTMLSpanElement | null>(null);
	const plusVRef = useRef<HTMLSpanElement | null>(null);
	const iconRef = useRef<HTMLSpanElement | null>(null);
	const textInnerRef = useRef<HTMLSpanElement | null>(null);
	const toggleBtnRef = useRef<HTMLButtonElement | null>(null);
	const [textLines, setTextLines] = useState<string[]>(["Menu", "Close"]);

	const openTlRef = useRef<gsap.core.Timeline | null>(null);
	const closeTweenRef = useRef<gsap.core.Tween | null>(null);
	const spinTweenRef = useRef<gsap.core.Tween | null>(null);
	const textCycleAnimRef = useRef<gsap.core.Tween | null>(null);
	const colorTweenRef = useRef<gsap.core.Tween | null>(null);
	const busyRef = useRef(false);
	const reducedMotionRef = useRef(false);

	openRef.current = open;

	useEffect(() => {
		reducedMotionRef.current =
			typeof window !== "undefined" &&
			window.matchMedia("(prefers-reduced-motion: reduce)").matches;
	}, []);

	const setOpenBoth = useCallback(
		(next: boolean) => {
			if (!isControlled) setInternalOpen(next);
			onOpenChange?.(next);
			if (next) onMenuOpen?.();
			else onMenuClose?.();
		},
		[isControlled, onOpenChange, onMenuOpen, onMenuClose],
	);

	const computeAnchor = useCallback(() => {
		const btn = toggleBtnRef.current;
		if (!btn) return null;
		const rect = btn.getBoundingClientRect();
		const vw = window.innerWidth;
		const vh = window.innerHeight;
		const width = Math.min(PANEL_WIDTH, vw - VIEWPORT_PAD * 2);
		let top: number;
		let left: number;
		if (placement === "right") {
			left = rect.right + PANEL_GAP;
			if (left + width > vw - VIEWPORT_PAD)
				left = Math.max(VIEWPORT_PAD, rect.left - width - PANEL_GAP);
			top = Math.max(VIEWPORT_PAD, rect.top);
		} else {
			left = Math.min(
				Math.max(VIEWPORT_PAD, rect.left),
				Math.max(VIEWPORT_PAD, vw - width - VIEWPORT_PAD),
			);
			top = rect.bottom + PANEL_GAP;
		}
		// Final position only: rest flush against the screen's left edge
		// instead of travelling right to sit beside/under the trigger.
		if (dockToLeftEdge) left = VIEWPORT_PAD;
		void vh;
		return { top, left };
	}, [placement, dockToLeftEdge]);

	// Keep an anchor inside the viewport using the mounted panel's size.
	// Used on open and on reposition so a later re-anchor can't drop the
	// flipped-up top (which shoved the panel towards the bottom).
	const flipIntoViewport = useCallback(
		(anchor: { top: number; left: number }) => {
			const panel = panelRef.current;
			if (!panel) return anchor;
			const rect = panel.getBoundingClientRect();
			const vw = window.innerWidth;
			const vh = window.innerHeight;
			let { top, left } = anchor;
			if (top + rect.height > vh - VIEWPORT_PAD) {
				top =
					placement === "right"
						? top
						: Math.max(VIEWPORT_PAD, vh - rect.height - VIEWPORT_PAD);
			}
			if (left + rect.width > vw - VIEWPORT_PAD) {
				left = Math.max(VIEWPORT_PAD, vw - rect.width - VIEWPORT_PAD);
			}
			return { top, left };
		},
		[placement],
	);

	/* ------------------------------------------------------------------ */
	/* GSAP setup (ported from the React Bits original)                    */
	/* ------------------------------------------------------------------ */

	const collectLayerEls = useCallback(() => {
		const preContainer = preLayersRef.current;
		const layers = preContainer
			? Array.from(preContainer.querySelectorAll<HTMLElement>(".sm-prelayer"))
			: [];
		preLayerElsRef.current = layers;
		return layers;
	}, []);

	const buildOpenTimeline = useCallback(() => {
		const panel = panelRef.current;
		const layers = preLayerElsRef.current;
		if (!panel) return null;

		openTlRef.current?.kill();
		if (closeTweenRef.current) {
			closeTweenRef.current.kill();
			closeTweenRef.current = null;
		}

		const itemEls = Array.from(panel.querySelectorAll(".sm-tool-labelwrap"));
		const sectionTitles = Array.from(
			panel.querySelectorAll(".sm-section-title"),
		);
		const footerEl = panel.querySelector(".sm-toolbox-footer");

		const offscreen = position === "left" ? -100 : 100;
		const layerStates = layers.map((el) => ({ el, start: offscreen }));
		const panelStart = offscreen;

		if (itemEls.length) gsap.set(itemEls, { yPercent: 140, rotate: 6 });
		if (sectionTitles.length) gsap.set(sectionTitles, { opacity: 0, y: 6 });
		if (footerEl) gsap.set(footerEl, { opacity: 0 });

		const tl = gsap.timeline({ paused: true });

		layerStates.forEach((ls, i) => {
			tl.fromTo(
				ls.el,
				{ xPercent: ls.start },
				{ xPercent: 0, duration: 0.5, ease: "power4.out" },
				i * 0.07,
			);
		});
		const lastTime = layerStates.length ? (layerStates.length - 1) * 0.07 : 0;
		const panelInsertTime = lastTime + (layerStates.length ? 0.08 : 0);
		const panelDuration = 0.65;
		tl.fromTo(
			panel,
			{ xPercent: panelStart },
			{ xPercent: 0, duration: panelDuration, ease: "power4.out" },
			panelInsertTime,
		);

		if (sectionTitles.length) {
			tl.to(
				sectionTitles,
				{
					opacity: 1,
					y: 0,
					duration: 0.45,
					ease: "power2.out",
					stagger: { each: 0.09, from: "start" },
				},
				panelInsertTime + panelDuration * 0.35,
			);
		}

		if (itemEls.length) {
			const itemsStart = panelInsertTime + panelDuration * 0.15;
			tl.to(
				itemEls,
				{
					yPercent: 0,
					rotate: 0,
					duration: 1,
					ease: "power4.out",
					stagger: { each: 0.055, from: "start" },
				},
				itemsStart,
			);
		}

		if (footerEl) {
			tl.to(
				footerEl,
				{
					opacity: 1,
					duration: 0.5,
					ease: "power2.out",
					onComplete: () => gsap.set(footerEl, { clearProps: "opacity" }),
				},
				panelInsertTime + panelDuration * 0.55,
			);
		}

		openTlRef.current = tl;
		return tl;
	}, [position]);

	const playOpen = useCallback(() => {
		if (busyRef.current) return;
		busyRef.current = true;
		const finish = () => {
			busyRef.current = false;
		};
		if (reducedMotionRef.current) {
			const panel = panelRef.current;
			if (panel) {
				gsap.set([panel, ...preLayerElsRef.current], {
					xPercent: 0,
					opacity: 1,
				});
				gsap.set(panel.querySelectorAll(".sm-tool-labelwrap"), {
					yPercent: 0,
					rotate: 0,
				});
				gsap.set(panel.querySelectorAll(".sm-section-title"), {
					opacity: 1,
					y: 0,
				});
				gsap.set(panel.querySelectorAll(".sm-toolbox-footer"), { opacity: 1 });
			}
			finish();
			return;
		}
		const tl = buildOpenTimeline();
		if (tl) {
			tl.eventCallback("onComplete", finish);
			tl.play(0);
		} else {
			finish();
		}
	}, [buildOpenTimeline]);

	const playClose = useCallback(() => {
		openTlRef.current?.kill();
		openTlRef.current = null;

		const panel = panelRef.current;
		const layers = preLayerElsRef.current;
		if (!panel) {
			setRendered(false);
			busyRef.current = false;
			return;
		}

		const resetItems = () => {
			const itemEls = Array.from(panel.querySelectorAll(".sm-tool-labelwrap"));
			if (itemEls.length) gsap.set(itemEls, { yPercent: 140, rotate: 6 });
			const sectionTitles = Array.from(
				panel.querySelectorAll(".sm-section-title"),
			);
			if (sectionTitles.length) gsap.set(sectionTitles, { opacity: 0, y: 6 });
			const footerEl = panel.querySelector(".sm-toolbox-footer");
			if (footerEl) gsap.set(footerEl, { opacity: 0 });
		};

		if (reducedMotionRef.current) {
			resetItems();
			setRendered(false);
			busyRef.current = false;
			return;
		}

		const all = [...layers, panel];
		closeTweenRef.current?.kill();
		const offscreen = position === "left" ? -100 : 100;
		closeTweenRef.current = gsap.to(all, {
			xPercent: offscreen,
			duration: 0.32,
			ease: "power3.in",
			overwrite: "auto",
			onComplete: () => {
				resetItems();
				busyRef.current = false;
				setRendered(false);
			},
		});
	}, [position]);

	const animateIcon = useCallback((opening: boolean) => {
		const icon = iconRef.current;
		if (!icon) return;
		spinTweenRef.current?.kill();
		if (reducedMotionRef.current) {
			gsap.set(icon, { rotate: opening ? 225 : 0 });
			return;
		}
		spinTweenRef.current = gsap.to(icon, {
			rotate: opening ? 225 : 0,
			duration: opening ? 0.8 : 0.35,
			ease: opening ? "power4.out" : "power3.inOut",
			overwrite: "auto",
		});
	}, []);

	const animateColor = useCallback(
		(opening: boolean) => {
			const btn = toggleBtnRef.current;
			if (!btn) return;
			colorTweenRef.current?.kill();
			if (changeMenuColorOnOpen && !reducedMotionRef.current) {
				const targetColor = opening ? openMenuButtonColor : menuButtonColor;
				colorTweenRef.current = gsap.to(btn, {
					color: targetColor,
					delay: 0.18,
					duration: 0.3,
					ease: "power2.out",
				});
			} else {
				gsap.set(btn, { color: menuButtonColor });
			}
		},
		[openMenuButtonColor, menuButtonColor, changeMenuColorOnOpen],
	);

	useEffect(() => {
		if (toggleBtnRef.current) {
			const targetColor =
				changeMenuColorOnOpen && openRef.current
					? openMenuButtonColor
					: menuButtonColor;
			gsap.set(toggleBtnRef.current, { color: targetColor });
		}
	}, [changeMenuColorOnOpen, menuButtonColor, openMenuButtonColor]);

	const animateText = useCallback((opening: boolean) => {
		const inner = textInnerRef.current;
		if (!inner) return;
		textCycleAnimRef.current?.kill();
		if (reducedMotionRef.current) {
			setTextLines([opening ? "Close" : "Menu"]);
			gsap.set(inner, { yPercent: 0 });
			return;
		}
		const currentLabel = opening ? "Menu" : "Close";
		const targetLabel = opening ? "Close" : "Menu";
		const cycles = 3;
		const seq = [currentLabel];
		let last = currentLabel;
		for (let i = 0; i < cycles; i++) {
			last = last === "Menu" ? "Close" : "Menu";
			seq.push(last);
		}
		if (last !== targetLabel) seq.push(targetLabel);
		seq.push(targetLabel);
		setTextLines(seq);

		gsap.set(inner, { yPercent: 0 });
		const lineCount = seq.length;
		const finalShift = ((lineCount - 1) / lineCount) * 100;
		textCycleAnimRef.current = gsap.to(inner, {
			yPercent: -finalShift,
			duration: 0.5 + lineCount * 0.07,
			ease: "power4.out",
		});
	}, []);

	/* ------------------------------------------------------------------ */
	/* Open / close state machine                                          */
	/* ------------------------------------------------------------------ */

	const focusActiveItem = useCallback(() => {
		const panel = panelRef.current;
		if (!panel) return;
		const rows = Array.from(
			panel.querySelectorAll<HTMLElement>(".sm-tool-row"),
		);
		const target = rows.find((r) => r.dataset.active === "true") ?? rows[0];
		target?.focus({ preventScroll: true });
	}, []);

	const openMenu = useCallback(() => {
		const next = computeAnchor();
		if (next) setAnchor(next);
		setRendered(true);
		setOpenBoth(true);
	}, [computeAnchor, setOpenBoth]);

	const closeMenu = useCallback(
		(returnFocus = true) => {
			if (!openRef.current && !rendered) return;
			setOpenBoth(false);
			// In controlled mode the parent flipping `open` drives the close
			// choreography via the sync effect below; run it here only otherwise.
			if (!isControlled) {
				animateIcon(false);
				animateColor(false);
				animateText(false);
				playClose();
			}
			if (returnFocus) {
				// Panel unmounts after the close tween; restore focus now so the
				// target survives (the button itself never unmounts).
				requestAnimationFrame(() =>
					toggleBtnRef.current?.focus({ preventScroll: true }),
				);
			}
		},
		[
			animateColor,
			animateIcon,
			animateText,
			isControlled,
			playClose,
			rendered,
			setOpenBoth,
		],
	);

	const toggleMenu = useCallback(() => {
		if (openRef.current) closeMenu(false);
		else {
			openMenu();
			if (!isControlled) {
				animateIcon(true);
				animateColor(true);
				animateText(true);
			}
		}
	}, [
		animateColor,
		animateIcon,
		animateText,
		closeMenu,
		isControlled,
		openMenu,
	]);

	// Controlled-mode sync: parent flips `open` -> run the same choreography.
	const prevOpenRef = useRef(open);
	useEffect(() => {
		const was = prevOpenRef.current;
		prevOpenRef.current = open;
		if (!isControlled || was === open) return;
		if (open) {
			// Anchor is computed below in the layout effect once rendered; the
			// open animation itself starts there. Icon/text need arming here.
			animateIcon(true);
			animateColor(true);
			animateText(true);
		} else if (rendered) {
			animateIcon(false);
			animateColor(false);
			animateText(false);
			playClose();
		}
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [open]);

	// Initial offscreen state + open choreography, once the portal mounts.
	useLayoutEffect(() => {
		if (!rendered || !open) return;
		const btn = toggleBtnRef.current;
		const next = computeAnchor();
		if (next) setAnchor(next);
		void btn;

		{
			const panel = panelRef.current;
			const plusH = plusHRef.current;
			const plusV = plusVRef.current;
			const icon = iconRef.current;
			const textInner = textInnerRef.current;
			if (!panel) return;

			const layers = collectLayerEls();
			const offscreen = position === "left" ? -100 : 100;
			gsap.set([panel, ...layers], { xPercent: offscreen, opacity: 1 });
			if (preLayersRef.current)
				gsap.set(preLayersRef.current, { xPercent: 0, opacity: 1 });
			if (plusH) gsap.set(plusH, { transformOrigin: "50% 50%", rotate: 0 });
			if (plusV) gsap.set(plusV, { transformOrigin: "50% 50%", rotate: 90 });
			if (icon) gsap.set(icon, { transformOrigin: "50% 50%" });
			if (textInner) gsap.set(textInner, { yPercent: 0 });
			if (toggleBtnRef.current)
				gsap.set(toggleBtnRef.current, { color: menuButtonColor });
		}

		// Flip the panel upward/leftward if it would overflow the viewport.
		if (panelRef.current) {
			setAnchor((prev) => {
				if (!prev) return prev;
				const flipped = flipIntoViewport(prev);
				if (flipped.top === prev.top && flipped.left === prev.left) return prev;
				return flipped;
			});
		}

		playOpen();
		const focusTimer = window.setTimeout(
			focusActiveItem,
			reducedMotionRef.current ? 0 : 120,
		);
		return () => {
			window.clearTimeout(focusTimer);
		};
		// Only on the open transition; anchor re-computation is handled by the
		// resize listener below.
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [rendered, open]);

	// Keep the anchored panel glued to the trigger while open.
	useEffect(() => {
		if (!open || !rendered) return;
		const reposition = (event?: Event) => {
			// Scrolling the panel's own content (.sm-panel-inner) doesn't move
			// the trigger; re-anchoring on it displaced the panel downwards.
			if (
				event?.type === "scroll" &&
				panelRef.current?.contains(event.target as Node)
			)
				return;
			const next = computeAnchor();
			if (next) setAnchor(flipIntoViewport(next));
		};
		window.addEventListener("resize", reposition);
		window.addEventListener("scroll", reposition, true);
		return () => {
			window.removeEventListener("resize", reposition);
			window.removeEventListener("scroll", reposition, true);
		};
	}, [open, rendered, computeAnchor, flipIntoViewport]);

	// When controlled externally and opened without openMenu(), mount the portal.
	useEffect(() => {
		if (open && !rendered) {
			setRendered(true);
		}
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [open]);

	/* ------------------------------------------------------------------ */
	/* Click-away + keyboard                                               */
	/* ------------------------------------------------------------------ */

	useEffect(() => {
		if (!closeOnClickAway || !open) return;
		const handleClickOutside = (event: MouseEvent) => {
			const target = event.target as Node;
			if (
				panelRef.current &&
				!panelRef.current.contains(target) &&
				toggleBtnRef.current &&
				!toggleBtnRef.current.contains(target)
			) {
				closeMenu(false);
			}
		};
		document.addEventListener("mousedown", handleClickOutside);
		return () => document.removeEventListener("mousedown", handleClickOutside);
	}, [closeOnClickAway, open, closeMenu]);

	const handlePanelKeyDown = (event: React.KeyboardEvent) => {
		const panel = panelRef.current;
		if (!panel) return;
		if (event.key === "Escape") {
			event.preventDefault();
			closeMenu(true);
			return;
		}
		if (
			event.key !== "ArrowDown" &&
			event.key !== "ArrowUp" &&
			event.key !== "Home" &&
			event.key !== "End"
		) {
			return;
		}
		const rows = Array.from(
			panel.querySelectorAll<HTMLElement>(".sm-tool-row"),
		);
		if (!rows.length) return;
		event.preventDefault();
		const current = rows.indexOf(document.activeElement as HTMLElement);
		let nextIndex: number;
		if (event.key === "Home") nextIndex = 0;
		else if (event.key === "End") nextIndex = rows.length - 1;
		else if (event.key === "ArrowDown")
			nextIndex = current < 0 ? 0 : (current + 1) % rows.length;
		else
			nextIndex =
				current < 0
					? rows.length - 1
					: (current - 1 + rows.length) % rows.length;
		rows[nextIndex]?.focus({ preventScroll: true });
	};

	const handleSelect = useCallback(
		(item: StaggeredMenuItem) => {
			onSelect?.(item);
			closeMenu(true);
		},
		[closeMenu, onSelect],
	);

	/* ------------------------------------------------------------------ */
	/* Render                                                              */
	/* ------------------------------------------------------------------ */

	const allSections: StaggeredMenuSection[] = sections?.length
		? sections
		: items.length
			? [{ items }]
			: [{ items: [] }];

	const preLayerColors = (() => {
		const raw = colors?.length ? colors.slice(0, 4) : ["#35353c", "#1e1e22"];
		const arr = [...raw];
		if (arr.length >= 3) {
			const mid = Math.floor(arr.length / 2);
			arr.splice(mid, 1);
		}
		return arr;
	})();

	const renderItem = (
		item: StaggeredMenuItem,
		indexInSection: number,
		sectionIndex: number,
	) => {
		const isActive =
			item.active ?? (activeId !== undefined && item.id === activeId);
		const content = (
			<>
				{item.icon ? (
					<span className="sm-tool-icon" aria-hidden="true">
						{item.icon}
					</span>
				) : null}
				<span className="sm-tool-text">
					<span className="sm-tool-labelwrap">
						<span className="sm-tool-label">{item.label}</span>
					</span>
					{item.description ? (
						<span className="sm-tool-labelwrap">
							<span className="sm-tool-description">{item.description}</span>
						</span>
					) : null}
				</span>
				<span className="sm-tool-trailing">
					{isActive ? (
						<span className="sm-tool-active-mark" aria-hidden="true">
							<Check size={13} strokeWidth={2.5} />
						</span>
					) : null}
					{item.shortcut ? (
						<kbd className="sm-tool-kbd">{item.shortcut}</kbd>
					) : null}
				</span>
			</>
		);
		const key = `${item.id ?? item.label}-${sectionIndex}-${indexInSection}`;
		const commonProps = {
			className: `sm-tool-row${isActive ? " is-active" : ""}`,
			"data-active": isActive ? "true" : undefined,
			"aria-checked": isActive,
			role: "menuitemradio" as const,
			"aria-label": item.ariaLabel ?? item.label,
		};
		if (onSelect) {
			return (
				<li key={key} className="sm-tool-rowwrap">
					<button
						type="button"
						{...commonProps}
						onClick={() => handleSelect(item)}
					>
						{content}
					</button>
				</li>
			);
		}
		return (
			<li key={key} className="sm-tool-rowwrap">
				<a
					{...commonProps}
					href={item.link ?? "#"}
					onClick={() => closeMenu(false)}
				>
					{content}
				</a>
			</li>
		);
	};

	const panelId = "staggered-menu-panel";

	const portal = rendered
		? createPortal(
				<div
					className="sm-portal"
					style={
						anchor
							? {
									top: anchor.top,
									left: anchor.left,
									width: Math.min(
										PANEL_WIDTH,
										window.innerWidth - VIEWPORT_PAD * 2,
									),
								}
							: { top: -9999, left: -9999, width: PANEL_WIDTH }
					}
					aria-hidden={!open}
				>
					<div ref={preLayersRef} className="sm-prelayers" aria-hidden="true">
						{preLayerColors.map((c, i) => (
							<div key={i} className="sm-prelayer" style={{ background: c }} />
						))}
					</div>
					<div
						id={panelId}
						ref={panelRef}
						className={`staggered-menu-panel${panelClassName ? ` ${panelClassName}` : ""}`}
						// biome-ignore lint/a11y/useSemanticElements: a native <dialog> would fight the GSAP transform choreography and portal anchoring; role="dialog" carries the same semantics here.
						role="dialog"
						aria-label={title}
						onKeyDown={handlePanelKeyDown}
					>
						<div className="sm-panel-inner">
							<div className="sm-toolbox-head">
								<div className="sm-toolbox-headtext">
									<h3 className="sm-toolbox-title">{title}</h3>
									{subtitle ? (
										<p className="sm-toolbox-subtitle">{subtitle}</p>
									) : null}
								</div>
								<span className="sm-toolbox-count" aria-hidden="true">
									{allSections.reduce((n, s) => n + s.items.length, 0)} tools
								</span>
							</div>

							{allSections.map((section, si) => (
								<section
									key={si}
									className="sm-tool-section"
									aria-label={section.title}
								>
									{section.title ? (
										<h4 className="sm-section-title">
											{displayItemNumbering ? (
												<span className="sm-section-index">
													{String(si + 1).padStart(2, "0")}
												</span>
											) : null}
											<span>{section.title}</span>
										</h4>
									) : null}
									<ul className="sm-panel-list">
										{section.items.length ? (
											section.items.map((it, idx) => renderItem(it, idx, si))
										) : (
											<li className="sm-tool-rowwrap" aria-hidden="true">
												<span className="sm-tool-row">
													<span className="sm-tool-text">
														<span className="sm-tool-labelwrap">
															<span className="sm-tool-label">No tools</span>
														</span>
													</span>
												</span>
											</li>
										)}
									</ul>
								</section>
							))}

							{footer ? (
								<div className="sm-toolbox-footer">{footer}</div>
							) : null}
						</div>
					</div>
				</div>,
				document.body,
			)
		: null;

	const showTriggerTextCycle = triggerLabel === undefined;

	return (
		<>
			<div
				className={`${className ? `${className} ` : ""}staggered-menu-wrapper`}
				style={{ ["--sm-accent" as string]: accentColor }}
				data-position={position}
				data-placement={placement}
				data-open={open || undefined}
			>
				<button
					ref={toggleBtnRef}
					className="sm-toggle"
					aria-label={open ? "Close tools menu" : "Open tools menu"}
					aria-expanded={open}
					aria-haspopup="dialog"
					aria-controls={panelId}
					onClick={toggleMenu}
					type="button"
					title={open ? "Close Toolbox" : "Open Toolbox"}
				>
					{triggerIcon ? (
						<span className="sm-toggle-icon" aria-hidden="true">
							{triggerIcon}
						</span>
					) : null}
					{showTriggerTextCycle ? (
						<span className="sm-toggle-textWrap" aria-hidden="true">
							<span ref={textInnerRef} className="sm-toggle-textInner">
								{textLines.map((l, i) => (
									<span className="sm-toggle-line" key={i}>
										{l}
									</span>
								))}
							</span>
						</span>
					) : (
						<span className="sm-toggle-label" aria-hidden="false">
							{triggerLabel}
						</span>
					)}
					{triggerMeta ? (
						<span className="sm-toggle-meta" aria-hidden="true">
							{triggerMeta}
						</span>
					) : null}
					<span ref={iconRef} className="sm-icon" aria-hidden="true">
						<span ref={plusHRef} className="sm-icon-line" />
						<span ref={plusVRef} className="sm-icon-line sm-icon-line-v" />
					</span>
				</button>
			</div>
			{portal}
		</>
	);
};

export default StaggeredMenu;
