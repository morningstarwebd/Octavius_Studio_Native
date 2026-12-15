"use client";

import { useEffect, useState, type ReactNode } from "react";
import {
  Check,
  Copy,
  Film,
  Folder,
  Info,
  Monitor,
  Settings,
  SlidersHorizontal,
  X,
  type LucideIcon,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { cn } from "@/lib/utils";
import {
  selectCanvasSize,
  selectPixelAspect,
  selectTimebase,
} from "../engine/selectors";
import { useEngineDispatch, useEngineSelector } from "../engine/engine-provider";
import { setProjectName } from "../engine/commands";
import { formatFrameRate, formatPixelAspect } from "./sequence-settings-model";

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Routes Sequence/Canvas nav items to the existing Sequence Settings dialog. */
  onOpenSequenceSettings?: () => void;
}

type SectionId = "general" | "sequence" | "canvas" | "media" | "advanced";

const NAV_ITEMS: { id: SectionId; label: string; icon: LucideIcon }[] = [
  { id: "general", label: "General", icon: Settings },
  { id: "sequence", label: "Sequence", icon: Film },
  { id: "canvas", label: "Canvas", icon: Monitor },
  { id: "media", label: "Media", icon: Folder },
  { id: "advanced", label: "Advanced", icon: SlidersHorizontal },
];

function InfoRow({
  label,
  value,
  mono = false,
  trailing,
}: {
  label: string;
  value: string;
  mono?: boolean;
  trailing?: ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-4 border-b border-white/[0.06] py-2 last:border-0">
      <span className="text-[12px] text-[#A1A6B0]">{label}</span>
      <span className="flex items-center gap-2">
        <span
          className={cn(
            "text-right text-[12px] text-[#E6E8ED]",
            mono && "font-mono text-[11px] tracking-tight",
          )}
        >
          {value}
        </span>
        {trailing}
      </span>
    </div>
  );
}

function InfoCard({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="overflow-hidden rounded-[6px] border border-[#272B31] bg-[#17191E]">
      <h3 className="border-b border-[#272B31] bg-[#1C1F24] px-3 py-2 text-[12px] font-semibold text-[#E6E8ED]">
        {title}
      </h3>
      <div className="px-3 py-1">{children}</div>
    </section>
  );
}

/**
 * Project-level settings only. Sequence geometry/timebase live in Sequence
 * Settings; global behaviour lives in Preferences. The sidebar routes to
 * those existing dialogs where they exist; items without a backing settings
 * screen are disabled rather than inventing new screens.
 */
export function ProjectSettingsDialog({
  open,
  onOpenChange,
  onOpenSequenceSettings,
}: Props) {
  const dispatch = useEngineDispatch();
  const project = useEngineSelector((s) => s);
  const canvas = useEngineSelector(selectCanvasSize);
  const timebase = useEngineSelector(selectTimebase);
  const par = useEngineSelector(selectPixelAspect);

  const [name, setName] = useState(project.name ?? "");
  const [section, setSection] = useState<SectionId>("general");
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (open) {
      setName(project.name ?? "");
      setSection("general");
      setCopied(false);
    }
  }, [open, project.name]);

  const root = project.sequences?.[project.rootSequenceId];
  const videoTracks = Object.values(project.tracks ?? {}).filter((t) => (t as { group?: string }).group === "video").length;
  const audioTracks = Object.values(project.tracks ?? {}).filter((t) => (t as { group?: string }).group === "audio").length;
  const clippedName = name.trim();
  const nameError = clippedName.length === 0 ? "Project name cannot be empty." : "";
  const projectId = project.id ?? "—";

  function apply() {
    if (nameError) return;
    if (clippedName !== project.name) dispatch(setProjectName(clippedName));
    onOpenChange(false);
  }

  function selectSection(id: SectionId) {
    if (id === "general") {
      setSection(id);
    } else if ((id === "sequence" || id === "canvas") && onOpenSequenceSettings) {
      onOpenSequenceSettings();
    }
  }

  function copyProjectId() {
    void navigator.clipboard?.writeText(projectId)
      .then(() => {
        setCopied(true);
        window.setTimeout(() => setCopied(false), 1600);
      })
      .catch(() => {});
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        showCloseButton={false}
        className="flex h-[min(760px,92vh)] w-full max-w-[min(1180px,calc(100%-2rem))] flex-col gap-0 overflow-hidden rounded-[7px] border-[#272B31] bg-[#17191E] p-0 shadow-2xl sm:max-w-[min(1180px,calc(100%-2rem))]"
      >
        {/* Header */}
        <div className="flex shrink-0 items-center gap-3 border-b border-[#272B31] px-5 py-4">
          <div className="flex size-8 shrink-0 items-center justify-center rounded-[6px] border border-[#272B31] bg-[#1C1F24] shadow-[inset_0_1px_0_rgba(255,255,255,0.05)]">
            <Settings className="size-4 text-[#A1A6B0]" />
          </div>
          <div className="min-w-0">
            <DialogTitle className="text-[15px] leading-tight font-semibold text-[#E6E8ED]">
              Project Settings
            </DialogTitle>
            <DialogDescription className="mt-0.5 text-[12px] text-[#A1A6B0]">
              Information stored in the project file. Sequence timing and canvas are edited in Sequence Settings.
            </DialogDescription>
          </div>
          <DialogClose asChild>
            <button
              type="button"
              aria-label="Close"
              className="ml-auto flex size-7 shrink-0 items-center justify-center rounded-[5px] border border-[#272B31] bg-[#1C1F24] text-[#A1A6B0] transition-colors hover:text-white focus-visible:ring-1 focus-visible:ring-[#7771A8] focus-visible:outline-none"
            >
              <X className="size-4" />
            </button>
          </DialogClose>
        </div>

        {/* Body: sidebar + workspace */}
        <div className="flex min-h-0 flex-1 flex-col md:flex-row">
          <nav
            aria-label="Project settings sections"
            className="flex shrink-0 flex-row flex-wrap gap-1.5 border-b border-[#272B31]/80 px-3 py-3 md:w-[250px] md:flex-col md:flex-nowrap md:border-r md:border-b-0 md:px-3 md:py-5"
          >
            {NAV_ITEMS.map(({ id, label, icon: Icon }) => {
              const selected = section === id;
              const routed = (id === "sequence" || id === "canvas") && Boolean(onOpenSequenceSettings);
              const unavailable = !routed && id !== "general";
              return (
                <button
                  key={id}
                  type="button"
                  disabled={unavailable}
                  aria-current={selected ? "page" : undefined}
                  onClick={() => selectSection(id)}
                  className={cn(
                    "relative flex items-center gap-2.5 rounded-[5px] px-3 py-2 text-left text-[12px] transition-colors focus-visible:ring-1 focus-visible:ring-[#7771A8] focus-visible:outline-none",
                    selected
                      ? "bg-[#292438] font-medium text-[#E6E8ED] shadow-[inset_0_0_0_1px_#51466F]"
                      : "text-[#A1A6B0] hover:bg-white/[0.04] hover:text-[#E6E8ED]",
                    unavailable && "cursor-not-allowed hover:bg-transparent hover:text-[#A1A6B0]",
                  )}
                >
                  {selected && (
                    <span className="absolute inset-y-2 left-0 w-[3px] rounded-full bg-[#8B78D6]" />
                  )}
                  <Icon className={cn("size-4 shrink-0", selected ? "text-[#B7A9E8]" : "text-[#777E89]")} />
                  {label}
                </button>
              );
            })}
          </nav>

          <div className="min-w-0 flex-1 space-y-4 overflow-y-auto px-5 py-4">
            <div className="space-y-1.5">
              <Label htmlFor="project-name" className="text-[12px] font-medium text-[#A1A6B0]">
                Project name
              </Label>
              <Input
                id="project-name"
                value={name}
                onChange={(e) => setName(e.target.value)}
                aria-invalid={Boolean(nameError)}
                className="h-[28px] rounded-[5px] border-[#272B31] bg-[#202329] px-2.5 text-[12px] text-[#E6E8ED] shadow-[inset_0_1px_3px_rgba(0,0,0,0.45)] focus-visible:border-[#7771A8] focus-visible:ring-[#7771A8]/35"
              />
              {nameError && <p className="text-xs text-destructive">{nameError}</p>}
            </div>

            <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
              <InfoCard title="Project Information">
                <InfoRow
                  label="Project ID"
                  value={projectId}
                  mono
                  trailing={
                    <button
                      type="button"
                      aria-label="Copy project ID"
                      title="Copy project ID"
                      onClick={copyProjectId}
                      className="flex size-7 items-center justify-center rounded-[5px] text-[#A1A6B0] transition-colors hover:bg-white/[0.06] hover:text-white focus-visible:ring-1 focus-visible:ring-[#7771A8] focus-visible:outline-none"
                    >
                      {copied ? <Check className="size-4 text-[#8B78D6]" /> : <Copy className="size-4" />}
                    </button>
                  }
                />
                <InfoRow label="Schema version" value={String(project.version ?? 1)} />
                <InfoRow label="Media assets" value={String(Object.keys(project.mediaAssets ?? {}).length)} />
                <InfoRow label="Imported rows" value={String((project.uploads as unknown[] | undefined)?.length ?? 0)} />
              </InfoCard>

              <InfoCard title="Default Sequence">
                <InfoRow label="Name" value={root?.name ?? "—"} />
                <InfoRow label="Canvas" value={`${canvas.width} × ${canvas.height}`} />
                <InfoRow label="Frame rate" value={`${formatFrameRate(timebase)} fps`} />
                <InfoRow label="Pixel aspect" value={formatPixelAspect(par)} />
                <InfoRow label="Tracks" value={`${videoTracks} video / ${audioTracks} audio`} />
              </InfoCard>
            </div>

            <div className="flex items-center gap-3 rounded-[6px] border border-[#272B31] bg-[#202329] px-3 py-2.5">
              <Info className="size-4 shrink-0 text-[#A1A6B0]" />
              <p className="text-[12px] text-[#A1A6B0]">
                Octavius currently maintains one root sequence. Independent additional sequences are not implemented.
              </p>
            </div>
          </div>
        </div>

        {/* Footer */}
        <div className="flex shrink-0 items-center justify-end gap-2 border-t border-[#272B31] bg-[#131519] px-5 py-3">
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            className="h-[32px] rounded-[5px] border-[#272B31] bg-[#1C1F24] px-4 text-[12px] text-[#E6E8ED] hover:bg-[#252930] hover:text-white"
          >
            Cancel
          </Button>
          <Button
            onClick={apply}
            disabled={Boolean(nameError)}
            className="h-[32px] rounded-[5px] border-0 bg-[#8B78D6] px-4 text-[12px] font-semibold text-[#171321] hover:bg-[#9B89E5]"
          >
            Apply
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
