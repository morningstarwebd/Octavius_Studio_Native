"use client";

import { useEffect, useState } from "react";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Slider } from "@/components/ui/slider";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { useAutoCaption } from "./hooks/use-auto-caption";
import { useEngineSelector, useEngineActiveId } from "./engine/engine-provider";
import { selectAllClips } from "./engine/selectors";
import { useUploadStore } from "@/store/upload-store";
import { Loader2, AlertCircle, Sparkles } from "lucide-react";

interface AutoCaptionModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function AutoCaptionModal({ open, onOpenChange }: AutoCaptionModalProps) {
  const { uploads } = useUploadStore();
  const engineClips = useEngineSelector(selectAllClips);
  const activeClipId = useEngineActiveId();

  // Find all video/audio clips on the timeline that have matching files in uploads
  const mediaClips = engineClips
    .filter((c) => c.type === "video" || c.type === "audio")
    .map((clip) => {
      const upload = uploads.find((u) => u.id === clip.assetId);
      return {
        clipId: clip.id,
        name: clip.name || "Untitled Clip",
        displayFrom: clip.display.from,
        file: upload?.file,
        src: (clip.details?.src as string) || "",
      };
    })
    .filter((item) => !!item.file);

  const [selectedClipId, setSelectedClipId] = useState<string>("");
  const [wordsPerLine, setWordsPerLine] = useState<number>(3);
  const [intensity, setIntensity] = useState<"light" | "medium" | "aggressive">("medium");
  const [language, setLanguage] = useState<"hi" | "en" | "hinglish">("en");

  const { generateAutoCaption, isGenerating, progress, statusText, error } = useAutoCaption();

  // Auto-select the active clip or first media clip
  useEffect(() => {
    if (open && mediaClips.length > 0) {
      const activeClipMedia = mediaClips.find((c) => c.clipId === activeClipId);
      if (activeClipMedia) {
        setSelectedClipId(activeClipMedia.clipId);
      } else {
        setSelectedClipId(mediaClips[0].clipId);
      }
    }
  }, [open, activeClipId, mediaClips.length]);

  const handleConfirm = async () => {
    const targetClip = mediaClips.find((c) => c.clipId === selectedClipId);
    if (!targetClip || !targetClip.file) return;

    await generateAutoCaption({
      file: targetClip.file,
      wordsPerLine,
      intensity,
      language,
      parentClipId: targetClip.clipId,
      displayFrom: targetClip.displayFrom,
    });

    // Close the modal on success
    if (!error) {
      setTimeout(() => {
        onOpenChange(false);
      }, 1000);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(val) => !isGenerating && onOpenChange(val)}>
      <DialogContent className="max-w-md bg-zinc-950 border border-zinc-800 text-zinc-100 p-6 rounded-lg">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2 text-lg font-bold">
            <Sparkles className="w-5 h-5 text-emerald-400" />
            Auto Generate Captions
          </DialogTitle>
        </DialogHeader>

        {mediaClips.length === 0 ? (
          <div className="flex flex-col items-center justify-center py-6 text-center text-sm text-zinc-400 gap-2">
            <AlertCircle className="w-8 h-8 text-zinc-500" />
            <p>No video or audio clips found on the timeline.</p>
            <p className="text-xs text-zinc-600">Please upload and drag media to the timeline first.</p>
          </div>
        ) : (
          <div className="space-y-5 pt-2">
            {/* Source Media Selector */}
            <div className="space-y-2">
              <Label className="text-xs font-semibold text-zinc-400">Select Video/Audio Source</Label>
              <Select
                value={selectedClipId}
                onValueChange={setSelectedClipId}
                disabled={isGenerating}
              >
                <SelectTrigger className="w-full bg-zinc-900 border-zinc-800">
                  <SelectValue placeholder="Select media clip" />
                </SelectTrigger>
                <SelectContent className="bg-zinc-900 border-zinc-800 text-zinc-100">
                  {mediaClips.map((item) => (
                    <SelectItem key={item.clipId} value={item.clipId}>
                      {item.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            {/* Words Per Line/Sentence Slider */}
            <div className="space-y-2">
              <div className="flex justify-between items-center">
                <Label className="text-xs font-semibold text-zinc-400">Words per Sentence</Label>
                <span className="text-sm font-bold text-emerald-400 bg-emerald-500/10 px-2 py-0.5 rounded">
                  {wordsPerLine}
                </span>
              </div>
              <Slider
                min={1}
                max={8}
                step={1}
                value={[wordsPerLine]}
                onValueChange={(val) => setWordsPerLine(val[0])}
                disabled={isGenerating}
                className="py-2"
              />
              <p className="text-[10px] text-zinc-500">Controls how many words appear on screen at once.</p>
            </div>

            {/* Power Word Intensity Selector */}
            <div className="space-y-2">
              <Label className="text-xs font-semibold text-zinc-400">Power Word Highlight Intensity</Label>
              <Select
                value={intensity}
                onValueChange={(val: any) => setIntensity(val)}
                disabled={isGenerating}
              >
                <SelectTrigger className="w-full bg-zinc-900 border-zinc-800">
                  <SelectValue placeholder="Select intensity" />
                </SelectTrigger>
                <SelectContent className="bg-zinc-900 border-zinc-800 text-zinc-100">
                  <SelectItem value="light">Light (Fewer Highlights)</SelectItem>
                  <SelectItem value="medium">Medium (Standard Highlights)</SelectItem>
                  <SelectItem value="aggressive">Aggressive (Maximum Highlights)</SelectItem>
                </SelectContent>
              </Select>
              <p className="text-[10px] text-zinc-500">
                Highlights words with different colors and animations based on importance.
              </p>
            </div>

            {/* Language Selector */}
            <div className="space-y-2">
              <Label className="text-xs font-semibold text-zinc-400">Language</Label>
              <Select
                value={language}
                onValueChange={(val: any) => setLanguage(val)}
                disabled={isGenerating}
              >
                <SelectTrigger className="w-full bg-zinc-900 border-zinc-800">
                  <SelectValue placeholder="Select language" />
                </SelectTrigger>
                <SelectContent className="bg-zinc-900 border-zinc-800 text-zinc-100">
                  <SelectItem value="en">English</SelectItem>
                  <SelectItem value="hi">Hindi</SelectItem>
                  <SelectItem value="hinglish">Hinglish (Hindi-English)</SelectItem>
                </SelectContent>
              </Select>
              <p className="text-[10px] text-zinc-500">
                Language of the audio for better transcription accuracy.
              </p>
            </div>

            {/* Progress / Status display */}
            {isGenerating && (
              <div className="space-y-2 bg-zinc-900/50 p-4 border border-zinc-900 rounded-lg">
                <div className="flex justify-between text-xs text-zinc-400">
                  <span>{statusText}</span>
                  <span className="font-semibold text-emerald-400">{progress}%</span>
                </div>
                <div className="w-full h-1.5 bg-zinc-800 rounded-full overflow-hidden">
                  <div
                    className="h-full bg-emerald-500 transition-[width] duration-300 rounded-full"
                    style={{ width: `${progress}%` }}
                  />
                </div>
              </div>
            )}

            {/* Error Message */}
            {error && (
              <div className="flex items-start gap-2 bg-red-950/30 border border-red-900/50 text-red-400 p-3 rounded-lg text-xs">
                <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" />
                <span>{error}</span>
              </div>
            )}

            {/* Action Buttons */}
            <div className="flex justify-end gap-2 pt-2 border-t border-zinc-900">
              <Button
                variant="ghost"
                onClick={() => onOpenChange(false)}
                disabled={isGenerating}
                className="text-zinc-400 hover:text-zinc-100"
              >
                Cancel
              </Button>
              <Button
                onClick={handleConfirm}
                disabled={isGenerating || !selectedClipId}
                className="bg-emerald-600 hover:bg-emerald-500 text-white font-semibold flex gap-2"
              >
                {isGenerating ? (
                  <>
                    <Loader2 className="w-4 h-4 animate-spin" />
                    Generating...
                  </>
                ) : (
                  "Generate Captions"
                )}
              </Button>
            </div>
          </div>
        )}
      </DialogContent>
    </Dialog>
  );
}
