/**
 * mini-timeline.tsx
 *
 * Compact "clip strip" used in the Color Workspace. Shows all clips on
 * the active video track with a draggable playhead. Time scale is
 * intentionally hidden - only the clips are visible (per design).
 * Reads previewUrl from clip.metadata for thumbnails.
 */
import { useEffect, useMemo, useRef, useState, useCallback } from "react";
import {
  useEngineTracks,
  useEngineClips,
  useEnginePlayhead,
  useEngineDispatch,
  useEngineSelector,
  useEngineDuration,
} from "../../engine";
import { setPlayhead, setSelection } from "../../engine/commands";
import { driveNativeTransport } from "../../player/native-transport-driver";
import { driveNativeAudio } from "../../player/native-audio-driver";
import { selectActiveClip } from "../../engine/selectors";
import { pxToMs } from "../../engine/time-scale";
import { cn } from "@/lib/utils";
import {
  Image as ImageIcon,
  Square,
  Sparkles,
  Film,
  Layers,
  Music,
} from "lucide-react";

function getClipTypeIcon(type: string) {
  switch (type) {
    case "adjustment":
      return Layers;
    case "colormatte":
      return Square;
    case "video":
      return Film;
    case "image":
      return ImageIcon;
    case "audio":
      return Music;
    default:
      return Sparkles;
  }
}

function getClipPreviewUrl(clip: { metadata?: Record<string, unknown> }): string | undefined {
  const meta = clip.metadata || {};
  return (meta.previewUrl as string | undefined) || (meta.thumbnail as string | undefined);
}

function formatMs(ms: number): string {
  const total = Math.floor(ms / 1000);
  const m = Math.floor(total / 60);
  const s = total % 60;
  const f = Math.floor((ms % 1000) / 10);
  return `${m.toString().padStart(2, "0")}:${s.toString().padStart(2, "0")}:${f.toString().padStart(2, "0")}`;
}

export function MiniTimeline() {
  const tracks = useEngineTracks();
  const clips = useEngineClips();
  const playhead = useEnginePlayhead();
  const dispatch = useEngineDispatch();
  const duration = useEngineDuration();
  const activeClip = useEngineSelector(selectActiveClip);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [containerWidth, setContainerWidth] = useState(0);
  const [tab, setTab] = useState<"clips" | "nodes" | "grades">("clips");

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width ?? 0;
      setContainerWidth(w);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const stripClips = useMemo(() => {
    const videoTrackIds = new Set(
      tracks.filter((t) => t.type === "video").map((t) => t.id)
    );
    const result = [];
    for (const c of clips) {
      if (!videoTrackIds.has(c.trackId)) continue;
      result.push({
        id: c.id,
        type: c.type,
        name: c.name,
        startMs: c.display.from,
        endMs: c.display.to,
        trackId: c.trackId,
        previewUrl: getClipPreviewUrl(c),
      });
    }
    return result.sort((a, b) => a.startMs - b.startMs);
  }, [clips, tracks]);

  const totalDuration = Math.max(duration || 0, 1);
  const pxPerMs = containerWidth > 0 && totalDuration > 0 ? containerWidth / totalDuration : 0;

  const handleScrub = useCallback(
    (clientX: number) => {
      const el = containerRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      const x = Math.max(0, Math.min(rect.width, clientX - rect.left));
      const ms = pxToMs(x, pxPerMs);
      dispatch(setPlayhead(ms));
      if (Number.isFinite(ms)) {
        void driveNativeTransport({ type: "seek", timeMs: ms });
        void driveNativeAudio({ type: "seek", timeMs: ms });
      }
    },
    [dispatch, pxPerMs]
  );

  return (
    <div className="flex flex-col h-full bg-card border-t border-border/60">
      {/* Tabs row */}
      <div className="flex items-center justify-between px-2 py-1 border-b border-border/40 flex-shrink-0">
        <div className="flex items-center gap-2 text-[10px]">
          <button
            onClick={() => setTab("clips")}
            className={cn(
              "flex items-center gap-1 px-2 py-0.5 rounded",
              tab === "clips"
                ? "bg-primary text-primary-foreground"
                : "text-muted-foreground hover:text-foreground"
            )}
          >
            <span className="w-2.5 h-2.5 rounded-sm border border-current inline-block" />
            Clips
          </button>
          <button
            onClick={() => setTab("nodes")}
            className={cn(
              "flex items-center gap-1 px-2 py-0.5 rounded",
              tab === "nodes"
                ? "bg-primary text-primary-foreground"
                : "text-muted-foreground hover:text-foreground"
            )}
          >
            <span className="w-2.5 h-2.5 rounded-full border border-current inline-block" />
            Nodes
          </button>
          <button
            onClick={() => setTab("grades")}
            className={cn(
              "flex items-center gap-1 px-2 py-0.5 rounded",
              tab === "grades"
                ? "bg-primary text-primary-foreground"
                : "text-muted-foreground hover:text-foreground"
            )}
          >
            <span className="w-2.5 h-2.5 rounded-sm border border-current inline-block" />
            Grades
          </button>
        </div>
        <div className="flex items-center gap-2 text-[10px] text-muted-foreground">
          <span>All Clips</span>
          <span aria-hidden>·</span>
          <span>{stripClips.length} clip{stripClips.length === 1 ? "" : "s"}</span>
        </div>
      </div>

      {/* Strip */}
      <div
        ref={containerRef}
        className="flex-1 relative cursor-pointer select-none overflow-hidden"
        onPointerDown={(e) => {
          handleScrub(e.clientX);
          let rafId: number | null = null;
          let pendingX = 0;
          const move = (ev: PointerEvent) => {
            pendingX = ev.clientX;
            if (rafId === null) {
              rafId = requestAnimationFrame(() => {
                rafId = null;
                handleScrub(pendingX);
              });
            }
          };
          const up = () => {
            if (rafId !== null) cancelAnimationFrame(rafId);
            window.removeEventListener("pointermove", move);
            window.removeEventListener("pointerup", up);
          };
          window.addEventListener("pointermove", move);
          window.addEventListener("pointerup", up);
        }}
      >
        {stripClips.length === 0 && (
          <div className="absolute inset-0 flex items-center justify-center text-[10px] text-muted-foreground">
            No clips on the timeline yet
          </div>
        )}
        {stripClips.map((c, i) => {
          const left = c.startMs * pxPerMs;
          const width = Math.max(60, (c.endMs - c.startMs) * pxPerMs);
          const Icon = getClipTypeIcon(c.type);
          const isActive = activeClip?.id === c.id;
          const isColor = c.type === "adjustment" || c.type === "colormatte";
          return (
            <div
              key={c.id}
              onClick={(e) => {
                e.stopPropagation();
                dispatch(setSelection([c.id]));
                dispatch(setPlayhead(c.startMs));
                void driveNativeTransport({ type: "seek", timeMs: c.startMs });
                void driveNativeAudio({ type: "seek", timeMs: c.startMs });
              }}
              className={cn(
                "absolute top-1 bottom-1 rounded-sm overflow-hidden border flex flex-col cursor-pointer transition-[border-color,box-shadow] hover:ring-1 hover:ring-primary/30",
                isActive
                  ? "border-primary ring-1 ring-primary/40"
                  : "border-border/60 hover:border-border",
                isColor
                  ? "bg-gradient-to-br from-amber-500/40 to-rose-500/20"
                  : "bg-muted/40"
              )}
              style={{ left, width: `min(${width}px, ${containerWidth - left}px)` }}
              title={`${c.name} · ${c.type} — click to select`}
            >
              {c.previewUrl && !isColor ? (
                <img
                  src={c.previewUrl}
                  alt={c.name}
                  className="flex-1 w-full object-cover"
                  draggable={false}
                />
              ) : (
                <div className="flex-1 w-full flex items-center justify-center bg-gradient-to-br from-muted/30 to-muted/10">
                  <Icon className="w-4 h-4 text-muted-foreground" />
                </div>
              )}
              <div className="flex items-center justify-between px-1 py-0.5 bg-black/60 text-[8px] text-white/80 flex-shrink-0">
                <span className="font-mono opacity-80">
                  {String(i + 1).padStart(2, "0")}
                </span>
                <span className="font-mono tabular-nums">
                  {formatMs(c.startMs)}
                </span>
              </div>
            </div>
          );
        })}

        {/* Playhead */}
        {pxPerMs > 0 && (
          <div
            className="absolute top-0 bottom-0 w-px bg-primary pointer-events-none"
            style={{ left: playhead * pxPerMs }}
          >
            <div className="absolute -top-1 -left-[5px] w-2.5 h-2.5 rotate-45 bg-primary" />
          </div>
        )}
      </div>
    </div>
  );
}
