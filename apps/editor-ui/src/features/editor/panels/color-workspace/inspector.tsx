/**
 * inspector.tsx
 *
 * Right-hand inspector for the Color Workspace.
 * A simple shadcn Accordion list of the color tools. The tool-rail
 * (left) drives which accordion is open via `activeTool` prop.
 *
 * Each section reads / writes the ACTIVE CLIP's per-clip effects
 * (cc-lumetri + cc-asc-cdl) through the grading bridge — identical
 * to what you would edit by hand in the Effect Controls panel.
 * No global grading state is involved.
 */
import { useEffect, useState } from "react";
import {
  Accordion,
  AccordionContent,
  AccordionItem,
  AccordionTrigger,
} from "@/components/ui/accordion";
import { BasicCorrection } from "./basic-correction";
import { ColorWheels } from "./color-wheels";
import { Curves } from "./curves";
import { HSLSecondary } from "./hsl-secondary";
import { Vignette } from "./vignette";
import { Qualifier } from "./qualifier";
import { LUTTool } from "./lut-tool";
import { useEngineSelector } from "../../engine";
import { selectActiveClip } from "../../engine/selectors";
import { formatTimelineUnit } from "../../utils/format";
import { MoreHorizontal, RotateCcw } from "lucide-react";
import type { ColorToolId } from "./tool-rail";
import { cn } from "@/lib/utils";

interface InspectorProps {
  clipId: string;
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
  activeTool: ColorToolId;
  onResetAll: () => void;
}

const TOOL_SECTION: Record<ColorToolId, string> = {
  primary: "basic",
  gallery: "basic",
  nodes: "basic",
  wheels: "wheels",
  curves: "curves",
  hsl: "hsl",
  qualifier: "qualifier",
  lut: "lut",
  "asc-cdl": "asc-cdl",
  vignette: "vignette",
  mask: "qualifier",
  tracker: "basic",
  sizing: "basic",
};

export function Inspector({ clipId: _clipId, params, onUpdate, activeTool, onResetAll }: InspectorProps) {
  const activeClip = useEngineSelector(selectActiveClip);
  const [open, setOpen] = useState<string[]>(["basic"]);

  // Sync the tool-rail selection to the accordion
  useEffect(() => {
    const section = TOOL_SECTION[activeTool];
    if (!section) return;
    setOpen((prev) => (prev.includes(section) ? prev : [...prev, section]));
  }, [activeTool]);

  return (
    <div className="h-full flex flex-col bg-card">
      {/* Header: clip name + timecode */}
      <div className="flex items-center justify-between gap-2 px-2 py-1.5 border-b border-border/40 flex-shrink-0">
        <div className="flex flex-col min-w-0">
          <div className="text-[11px] font-medium truncate max-w-[200px]">
            {activeClip?.name ?? "No clip selected"}
          </div>
          <div className="text-[9px] text-muted-foreground font-mono tabular-nums">
            {activeClip
              ? formatTimelineUnit(activeClip.display.from, 30)
              : "00:00:00"}
          </div>
        </div>
        <div className="flex items-center gap-1">
          <button
            onClick={onResetAll}
            className="p-1 rounded text-muted-foreground hover:text-foreground"
            title="Reset all"
          >
            <RotateCcw className="w-3.5 h-3.5" />
          </button>
          <button className="p-1 rounded text-muted-foreground hover:text-foreground" title="More">
            <MoreHorizontal className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Accordion list — mirrors the mockup: Basic, Wheels, Curves, HSL, Qualifier, LUT, ASC CDL, Vignette */}
      <div className="flex-1 min-h-0 overflow-y-auto no-scrollbar">
        <Accordion
          type="multiple"
          value={open}
          onValueChange={(v) => setOpen(v)}
          className="px-2 pb-2"
        >
          <AccordionItem value="basic" className="border-b border-border/40">
            <AccordionTrigger
              className={cn(
                "text-[10px] font-medium uppercase tracking-wide hover:no-underline py-1.5",
                activeTool === "primary" && "text-primary"
              )}
            >
              Basic Correction
            </AccordionTrigger>
            <AccordionContent className="pb-1.5">
              <BasicCorrection params={params} onUpdate={onUpdate} />
            </AccordionContent>
          </AccordionItem>

          <ToolSection id="wheels" title="Wheels" active={activeTool === "wheels"}>
            <ColorWheels params={params} onUpdate={onUpdate} />
          </ToolSection>
          <ToolSection id="curves" title="Curves" active={activeTool === "curves"}>
            <Curves params={params} onUpdate={onUpdate} />
          </ToolSection>
          <ToolSection id="hsl" title="HSL" active={activeTool === "hsl"}>
            <HSLSecondary params={params} onUpdate={onUpdate} />
          </ToolSection>
          <ToolSection id="qualifier" title="Qualifier" active={activeTool === "qualifier"}>
            <Qualifier params={params} onUpdate={onUpdate} />
          </ToolSection>
          <ToolSection id="lut" title="LUT" active={activeTool === "lut"}>
            <LUTTool params={params} onUpdate={onUpdate} />
          </ToolSection>
          <ToolSection id="asc-cdl" title="ASC CDL" active={activeTool === "asc-cdl"}>
            <AscCdlSection params={params} onUpdate={onUpdate} />
          </ToolSection>
          <ToolSection id="vignette" title="Vignette" active={activeTool === "vignette"}>
            <Vignette params={params} onUpdate={onUpdate} />
          </ToolSection>
        </Accordion>
      </div>
    </div>
  );
}

function AscCdlSection({
  params,
  onUpdate,
}: {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}) {
  // LUT/ASC-CDL in the workspace ride the same Lumetri/ASC-CDL effect
  // stack as the Edit workspace. These controls surface the `cc-asc-cdl`
  // effect params (slope/offset/power/saturation). When no ASC-CDL effect
  // exists on the clip, the first slider drag auto-creates it via the
  // clip's ASC-CDL bridge (handled in the tool's own onUpdate wiring if
  // needed) — for Lumetri-bound LUT we still surface the mapping here
  // as a compact helper; advanced ASC-CDL users add the dedicated effect
  // through Effect Controls.
  const getNum = (obj: Record<string, unknown>, key: string, fallback: number) =>
    typeof obj[key] === "number" ? (obj[key] as number) : fallback;

  // Lumetri creative.look is the path for LUTs inside cc-lumetri.
  const asc = (params.ascCdl || {}) as Record<string, unknown>;
  return (
    <div className="space-y-3 p-2">
      <div className="text-[9px] text-muted-foreground leading-relaxed">
        ASC CDL controls ride the <span className="text-foreground font-medium">cc-asc-cdl</span> effect. Add that
        effect to the clip in the Edit workspace to drive these sliders; otherwise adjust
        the grade through Primary / Curves / HSL on the Lumetri effect on this clip.
      </div>
      <div className="grid grid-cols-3 gap-2 text-[9px]">
        <div className="flex flex-col gap-1">
          <span className="text-muted-foreground">Slope R</span>
          <span className="font-mono tabular-nums">{getNum(asc, "slopeR", 1).toFixed(2)}</span>
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-muted-foreground">Slope G</span>
          <span className="font-mono tabular-nums">{getNum(asc, "slopeG", 1).toFixed(2)}</span>
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-muted-foreground">Slope B</span>
          <span className="font-mono tabular-nums">{getNum(asc, "slopeB", 1).toFixed(2)}</span>
        </div>
      </div>
      <div className="text-[9px] text-muted-foreground/70">
        Use Edit → Effect Controls → Add Effect → ASC CDL to enable full slope/offset/power controls for this clip.
      </div>
    </div>
  );
}

function ToolSection({
  id,
  title,
  active,
  children,
}: {
  id: string;
  title: string;
  active: boolean;
  children: React.ReactNode;
}) {
  return (
    <AccordionItem value={id} className="border-b border-border/40">
      <AccordionTrigger
        className={cn(
          "text-[10px] font-medium uppercase tracking-wide hover:no-underline py-1.5",
          active && "text-primary"
        )}
      >
        {title}
      </AccordionTrigger>
      <AccordionContent className="pb-1.5">{children}</AccordionContent>
    </AccordionItem>
  );
}
