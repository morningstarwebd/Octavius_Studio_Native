import { usePlayerRef } from "../engine/engine-hooks";
import {
  MouseEvent,
  TouchEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useEngineFps, useEngineDispatch, useEnginePlayhead, useEngineSelector } from "../engine/engine-provider";
import { setPlayhead, splitClip } from "../engine/commands";
import { selectClipAtPlayhead } from "../engine/selectors";
import { msToPx, msToFrame } from "../engine/time-scale";
import { useRafThrottle } from "../hooks/use-raf-throttle";
import { getToolCursor } from "../utils/cursors";
import { engineStore } from "../engine/engine-core";
import {
	beginNativeSeek,
	driveNativeTransport,
	finishNativeSeek,
	isNativeTransportDriving,
	noteNativeSeek,
} from "../player/native-transport-driver";
import { driveNativeAudio } from "../player/native-audio-driver";
import { refreshNativePreviewNow } from "../player/native-preview-scrub";

interface PlayheadProps {
  scrollLeft: number;
  pixelsPerMs: number;
  overlayMode?: boolean;
}

const DRAG_THRESHOLD = 3; // pixels — radial distance before a mousedown becomes a drag
const RULER_H = 28;
const CACHE_BAR_H = 4;

const Playhead = ({ scrollLeft, pixelsPerMs, overlayMode }: PlayheadProps) => {
  const playheadRef = useRef<HTMLDivElement>(null);
  const playerRef = usePlayerRef();
  const fps = useEngineFps();
  const engineDispatch = useEngineDispatch();
  const enginePlayheadTime = useEnginePlayhead();
  const activeTool = useEngineSelector((state) => state.ui?.activeTool ?? "select");

  // NOTE: deliberately NO useCurrentPlayerFrame() here. The playhead's
  // position comes from the engine store (10Hz during playback); the earlier
  // per-frame hook re-rendered this element 30-60x/sec for a value it
  // never actually used.

  // ── Drag state ──
  const [isDragging, setIsDragging] = useState(false);
  const [dragPosition, setDragPosition] = useState<number>(0);

	// Refs for the mousedown → mouseup lifecycle
	const dragStartRef = useRef({ x: 0, y: 0, startTimeMs: 0, startClientX: 0 });
	const hasMovedRef = useRef(false); // true once threshold is crossed
	const isMouseDownRef = useRef(false); // true only between playhead mousedown and mouseup
	const lastSeekMsRef = useRef(0); // latest drag target, for the release commit
	const activeToolRef = useRef(activeTool); // stable ref for global listeners

  // Keep ref in sync with latest render value
  useEffect(() => {
    activeToolRef.current = activeTool;
  }, [activeTool]);

  // ── Position ──
  const rawPosition = useMemo(() => {
    if (isDragging) {
      return dragPosition;
    }
    const timeMs = enginePlayheadTime || 0;
    return Math.round(msToPx(timeMs, pixelsPerMs) * 100) / 100;
  }, [isDragging, dragPosition, enginePlayheadTime, pixelsPerMs]);

  // overlayMode lives in the right-side container (above the scroll), so
  // its left must compensate for scrollLeft to stay locked to the ruler.
  const position = overlayMode ? rawPosition - scrollLeft : rawPosition;

  // ── Cursor ──
  const cursor = isDragging ? "grabbing" : "col-resize";

  const color = "#EF4444";

  // ── RAF-throttled store dispatch + video seek ──
  //
  // Native drag parity (P3): a playhead drag is a seek like any other, so it
  // drives BOTH native legs alongside the web player. Before this, dragging
  // moved only the web playhead: `timeline.transport` stayed `unreached`,
  // the native clock kept stale truth, and — with Native Preview ON — the
  // monitor kept showing the frame from the pre-drag position (or black)
  // because no native frame was ever requested for the new position.
  // Fire-and-forget: the drivers report failures themselves (Lock 7) and the
  // RAF callback must stay void. Off-shell both resolve null (no-ops).
	const throttledSeek = useRafThrottle((newTimeMs: number) => {
		const newFrame = msToFrame(newTimeMs, fps);
		playerRef?.seekTo(newFrame);
		engineDispatch(setPlayhead(newTimeMs));
		void driveNativeTransport({ type: "seek", timeMs: newTimeMs });
		void driveNativeAudio({ type: "seek", timeMs: newTimeMs });
		// The pointer is the temporary authority while seeking: record the
		// target so the release commits exactly here, not wherever a stale
		// tick last reported.
		noteNativeSeek();
	});

  // ── Tool-aware click action ──
  // Called on mouseup when the user clicked (didn't drag) on the playhead.
  const handlePlayheadClick = () => {
    const tool = activeToolRef.current;
    if (tool === "razor") {
      // Razor click at playhead → split the clip underneath
      const state = engineStore.getState();
      const clip = selectClipAtPlayhead(state);
      if (clip) {
        const playheadMs = state.ui?.playheadTime ?? 0;
        engineDispatch(splitClip(clip.id, playheadMs));
      }
    } else {
      // Default tools: seek to the playhead's current position (already there)
      // No additional action needed — the playhead stays where it was mousedown'd.
    }
  };

  // ── Mouse down — start potential interaction ──
  const handleMouseDown = (
    e: MouseEvent<HTMLDivElement> | TouchEvent<HTMLDivElement>
  ) => {
    e.preventDefault();
    e.stopPropagation();
    e.nativeEvent.stopImmediatePropagation();

    const clientX = "touches" in e ? e.touches[0].clientX : e.clientX;
    const clientY = "touches" in e ? e.touches[0].clientY : e.clientY;
    const currentTimeMs = enginePlayheadTime || 0;

    dragStartRef.current = {
      x: clientX,
      y: clientY,
      startTimeMs: currentTimeMs,
      startClientX: clientX,
    };
    hasMovedRef.current = false;
    isMouseDownRef.current = true;
    setDragPosition(msToPx(currentTimeMs, pixelsPerMs));
    // Don't set isDragging yet — wait for threshold to be crossed
  };

  // ── Global mouse/touch move + up listeners ──
  useEffect(() => {
    const handleMouseMove = (e: MouseEvent) => {
      if (!isMouseDownRef.current) return;
      const dx = e.clientX - dragStartRef.current.x;
      const dy = e.clientY - dragStartRef.current.y;

		// Check threshold (only before drag starts)
		if (!hasMovedRef.current) {
			if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
			// Threshold crossed — start drag and capture whether playback
			// was active, so the release can resume exactly that state.
			hasMovedRef.current = true;
			setIsDragging(true);
			beginNativeSeek();
			// Change body cursor to grabbing
			document.body.style.cursor = "grabbing";
		}

		// During drag: update position
		const deltaX = e.clientX - dragStartRef.current.startClientX;
		const newTimeMs = Math.max(0, dragStartRef.current.startTimeMs + (deltaX / pixelsPerMs));
		lastSeekMsRef.current = newTimeMs;
		setDragPosition(msToPx(newTimeMs, pixelsPerMs));
		throttledSeek(newTimeMs);
	};

    const handleTouchMove = (e: TouchEvent) => {
      if (!isMouseDownRef.current) return;
      const dx = e.touches[0].clientX - dragStartRef.current.x;
      const dy = e.touches[0].clientY - dragStartRef.current.y;

		if (!hasMovedRef.current) {
			if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
			hasMovedRef.current = true;
			setIsDragging(true);
			beginNativeSeek();
			document.body.style.cursor = "grabbing";
		}

		const deltaX = e.touches[0].clientX - dragStartRef.current.startClientX;
		const newTimeMs = Math.max(0, dragStartRef.current.startTimeMs + (deltaX / pixelsPerMs));
		lastSeekMsRef.current = newTimeMs;
		setDragPosition(msToPx(newTimeMs, pixelsPerMs));
		throttledSeek(newTimeMs);
	};

		const handleUp = () => {
			const wasInteracting = isMouseDownRef.current;
			isMouseDownRef.current = false;
			if (hasMovedRef.current) {
				// Drag ended — restore body cursor based on active tool
				const tool = activeToolRef.current;
				document.body.style.cursor = getToolCursor(tool);
				// Land the exact final position: the RAF throttle may have
				// dropped the last move, so commit synchronously on every leg
				// (web player, store, native transport, native audio).
				const finalMs = lastSeekMsRef.current;
				const finalFrame = msToFrame(finalMs, fps);
				playerRef?.seekTo(finalFrame);
				engineDispatch(setPlayhead(finalMs));
				void driveNativeTransport({ type: "seek", timeMs: finalMs });
				void driveNativeAudio({ type: "seek", timeMs: finalMs });
				const { resume } = finishNativeSeek();
				if (resume && isNativeTransportDriving()) {
					// The drag began during playback: the seeks above paused
					// the native transport by design, so resume it (and the
					// sink) from the drop position. The web player never
					// stopped, so only the native legs need the resume.
					void driveNativeTransport({ type: "play" });
					void driveNativeAudio({ type: "play" });
				} else {
					// Paused drag: request the exact drop frame. No-op unless
					// Native Preview is on and installed.
					refreshNativePreviewNow();
				}
			} else if (wasInteracting) {
				// Click (no drag) on the playhead — route to tool-aware action
				handlePlayheadClick();
			}
			setIsDragging(false);
			hasMovedRef.current = false;
		};

    // Always attach listeners so we can detect threshold crossing and handle mouseup
    document.addEventListener("mousemove", handleMouseMove as any);
    document.addEventListener("mouseup", handleUp);
    document.addEventListener("touchmove", handleTouchMove as any);
    document.addEventListener("touchend", handleUp);

    return () => {
      document.removeEventListener("mousemove", handleMouseMove as any);
      document.removeEventListener("mouseup", handleUp);
      document.removeEventListener("touchmove", handleTouchMove as any);
      document.removeEventListener("touchend", handleUp);
      // Cleanup: restore body cursor if component unmounts mid-drag
      isMouseDownRef.current = false;
      if (hasMovedRef.current) {
        const tool = activeToolRef.current;
        document.body.style.cursor = getToolCursor(tool);
      }
    };
  }, [pixelsPerMs, playerRef, fps, engineDispatch, throttledSeek]);

  // overlayMode: single continuous playhead — head sits on the time scale,
  // line runs through the entire track canvas (ruler boundary → bottom).
  if (overlayMode) {
    return (
      <div
        ref={playheadRef}
        onMouseDown={handleMouseDown}
        onTouchStart={handleMouseDown}
        onClick={(e) => e.stopPropagation()}
        onDragStart={(e) => e.preventDefault()}
        id="playhead"
        className="absolute z-50 pointer-events-auto"
        style={{
          left: `${position}px`,
          top: 0,
          bottom: 0,
          width: "14px",
          cursor,
          transform: "translateX(-6px)",
        }}
      >
        {/* head diamond — sits on the ruler time scale, above the line */}
        <div
          className="absolute left-1/2 -translate-x-1/2 z-10"
          style={{
            top: 0,
            width: 12,
            height: 10,
            backgroundColor: color,
            clipPath: "polygon(50% 100%, 0 0, 100% 0)",
            boxShadow: "0 1px 6px rgba(239,68,68,0.5)",
          }}
        />
        {/* line — continuous from the very top (above ruler) through the entire track workspace */}
        <div
          className="absolute left-1/2 -translate-x-1/2 w-px"
          style={{
            top: 0,
            bottom: 0,
            backgroundColor: color,
            boxShadow: "0 0 8px rgba(197,174,255,0.45)",
          }}
        />
        {/* full-height invisible grab area */}
        <div className="absolute inset-0" style={{ cursor }} />
      </div>
    );
  }

  return (
    <div
      ref={playheadRef}
      onMouseDown={handleMouseDown}
      onTouchStart={handleMouseDown}
      onClick={(e) => e.stopPropagation()}
      onDragStart={(e) => e.preventDefault()}
      id="playhead"
      className="absolute top-0 bottom-0 z-50"
      style={{
        left: `${position}px`,
        width: "14px",
        cursor,
        transform: "translateX(-6px)",
      }}
    >
      <div
        className="w-px h-full mx-auto"
        style={{ backgroundColor: color, boxShadow: "0 0 8px rgba(197,174,255,0.45)" }}
      />
    </div>
  );
};

export default Playhead;
