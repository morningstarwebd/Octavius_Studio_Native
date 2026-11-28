"use client";

import { useEffect, useSyncExternalStore, useState } from "react";
import { useTheme } from "next-themes";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  PREVIEW_QUALITY_MODES,
  getPreviewQuality,
  subscribePreviewQuality,
  type PreviewQualityMode,
} from "../player/preview-quality";
import {
  getAppPreferences,
  resetAppPreferences,
  setPlaybackQuality,
  setSnapByDefault,
  subscribeAppPreferences,
} from "./app-preferences";
import { cn } from "@/lib/utils";

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onOpenShortcuts: () => void;
  initialCategory?: string;
}

const CATEGORIES = [
  "General",
  "Appearance",
  "Audio",
  "Playback",
  "Timeline",
  "Media",
  "Memory",
  "Graphics",
  "Keyboard",
  "Labels",
] as const;

type Category = (typeof CATEGORIES)[number];

const UNAVAILABLE: Partial<Record<Category, string>> = {
  Audio: "Audio device selection is not implemented in this build.",
  Media: "Import behaviour is not configurable in this build.",
  Memory: "Memory limits are managed by the native preview budget, not a user preference.",
  Graphics: "GPU selection is not implemented in this build.",
  Labels: "Clip and track label colours are not configurable in this build.",
};

function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-6 py-2">
      <Label>{label}</Label>
      {children}
    </div>
  );
}

/** Global preferences only — never reads or writes project/sequence state. */
export function PreferencesDialog({ open, onOpenChange, onOpenShortcuts, initialCategory }: Props) {
  const [category, setCategory] = useState<Category>("General");

  useEffect(() => {
    if (!open) return;
    setCategory(
      CATEGORIES.find((c) => c === initialCategory) ?? "General",
    );
  }, [open, initialCategory]);
  const { theme, setTheme } = useTheme();
  const prefs = useSyncExternalStore(subscribeAppPreferences, getAppPreferences, getAppPreferences);
  const qualitySnapshot = useSyncExternalStore(
    subscribePreviewQuality,
    getPreviewQuality,
    getPreviewQuality,
  );

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-[680px]">
        <DialogHeader>
          <DialogTitle>Preferences</DialogTitle>
          <DialogDescription>
            Application-wide settings. These persist independently of every project.
          </DialogDescription>
        </DialogHeader>

        <div className="flex min-h-[280px] gap-4">
          <div className="w-36 shrink-0 space-y-0.5 border-r border-border pr-2">
            {CATEGORIES.map((item) => (
              <button
                key={item}
                onClick={() => setCategory(item)}
                className={cn(
                  "w-full rounded px-2 py-1.5 text-left text-xs transition-colors",
                  category === item ? "bg-primary/15 text-foreground" : "text-muted-foreground hover:bg-muted",
                )}
              >
                {item}
              </button>
            ))}
          </div>

          <div className="flex-1 text-sm">
            {category === "General" && (
              <div className="space-y-2">
                <p className="text-xs text-muted-foreground">
                  Application preferences are stored globally and survive project changes and restarts.
                </p>
                <Button
                  variant="outline"
                  onClick={() => {
                    resetAppPreferences();
                    setTheme("system");
                  }}
                >
                  Restore preference defaults
                </Button>
              </div>
            )}

            {category === "Appearance" && (
              <Row label="Color theme">
                <Select value={theme ?? "system"} onValueChange={setTheme}>
                  <SelectTrigger className="w-40"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    <SelectItem value="system">System</SelectItem>
                    <SelectItem value="dark">Dark</SelectItem>
                    <SelectItem value="light">Light</SelectItem>
                  </SelectContent>
                </Select>
              </Row>
            )}

            {category === "Playback" && (
              <Row label="Preview quality">
                <Select
                  value={qualitySnapshot}
                  onValueChange={(value) => setPlaybackQuality(value as PreviewQualityMode)}
                >
                  <SelectTrigger className="w-48"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    {PREVIEW_QUALITY_MODES.map((mode) => (
                      <SelectItem key={mode.id} value={mode.id}>{mode.label}</SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Row>
            )}

            {category === "Timeline" && (
              <Row label="Snap enabled by default">
                <input
                  type="checkbox"
                  checked={prefs.timeline.snapByDefault}
                  onChange={(e) => setSnapByDefault(e.target.checked)}
                  className="h-4 w-4 accent-primary"
                />
              </Row>
            )}

            {category === "Keyboard" && (
              <div className="space-y-2">
                <p className="text-xs text-muted-foreground">Keyboard shortcut overrides are stored globally.</p>
                <Button variant="outline" onClick={onOpenShortcuts}>Edit shortcuts…</Button>
              </div>
            )}

            {UNAVAILABLE[category] && (
              <p className="text-xs text-muted-foreground">{UNAVAILABLE[category]}</p>
            )}
          </div>
        </div>

        <DialogFooter>
          <Button onClick={() => onOpenChange(false)}>Done</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
