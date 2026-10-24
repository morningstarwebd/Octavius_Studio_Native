import { useRef, useEffect } from "react";
import { createTextureStateMachine, type TextureStateMachine } from "../../engine/texture-state-machine";
import { dbg } from "../../utils/debug-logger";
import { isTransitionDebugEnabled } from "../../render/transition-debug";
import { getClipSrc } from "./types";
import type { TransitionPlacement, TransitionSource } from "../../engine/engine-core";

interface UseOffscreenVideosOptions {
  activeTransition: any;
  placement: TransitionPlacement;
  incomingSource: TransitionSource;
  clips: { id: string; details: Record<string, unknown> }[];
  fps: number;
  timeMs: number;
}

export function useOffscreenVideos({
  activeTransition,
  placement,
  incomingSource,
  clips,
  fps,
  timeMs,
}: UseOffscreenVideosOptions) {
  const offscreenVideoARef = useRef<HTMLVideoElement | null>(null);
  const offscreenVideoBRef = useRef<HTMLVideoElement | null>(null);
  const videosReadyRef = useRef(false);
  const textureSmRef = useRef<(TextureStateMachine & { getState?: () => string }) | null>(null);
  const activeTransitionIdRef = useRef<string | null>(null);
  const timeMsRef = useRef(timeMs);
  timeMsRef.current = timeMs;

  const currentId = activeTransition?.transition?.id ?? null;

  useEffect(() => {
    if (currentId === activeTransitionIdRef.current) return;
    activeTransitionIdRef.current = currentId;

    videosReadyRef.current = false;

    if (!activeTransition) {
      if (offscreenVideoARef.current) {
        offscreenVideoARef.current.pause();
        offscreenVideoARef.current.src = "";
        offscreenVideoARef.current = null;
      }
      if (offscreenVideoBRef.current) {
        offscreenVideoBRef.current.pause();
        offscreenVideoBRef.current.src = "";
        offscreenVideoBRef.current = null;
      }
      textureSmRef.current = null;
      return;
    }

    const _probeOverlap = activeTransition.overlap.presentationWindow;
    if (placement === "BETWEEN" && isTransitionDebugEnabled()) {
      console.log(`[Transition:PROBE-MOUNTED] ${activeTransition.transition.id}`, {
        transitionId: activeTransition.transition.id,
        kind: activeTransition.transition.kind,
        overlapStart: _probeOverlap.start,
        overlapEnd: _probeOverlap.end,
        timeMs: timeMsRef.current,
      });
    }

    const { transition } = activeTransition;
    const srcA = getClipSrc(transition.outgoingClipId, clips);
    const srcB = incomingSource.type === "clip" ? getClipSrc(incomingSource.clip.id, clips) : null;

    const sm = createTextureStateMachine({ fps });
    textureSmRef.current = sm as typeof textureSmRef.current;

    let readyA = !srcA;
    let readyB = !srcB;

    const checkReady = () => {
      if (readyA && readyB) {
        videosReadyRef.current = true;
      }
    };
    checkReady();

    if (srcA) {
      const vidA = document.createElement("video");
      vidA.src = srcA;
      vidA.crossOrigin = "anonymous";
      vidA.muted = true;
      vidA.playsInline = true;
      vidA.preload = "auto";
      vidA.style.position = "absolute";
      vidA.style.left = "-9999px";
      vidA.style.width = "1px";
      vidA.style.height = "1px";
      vidA.addEventListener(
        "loadeddata",
        () => {
          dbg("webgl", `Offscreen video A: loadeddata`, {
            clipId: transition.outgoingClipId,
            videoWidth: vidA.videoWidth,
            videoHeight: vidA.videoHeight,
            duration: vidA.duration,
          });
          sm.onLoaded("outgoing");
          readyA = true;
          checkReady();
        },
        { once: true }
      );
      vidA.addEventListener("seeked", () => {
        sm.onSeeked("outgoing", vidA);
      });
      document.body.appendChild(vidA);
      offscreenVideoARef.current = vidA;
    }

    if (srcB) {
      const vidB = document.createElement("video");
      vidB.src = srcB;
      vidB.crossOrigin = "anonymous";
      vidB.muted = true;
      vidB.playsInline = true;
      vidB.preload = "auto";
      vidB.style.position = "absolute";
      vidB.style.left = "-9999px";
      vidB.style.width = "1px";
      vidB.style.height = "1px";
      vidB.addEventListener(
        "loadeddata",
        () => {
          dbg("webgl", `Offscreen video B: loadeddata`, {
            clipId: transition.incomingClipId,
            videoWidth: vidB.videoWidth,
            videoHeight: vidB.videoHeight,
            duration: vidB.duration,
          });
          sm.onLoaded("incoming");
          readyB = true;
          checkReady();
        },
        { once: true }
      );
      vidB.addEventListener("seeked", () => {
        sm.onSeeked("incoming", vidB);
      });
      document.body.appendChild(vidB);
      offscreenVideoBRef.current = vidB;
    }

    return () => {
      videosReadyRef.current = false;
      textureSmRef.current = null;
      if (offscreenVideoARef.current) {
        offscreenVideoARef.current.pause();
        offscreenVideoARef.current.src = "";
        offscreenVideoARef.current.remove();
        offscreenVideoARef.current = null;
      }
      if (offscreenVideoBRef.current) {
        offscreenVideoBRef.current.pause();
        offscreenVideoBRef.current.src = "";
        offscreenVideoBRef.current.remove();
        offscreenVideoBRef.current = null;
      }
    };
  }, [activeTransition?.transition?.id]);

  return {
    offscreenVideoARef,
    offscreenVideoBRef,
    videosReadyRef,
    textureSmRef,
  };
}
