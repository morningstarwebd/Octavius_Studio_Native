/**
 * scopes-grid.tsx
 *
 * 4-up scope panel for the Color Workspace. Shows all four scopes
 * (Waveform, RGB Parade, Vectorscope, Histogram) in a single row,
 * each with a header. Tapping a scope name in the header switches
 * to single-scope view; a 4-up dropdown switches back.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import {
  captureFrameForScopes,
  computeScopes,
  getScopeData,
} from "../video-scopes/compute-scopes";
import {
  drawWaveform,
  drawRGBParade,
  drawVectorscope,
  drawHistogram,
} from "../video-scopes/render-scopes";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  OCTAVIUS_ICON_SIZE,
  SCOPE_GLYPHS,
  OctaviusScopeAlert,
  OctaviusSnapshot,
} from "@/components/shared/octavius-icons";
import { cn } from "@/lib/utils";

type ScopeType = "waveform" | "parade" | "vectorscope" | "histogram";
type LayoutMode = "row" | ScopeType;

const LAYOUT_OPTIONS: { value: LayoutMode; label: string }[] = [
  { value: "row", label: "4 Up" },
  { value: "waveform", label: "Waveform" },
  { value: "parade", label: "RGB Parade" },
  { value: "vectorscope", label: "Vectorscope" },
  { value: "histogram", label: "Histogram" },
];

type ScopeData = ReturnType<typeof computeScopes>;

// Shared mutable ref for scope data — written by the capture loop
// inside ScopesGrid, read by ScopeCell draw callbacks.
let cachedScopeData: ScopeData | null = null;

interface ScopeCellProps {
  title: string;
  scope: string;
  size: { w: number; h: number };
  draw: (ctx: CanvasRenderingContext2D, w: number, h: number) => void;
}

function ScopeCell({ title, scope, size, draw }: ScopeCellProps) {
  const ScopeGlyph = SCOPE_GLYPHS[scope];
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rafRef = useRef<number>(0);

  const loop = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas) {
      rafRef.current = requestAnimationFrame(loop);
      return;
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) {
      rafRef.current = requestAnimationFrame(loop);
      return;
    }
    const w = canvas.width;
    const h = canvas.height;
    if (w < 1 || h < 1) {
      rafRef.current = requestAnimationFrame(loop);
      return;
    }
    ctx.fillStyle = "rgb(13,14,16)";
    ctx.fillRect(0, 0, w, h);
    if (cachedScopeData) draw(ctx, w, h);
    rafRef.current = requestAnimationFrame(loop);
  }, [draw]);

  useEffect(() => {
    rafRef.current = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(rafRef.current);
  }, [loop]);

  useEffect(() => {
    const c = canvasRef.current;
    if (!c) return;
    c.width = size.w;
    c.height = size.h;
  }, [size.w, size.h]);

  return (
    <div className="flex flex-col bg-[rgb(17,17,20)] border border-border/30 rounded-sm overflow-hidden min-w-0 min-h-0">
      <div className="px-2 py-0.5 text-[9px] uppercase tracking-wide text-muted-foreground bg-card/70 border-b border-border/30 flex-shrink-0 flex items-center gap-1.5">
        {ScopeGlyph && <ScopeGlyph size={OCTAVIUS_ICON_SIZE.timeline} />}
        <span className="min-w-0 truncate">{title}</span>
      </div>
      <div className="flex-1 min-h-0 min-w-0">
        <canvas ref={canvasRef} className="w-full h-full" />
      </div>
    </div>
  );
}

export function ScopesGrid() {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [layout, setLayout] = useState<LayoutMode>("row");
  const [grid, setGrid] = useState({ w: 0, h: 0 });

  // Start the capture loop only while ScopesGrid is mounted.
  // This replaces the old module-level ensureCapture() which ran
  // an infinite requestAnimationFrame loop from import time and
  // caused the browser cursor to spin continuously.
  useEffect(() => {
    let rafId = 0;
    let running = true;
    let inflight = false;
    // Skip the recompute when the delivered frame has not advanced. Without
    // this the loop ran `computeScopes` on every animation frame — including
    // every frame of a panel-resize drag — even though the pixels were
    // identical, which is what made resizing unresponsive.
    let lastSequence: number | null = null;
    const tick = () => {
      if (!running) return;
      // Phase 1: native delivered frame (readback). The capture itself is
      // rate-limited and shared; async with an in-flight guard so reads never
      // stack.
      if (!inflight) {
        inflight = true;
        void captureFrameForScopes().then(({ image, sequence }) => {
          inflight = false;
          if (!running || !image) return;
          if (sequence !== null && sequence === lastSequence) return;
          lastSequence = sequence;
          cachedScopeData = computeScopes(image);
        });
      }
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
    return () => {
      running = false;
      cancelAnimationFrame(rafId);
    };
  }, []);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      const rect = entries[0]?.contentRect;
      if (rect) setGrid({ w: rect.width, h: rect.height });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const showAll = layout === "row";
  const showWave = showAll || layout === "waveform";
  const showParade = showAll || layout === "parade";
  const showVectorscope = showAll || layout === "vectorscope";
  const showHistogram = showAll || layout === "histogram";

  const visibleCount = [showWave, showParade, showVectorscope, showHistogram].filter(Boolean).length;
  const cellSize = (key: ScopeType) => {
    if (showAll) {
      const w = visibleCount > 0 ? Math.floor(grid.w / visibleCount) : 0;
      return { w, h: grid.h };
    }
    if (layout === key) return { w: grid.w, h: grid.h };
    return { w: 0, h: 0 };
  };

  const drawWave = useCallback(
    (ctx: CanvasRenderingContext2D, w: number, h: number) => {
      drawWaveform(ctx, (cachedScopeData ?? getScopeData()).waveform, w, h);
    },
    []
  );
  const drawParade = useCallback(
    (ctx: CanvasRenderingContext2D, w: number, h: number) => {
      drawRGBParade(ctx, (cachedScopeData ?? getScopeData()).rgbParade, w, h);
    },
    []
  );
  const drawVectorscopeFn = useCallback(
    (ctx: CanvasRenderingContext2D, w: number, h: number) => {
      drawVectorscope(ctx, cachedScopeData ?? getScopeData(), Math.min(w, h));
    },
    []
  );
  const drawHistogramFn = useCallback(
    (ctx: CanvasRenderingContext2D, w: number, h: number) => {
      drawHistogram(ctx, (cachedScopeData ?? getScopeData()).histogram, w, h);
    },
    []
  );

  const setScope = (s: ScopeType) => {
    if (showAll) {
      setLayout(s);
    } else {
      // toggle back to row if same
      setLayout((cur) => (cur === s ? "row" : s));
    }
  };

  return (
    <div className="h-full flex flex-col bg-card">
      <div className="flex items-center justify-between px-2 py-1 border-b border-border/40 text-[10px] flex-shrink-0">
        <div className="flex items-center gap-2 text-muted-foreground">
          <span>Scopes</span>
          <div className="flex items-center gap-0.5">
            <ScopeTab label="Waveform" active={showAll || layout === "waveform"} onClick={() => setScope("waveform")} />
            <ScopeTab label="Parade" active={layout === "parade"} onClick={() => setScope("parade")} />
            <ScopeTab label="Vectorscope" active={layout === "vectorscope"} onClick={() => setScope("vectorscope")} />
            <ScopeTab label="Histogram" active={layout === "histogram"} onClick={() => setScope("histogram")} />
          </div>
        </div>
        <div className="flex items-center gap-1">
          <Select value={layout} onValueChange={(v) => setLayout(v as LayoutMode)}>
            <SelectTrigger className="h-5 text-[10px] w-[100px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {LAYOUT_OPTIONS.map((o) => (
                <SelectItem key={o.value} value={o.value} className="text-[10px]">
                  {o.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <button
            className="p-1 rounded text-muted-foreground hover:text-foreground"
            title="Snapshot"
          >
            <OctaviusSnapshot size={OCTAVIUS_ICON_SIZE.panel} />
          </button>
          <button
            className="p-1 rounded text-muted-foreground hover:text-foreground"
            title="Alerts"
          >
            <OctaviusScopeAlert size={OCTAVIUS_ICON_SIZE.panel} />
          </button>
        </div>
      </div>
      <div
        ref={containerRef}
        className={showAll ? "flex-1 grid gap-1 p-1 min-h-0" : "flex-1 p-1 min-h-0"}
        style={showAll ? { gridTemplateColumns: "repeat(4, minmax(0, 1fr))" } : undefined}
      >
        {showWave && (
          <ScopeCell
            title="Waveform"
            scope="waveform"
            size={cellSize("waveform")}
            draw={drawWave}
          />
        )}
        {showParade && (
          <ScopeCell
            title="RGB Parade"
            scope="parade"
            size={cellSize("parade")}
            draw={drawParade}
          />
        )}
        {showVectorscope && (
          <ScopeCell
            title="Vectorscope"
            scope="vectorscope"
            size={cellSize("vectorscope")}
            draw={drawVectorscopeFn}
          />
        )}
        {showHistogram && (
          <ScopeCell
            title="Histogram"
            scope="histogram"
            size={cellSize("histogram")}
            draw={drawHistogramFn}
          />
        )}
      </div>
    </div>
  );
}

function ScopeTab({ label, active, onClick }: { label: string; active: boolean; onClick: () => void }) {
  return (
    <button onClick={onClick} className={cn("px-2 py-0.5 rounded text-[10px]", active ? "bg-primary text-primary-foreground" : "text-muted-foreground hover:text-foreground")}>
      {label}
    </button>
  );
}
