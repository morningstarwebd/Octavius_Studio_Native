"use client";

/**
 * editor.tsx â€” engine-first editor shell
 *
 * This file now bootstraps the editor from the new engine only.
 * A thin engine-backed compatibility adapter is kept for un-migrated
 * consumers inside the app.
 */

// Load @fontsource fonts â€” lazy so they don't block initial render.
// The CSS is injected after the editor shell has painted.
import("./data/font-imports");

import {
	useEffect,
	useLayoutEffect,
	useMemo,
	useRef,
	useState,
	useCallback,
	createContext,
	useContext,
} from "react";
import { createPortal } from "react-dom";
import { audioDataManager } from "./player/lib/audio-data";
import { useAudioMeterFeed } from "./player/lib/use-audio-meter-feed";
import { getRMS, toDecibel, range, clamp } from "./player/items/audio-bars/audio-utils";
import { selectFps } from "./engine/selectors";
import type { ReactNode, RefObject } from "react";
import { BrowserAgentWindow } from "@/features/browser-agent";

// Engine
import { EngineProvider } from "./engine/engine-provider";
import {
	PanelVisibilityProvider,
	usePanelVisibility,
} from "./panel-visibility-context";
import { MaskDrawingProvider } from "./panels/mask-drawing-context";
import { HSLEyedropperProvider } from "./panels/hsl-eyedropper-context";
import {
	engineStore,
	createEmptyProject,
	type Project,
	type Clip,
} from "./engine/engine-core";
import { normalizeAdjustmentEffects } from "./engine/adjustment-effects";
import { setPlayhead, setScroll, setSelection, setZoom, setGlobalGrading, updateUpload, removeUpload } from "./engine/commands";
import { nativeFileUrl } from "./bridge/native-asset-url";
// Engine is the single source of truth for project state

// Color Grading Engine initialization
import { createGradingEngine } from "./render/color-grading-engine";
import {
	isLumetriColorParams,
	createLumetriColorParams,
} from "./engine/lumetri-types";

/**
 * Initialize the grading engine on boot
 * Called once when editor loads
 */
let gradingEngineInitialized = false;

async function initializeGradingEngine(): Promise<boolean> {
	if (gradingEngineInitialized) return true;

	try {
		const canvas = document.createElement("canvas");
		canvas.width = 1920;
		canvas.height = 1080;

		const engine = createGradingEngine({
			width: 1920,
			height: 1080,
			enableFloatTextures: true,
			enableLinearProcessing: true,
		});

		const success = await engine.initialize(canvas);
		if (success) {
			gradingEngineInitialized = true;
			console.log("âœ… Color Grading Engine initialized");
		}
		return success;
	} catch (error) {
		console.error("âŒ Failed to initialize grading engine:", error);
		return false;
	}
}

/**
 * Validate and fix Lumetri params in all clips
 * Returns cleaned project with validated Lumetri
 */
function validateProjectLumetri(project: Project): Project {
	const validatedClips = { ...project.clips };
	let hasChanges = false;

	for (const [clipId, clip] of Object.entries(validatedClips)) {
		const appliedEffects = clip.appliedEffects || [];
		const lumetriEffect = appliedEffects.find(
			(e) => e.kind === "lumetri-color",
		);

		if (lumetriEffect && lumetriEffect.params) {
			if (!isLumetriColorParams(lumetriEffect.params)) {
				// Reset invalid Lumetri to defaults
				const defaultLumetri = createLumetriColorParams();
				lumetriEffect.params = defaultLumetri;
				hasChanges = true;
				console.log(`[Editor] Fixed invalid Lumetri in clip ${clipId}`);
			}
		}
	}

	return hasChanges ? { ...project, clips: validatedClips } : project;
}

// Store + hooks
import useDataState from "./store/use-data-state";
import useLayoutStore from "./store/use-layout-store";
import useTimelineEvents from "./hooks/use-timeline-events";
import { useShortcut } from "./hooks/use-shortcuts";
import { useMarkerShortcuts } from "./panels/timeline-markers";

// Native transport surface (GATE 1.2). Read-only observer of the Rust playback
// clock; a no-op outside the Tauri shell, so the web editor is unaffected.
import {
	installNativeTransport,
	uninstallNativeTransport,
} from "./player/native-transport";
// W7.1: routes transport intents to the Rust engine and lets its clock own the
// playhead. Also a no-op outside the Tauri shell.
import {
	installNativeTransportDriver,
	uninstallNativeTransportDriver,
} from "./player/native-transport-driver";
import { readNativePlayheadMs } from "./player/native-playhead-anchor";
// Native program-monitor surface (GATE 1.3). Read-only observer of the Rust
// render loop's `octavius://preview-frame`; a no-op outside the Tauri shell.
import {
	installNativePreview,
	uninstallNativePreview,
} from "./player/native-preview";
import { startNativePreviewAlwaysOn } from "./player/native-preview-always-on";
// Lock 3 revision mirror (plan V2 Phase 1 REMAIN). Read-only subscriber to
// the shell's `octavius://project-changed`; a no-op outside the shell.
import {
	installNativeRevisionMirror,
	subscribeNativeProjectChanged,
} from "./bridge/native-revision-mirror";
import { noteNativeProjectRevision } from "./player/native-preview-revision";
import { refreshNativeHistoryState } from "./bridge/native-history-state";
import { isNativeShell, reportBootReady } from "./bridge/native-event-bridge";
import { nativePersistenceClient } from "./bridge/native-persistence-client";
// Phase 9 wiring. Routes audio-transport intents to the native cpal sink
// alongside the video transport; a no-op outside the Tauri shell.
import {
	installNativeAudioDriver,
	uninstallNativeAudioDriver,
} from "./player/native-audio-driver";

// Layout
import {
	ResizableHandle,
	ResizablePanel,
	ResizablePanelGroup,
} from "@/components/ui/resizable";
import PanelAnimationLayer, {
	registerPanelRef,
	settleLayoutNow,
	sweepGenieTransientStyles,
	restoreGenieTransientStyles,
	waitForGeometryStable,
} from "./panels/panel-animation-layer";
import { useIsRevealing } from "./panel-visibility-context";
import {
	computeExpandedRect,
	runShellExpand,
	prefersReducedMotion as prefersReducedMotionExpand,
	PANEL_CONTENT_REVEAL_AT_MS,
} from "./panels/panel-expand-animation";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useIsLargeScreen } from "@/hooks/use-media-query";
import { cn } from "@/lib/utils";

// Feature components
import Timeline from "./timeline";
import Scene from "./scene";
import { SceneRef } from "./scene/scene.types";
import Navbar from "./navbar";


import ControlItemHorizontal from "./control-item-horizontal";
import CropModal from "./crop-modal/crop-modal";
import DragOverlay from "./drag-overlay";
import PointerMediaDragLayer from "./drag/pointer-media-drag-layer";
import MenuList from "./menu-list";
import FloatingControl from "./control-item/floating-controls/floating-control";
import VideoScopesPanel from "./panels/video-scopes-panel";
import ColorWorkspace from "./panels/color-workspace";
import { AIPanel } from "./ai/ui/ai-panel";
import { useEngineSelector, useEngineDispatch } from "./engine/engine-provider";
import MediaToolbar from "./media-toolbar";
import ProjectPanel from "./panels/project-panel";
import EffectControlsPanel from "./panels/effect-controls-panel";
import TextPropertiesPanel from "./panels/text-properties-panel";
import SubtitlePanel from "./panels/subtitle-panel";
import TransitionPanel from "./panels/transition-panel";
import SourceControlPanel from "./panels/source-control-panel";
import { RotoscopeMount } from "./panels/rotoscope";
import RotoscopePanel from "./panels/rotoscope/rotoscope-panel";
import { selectRotoscopePanelOpen, selectActiveClip, selectSelection } from "./engine/selectors";
import { setRotoscopePanelOpen, setShowVideoScopes } from "./engine/commands";
import { AudioGraphMount } from "./panels/audio-graph-mount";
// Dev/test-only: dynamically imported so the test-harness code (which
// pulls in the audio measurement utilities, fixtures, and the entire
// audio-effect graph compiler) is NOT included in the production editor
// bundle. The dynamic import returns a no-op in production builds.
async function maybeMountAudioTestApi(): Promise<void> {
  if (typeof window === "undefined") return;
  if ((window as any).__audioTest) return;
  // Only attempt the mount in dev mode, when forced by the Playwright
  // harness, or when the user passes ?audioTest=1 in the URL.
  const dev = (() => {
    try { return (import.meta as any)?.env?.DEV === true; } catch { return false; }
  })();
  const forced = (window as any).__AUDIO_TEST__ === true;
  const qp = new URLSearchParams(window.location.search).get("audioTest") === "1";
  if (!dev && !forced && !qp) return;
  try {
    const mod = await import("./audio/test-harness/mount");
    mod.maybeMountAudioTestApi();
  } catch (e) {
    // Best-effort: test harness is optional.
    console.warn("[audioTest] mount skipped:", e);
  }
}
import EditingToolbar from "./editing-toolbar";
import DecibelMeter from "./timeline/decibel-meter";

// Fonts
import { loadFonts, toFontData, normalizePersistedFonts } from "./utils/fonts";
import type { FontData } from "./engine/engine-core";
import { SECONDARY_FONT, SECONDARY_FONT_URL } from "./constants/constants";
import { FONTS } from "./data/fonts";

// â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
// Project persistence

const PROJECT_STORAGE_KEY = "acs_project_v1";

// Serializing the whole project + localStorage.setItem is synchronous
// main-thread work proportional to project size. It must NOT run on every
// dispatch (the store notifies ~10x/sec during playback and per mousemove
// during drags) â€” coalesce to at most one save per idle window, and flush
// on tab hide/close so nothing is lost.
const PROJECT_SAVE_DEBOUNCE_MS = 800;

function saveProjectToStorage(project: Project): void {
	try {
		localStorage.setItem(PROJECT_STORAGE_KEY, JSON.stringify(project));
	} catch {
		// storage unavailable / quota exceeded
	}
}

function loadProjectFromStorage(): Project {
	try {
		const raw = localStorage.getItem(PROJECT_STORAGE_KEY);
		if (!raw) return createEmptyProject();

		const parsed = JSON.parse(raw) as Partial<Project>;
		if (
			parsed &&
			typeof parsed === "object" &&
			parsed.clips &&
			parsed.tracks &&
			parsed.sequences
		) {
			const rootSeqId =
				parsed.rootSequenceId || Object.keys(parsed.sequences || {})[0];
			const seq = rootSeqId ? parsed.sequences?.[rootSeqId] : null;

			if (!rootSeqId || !seq) {
				console.log("Invalid project in storage, creating empty");
				return createEmptyProject();
			}

		// Filter out uploads that no longer point at anything resolvable.
		//
		// Native import writes an asset-protocol URL plus `nativePath`, so the
		// identity to test is `nativePath`, not the URL scheme. A `blob:` string
		// alone means a row created by the retired browser import pipeline: the
		// object URL died with the document and there is no file behind it, so
		// keeping it only produces a panel entry that cannot play.
		//
		// Synthetic canvas-generated items (adjustment layers, color mattes) are
		// still dropped — they have no file to point at by design.
		const validUploads = (parsed.uploads || []).filter((upload) => {
			if (!upload.objectUrl) return false;
			if (upload.type === "adjustment" || upload.type === "colormatte") return false;
			if (upload.nativePath) return true;
			return !upload.objectUrl.startsWith("blob:");
		});
		// assetId → native path, so a clip can be rescued from a stale `blob:`
		// src by re-pointing it at the row's real file. This is what the old
		// `!src.startsWith("blob:")` test got wrong: it deleted every clip whose
		// src happened to be a blob string, even when its media still existed.
		const nativePathByAssetId = new Map<string, string>();
		for (const upload of validUploads) {
			if (upload.nativePath) nativePathByAssetId.set(upload.id, upload.nativePath);
		}

		// Clear clips that reference invalid upload URLs or are adjustment/colormatte
		const validClipIds = new Set<string>();
		const validClips = { ...parsed.clips };
		for (const [clipId, clip] of Object.entries(validClips)) {
			const clipAny = clip as any;
			// Remove adjustment and color matte clips — they are synthetic
			if (clipAny?.type === "adjustment" || clipAny?.type === "colormatte") {
				delete validClips[clipId];
				continue;
			}
			const src = clipAny?.details?.src || clipAny?.metadata?.previewUrl;
			// Re-point a stale blob src at the media's real stored file.
			const nativePath = clipAny?.assetId ? nativePathByAssetId.get(clipAny.assetId) : undefined;
			if (nativePath && typeof src === "string" && src.startsWith("blob:")) {
				const resolved = nativeFileUrl(nativePath);
				clipAny.details = { ...clipAny.details, src: resolved };
				clipAny.metadata = { ...clipAny.metadata, previewUrl: resolved };
				validClipIds.add(clipId);
			} else if (src && !src.startsWith("blob:")) {
				validClipIds.add(clipId);
			} else {
				delete validClips[clipId];
			}
		}

		// Drop media-library rows that no longer point at a real file.
		//
		// `MediaAsset` has no `url`/`src` field, so the previous filter compared
		// two fields that are never written and discarded every row — the media
		// library silently emptied itself on every reload. The identity is
		// `nativePath` (a file in project storage) or `sourceUrl` (a remote clip).
		const validMediaAssets = (parsed.mediaAssets || []).filter(
			(asset: any) => {
				if (!asset) return false;
				const identity = asset.nativePath || asset.sourceUrl;
				if (!identity) return false;
				return !String(identity).startsWith("blob:");
			},
		);

			// Backfill canonical appliedEffects from legacy details adjustments
			for (const [clipId, clip] of Object.entries(validClips)) {
				if (clip) validClips[clipId] = normalizeAdjustmentEffects(clip as Clip);
			}

			// Self-heal poisoned timeline state: no clip may have NaN/Infinity/negative display
			// (e.g., Pexels ingestion with malformed duration). Repair in place so the
			// project recovers without losing the underlying media asset.
			for (const [clipId, clip] of Object.entries(validClips)) {
				if (!clip) continue;
				const disp = (clip as any).display as { from: number; to: number } | undefined;
				const fromOk = disp && Number.isFinite(disp.from) && disp.from >= 0;
				const toOk = disp && Number.isFinite(disp.to) && disp.to > (disp.from ?? 0);
				if (!fromOk || !toOk) {
					const durMs = (() => {
						const raw = (clip as any).details?.duration as unknown;
						if (typeof raw === "number" && Number.isFinite(raw) && raw > 0) return raw * 1000;
						const t = (clip as any).trim;
						if (t && Number.isFinite(t.from) && Number.isFinite(t.to) && t.to > t.from) return t.to - t.from;
						return 5000;
					})();
					const safeFrom = fromOk ? (disp as any).from : 0;
					(clip as any).display = { from: safeFrom, to: safeFrom + durMs };
					const trim = (clip as any).trim as { from: number; to: number } | undefined;
					if (!trim || !Number.isFinite(trim.from) || !Number.isFinite(trim.to) || trim.to <= trim.from) {
						(clip as any).trim = { from: 0, to: durMs };
					}
				}
			}

			// Migrate legacy multiplier volumes (old Effect Controls wrote 0-2
			// and the extracted-audio creator wrote volume:1). Percent
			// canonical is 100 = unity, 0 = mute. Heuristic: v in (0,2] is a
			// multiplier — dominant legacy case 1 = 100% (creator) and
			// 0.5/1.5 etc from the old slider. Percent 1%/2% are inaudible
			// anyway, so promoting them is safe; 0 stays mute (extraction-
			// muted video contract).
			for (const clip of Object.values(validClips) as Clip[]) {
				const raw = (clip as unknown as { details?: Record<string, unknown> })?.details?.volume as unknown;
				if (typeof raw === "number" && raw > 0 && raw <= 2) {
					(clip as unknown as { details: Record<string, unknown> }).details.volume = Math.round(raw * 100);
				}
			}

			const defaultUi = createEmptyProject().ui;
			const parsedUi = (parsed.ui as unknown as Record<string, unknown>) || {};
			const parsedGuides = (parsedUi.guides as unknown as Record<string, unknown>) || {};
			const mergedGuides = {
				...defaultUi.guides,
				...(parsedGuides as object),
				composition: {
					...defaultUi.guides.composition,
					...((parsedGuides.composition as Record<string, unknown>) || {}),
				},
				aspectRatio: {
					...defaultUi.guides.aspectRatio,
					...((parsedGuides.aspectRatio as Record<string, unknown>) || {}),
				},
				safeZone: {
					...defaultUi.guides.safeZone,
					...((parsedGuides.safeZone as Record<string, unknown>) || {}),
					visibleKinds: {
						...defaultUi.guides.safeZone.visibleKinds,
						...((((parsedGuides.safeZone as Record<string, unknown>)?.visibleKinds as Record<string, unknown>) || {})),
					},
				},
				customOverlay: {
					...defaultUi.guides.customOverlay,
					...((parsedGuides.customOverlay as Record<string, unknown>) || {}),
				},
			};
			// Normalize persisted font entries to canonical FontData (legacy
			// family-keyed rows + redundant compactFonts collapse here).
			return {
				...createEmptyProject(),
				...parsed,
				fonts: normalizePersistedFonts(
					parsed.fonts as Array<Partial<FontData> & { family?: string }>
				),
				rootSequenceId: rootSeqId,
				uploads: validUploads,
				clips: validClips,
				mediaAssets: validMediaAssets,
				ui: { ...defaultUi, ...(parsedUi as object), guides: mergedGuides },
				globalGrading: parsed.globalGrading || { enabled: false, params: {} },
				compactFonts: undefined,
			} as Project;
		}
		return createEmptyProject();
	} catch (e) {
		console.log("Failed to load project, creating empty");
		return createEmptyProject();
	}
}

// LegacyStateAdapter is now imported from engine/legacy-state-adapter.ts

// â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
// Fullscreen context

interface FullscreenCtx {
	fullscreenPanel: string | null;
	setFullscreenPanel: (p: string | null) => void;
}
const FullscreenContext = createContext<FullscreenCtx>({
	fullscreenPanel: null,
	setFullscreenPanel: () => {},
});
const useFullscreen = () => useContext(FullscreenContext);

interface PanelSelectionCtx {
	selectedPanel: string | null;
	setSelectedPanel: (p: string | null) => void;
}
const PanelSelectionContext = createContext<PanelSelectionCtx>({
	selectedPanel: null,
	setSelectedPanel: () => {},
});
export const usePanelSelection = () => useContext(PanelSelectionContext);

function FullscreenProvider({ children }: { children: ReactNode }) {
	const [fullscreenPanel, setFullscreenPanel] = useState<string | null>(null);
	const [selectedPanel, setSelectedPanel] = useState<string | null>(null);

	// Registered in the central shortcut registry (visible in Help → Keyboard Shortcuts).
	useShortcut("Escape", () => setFullscreenPanel(null), {
		description: "Exit fullscreen panel",
	});
	return (
		<FullscreenContext.Provider value={{ fullscreenPanel, setFullscreenPanel }}>
			<PanelSelectionContext.Provider
				value={{ selectedPanel, setSelectedPanel }}
			>
				{children}
			</PanelSelectionContext.Provider>
		</FullscreenContext.Provider>
	);
}

const FLOATING_PANEL_IDS: ReadonlySet<string> = new Set([
	"sidepanel", // Transition / Keyframes
	"timeline",  // Timeline
	"scene",     // Preview
	"source",    // Source Control
	"project",   // Media Panel
]);
function getPanelExpansionLayer(): HTMLElement | null {
	if (typeof document === "undefined") return null;
	let el = document.getElementById("panel-expansion-layer") as HTMLElement | null;
	if (el) return el;
	el = document.createElement("div");
	el.id = "panel-expansion-layer";
	// No containing-block styles — fixed children resolve to viewport.
	// Keep out of layout flow; children are position:fixed with own z-index.
	document.body.appendChild(el);
	return el;
}
type SidePanelPhase = "idle" | "expanding" | "expanded" | "collapsing";

function ResizablePanelWrapper({
	id,
	children,
	className,
	rounded,
}: {
	id: string;
	children: ReactNode;
	className?: string;
	rounded?: boolean;
}) {
	const { fullscreenPanel, setFullscreenPanel } = useFullscreen();
	const { selectedPanel, setSelectedPanel } = usePanelSelection();
	const isFullscreen = fullscreenPanel === id;
	const isAnyFullscreen = fullscreenPanel !== null;
	const isSelected = selectedPanel === id;
	const isFloating = FLOATING_PANEL_IDS.has(id);

	const wrapperRef = useRef<HTMLDivElement>(null);
	const placeholderRef = useRef<HTMLDivElement>(null);
	const animRef = useRef<Animation | null>(null);
	const compactRectRef = useRef<DOMRect | null>(null);
	const flightOriginRef = useRef<DOMRect | null>(null);
	const timeoutsRef = useRef<number[]>([]);
	const lastCollapseAtRef = useRef<number>(0);
	const sweepRestoreRef = useRef<(() => void) | null>(null);
	const COLLAPSE_GRACE_MS = 400;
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
		[id, setSelectedPanel],
	);

	// Invalidate cached docked rect whenever any panel visibility changes, the
	// window resizes, or react-resizable-panels commits a new layout — the next
	// expand must measure live, never reuse a stale slot.
	// Must NOT invalidate the active flight's immutable origin.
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
		// Re-entrancy guard — synchronous, not state-dependent. Prevents the
		// second click of a double-click from seeing a stale phase="idle"
		// closure and starting a second competing flight.
		if (isTogglingRef.current) return;
		// Ignore dblclicks that bubbled from interactive children (asset/effect cards etc.)
		if (e) {
			const target = e.target as HTMLElement;
			if (target.closest("[data-no-panel-toggle]")) return;
		}
		// Grace window after a collapse: prevents the second click of a scrim/close-button
		// double-click from immediately re-expanding (close → instant snap → dblclick lands
		// on the docked panel). See useEffect collapse below that stamps lastCollapseAtRef.
		if (Date.now() - lastCollapseAtRef.current < COLLAPSE_GRACE_MS) return;
		if (!isFloating) {
			setFullscreenPanel(isFullscreen ? null : id);
			return;
		}
		const curPhase = phaseRef.current;
		if (curPhase === "expanding" || curPhase === "collapsing") return;
		if (curPhase === "idle") {
			const el = wrapperRef.current;
			if (!el) { setFullscreenPanel(id); return; }
			if (prefersReducedMotionExpand()) { setFullscreenPanel(id); setPhaseSync("expanded"); return; }
			// GEOMETRY LOCK — the universal invariant: expansion must never
			// originate from a rect that was captured before the docked layout
			// finished committing. waitForGeometryStable returns only when this
			// panel's left/top/width/height have been identical (within epsilon)
			// across consecutive frames — covering hide/show FLIPs, flex-basis
			// transitions, ResizeObserver commits, nested group recalculation,
			// and drag-resize alike. Panel-agnostic by construction.
			isTogglingRef.current = true;
			phaseRef.current = "expanding";
			await waitForGeometryStable(el);
			// If another toggle completed while we were waiting, abort.
			if (phaseRef.current !== "expanding") { isTogglingRef.current = false; return; }
			// Verify the element is still mounted and trustworthy after the wait.
			if (!wrapperRef.current) { isTogglingRef.current = false; phaseRef.current = "idle"; return; }
			// F5: after settling, sweep any lingering Genie transforms and force layout.
			try {
				sweepRestoreRef.current?.();
				sweepRestoreRef.current = null;
				const restore = sweepGenieTransientStyles(el);
				sweepRestoreRef.current = restore;
			} catch { /* ignore sweep failures */ }
			void el.offsetWidth;
			const r = el.getBoundingClientRect();
			// Degenerate rect (post-sweep) → instant expand, no mispositioned flight.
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
			// Collapse is instant and handled by the effect below — this just clears the fullscreen flag.
			// The effect will stamp the grace window and restore the sweep.
			setFullscreenPanel(null);
		}
	}, [id, isFloating, isFullscreen, setFullscreenPanel, setPhaseSync]);

	// Keep ref in sync with state — effects that call setPhase directly must also update the ref.
	useEffect(() => {
		phaseRef.current = phase;
		// Once React has committed the new phase, the synchronous re-entrancy guard can be released.
		if (phase !== "expanding") isTogglingRef.current = false;
	}, [phase]);

	// Reduced-motion: keep phase in sync with intent, no animation.
	useEffect(() => {
		if (!isFloating) return;
		if (prefersReducedMotionExpand()) {
			if (isFullscreen && phase === "idle") { setPhaseSync("expanded"); setContentHidden(false); setScrimVisible(true); }
			if (!isFullscreen && phase === "expanded") { setPhaseSync("idle"); setContentHidden(false); setScrimVisible(false); }
		}
	}, [isFloating, isFullscreen, phase, setPhaseSync]);

	// Expanding â€” shell travels to the centered rect; scrim fades; content unfolds in the last ~180ms.
	useLayoutEffect(() => {
		if (!isFloating || phase !== "expanding") return;
		const el = wrapperRef.current;
		if (!el) { setPhaseSync("expanded"); setContentHidden(false); return; }
		let cancelled = false;
		let scrimTimer: number | null = null;
		(async () => {
			// Wait for the *placeholder's* geometry to be stable — it is the dock slot after the hide/show commit.
			const phForWait = placeholderRef.current;
			if (phForWait) {
				try { await waitForGeometryStable(phForWait); } catch {}
			} else {
				try { await waitForGeometryStable(el); } catch {}
			}
			if (cancelled || phaseRef.current !== "expanding") return;
			// Placeholder-authoritative: after layout is settled, the live placeholder is the dock slot.
			let fromRect: DOMRect;
			const phLive = placeholderRef.current;
			if (phLive) {
				const st = await waitForGeometryStable(phLive);
				const phRectLive = st ?? phLive.getBoundingClientRect();
				if (phRectLive.width >= 8 && phRectLive.height >= 8) {
					fromRect = new DOMRect(phRectLive.x, phRectLive.y, phRectLive.width, phRectLive.height);
					compactRectRef.current = fromRect;
					// Keep the fixed shell's render geometry in sync with the authoritative placeholder.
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
			// (legacy drift check removed — placeholder-authoritative path above handles it)
		// Shell: animate layout geometry live — children reflow at natural scale, never bitmap-scaled.
		// Prime at the compact rect, then flight to the expanded rect.
		const toRect = computeExpandedRect(id);
		// Settle any FLIP that started between toggle() and this commit (React
		// may have flushed a concurrent visibility mutation in between).
		try { settleLayoutNow(); } catch { /* ignore */ }
		// F5 post-commit verification: after the wrapper is already `position:fixed`
		// (via floatingInline + fullscreenCls), its getBoundingClientRect must
		// equal the primed inline rect if the containing block is truly the
		// viewport. If it diverges, a Genie/FLIP transform landed between
		// toggle() and this commit — self-heal by sweeping again and
		// re-priming from the true live rect rather than applying an offset.
		el.style.left = `${fromRect.left}px`;
		el.style.top = `${fromRect.top}px`;
		el.style.width = `${fromRect.width}px`;
		el.style.height = `${fromRect.height}px`;
		el.getBoundingClientRect();
		{
			const actual = el.getBoundingClientRect();
			if (Math.abs(actual.left - fromRect.left) > 2 || Math.abs(actual.top - fromRect.top) > 2 || Math.abs(actual.width - fromRect.width) > 2 || Math.abs(actual.height - fromRect.height) > 2) {
				try {
					const extraRestore = sweepGenieTransientStyles(el);
					const prevRestore = sweepRestoreRef.current;
					sweepRestoreRef.current = () => {
						try { extraRestore(); } catch { /* ignore */ }
						try { prevRestore?.(); } catch { /* ignore */ }
					};
				} catch { /* ignore */ }
				const live = el.getBoundingClientRect();
				if (live.width >= 8 && live.height >= 8 && (Math.abs(live.left - fromRect.left) > 2 || Math.abs(live.top - fromRect.top) > 2 || Math.abs(live.width - fromRect.width) > 2 || Math.abs(live.height - fromRect.height) > 2)) {
					if (process.env.NODE_ENV !== "production") {
						// eslint-disable-next-line no-console
						console.debug("[expand-verify] self-healed fixed containing-block", {
							panel: id,
							expected: { left: fromRect.left, top: fromRect.top, w: fromRect.width, h: fromRect.height },
							actualBefore: { left: actual.left, top: actual.top, w: actual.width, h: actual.height },
							live: { left: live.left, top: live.top, w: live.width, h: live.height },
						});
					}
					fromRect = live;
					compactRectRef.current = live;
					flightOriginRef.current = new DOMRect(live.x, live.y, live.width, live.height);
					el.style.left = `${live.left}px`;
					el.style.top = `${live.top}px`;
					el.style.width = `${live.width}px`;
					el.style.height = `${live.height}px`;
					el.getBoundingClientRect();
				}
			}
		}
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
		// Content stays clipped/hidden until the shell is sufficiently established,
		// then unfolds (opacity + translateY + clip) in the final stretch.
			queueTimeout(() => setContentHidden(false), PANEL_CONTENT_REVEAL_AT_MS);
		})();
		return () => { cancelled = true; if (scrimTimer) window.clearTimeout(scrimTimer); try { animRef.current?.cancel(); } catch { /* ignore */ } animRef.current = null; };
	}, [isFloating, phase, queueTimeout]);

	// Collapse: instant â€” no animation, snap to default dock position.
	// Covers Esc (FullscreenProvider), close button, scrim click, and interrupted expand.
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

	// Scrim for the non-animated reduced-motion expanded state
	useEffect(() => {
		if (!isFloating || phase === "expanding" || phase === "collapsing") return;
		if (prefersReducedMotionExpand()) {
			if (phase === "expanded") setScrimVisible(true);
			if (phase === "idle") setScrimVisible(false);
		}
	}, [isFloating, phase]);

	// Keep other panels mounted when any floating panel is expanded
	// (editor stays visible behind the scrim). Non-floating fullscreen still hides peers.
	if (isAnyFullscreen && !isFullscreen && !FLOATING_PANEL_IDS.has(fullscreenPanel!)) return null;

	const isFloatingActive = isFloating && phase !== "idle";
	const floatingInline: React.CSSProperties | undefined = (() => {
		if (!isFloating) return undefined;
		if (phase === "expanding") {
			const r = flightOriginRef.current ?? compactRectRef.current;
			if (r) return { left: r.left, top: r.top, width: r.width, height: r.height } as React.CSSProperties;
			return undefined;
		}
		if (phase === "expanded" || phase === "collapsing") {
			const r = computeExpandedRect(id);
			return { left: r.left, top: r.top, width: r.width, height: r.height } as React.CSSProperties;
		}
		return undefined;
	})();
	const radiusCls = rounded && phase === "idle" && !isFullscreen ? "rounded-2xl" : isFloatingActive ? "rounded-2xl" : "";
	const fullscreenCls = isFloatingActive
		? "fixed z-[9999] bg-[#18181D] border border-white/10 shadow-[0_0_0_1px_rgba(255,255,255,0.03),0_24px_64px_rgba(0,0,0,0.55),0_12px_28px_rgba(0,0,0,0.35),inset_0_1px_0_rgba(255,255,255,0.04)] overflow-hidden"
		: isFullscreen
			? "fixed inset-0 z-[9999] bg-card"
			: "";
	const showChrome = isFloating ? (phase === "expanded" || phase === "expanding") : isFullscreen;
	const scrimMounted = isFloatingActive;

	return (
		<>
			{isFloatingActive && <div ref={placeholderRef} aria-hidden="true" className={cn("h-full min-h-0 w-full min-w-0 studio-panel", rounded ? "rounded-2xl" : "")} />}
			{(() => {
				const shell = (
					<>
						{scrimMounted && (
							<div
								aria-hidden="true"
								className="fixed inset-0 z-[9998] bg-black/40 backdrop-blur-[6px] transition-[background-color,backdrop-filter] duration-[480ms] ease-[cubic-bezier(0.16,1,0.3,1)]"
								style={{ opacity: scrimVisible ? 1 : 0 }}
								onClick={() => {
									if (phase === "expanded") setFullscreenPanel(null);
								}}
								onDoubleClick={(e) => e.stopPropagation()}
							/>
						)}
						<div
							ref={wrapperRef}
							data-expand-flight={isFloatingActive ? "active" : undefined}
				className={cn(
					"relative group h-full min-h-0 overflow-hidden",
					fullscreenCls,
					"studio-panel",
					radiusCls,
					className,
					contentHidden && isFloatingActive && "panel-content-hidden",
				)}
				style={phase === "expanding" || phase === "expanded" ? floatingInline : phase === "collapsing" ? undefined : undefined}
				onDoubleClick={toggle}
				onClick={handleClick}
			>
				{isFloating && id !== "sidepanel" ? (
					<div className="panel-expand-group h-full w-full min-h-0 flex flex-col" style={{ ["--peg-delay" as string]: "0ms" }}>
						{children}
					</div>
				) : (
					children
				)}
				{isSelected && (
					<div
						className={cn(
							"absolute inset-0 pointer-events-none ring-1 ring-[rgba(197,174,255,0.45)] ring-inset z-50 transition-opacity duration-300 ease-[cubic-bezier(0.16,1,0.3,1)]",
							radiusCls,
							isFloating && (phase === "expanding" || phase === "expanded") ? "opacity-0" : "opacity-100"
						)}
					/>
				)}
				{showChrome && (
					<div className="absolute top-2 right-2 z-[10000]">
						<button
							onClick={(e) => { e.stopPropagation(); setFullscreenPanel(null); }}
							onDoubleClick={(e) => e.stopPropagation()}
							aria-label="Close expanded panel"
							className="bg-[rgba(0,0,0,0.5)] hover:bg-[rgba(180,150,255,0.4)] text-white p-1 rounded-md border border-[rgba(255,255,255,0.1)] transition-colors"
						>
							<svg
								width="14"
								height="14"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								strokeWidth="2"
							>
								<path d="M18 6L6 18M6 6l12 12" />
							</svg>
						</button>
					</div>
				)}
			</div>
					</>
				);
				if (isFloating && isFloatingActive) {
					const layer = getPanelExpansionLayer();
					return layer ? createPortal(shell, layer) : shell;
				}
				return shell;
			})()}
		</>
	);
}

const GENIE_STYLE = `
/* react-resizable-panels renders [data-panel] in newer versions, but our wrapper uses [data-slot] â€” target both */
.genie-layout-animating [data-panel],
.genie-layout-animating [data-slot="resizable-panel"] {
  transition: flex-basis var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1),
              flex-grow var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1),
              flex var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1),
              width var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1),
              height var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1) !important;
}
.genie-layout-animating .genie-panel-shell {
  transition: flex-basis var(--genie-layout-duration, 620ms) cubic-bezier(0.32, 0.72, 0, 1);
}
.genie-dock-pulse {
  --genie-pulse-scale: 1.02;
  animation: genie-dock-pulse 140ms cubic-bezier(0.16, 1, 0.3, 1);
}
@keyframes genie-dock-pulse {
  0% { transform: scale(1); filter: brightness(1); }
  40% { transform: scale(var(--genie-pulse-scale, 1.02)); filter: brightness(1.12); }
  100% { transform: scale(1); filter: brightness(1); }
}
/* â”€â”€ Sidepanel two-layer animation â€” content groups unfold inside the live shell â”€â”€ */
.panel-expand-group {
  --peg-delay: 0ms;
  transition:
    opacity 180ms cubic-bezier(0.16, 1, 0.3, 1) var(--peg-delay),
    transform 180ms cubic-bezier(0.16, 1, 0.3, 1) var(--peg-delay),
    clip-path 200ms cubic-bezier(0.16, 1, 0.3, 1) var(--peg-delay);
  will-change: opacity, transform;
}
.panel-content-hidden .panel-expand-group {
  opacity: 0;
  transform: translateY(-8px);
}
.panel-expand-list {
  clip-path: inset(0 0 0 0);
}
.panel-content-hidden .panel-expand-group.panel-expand-list {
  clip-path: inset(0 0 65% 0);
}
@media (prefers-reduced-motion: reduce) {
  .panel-expand-group { transition: none !important; }
  .panel-content-hidden .panel-expand-group { opacity: 1; transform: none; clip-path: none; }
}
`;

// â”€â”€â”€ Genie: per-panel wrapper that registers geometry + reveal state â”€â”€â”€â”€â”€â”€â”€â”€â”€

function GeniePanel({
  panel,
  children,
  className,
}: {
  panel: "sourceMonitor" | "projectPanel" | "effectControls" | "preview" | "keyframePanel" | "timeline" | "videoScopes" | "rotoscopePanel";
  children: React.ReactNode;
  className?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const revealing = useIsRevealing(panel);
  useEffect(() => {
    registerPanelRef(panel, ref.current);
    return () => registerPanelRef(panel, null);
  }, [panel]);
  return (
    <div
      ref={ref}
      data-genie-panel={panel}
      className={className}
      style={
        revealing
          ? { opacity: 0, pointerEvents: "none", transition: "opacity 140ms ease-out" }
          : { opacity: 1, transition: "opacity 140ms ease-out" }
      }
    >
      {children}
    </div>
  );
}

// â”€â”€ Pixel-floored minSize for resizable panels (percentage-only API) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
// react-resizable-panels v3 minSize is percentage-based. Convert a pixel floor
// (e.g. 300px for the Media/Effects dock) to a percentage of the viewport so
// the panel can never be squeezed into an unusable width like the screenshot.
function useMinSizePx(minPx: number): number {
	const [pct, setPct] = useState(() => {
		if (typeof window === "undefined") return 18;
		return Math.min(40, (minPx / window.innerWidth) * 100);
	});
	useEffect(() => {
		let raf = 0;
		const update = () => {
			cancelAnimationFrame(raf);
			raf = requestAnimationFrame(() =>
				setPct(Math.min(40, (minPx / window.innerWidth) * 100)),
			);
		};
		update();
		window.addEventListener("resize", update);
		return () => {
			cancelAnimationFrame(raf);
			window.removeEventListener("resize", update);
		};
	}, [minPx]);
	return pct;
}

// â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
// Layout components

const LeftSidebar = () => {
	const { panelVisibility } = usePanelVisibility();
	if (!panelVisibility.sourceMonitor && !panelVisibility.projectPanel)
		return null;
	return (
		<div className="w-full flex flex-none h-[calc(100vh-60px)]">
			<ResizablePanelGroup direction="vertical" className="w-full min-h-0" onLayout={() => window.dispatchEvent(new Event("editor-panel-layout"))}>
				{panelVisibility.sourceMonitor && (
					<ResizablePanel id="sourceMonitor" order={1} defaultSize={59} minSize={5} className="min-h-0">
					<GeniePanel panel="sourceMonitor" className="h-full min-h-0">
					<ResizablePanelWrapper id="source" rounded>
						<SourceControlPanel />
					</ResizablePanelWrapper>
					</GeniePanel>
					</ResizablePanel>
				)}
				{panelVisibility.sourceMonitor && panelVisibility.projectPanel && (
					<ResizableHandle className="h-2" />
				)}
				{panelVisibility.projectPanel && (
					<ResizablePanel id="projectPanel" order={2} defaultSize={41} minSize={5} className="min-h-0">
						<GeniePanel panel="projectPanel" className="h-full min-h-0">
						<ResizablePanelWrapper id="project" rounded>
							<ProjectPanel />
						</ResizablePanelWrapper>
						</GeniePanel>
					</ResizablePanel>
				)}
			</ResizablePanelGroup>
		</div>
	);
};

// Minimal empty state for the Effect Controls panel (no clip selected):
// one slider icon, one heading, one sentence — deliberately nothing else.
function EffectControlsEmptyState() {
	return (
		<div className="flex h-full min-h-0 w-full flex-col items-center justify-center px-6 text-center">
			<svg width="34" height="34" viewBox="0 0 48 48" fill="none" aria-hidden="true" className="shrink-0 text-primary">
				<line x1="8" y1="12" x2="25.5" y2="12" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<line x1="34.5" y1="12" x2="40" y2="12" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<circle cx="30" cy="12" r="4" stroke="currentColor" strokeWidth="2" />
				<line x1="8" y1="24" x2="12.5" y2="24" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<line x1="21.5" y1="24" x2="40" y2="24" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<circle cx="17" cy="24" r="4" stroke="currentColor" strokeWidth="2" />
				<line x1="8" y1="36" x2="28.5" y2="36" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<line x1="37.5" y1="36" x2="40" y2="36" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
				<circle cx="33" cy="36" r="4" stroke="currentColor" strokeWidth="2" />
			</svg>
			<h3 className="mt-5 text-[17px] font-semibold leading-[1.2] tracking-[-0.01em] text-foreground">
				Effect Controls Panel
			</h3>
			<p className="mt-2 max-w-[300px] text-[13px] leading-[1.5] text-muted-foreground">
				Here you can edit or control the effects.
			</p>
		</div>
	);
}

const RightSidebar = () => {
	const { selectedPanel, setSelectedPanel } = usePanelSelection();
	const selection = useEngineSelector(selectSelection);
	const hasClipSelected = selection.length > 0;
	const { panelVisibility } = usePanelVisibility();

	if (!panelVisibility.effectControls) return null;

	return (
		<GeniePanel panel="effectControls">
			<div className="studio-panel flex flex-col h-[calc(100vh-60px)] w-full min-w-0 overflow-hidden rounded-2xl">
			<div className="flex flex-col h-full min-h-0 relative">
			{selectedPanel === "effects" && (
				<div className="absolute inset-0 pointer-events-none ring-1 ring-[rgba(197,174,255,0.45)] ring-inset z-50 rounded-2xl" />
			)}
				<Tabs
					defaultValue="effects"
					className="flex flex-col h-full"
					onClick={(e) => {
						e.stopPropagation();
					}}
				>
					<TabsList className="studio-tabbar flex-none h-9 px-2 border-b rounded-none overflow-x-auto whitespace-nowrap w-full justify-evenly [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
						<TabsTrigger
							value="effects"
							className="text-[11px] h-full px-4 rounded-none gap-1.5 font-medium flex-none"
							onClick={() => setSelectedPanel("effects")}
						>
							Effect Controls
						</TabsTrigger>
						<TabsTrigger
							value="text"
							className="text-[11px] h-full px-4 rounded-none gap-1.5 font-medium flex-none"
							onClick={() => setSelectedPanel("text")}
						>
							Text
						</TabsTrigger>
						<TabsTrigger
							value="subtitle"
							className="text-[11px] h-full px-4 rounded-none gap-1.5 font-medium flex-none"
						onClick={() => setSelectedPanel("subtitle")}
					>
						Subtitle
					</TabsTrigger>
			</TabsList>
				<TabsContent value="effects" className="flex-1 overflow-hidden mt-0">
					{hasClipSelected ? <EffectControlsPanel /> : <EffectControlsEmptyState />}
				</TabsContent>
				<TabsContent value="text" className="flex-1 overflow-hidden mt-0">
					<TextPropertiesPanel />
				</TabsContent>
				<TabsContent value="subtitle" className="flex-1 overflow-hidden mt-0">
					<SubtitlePanel />
				</TabsContent>
				</Tabs>
			</div>
		</div>
		</GeniePanel>
	);
};

const SidePanel = () => (
	<div className="studio-panel flex flex-col w-full h-full min-h-0 overflow-hidden">
		<TransitionPanel />
	</div>
);

const CenterArea = ({
	sceneRef,
}: {
	sceneRef: RefObject<SceneRef | null>;
}) => {
	const { panelVisibility } = usePanelVisibility();
	const [waveformMeterVisible, setWaveformMeterVisible] = useState(false);
	useEffect(() => {
		const h = (e: CustomEvent) => setWaveformMeterVisible(!!e.detail);
		window.addEventListener("timeline-waveform-toggle", h as EventListener);
		return () => window.removeEventListener("timeline-waveform-toggle", h as EventListener);
	}, []);
	const showTopRow = panelVisibility.preview || panelVisibility.keyframePanel;
	return (
		<div className="flex flex-col bg-background h-full min-w-0 overflow-hidden">
			<ResizablePanelGroup
				direction="vertical"
				className="h-full min-h-0 min-w-0"
				onLayout={() => window.dispatchEvent(new Event("editor-panel-layout"))}
			>
				{showTopRow && (
					<ResizablePanel
						id="center-top"
						order={1}
						defaultSize={60}
						minSize={10}
						className="min-h-0 min-w-0"
					>
						<ResizablePanelGroup
							direction="horizontal"
							className="h-full min-h-0 min-w-0"
							onLayout={() => window.dispatchEvent(new Event("editor-panel-layout"))}
						>
							{panelVisibility.preview && (
								<ResizablePanel
									id="preview"
									order={1}
									defaultSize={panelVisibility.keyframePanel ? 70 : 100}
									minSize={20}
									className="min-h-0 min-w-0"
								>
									<GeniePanel panel="preview" className="h-full min-h-0">
									<ResizablePanelWrapper id="scene" rounded>
										<div className="flex-1 relative overflow-hidden w-full h-full min-h-0 studio-panel">
											<div className="absolute left-3 top-2 z-20 text-[11px] font-medium text-foreground/90">
												Preview
											</div>
											<CropModal />
											<Scene ref={sceneRef} />
										</div>
									</ResizablePanelWrapper>
									</GeniePanel>
								</ResizablePanel>
							)}
							{panelVisibility.preview && panelVisibility.keyframePanel && (
								<ResizableHandle className="w-2" />
							)}
							{panelVisibility.keyframePanel && (
								<ResizablePanel
									id="keyframePanel"
									order={2}
									defaultSize={panelVisibility.preview ? 30 : 100}
									minSize={10}
									className="min-h-0 min-w-0"
								>
									<GeniePanel panel="keyframePanel" className="h-full min-h-0">
									<ResizablePanelWrapper id="sidepanel" rounded>
										<SidePanel />
									</ResizablePanelWrapper>
									</GeniePanel>
								</ResizablePanel>
							)}
						</ResizablePanelGroup>
					</ResizablePanel>
				)}
				{showTopRow && panelVisibility.timeline && (
					<ResizableHandle className="h-2" />
				)}
				{panelVisibility.timeline && (
					<ResizablePanel
						id="timeline"
						order={2}
						defaultSize={showTopRow ? 40 : 100}
						minSize={10}
						className="min-h-0 min-w-0"
					>
						<GeniePanel panel="timeline" className="h-full min-h-0">
						<ResizablePanelWrapper id="timeline" rounded>
							<div className="w-full h-full flex flex-col overflow-hidden min-h-0 studio-panel-muted">
								<MediaToolbar />
								<div className="flex-1 min-h-0 flex overflow-hidden">
									<EditingToolbar className="flex-none" />
									{waveformMeterVisible && <VerticalTimelineMeter />}
									<div className="flex-1 min-h-0 border-r border-border/40 relative overflow-hidden">
										<Timeline />
										<div className="absolute right-0 top-0 bottom-0 w-1.5 bg-border/60 cursor-col-resize hover:bg-primary/50 transition-colors z-50" />
									</div>
								</div>
							</div>
						</ResizablePanelWrapper>
						</GeniePanel>
					</ResizablePanel>
				)}
			</ResizablePanelGroup>
		</div>
	);
};

const SceneContainer = ({
	sceneRef,
}: {
	sceneRef: RefObject<SceneRef | null>;
}) => (
	<div className="flex flex-col bg-background h-full">
		<div className="flex-1 min-h-0">
			<ResizablePanelGroup direction="vertical" className="h-full">
				<ResizablePanel defaultSize={65} minSize={10}>
					<ResizablePanelWrapper id="scene" rounded>
						<div className="flex-1 relative overflow-hidden w-full h-full">
							<CropModal />
							<Scene ref={sceneRef} />
						</div>
					</ResizablePanelWrapper>
				</ResizablePanel>
				<ResizableHandle />
				<ResizablePanel defaultSize={35} minSize={10}>
					<ResizablePanelWrapper id="media-toolbar" rounded>
						<MediaToolbar />
					</ResizablePanelWrapper>
				</ResizablePanel>
			</ResizablePanelGroup>
		</div>
	</div>
);

const TimelineContainer = () => (
	<div className="w-full h-full flex">
		<EditingToolbar className="flex-none" />
		<div className="flex-1 min-h-0 border-r border-border/40">
			<Timeline />
		</div>
	</div>
);

const VideoScopesPanelWrapper = () => {
	const dispatch = useEngineDispatch();
	const { panelVisibility } = usePanelVisibility();
	const engineShow = useEngineSelector((s: any) => s.ui?.showVideoScopes ?? false);
	const shouldShow = panelVisibility.videoScopes;
	useEffect(() => {
		if (shouldShow !== engineShow) {
			dispatch(setShowVideoScopes(shouldShow));
		}
	}, [shouldShow, engineShow, dispatch]);
	if (!shouldShow) return null;
	return (
		<GeniePanel panel="videoScopes">
			<VideoScopesPanel />
		</GeniePanel>
	);
};

const RotoscopePanelWrapper = () => {
	const dispatch = useEngineDispatch();
	const { panelVisibility } = usePanelVisibility();
	const engineOpen = useEngineSelector(selectRotoscopePanelOpen);
	const shouldShow = panelVisibility.rotoscopePanel;
	useEffect(() => {
		if (shouldShow !== engineOpen) {
			dispatch(setRotoscopePanelOpen(shouldShow));
		}
	}, [shouldShow, engineOpen, dispatch]);
	if (!shouldShow) return null;
	return (
		<GeniePanel panel="rotoscopePanel">
			<RotoscopePanel />
		</GeniePanel>
	);
};

// Compact vertical dB meter for beside the editing toolbar â€” thin, same height as timeline area
// Perf contract mirrors timeline/decibel-meter.tsx: renders ONCE, the rAF loop
// writes element styles directly (no setState), and idles when paused. The old
// version ran 3 setStates/frame forever and restarted its rAF chain every frame
// via a [currentFrame] dependency.
function VerticalTimelineMeter() {
  useAudioMeterFeed();
  const fps = useEngineSelector(selectFps);
  const isPlaying = useEngineSelector((s) => s.ui?.isPlaying ?? false);
  const fillRef = useRef<HTMLDivElement>(null);
  const peakLineRef = useRef<HTMLDivElement>(null);
  const dbTextRef = useRef<HTMLDivElement>(null);
  const levelPeakRef = useRef(0);
  const peakTimerRef = useRef(0);
  const rafRef = useRef<number | null>(null);

  const isPlayingRef = useRef(isPlaying);
  isPlayingRef.current = isPlaying;
  const fpsRef = useRef(fps);
  fpsRef.current = fps;

  useEffect(() => {
    const tick = () => {
      rafRef.current = requestAnimationFrame(tick);
      if (!isPlayingRef.current) return;
      // Phase 4: frames come from the native playhead anchor (the clock
      // itself, sampled per animation frame), falling back to the store mirror
      // before the first anchor lands — read inside the rAF so the meter keeps
      // its render-once contract.
      const fpsNow = fpsRef.current || 30;
      const playheadMs =
        readNativePlayheadMs() ?? engineStore.getState().ui?.playheadTime ?? 0;
      const currentFrame = Math.floor((playheadMs / 1000) * fpsNow);
      const fft = audioDataManager.getAudioDataForFrame(currentFrame);
      const rms = getRMS(fft);
      const db = rms > 0 ? toDecibel(rms) : -Infinity;
      const normalized = clamp(range(db, -60, 0), 0, 1);
      if (fillRef.current) fillRef.current.style.height = `${normalized * 100}%`;
      if (dbTextRef.current) dbTextRef.current.textContent = rms > 0 ? db.toFixed(1) : "-∞";
      if (normalized >= levelPeakRef.current) {
        levelPeakRef.current = normalized;
        peakTimerRef.current = 0;
        if (peakLineRef.current) peakLineRef.current.style.bottom = `${normalized * 100}%`;
      } else {
        peakTimerRef.current++;
        if (peakTimerRef.current > 30 * (fpsNow / 30)) {
          levelPeakRef.current = normalized;
          peakTimerRef.current = 0;
          if (peakLineRef.current) peakLineRef.current.style.bottom = `${normalized * 100}%`;
        }
      }
    };
    rafRef.current = requestAnimationFrame(tick);
    return () => { if (rafRef.current) cancelAnimationFrame(rafRef.current); };
  }, []);

  return (
    <div className="flex flex-col items-center bg-[#0B0B0E] border-l border-[rgba(255,255,255,0.06)] w-8 shrink-0 select-none py-1" style={{ minHeight: 0 }}>
      <div ref={dbTextRef} className="text-[7px] font-mono text-muted-foreground tabular-nums leading-none mb-1">-âˆž</div>
      <div className="relative w-1.5 flex-1 rounded-full overflow-hidden bg-white/10 min-h-[40px]">
        <div
          ref={fillRef}
          className="absolute bottom-0 left-0 right-0 transition-[height] duration-[50ms] ease-linear"
          style={{
            height: "0%",
            background: "linear-gradient(to top, #22c55e 0%, #22c55e 50%, #eab308 75%, #ef4444 100%)",
          }}
        />
        <div
          ref={peakLineRef}
          className="absolute left-0 right-0 h-[2px] bg-white/70"
          style={{ bottom: "0%" }}
        />
      </div>
      <div className="text-[6px] text-muted-foreground/30 mt-1">dB</div>
    </div>
  );
}

// â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
// Editor shell

function EditorShell() {
	const dispatch = useEngineDispatch();
	const { setFonts } = useDataState();
	const { setTrackItem } = useLayoutStore();
	const sceneRef = useRef<SceneRef>(null);
	const isLargeScreen = useIsLargeScreen();
	const { panelVisibility } = usePanelVisibility();
	const bootstrapped = useRef(false);

	// stateManager removed - engine is the single source of truth

	// Engine-only hooks
	useTimelineEvents();
	// NOTE: useKeyframePlayback is mounted INSIDE the composition providers
	// (composition.tsx <KeyframePlaybackDriver/>) â€” context refs read null
	// from this shell, which silently disabled all keyframe animation.
	useMarkerShortcuts();

	// Grading engine state
	const [gradingReady, setGradingReady] = useState(false);

	// Project initialization from engine only
	useEffect(() => {
		if (bootstrapped.current) return;
		bootstrapped.current = true;

		const stored = loadProjectFromStorage();
		let project = stored ?? createEmptyProject();

		// Validate Lumetri params in loaded project
		project = validateProjectLumetri(project);

		// Initialize grading engine
		initializeGradingEngine().then((success) => {
			setGradingReady(success);
			console.log(success ? "âœ… Grading ready" : "âš ï¸ Grading fallback mode");
		});

		// NOT facade-routed on purpose: the Rust reducer DECLINES LoadProject by
		// design ("full replace handled by the loader"), so a mirrored
		// LOAD_PROJECT would be reported as a decline and would trigger the
		// facade's reconcile — re-hydrating the just-loaded project from the
		// (still empty) native store. The project reaches Rust through the
		// native persistence hydrate below, which is the load path the shell
		// actually owns.
		engineStore.dispatch({ type: "LOAD_PROJECT", payload: { project } });

		// Boot hydrate (native-preview reload fix): the dispatch above restores
		// the TS store ONLY — the Rust reducer rejects LoadProject by design,
		// so without this push the shell keeps an empty project after every
		// reload while the UI shows clips, and the native preview renders
		// black with zero skips. Off-shell this resolves null (no-op); a shape
		// mismatch rejects loudly and is reported, never swallowed — silently
		// keeping the empty store is the defect.
		if (isNativeShell()) {
			// Cold-start readiness ping: proves WebView → IPC end to end so
			// the shell marks `ipc-ready` and disarms the startup watchdog.
			// Fire-and-forget and self-guarding (no-op off-shell, logged
			// rejection) so boot can never break on it.
			reportBootReady();
			// Vault boot-restore: if the user checked "Remember on this PC",
			// the OS store still holds the key — rebuild the keyless
			// connection descriptor so the UI shows Connected without
			// re-entry. Fire-and-forget; boot never blocks on it.
			void (async () => {
				try {
					const { useAIStore } = await import("./ai/store/ai-store");
					const restored = await useAIStore.getState().restorePersisted();
					if (restored) {
						console.log("[editor] AI vault credential restored from OS store");
					}
				} catch (error: unknown) {
					console.error("[editor] AI vault restore failed", error);
				}
			})();
			// Phase 0: point the shell at project-owned asset storage BEFORE
			// hydrate (hydrate swaps the project, which repoints the provider
			// base) and BEFORE any import can land. Then hydrate, then migrate
			// legacy blob/OPFS rows into that storage. Each step logs loudly;
			// a failed step never blocks the editor from booting.
			void (async () => {
				try {
					const { nativeMediaClient } = await import("./bridge/native-media-client");
					const assetsDir = await nativeMediaClient.assetsInit();
					if (assetsDir) {
						console.log("[editor] native asset storage ok:", assetsDir);
					} else {
						console.error("[editor] native asset storage returned empty");
					}
				} catch (error: unknown) {
					console.error("[editor] native asset storage init failed", error);
				}
				try {
					const stored = await nativePersistenceClient.hydrateProject(
						project as unknown as Record<string, unknown>,
					);
					if (stored) {
						console.log("[editor] native boot hydrate ok");
					} else {
						console.error("[editor] native boot hydrate returned empty");
					}
				} catch (error: unknown) {
					console.error("[editor] native boot hydrate failed", error);
				}
				try {
					const { migrateLegacyMediaToNativeStorage } = await import(
						"./bridge/native-migration"
					);
					const outcome = await migrateLegacyMediaToNativeStorage();
					const left = outcome.skipped.length;
					console.log(
						`[editor] native media migration: ${outcome.migratedUploads} uploads, ` +
							`${outcome.migratedClips} clips moved` +
							(left > 0 ? `, ${left} left behind` : ""),
					);
					for (const skip of outcome.skipped) {
						console.warn("[editor] media left on blob storage:", skip.id, skip.reason);
					}
				} catch (error: unknown) {
					console.error("[editor] native media migration failed", error);
				}

				// Phase 0D: reconcile the media library against the ACTIVE project.
				//
				// The first `assetsInit` ran BEFORE the hydrate, so it named the
				// pre-hydrate project's directory. The project changed under it, so
				// ask again now that the hydrated project is the live one — every
				// comparison below is against the directory the renderer will use.
				//
				// A row whose file lives outside the project is adopted into project
				// storage and the clips that referenced it are re-pointed. Without
				// this, such a clip names an asset the project never registered and
				// the renderer refuses it: a blank frame with a "clip not shown"
				// badge, while the audio companion (registered) still plays.
				try {
					const { nativeMediaClient } = await import("./bridge/native-media-client");
					const assetsDir = await nativeMediaClient.assetsInit();
					if (assetsDir) {
						const { reconcileProjectMedia } = await import("./bridge/media-reconciliation");
						const outcome = await reconcileProjectMedia(assetsDir);
						const left = outcome.skipped.length;
						console.log(
							`[editor] media reconciliation: ${outcome.adoptedUploads} uploads adopted into the project, ${outcome.relinkedClips} clips re-pointed${left > 0 ? `, ${left} left behind` : ""}`,
						);
						for (const skip of outcome.skipped) {
							console.warn(
								"[editor] media left outside the project:",
								skip.id,
								skip.reason,
							);
						}
					}
				} catch (error: unknown) {
					console.error("[editor] media reconciliation failed", error);
				}
			})();
	}

	// Native-project hydration and media migration are the shell's boot path.
	// There is deliberately no OPFS rehydration pass here any more: every row the
	// editor keeps now carries a `nativePath` naming a real file in project
	// storage, so there is nothing to resolve asynchronously and no ghost row to
	// evict. The browser pipeline that made `blob:` / OPFS rows is gone, and the
	// reload filter above already re-points any legacy row it finds.
}, []);

	// Native transport surface (GATE 1.2, ledger W7.1). Subscribes to the Rust
	// shell's `octavius://playback-tick` so the native playback clock is
	// observable from React. Deliberately READ-ONLY: it mirrors the transport and
	// notifies in-process subscribers, and writes no playhead — taking over the
	// playhead write is the authority handoff and belongs with the native
	// play/pause/seek wiring (GATE 1.3), otherwise two clocks would race on
	// `livePlayheadRef` and break I.1.
	//
	// Outside the Tauri shell this is inert: nothing is subscribed, no timer is
	// created, and the effect's cleanup is a no-op — so the web editor boots and
	// behaves exactly as before (I.6).
	useEffect(() => {
		installNativeTransport();
		// W7.1: put the Rust playback engine in charge of the transport. Install
		// order matters — the driver subscribes to the mirror, so the mirror must
		// exist first. Teardown releases the playhead latch, which restores the
		// web drivers exactly (GATE 1 constraint f).
		installNativeTransportDriver();
		// Lock 3: observe the shell's revision events (read-only; refreshes the
		// cheap history snapshot, never the whole project per event).
		const unmirror = installNativeRevisionMirror();
		// Paused-preview freshness: a content edit made while paused refreshes
		// the native still, so the monitor cannot keep showing the previous
		// revision's pixels. While playing the live stream self-heals.
		const unRevision = subscribeNativeProjectChanged((payload) =>
			noteNativeProjectRevision(payload.changed),
		);
		// Seed the undo/redo buttons from native truth once at boot (the
		// mirror only refreshes on later mutations).
		void refreshNativeHistoryState().catch((error: unknown) => {
			console.error("[editor] native history seed refresh failed", error);
		});
		// Phase 9: route audio-transport intents to the native sink alongside
		// video. Coverage is disjoint by construction (blob rows lack native
		// paths; native rows lack playable URLs), so no mute arbitration.
		installNativeAudioDriver();
		return () => {
			uninstallNativeAudioDriver();
			unRevision();
			unmirror?.();
			uninstallNativeTransportDriver();
			uninstallNativeTransport();
		};
	}, []);

	// Native program-monitor surface (GATE 1.3). Subscribes to the Rust render
	// loop's `octavius://preview-frame` so the native pipeline's pixels are
	// observable from React. Deliberately READ-ONLY and separate from the
	// transport effect above: it has no playhead semantics, so it needs no
	// ordering relative to the authority handoff.
	//
	// Native preview is always on (no switch): the shell default is ON
	// (`preview_default.rs` NativeOnly) and this effect enables the loop on
	// mount with retry for a late shell. Outside the Tauri shell this is
	// inert: nothing is subscribed, no timer is created, and teardown only
	// drops the mirror (I.6).
	useEffect(() => {
		installNativePreview();
		const stopAlwaysOn = startNativePreviewAlwaysOn();
		return () => {
			stopAlwaysOn();
			uninstallNativePreview();
		};
	}, []);

	// Auto-save engine state to localStorage â€” DEBOUNCED.
	// The subscription used to call saveProjectToStorage on EVERY dispatch
	// (JSON.stringify of the whole project + sync localStorage.setItem),
	// taxing every gesture including the 10Hz playhead tick during playback.
	// Playhead-only changes and playback churn are skipped entirely; any
	// other dispatch schedules a trailing save. Flush on visibilitychange/
	// pagehide so a quick close never loses the last edit.
	useEffect(() => {
		let timer: ReturnType<typeof setTimeout> | null = null;
		let pendingState: Project | null = null;

		const flush = () => {
			timer = null;
			if (pendingState) {
				saveProjectToStorage(pendingState);
				pendingState = null;
			}
		};

		const unsub = engineStore.subscribe((state, command) => {
			// Pure playhead movement is playback/scrub churn, never a document edit.
			if (command?.type === "SET_PLAYHEAD") return;
			pendingState = state;
			if (timer === null) {
				timer = setTimeout(flush, PROJECT_SAVE_DEBOUNCE_MS);
			}
		});

		const onFlushEvent = () => {
			if (timer !== null) {
				clearTimeout(timer);
				flush();
			}
		};
		document.addEventListener("visibilitychange", onFlushEvent);
		window.addEventListener("pagehide", onFlushEvent);

		return () => {
			unsub();
			if (timer !== null) clearTimeout(timer);
			document.removeEventListener("visibilitychange", onFlushEvent);
			window.removeEventListener("pagehide", onFlushEvent);
			// Final best-effort save on unmount with the latest known state.
			if (pendingState) saveProjectToStorage(pendingState);
		};
	}, []);

	// Global undo/redo keyboard shortcuts — via the central registry.
	useShortcut("mod+z", () => engineStore.undo(), { description: "Undo" });
	useShortcut("mod+shift+z", () => engineStore.redo(), { description: "Redo" });
	useShortcut("mod+y", () => engineStore.redo(), { description: "Redo (Ctrl+Y)" });
	// Load fonts
	useEffect(() => {
		(async () => {
			const primary = FONTS.find((f) => f.postScriptName === SECONDARY_FONT);
			if (primary)
				await loadFonts([{ family: SECONDARY_FONT, url: SECONDARY_FONT_URL }]);
			setFonts(toFontData(FONTS));
		})();
	}, []);

	const workspace = useEngineSelector((s) => s.ui?.workspace ?? "edit");

	// Disable global grading when in edit workspace to prevent stale color
	// workspace params from tinting the preview in edit mode.
	// Re-enable when returning to color workspace so grading persists.
	const globalGrading = useEngineSelector((s) => s.globalGrading);
	useEffect(() => {
		if (workspace === "edit" && globalGrading?.enabled) {
			dispatch(setGlobalGrading({ enabled: false }));
		} else if (
			workspace === "color" &&
			!globalGrading?.enabled &&
			globalGrading?.params &&
			Object.keys(globalGrading.params).length > 0
		) {
			dispatch(setGlobalGrading({ enabled: true }));
		}
	}, [workspace]); // only run when workspace changes

	const navbarProps = {
		projectName: "Untitled video",
		user: null,
		setProjectName: () => {},
	};

	const leftMinSize = useMinSizePx(300);

	// â”€â”€ COLOR WORKSPACE â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
	if (workspace === "color" && isLargeScreen) {
		return (
			<FullscreenProvider>
				<div className="studio-shell pc-app-bg flex h-screen flex-col overflow-hidden bg-background">
				<Navbar {...navbarProps} />
					<div className="z-[1] flex-1">
						<ColorWorkspace sceneRef={sceneRef} />
					</div>
					<FloatingControl />
					<CropModal />
				</div>
			</FullscreenProvider>
		);
	}

	// â”€â”€ EDIT WORKSPACE â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
	if (isLargeScreen) {
		return (
			<FullscreenProvider>
				<style dangerouslySetInnerHTML={{ __html: GENIE_STYLE }} />
				<PanelAnimationLayer />
				<div className="studio-shell pc-app-bg flex h-screen flex-col overflow-hidden bg-background">
				<Navbar {...navbarProps} />
					<div data-genie-layout-root className="flex flex-1 min-h-0 overflow-hidden z-0 pt-2 bg-background">
						<ResizablePanelGroup direction="horizontal" className="flex-1" onLayout={() => window.dispatchEvent(new Event("editor-panel-layout"))}>
							{(panelVisibility.sourceMonitor || panelVisibility.projectPanel) && (
								<>
									<ResizablePanel id="left-sidebar" order={1} defaultSize={25} minSize={leftMinSize}>
										<LeftSidebar />
									</ResizablePanel>
									<ResizableHandle className="w-2" />
								</>
							)}
							<ResizablePanel id="center-area" order={2} defaultSize={55} minSize={20}>
								<CenterArea sceneRef={sceneRef} />
							</ResizablePanel>
							{panelVisibility.effectControls && (
								<>
									<ResizableHandle className="w-2" />
									<ResizablePanel id="effect-controls" order={3} defaultSize={20} minSize={10}>
										<RightSidebar />
									</ResizablePanel>
								</>
							)}
							{panelVisibility.aiChat && (
								<>
									<ResizableHandle className="w-2" />
									<ResizablePanel id="ai-chat" order={4} defaultSize={24} minSize={15}>
										<ResizablePanelWrapper id="aiChat" rounded>
											<AIPanel />
										</ResizablePanelWrapper>
									</ResizablePanel>
								</>
							)}
						</ResizablePanelGroup>
					</div>
					<FloatingControl />
					<CropModal />
					<VideoScopesPanelWrapper />
					<RotoscopePanelWrapper />
					<DragOverlay />
					<PointerMediaDragLayer />
				</div>
			</FullscreenProvider>
		);
	}

	return (
		<FullscreenProvider>
			<style dangerouslySetInnerHTML={{ __html: GENIE_STYLE }} />
			<PanelAnimationLayer />
			<div className="studio-shell pc-app-bg flex h-screen flex-col overflow-hidden bg-background">
			<Navbar {...navbarProps} />
				<div data-genie-layout-root className="flex flex-1 min-h-0 flex-col overflow-hidden z-[1] pt-2 bg-background">
					<SceneContainer sceneRef={sceneRef} />
				</div>
				<div className="border-t border-border/60 overflow-y-auto max-h-64 bg-card z-[1]">
					<ControlItemHorizontal />
				</div>
				<FloatingControl />
				<VideoScopesPanelWrapper />
				<RotoscopePanelWrapper />
				<DragOverlay />
			</div>
		</FullscreenProvider>
	);
}

// â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
// Root export

export default function Editor() {
	useEffect(() => {
		maybeMountAudioTestApi();
	}, []);
	return (
		<EngineProvider>
			<PanelVisibilityProvider>
				<MaskDrawingProvider>
					<HSLEyedropperProvider>
					<AudioGraphMount /><EditorShell /><BrowserAgentWindow />
				</HSLEyedropperProvider>
				</MaskDrawingProvider>
			</PanelVisibilityProvider>
		</EngineProvider>
	);
}



