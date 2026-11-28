"use client";

import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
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
}

function InfoRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-baseline justify-between gap-4 border-b border-border/60 py-1.5 text-xs last:border-0">
      <span className="text-muted-foreground">{label}</span>
      <span className="text-right font-mono">{value}</span>
    </div>
  );
}

/**
 * Project-level settings only. Sequence geometry/timebase live in Sequence
 * Settings; global behaviour lives in Preferences.
 */
export function ProjectSettingsDialog({ open, onOpenChange }: Props) {
  const dispatch = useEngineDispatch();
  const project = useEngineSelector((s) => s);
  const canvas = useEngineSelector(selectCanvasSize);
  const timebase = useEngineSelector(selectTimebase);
  const par = useEngineSelector(selectPixelAspect);

  const [name, setName] = useState(project.name ?? "");
  useEffect(() => {
    if (open) setName(project.name ?? "");
  }, [open, project.name]);

  const root = project.sequences?.[project.rootSequenceId];
  const videoTracks = Object.values(project.tracks ?? {}).filter((t) => (t as { group?: string }).group === "video").length;
  const audioTracks = Object.values(project.tracks ?? {}).filter((t) => (t as { group?: string }).group === "audio").length;
  const clippedName = name.trim();
  const nameError = clippedName.length === 0 ? "Project name cannot be empty." : "";

  function apply() {
    if (nameError) return;
    if (clippedName !== project.name) dispatch(setProjectName(clippedName));
    onOpenChange(false);
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-[560px]">
        <DialogHeader>
          <DialogTitle>Project Settings</DialogTitle>
          <DialogDescription>
            Information stored in the project file. Sequence timing and canvas are edited in Sequence Settings.
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-1.5">
          <Label htmlFor="project-name">Project name</Label>
          <Input
            id="project-name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            aria-invalid={Boolean(nameError)}
          />
          {nameError && <p className="text-xs text-destructive">{nameError}</p>}
        </div>

        <div className="grid grid-cols-2 gap-x-6">
          <div>
            <div className="mb-1 text-xs font-medium">Project information</div>
            <InfoRow label="Project ID" value={project.id ?? "—"} />
            <InfoRow label="Schema version" value={String(project.version ?? 1)} />
            <InfoRow label="Media assets" value={String(Object.keys(project.mediaAssets ?? {}).length)} />
            <InfoRow label="Imported rows" value={String((project.uploads as unknown[] | undefined)?.length ?? 0)} />
          </div>
          <div>
            <div className="mb-1 text-xs font-medium">Default sequence</div>
            <InfoRow label="Name" value={root?.name ?? "—"} />
            <InfoRow label="Canvas" value={`${canvas.width} × ${canvas.height}`} />
            <InfoRow label="Frame rate" value={`${formatFrameRate(timebase)} fps`} />
            <InfoRow label="Pixel aspect" value={formatPixelAspect(par)} />
            <InfoRow label="Tracks" value={`${videoTracks} video / ${audioTracks} audio`} />
          </div>
        </div>

        <p className="text-xs text-muted-foreground">
          Octavius currently maintains one root sequence. Independent additional sequences are not implemented.
        </p>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>Cancel</Button>
          <Button onClick={apply} disabled={Boolean(nameError)}>Apply</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
