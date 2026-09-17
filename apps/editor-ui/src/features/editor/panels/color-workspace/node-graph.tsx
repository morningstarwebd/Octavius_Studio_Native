/**
 * node-graph.tsx
 *
 * Compact node-graph representation of the color pipeline.
 * Shows the fixed pipeline: Primary -> Wheels -> Curves -> HSL -> Output.
 * Tapping a node expands that section in the inspector.
 */
import { cn } from "@/lib/utils";

interface NodeDef {
  id: string;
  title: string;
  index: string;
}

const NODES: NodeDef[] = [
  { id: "primary", title: "Primary", index: "01" },
  { id: "wheels", title: "Wheels", index: "02" },
  { id: "curves", title: "Curves", index: "03" },
  { id: "hsl", title: "HSL", index: "04" },
];

const OUTPUT_NODE: NodeDef = { id: "output", title: "Output", index: "Out" };

interface NodeGraphProps {
  active?: string;
  onSelect?: (id: string) => void;
}

export function NodeGraph({ active, onSelect }: NodeGraphProps) {
  return (
    <div className="px-2 py-1.5 flex items-center justify-between gap-1 overflow-x-auto no-scrollbar">
      {NODES.map((n, i) => {
        const isActive = active === n.id;
        return (
          <div key={n.id} className="flex items-center gap-1">
            <button
              onClick={() => onSelect?.(n.id)}
              className={cn(
                "min-w-[60px] flex flex-col items-center px-2 py-1 rounded border text-[9px] leading-tight",
                isActive
                  ? "border-primary bg-primary/10 text-primary"
                  : "border-border/60 bg-card hover:bg-accent/30"
              )}
            >
              <span className="opacity-60">{n.index}</span>
              <span className="font-medium">{n.title}</span>
              <div className="flex items-center gap-0.5 mt-0.5">
                <span className="w-1.5 h-1.5 rounded-full bg-amber-400" />
                <span className="w-1.5 h-1.5 rounded-full bg-emerald-400" />
                <span className="w-1.5 h-1.5 rounded-full bg-sky-400" />
              </div>
            </button>
            {i < NODES.length && (
              <span className="text-muted-foreground text-[10px]">→</span>
            )}
          </div>
        );
      })}
      <span className="text-muted-foreground text-[10px]">→</span>
      <button
        onClick={() => onSelect?.("output")}
        className="min-w-[60px] flex flex-col items-center px-2 py-1 rounded border border-border/60 bg-card text-[9px] leading-tight hover:bg-accent/30"
      >
        <span className="opacity-60">{OUTPUT_NODE.index}</span>
        <span className="font-medium">Output</span>
        <div className="flex items-center gap-0.5 mt-0.5">
          <span className="w-1.5 h-1.5 rounded-full bg-amber-400" />
          <span className="w-1.5 h-1.5 rounded-full bg-rose-400" />
          <span className="w-1.5 h-1.5 rounded-full bg-violet-400" />
        </div>
      </button>
      <button
        className="ml-1 w-6 h-6 rounded border border-dashed border-border/60 text-muted-foreground hover:text-foreground hover:border-primary/50 flex items-center justify-center text-[12px] flex-shrink-0"
        title="Add node"
      >
        +
      </button>
    </div>
  );
}
