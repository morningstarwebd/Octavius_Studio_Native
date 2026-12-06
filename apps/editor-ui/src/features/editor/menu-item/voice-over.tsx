import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Loader2 } from "lucide-react";
import { showEditorNotice } from "../editor-notice";
import type { Voice } from "../interfaces/editor";
import { addEditorSoundEffect } from "./sfx-add";
import { generateAndAddVoiceOver } from "./voice-over-add";

export const VoiceOver = () => {
  const [voiceId, setVoiceId] = useState<string>("");
  const [voices, setVoices] = useState<Voice[]>([]);
  const [voicesLoading, setVoicesLoading] = useState(true);
  const [textValue, setTextValue] = useState<string>("");
  const [isGenerating, setIsGenerating] = useState(false);

  // U3: the voice picker previously didn't exist (an empty placeholder),
  // so `voiceId` could never be set and generation could never start.
  // Load the real voice list from the existing /api/voices route.
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const response = await fetch("/api/voices", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ limit: 20, page: 1, query: {} }),
        });
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        const data = await response.json();
        if (!cancelled && Array.isArray(data.voices)) {
          setVoices(data.voices as Voice[]);
        }
      } catch {
        if (!cancelled) setVoices([]);
      } finally {
        if (!cancelled) setVoicesLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const handleGenerate = async () => {
    setIsGenerating(true);
    try {
      const result = await generateAndAddVoiceOver(
        { voiceId, text: textValue },
        {
          generate: voiceOverMedia,
          addAudio: (payload) => addEditorSoundEffect(payload),
        },
      );
      if (result.ok) {
        showEditorNotice("Voice over added to the timeline.");
      } else {
        showEditorNotice(`Voice over failed: ${result.error}`);
      }
    } finally {
      setIsGenerating(false);
    }
  };

  return (
    <div className="flex h-full flex-col">
      <ScrollArea>
        <div className="mb-8 flex flex-1 flex-col">
          <div className="text-text-primary flex h-12 flex-none items-center px-4 text-sm font-medium">
            Generate AI voice over
          </div>
          <div className="flex flex-col gap-4 px-4">
            <div className="flex flex-col gap-2">
              <Textarea
                placeholder="type your script here"
                className="text-[10px]"
                value={textValue}
                onChange={(e) => setTextValue(e.target.value)}
              />
            </div>
            <div className="flex flex-col gap-2">
              <p className="text-sm">Speaker voice</p>
              <select
                value={voiceId}
                onChange={(e) => setVoiceId(e.target.value)}
                disabled={voicesLoading || voices.length === 0 || isGenerating}
                className="h-9 rounded-md border border-input bg-transparent px-2 text-sm text-foreground disabled:opacity-50"
              >
                <option value="">
                  {voicesLoading
                    ? "Loading voices…"
                    : voices.length === 0
                      ? "No voices available"
                      : "Select a voice"}
                </option>
                {voices.map((voice) => (
                  <option key={voice.id} value={voice.id}>
                    {voice.name}
                  </option>
                ))}
              </select>
            </div>
          </div>
        </div>
      </ScrollArea>
      <div className="relative bottom-4 mt-8 h-10 w-full px-4">
        <Button
          onClick={() => void handleGenerate()}
          size={"sm"}
          className="w-full"
          disabled={isGenerating || !voiceId || !textValue.trim()}
        >
          {isGenerating ? (
            <>
              <Loader2 className="mr-2 h-4 w-4 animate-spin" /> Generating…
            </>
          ) : (
            "Generate Voice"
          )}
        </Button>
      </div>
    </div>
  );
};

async function voiceOverMedia(
  voiceId: string,
  text: string
): Promise<{ url: string }> {
  const voiceOverResponse = await fetch("/api/voice-over", {
    method: "POST",
    headers: {
      "Content-Type": "application/json"
    },
    body: JSON.stringify({ voiceId, text })
  });

  if (!voiceOverResponse.ok) {
    throw new Error(
      `Failed to start voice-over generation (HTTP ${voiceOverResponse.status}).`,
    );
  }

  const voiceOverData = await voiceOverResponse.json();
  const { voiceOver } = voiceOverData;

  return new Promise((resolve, reject) => {
    // U3: cap the poll (~2 minutes) so a stuck job fails honestly
    // instead of polling forever behind a spinner.
    let attempts = 0;
    const checkStatus = async () => {
      try {
        const statusResponse = await fetch(`/api/voice-over/${voiceOver.id}`);

        if (!statusResponse.ok) {
          throw new Error(
            `Failed to fetch voice-over status (HTTP ${statusResponse.status}).`,
          );
        }

        const statusInfo = await statusResponse.json();
        const { status, url } = statusInfo.voiceOver;

        if (status === "COMPLETED") {
          if (!url) throw new Error("Failed to fetch export url.");
          resolve({ url });
        } else if (status === "PENDING" || status === "PROGRESS") {
          attempts += 1;
          if (attempts > 48) {
            reject(
              new Error("Timed out waiting for voice-over generation to finish."),
            );
            return;
          }
          setTimeout(checkStatus, 2500);
        } else {
          reject(new Error(`Unexpected status: ${status}`));
        }
      } catch (error) {
        reject(error);
      }
    };

    checkStatus();
  });
}
