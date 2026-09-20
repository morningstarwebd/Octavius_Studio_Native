/**
 * hooks/use-timeline-events.ts
 *
 * Bridge between the player-bus and the engine.
 *
 * Player-bus PLAY/PAUSE/TOGGLE_PLAY events are routed to the engine
 * store as `setPlaying` commands. The player.tsx component observes
 * `ui.isPlaying` and imperatively drives whichever player path is
 * currently active (live Remotion or cached <video>). This is what
 * makes a single play/pause button work for both paths.
 *
 * SEEK still goes to both the live player (via `seekTo`) and the
 * engine store so the timeline ruler updates.
 *
 * Player frame updates from the live path are written back to the
 * engine store as `setPlayhead` so the timeline ruler follows the
 * playback.  This is the only place we read the live player back.
 */
import { useEffect, useRef } from "react";
import { usePlayerRef } from "../engine/engine-hooks";
import { engineStore } from "../engine/engine-core";
import { onPlayerEvent } from "./player-bus";
import { setPlaying } from "../engine/commands";
import { getLivePlayheadMs } from "../player/media-playhead";
import { pushLivePlayhead, flushLivePlayhead } from "../player/live-playhead";
import { driveNativeTransport } from "../player/native-transport-driver";
import { driveNativeAudio } from "../player/native-audio-driver";
import { createEditorDispatcher } from "../bridge/dispatch-facade";

// Lock 1: transport intents (setPlaying) go through the ONE facade so the
// native store learns transport state. Module-level: engineStore is the
// singleton, so one shared dispatcher is correct (no per-render binding).
// Local leg runs synchronously first (web timing unchanged); native leg is
// fire-and-forget with failures reported by the facade, never thrown here.
const dispatchIntent = createEditorDispatcher((command, opts) =>
  engineStore.dispatch(command, opts),
);

const useTimelineEvents = (): void => {
  const playerRef = usePlayerRef();
  const fpsRef = useRef<number>(30);
  const isPlayingRef = useRef<boolean>(false);
  const cachedActiveRef = useRef<boolean>(false);

  useEffect(() => {
    const unsub = engineStore.subscribe((state) => {
      const fps = state.sequences[state.rootSequenceId]?.fps ?? 30;
      fpsRef.current = fps;
      isPlayingRef.current = state.ui?.isPlaying ?? false;
    });
    return unsub;
  }, []);

  // Track whether the cached segment path is active.  When it is,
  // the live player's frameupdate handler must NOT dispatch setPlayhead
  // — the cached RAF loop (use-cached-playhead-advance) is the sole
  // source of truth for the playhead during cached playback.
  useEffect(() => {
    const unsub = engineStore.subscribe((state) => {
      // playerRef is null when the cached path is active (the live
      // Remotion player unmounts and sets playerRef to null).
      cachedActiveRef.current = (state as any).playerRef == null;
    });
    return unsub;
  }, []);

  useEffect(() => {
    if (!playerRef) return;

    const player = playerRef as any;
    if (!player?.addEventListener) return;

    let isSyncing = false;

    const handleFrameUpdate = () => {
      // Skip if: already syncing, not playing, OR cached path is active.
      // When the cached segment is playing, use-cached-playhead-advance
      // is the sole source of truth for the playhead.
      if (isSyncing || !isPlayingRef.current || cachedActiveRef.current) return;
      try {
        isSyncing = true;
        // Option 1 (media-sync fix): during auto-playback the playhead follows
        // the actual decoded video (media authority) so the timeline can't
        // outrun decode. Fall back to Remotion's frame clock when no active
        // video is available (scrub/seek/pause are already excluded by the
        // isPlayingRef guard; a mid-seek element is excluded inside the helper).
        const mediaMs = getLivePlayheadMs();
        const timeMs =
          typeof mediaMs === "number"
            ? mediaMs
            : ((player.getCurrentFrame?.() ?? 0) / fpsRef.current) * 1000;
        pushLivePlayhead(timeMs);
      } catch {
        // ignore
      } finally {
        isSyncing = false;
      }
    };

    player.addEventListener("frameupdate", handleFrameUpdate);
    return () => {
      player.removeEventListener("frameupdate", handleFrameUpdate);
    };
  }, [playerRef]);

  useEffect(() => {
    const unsub = onPlayerEvent((event) => {
      const ref = playerRef;
      // W7.1: mirror every transport intent into the native engine. This is
      // ADDITIVE — the web path below still drives the player element for
      // pixels; the native clock additionally becomes the playhead authority
      // (see native-transport-driver.ts). A no-op outside the Tauri shell.
      // Phase 9: the native cpal sink rides the same intents (coverage is
      // disjoint by construction — blob rows lack native paths, native rows
      // lack playable URLs — so no mute arbitration; see
      // native-audio-driver.ts).
      switch (event.type) {
        case "SEEK":
          driveNativeTransport({ type: "seek", timeMs: event.timeMs });
          driveNativeAudio({ type: "seek", timeMs: event.timeMs });
          break;
        case "PLAY":
          driveNativeTransport({ type: "play" });
          driveNativeAudio({ type: "play" });
          break;
        case "PAUSE":
          driveNativeTransport({ type: "pause" });
          driveNativeAudio({ type: "pause" });
          break;
        case "TOGGLE_PLAY":
          driveNativeTransport({
            type: "toggle",
            currentlyPlaying: engineStore.getState().ui?.isPlaying ?? false,
          });
          driveNativeAudio(
            engineStore.getState().ui?.isPlaying ? { type: "pause" } : { type: "play" },
          );
          break;
        case "SEEK_BY_FRAMES": {
          driveNativeTransport({ type: "stepFrames", frames: event.frames });
          // Both native legs belong in THIS switch — the switch above is the
          // native mirror, the switch below is the web player. The sink's target
          // is derived from the STORE playhead, exactly as the timeline header's
          // frame buttons derive theirs, and never from the web player's `ref`:
          // it used to live in the web switch behind `if (!ref) return`, so in
          // the shell the sink leg silently disappeared whenever no player
          // element was mounted, and its target came from a TypeScript-only
          // object rather than the playhead the user can see.
          const stepFps = fpsRef.current > 0 ? fpsRef.current : 30;
          const stepBaseMs = engineStore.getState().ui?.playheadTime ?? 0;
          driveNativeAudio({
            type: "seek",
            timeMs: Math.max(0, stepBaseMs + (event.frames / stepFps) * 1000),
          });
          break;
        }
      }
      switch (event.type) {
        case "SEEK": {
          pushLivePlayhead(event.timeMs, { force: true });
          void dispatchIntent(setPlaying(false), { skipHistory: true });
          if (ref) {
            const frame = Math.round((event.timeMs / 1000) * fpsRef.current);
            try { ref.seekTo(frame); } catch { /* ignore */ }
          }
          break;
        }
        case "PLAY":
          void dispatchIntent(setPlaying(true), { skipHistory: true });
          if (ref) {
            try { ref.play(); } catch { /* ignore */ }
          }
          break;
        case "PAUSE":
          void dispatchIntent(setPlaying(false), { skipHistory: true });
          // Land the exact final playhead in the store before isPlaying flips,
          // since the provider switches to reading the store (not the ref) once
          // paused — avoids up to one throttle-window of staleness at rest.
          flushLivePlayhead();
          if (ref) {
            try { ref.pause(); } catch { /* ignore */ }
          }
          break;
        case "TOGGLE_PLAY": {
          const current = engineStore.getState().ui?.isPlaying ?? false;
          void dispatchIntent(setPlaying(!current), { skipHistory: true });
          if (ref) {
            try {
              if (current) ref.pause(); else ref.play();
            } catch { /* ignore */ }
          }
          break;
        }
        case "SEEK_BY_FRAMES": {
          if (!ref) return;
          try {
            const currentFrame = (ref as any).getCurrentFrame?.() ?? 0;
            const targetFrame = Math.round(currentFrame) + event.frames;
            ref.seekTo(targetFrame);
          } catch { /* ignore */ }
          break;
        }
      }
    });
    return unsub;
  }, [playerRef]);
};

export default useTimelineEvents;