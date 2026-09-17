"use client";

import { useEffect, useState } from "react";
import { Dialog, DialogContent, DialogHeader, DialogTitle, DialogDescription, DialogFooter } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { toast } from "sonner";
import { MEDIA_PROVIDER_CONFIGS, useMediaSourcesStore, type MediaProviderId } from "../state/media-sources-store";

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  initialProvider?: MediaProviderId;
}

export function MediaSourcesDialog({ open, onOpenChange, initialProvider = "pexels" }: Props) {
  const keys = useMediaSourcesStore((s) => s.keys);
  const setKey = useMediaSourcesStore((s) => s.setKey);
  const clearKey = useMediaSourcesStore((s) => s.clearKey);
  const [providerId] = useState<MediaProviderId>(initialProvider);
  const [localKey, setLocalKey] = useState("");
  const [testing, setTesting] = useState(false);
  const cfg = MEDIA_PROVIDER_CONFIGS[providerId];

  useEffect(() => {
    if (!open) return;
    setLocalKey(keys[providerId] ?? "");
  }, [open, providerId, keys]);

  const hasKey = Boolean(keys[providerId]?.trim());

  const onSave = () => {
    const trimmed = localKey.trim();
    if (!trimmed) {
      toast.error("Paste your Pexels API key.");
      return;
    }
    setKey(providerId, trimmed);
    toast.success("Pexels key saved for this session.");
    onOpenChange(false);
  };

  const onClear = () => {
    clearKey(providerId);
    setLocalKey("");
    toast.info("Pexels key cleared from memory.");
  };

  const onTest = async () => {
    const key = localKey.trim() || keys[providerId] || "";
    if (!key) {
      toast.error("Enter a key first.");
      return;
    }
    setTesting(true);
    try {
      const res = await fetch("/api/media-search/test", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ providerId, apiKey: key }),
      });
      const j = await res.json().catch(() => ({}));
      if (res.ok && j.ok) {
        toast.success(j.message ?? "Connected — Pexels is responding.");
      } else {
        const code = j.code as string | undefined;
        if (code === "PROVIDER_AUTH_FAILED") toast.error("Key rejected — check your Pexels API key.");
        else if (code === "PROVIDER_RATE_LIMITED") toast.warning("Rate limited — wait a moment and retry.");
        else toast.error(j.error ?? j.message ?? `Test failed ${res.status}`);
      }
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    } finally {
      setTesting(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="border-white/[0.06] bg-[#101014] shadow-2xl sm:max-w-md">
        <DialogHeader>
          <DialogTitle className="text-[15px] font-medium text-[#EAEAEA]">Media Sources — {cfg.label}</DialogTitle>
          <DialogDescription className="text-[11px] text-[#6F6F78]">
            Bring your own key. Keys stay in memory for this session only — never written to disk or logs.
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="rounded-md border border-white/[0.06] bg-white/[0.02] px-3 py-2">
            <div className="text-[12px] font-medium text-[#EAEAEA]">{cfg.label}</div>
            <div className="mt-1 text-[11px] leading-relaxed text-[#9A9AA3]">{cfg.hint}</div>
            <div className="mt-2 flex gap-3 text-[11px]">
              <a href={cfg.keyHelpUrl} target="_blank" rel="noreferrer" className="text-[#B9A3FF] hover:underline">
                Get API key
              </a>
              <span className="text-white/20">·</span>
              <a href={cfg.tutorialUrl} target="_blank" rel="noreferrer" className="text-[#B9A3FF] hover:underline">
                Tutorial
              </a>
            </div>
          </div>

          <div className="space-y-1.5">
            <Label className="text-[11px] font-medium text-[#9A9AA3]">API Key</Label>
            <Input
              type="password"
              value={localKey}
              onChange={(e) => setLocalKey(e.target.value)}
              placeholder="Paste Pexels API key"
              className="h-9 text-[12px]"
            />
            {hasKey ? <div className="text-[11px] text-emerald-400">● Configured for this session</div> : <div className="text-[11px] text-white/40">Not configured — searches will show a setup prompt.</div>}
          </div>
        </div>

        <DialogFooter className="gap-2">
          <Button variant="ghost" size="sm" onClick={onClear} className="text-[12px]">
            Clear
          </Button>
          <Button variant="outline" size="sm" onClick={onTest} disabled={testing} className="text-[12px]">
            {testing ? "Testing…" : "Test Connection"}
          </Button>
          <Button size="sm" onClick={onSave} className="bg-[#B9A3FF] text-[#14121F] text-[12px] hover:bg-[#C5AEFF]">
            Save for session
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
