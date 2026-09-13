/**
 * debug/render-debug-overlay.tsx
 *
 * Per-frame debug overlay for the render system.
 *
 * Displays real-time information about:
 *   - FPS and frame timing
 *   - Cache status (green/yellow/red) for current playhead position
 *   - Active segment and path (cached vs live)
 *   - Render queue stats
 *   - OPFS storage usage
 *   - Audio sync status
 *
 * Toggle with Ctrl+Shift+D (or Cmd+Shift+D on Mac).
 * Position: top-right corner, semi-transparent overlay.
 */

"use client";

import React, { useEffect, useState, useRef, useCallback } from "react";
import { useEngineSelector } from "../engine/engine-provider";
import { selectDuration, selectPlayheadTime } from "../engine/selectors";
import { getCurrentTier, getPersistedEntries, subscribePreviewCacheStatus } from "../render/preview-cache/manager";
import { getRenderQueue, type RenderQueueStats } from "../render/render-queue";
import { opfsStorage } from "../render/preview-cache/opfs-storage";
import { isWebCodecsSupported } from "../render/proxy-generator";

interface DebugOverlayProps {
  /** Whether the overlay is visible */
  visible?: boolean;
  /** Position of the overlay */
  position?: "top-left" | "top-right" | "bottom-left" | "bottom-right";
}

interface FrameStats {
  fps: number;
  frameTime: number;
  lastFrameTime: number;
}

interface CacheStatus {
  status: "green" | "yellow" | "red";
  segmentId: string | null;
  segmentRange: string | null;
  path: "cached" | "live";
}

interface StorageStats {
  renderBytes: number;
  proxyBytes: number;
  audioBytes: number;
  totalBytes: number;
}

export const RenderDebugOverlay: React.FC<DebugOverlayProps> = ({
  visible = true,
  position = "top-right",
}) => {
  const [isVisible, setIsVisible] = useState(visible);
  const [frameStats, setFrameStats] = useState<FrameStats>({
    fps: 0,
    frameTime: 0,
    lastFrameTime: 0,
  });
  const [cacheStatus, setCacheStatus] = useState<CacheStatus>({
    status: "red",
    segmentId: null,
    segmentRange: null,
    path: "live",
  });
  const [queueStats, setQueueStats] = useState<RenderQueueStats>({
    pending: 0,
    running: 0,
    done: 0,
    failed: 0,
    total: 0,
  });
  const [storageStats, setStorageStats] = useState<StorageStats>({
    renderBytes: 0,
    proxyBytes: 0,
    audioBytes: 0,
    totalBytes: 0,
  });
  const [currentTier, setCurrentTier] = useState(getCurrentTier());

  const frameCountRef = useRef(0);
  const lastFpsUpdateRef = useRef(performance.now());
  const animFrameRef = useRef<number>(0);

  // Engine selectors.
  const playhead = useEngineSelector(selectPlayheadTime);
  const duration = useEngineSelector(selectDuration);
  const rootSequenceId = useEngineSelector((s) => s.rootSequenceId);

  // Toggle visibility with keyboard shortcut.
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key === "D") {
        e.preventDefault();
        setIsVisible((v) => !v);
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, []);

  // Frame timing loop.
  useEffect(() => {
    if (!isVisible) return;

    let lastTime = performance.now();

    const tick = (now: number) => {
      const delta = now - lastTime;
      lastTime = now;
      frameCountRef.current++;

      // Update frame time.
      setFrameStats((prev) => ({
        ...prev,
        frameTime: delta,
        lastFrameTime: now,
      }));

      // Update FPS every second.
      if (now - lastFpsUpdateRef.current >= 1000) {
        setFrameStats((prev) => ({
          ...prev,
          fps: frameCountRef.current,
        }));
        frameCountRef.current = 0;
        lastFpsUpdateRef.current = now;
      }

      animFrameRef.current = requestAnimationFrame(tick);
    };

    animFrameRef.current = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(animFrameRef.current);
  }, [isVisible]);

  // Subscribe to cache status changes.
  useEffect(() => {
    if (!isVisible) return;
    return subscribePreviewCacheStatus(() => {
      setCurrentTier(getCurrentTier());
    });
  }, [isVisible]);

  // Update cache status based on playhead.
  useEffect(() => {
    if (!isVisible) return;

    const entries = getPersistedEntries();
    const segments = Object.values(entries).filter((e) => e.kind === "segment");

    // Find segment covering current playhead.
    const currentSegment = segments.find(
      (s) =>
        s.kind === "segment" &&
        s.startMs <= playhead &&
        s.endMs > playhead &&
        s.rootSequenceId === rootSequenceId,
    );

    if (currentSegment && currentSegment.kind === "segment") {
      setCacheStatus({
        status: currentSegment.status === "fresh" ? "green" : "yellow",
        segmentId: currentSegment.id,
        segmentRange: `[${currentSegment.startMs.toFixed(0)}, ${currentSegment.endMs.toFixed(0)}]`,
        path: "cached",
      });
    } else {
      setCacheStatus({
        status: "red",
        segmentId: null,
        segmentRange: null,
        path: "live",
      });
    }
  }, [playhead, rootSequenceId, isVisible]);

  // Update queue stats periodically.
  useEffect(() => {
    if (!isVisible) return;

    const interval = setInterval(() => {
      const queue = getRenderQueue();
      setQueueStats(queue.getStats());
    }, 500);

    return () => clearInterval(interval);
  }, [isVisible]);

  // Update storage stats periodically.
  useEffect(() => {
    if (!isVisible) return;

    const updateStorage = async () => {
      const renderBytes = await opfsStorage.totalBytes("render");
      const proxyBytes = await opfsStorage.totalBytes("proxy");
      const audioBytes = await opfsStorage.totalBytes("audio");
      setStorageStats({
        renderBytes,
        proxyBytes,
        audioBytes,
        totalBytes: renderBytes + proxyBytes + audioBytes,
      });
    };

    updateStorage();
    const interval = setInterval(updateStorage, 5000);
    return () => clearInterval(interval);
  }, [isVisible]);

  const formatBytes = useCallback((bytes: number): string => {
    if (bytes === 0) return "0 B";
    const k = 1024;
    const sizes = ["B", "KB", "MB", "GB"];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return `${parseFloat((bytes / Math.pow(k, i)).toFixed(1))} ${sizes[i]}`;
  }, []);

  const formatMs = useCallback((ms: number): string => {
    return `${ms.toFixed(1)}ms`;
  }, []);

  if (!isVisible) return null;

  const positionStyles: React.CSSProperties = {
    position: "fixed",
    zIndex: 99999,
    padding: "8px 12px",
    backgroundColor: "rgba(0, 0, 0, 0.85)",
    color: "#fff",
    fontFamily: "monospace",
    fontSize: "11px",
    lineHeight: "1.4",
    borderRadius: "4px",
    pointerEvents: "none",
    userSelect: "none",
    minWidth: "200px",
    ...(position === "top-left" && { top: 8, left: 8 }),
    ...(position === "top-right" && { top: 8, right: 8 }),
    ...(position === "bottom-left" && { bottom: 8, left: 8 }),
    ...(position === "bottom-right" && { bottom: 8, right: 8 }),
  };

  const statusColor = {
    green: "#22c55e",
    yellow: "#eab308",
    red: "#ef4444",
  };

  return (
    <div style={positionStyles}>
      {/* Header */}
      <div style={{ borderBottom: "1px solid #333", paddingBottom: "4px", marginBottom: "4px" }}>
        <strong>Render Debug</strong>
        <span style={{ marginLeft: "8px", color: "#888" }}>
          Ctrl+Shift+D to toggle
        </span>
      </div>

      {/* Frame Stats */}
      <div style={{ marginBottom: "4px" }}>
        <span style={{ color: "#888" }}>FPS:</span>{" "}
        <span style={{ color: frameStats.fps >= 24 ? "#22c55e" : frameStats.fps >= 15 ? "#eab308" : "#ef4444" }}>
          {frameStats.fps}
        </span>
        <span style={{ marginLeft: "8px", color: "#888" }}>Frame:</span>{" "}
        <span>{formatMs(frameStats.frameTime)}</span>
      </div>

      {/* Playhead */}
      <div style={{ marginBottom: "4px" }}>
        <span style={{ color: "#888" }}>Playhead:</span>{" "}
        <span>{formatMs(playhead)}</span>
        <span style={{ color: "#666" }}> / {formatMs(duration)}</span>
      </div>

      {/* Cache Status */}
      <div style={{ marginBottom: "4px" }}>
        <span style={{ color: "#888" }}>Cache:</span>{" "}
        <span style={{ color: statusColor[cacheStatus.status] }}>
          ● {cacheStatus.status.toUpperCase()}
        </span>
        <span style={{ marginLeft: "8px", color: "#888" }}>Path:</span>{" "}
        <span style={{ color: cacheStatus.path === "cached" ? "#22c55e" : "#eab308" }}>
          {cacheStatus.path}
        </span>
      </div>

      {cacheStatus.segmentId && (
        <div style={{ marginBottom: "4px", color: "#666", fontSize: "10px" }}>
          Segment: {cacheStatus.segmentId.substring(0, 8)}... {cacheStatus.segmentRange}
        </div>
      )}

      {/* Tier */}
      <div style={{ marginBottom: "4px" }}>
        <span style={{ color: "#888" }}>Tier:</span>{" "}
        <span style={{ color: "#60a5fa" }}>{currentTier}</span>
        <span style={{ marginLeft: "8px", color: "#888" }}>WebCodecs:</span>{" "}
        <span style={{ color: isWebCodecsSupported() ? "#22c55e" : "#ef4444" }}>
          {isWebCodecsSupported() ? "Yes" : "No"}
        </span>
      </div>

      {/* Render Queue */}
      <div style={{ marginBottom: "4px" }}>
        <span style={{ color: "#888" }}>Queue:</span>{" "}
        <span>
          {queueStats.running > 0 && (
            <span style={{ color: "#eab308" }}>{queueStats.running} running </span>
          )}
          {queueStats.pending > 0 && (
            <span style={{ color: "#60a5fa" }}>{queueStats.pending} pending </span>
          )}
          {queueStats.done > 0 && (
            <span style={{ color: "#22c55e" }}>{queueStats.done} done </span>
          )}
          {queueStats.failed > 0 && (
            <span style={{ color: "#ef4444" }}>{queueStats.failed} failed </span>
          )}
          {queueStats.total === 0 && <span style={{ color: "#666" }}>idle</span>}
        </span>
      </div>

      {/* Storage */}
      <div style={{ borderTop: "1px solid #333", paddingTop: "4px", marginTop: "4px" }}>
        <div>
          <span style={{ color: "#888" }}>Render:</span>{" "}
          <span>{formatBytes(storageStats.renderBytes)}</span>
        </div>
        <div>
          <span style={{ color: "#888" }}>Proxy:</span>{" "}
          <span>{formatBytes(storageStats.proxyBytes)}</span>
        </div>
        <div>
          <span style={{ color: "#888" }}>Audio:</span>{" "}
          <span>{formatBytes(storageStats.audioBytes)}</span>
        </div>
        <div style={{ fontWeight: "bold" }}>
          <span style={{ color: "#888" }}>Total:</span>{" "}
          <span>{formatBytes(storageStats.totalBytes)}</span>
        </div>
      </div>
    </div>
  );
};

export default RenderDebugOverlay;
