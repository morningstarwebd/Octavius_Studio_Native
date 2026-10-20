"use client";

import { useState, useCallback } from "react";
import { generateCaptions } from "@/features/editor/utils/captions";
import { DEFAULT_CAPTION_SCALE } from "@/features/editor/constants/constants";
import { loadFonts } from "@/features/editor/utils/fonts";
import { engineStore, createTrack, nanoid, type Clip, type EditorCommand } from "@/features/editor/engine/engine-core";
import { dispatchEditorCommand, dispatchEditorCommands } from "@/features/editor/bridge/dispatch-facade";
import { addTrack, addClip, setSelection } from "@/features/editor/engine/commands";
import { selectTracksByGroup } from "@/features/editor/engine/selectors";
import { ensureBackendRunning } from "@/features/editor/utils/caption-backend";
import { CAPTION_BACKEND } from "@/constants/api";

export interface AutoCaptionOptions {
  file: File;
  wordsPerLine: number;
  intensity: "light" | "medium" | "aggressive";
  language: "hi" | "en" | "hinglish";
  parentClipId: string;
  displayFrom: number;
}

export function useAutoCaption() {
  const [isGenerating, setIsGenerating] = useState(false);
  const [progress, setProgress] = useState(0);
  const [statusText, setStatusText] = useState("");
  const [error, setError] = useState<string | null>(null);

  const generateAutoCaption = useCallback(async (options: AutoCaptionOptions) => {
    const { file, wordsPerLine, intensity, language, parentClipId, displayFrom } = options;

    setIsGenerating(true);
    setProgress(0);
    setStatusText("Checking caption engine...");
    setError(null);

    // Ensure the Python caption backend is running
    const backend = await ensureBackendRunning();
    if (!backend.ready) {
      setError(backend.message);
      setIsGenerating(false);
      return;
    }

    setStatusText("Uploading video/audio...");

    try {
      const formData = new FormData();
      formData.append("file", file);
      formData.append("words_per_line", wordsPerLine.toString());
      formData.append("intensity", intensity);
      formData.append("target_lang", language);

      // 1. POST /api/jobs
      const response = await fetch(`${CAPTION_BACKEND.BASE_URL}${CAPTION_BACKEND.JOBS}`, {
        method: "POST",
        body: formData,
      });

      if (!response.ok) {
        const errorData = await response.json().catch(() => ({}));
        throw new Error(errorData.detail || "Failed to start captioning job.");
      }

      const jobData = await response.json();
      const jobId = jobData.id;

      setStatusText("Processing audio...");

      // 2. Poll job status
      let isCompleted = false;
      const pollUrl = `${CAPTION_BACKEND.BASE_URL}/api/jobs/${jobId}`;

      while (!isCompleted) {
        await new Promise((resolve) => setTimeout(resolve, 1500));

        const statusResponse = await fetch(pollUrl);
        if (!statusResponse.ok) {
          throw new Error("Failed to check job progress.");
        }

        const statusData = await statusResponse.json();
        setProgress(statusData.progress || 0);

        if (statusData.status === "completed") {
          isCompleted = true;
        } else if (statusData.status === "failed") {
          throw new Error(statusData.error || "Captioning job failed.");
        }
      }

      // 3. Fetch word-level segments
      setStatusText("Retrieving segments...");
      const segmentsResponse = await fetch(`${CAPTION_BACKEND.BASE_URL}/api/jobs/${jobId}/segments`);
      if (!segmentsResponse.ok) {
        throw new Error("Failed to retrieve captions segments.");
      }

      const segmentsData = await segmentsResponse.json();
      const allWords = (segmentsData.segments || []).flatMap((seg: any) => seg.words || []);

      if (allWords.length === 0) {
        throw new Error("No words transcribed from the media file.");
      }

      setStatusText("Generating captions timeline...");

      // 4. Construct CaptionsInput for generateCaptions utility
      const captionsInput = {
        sourceUrl: file.name,
        results: {
          main: {
            words: allWords.map((w: any) => ({
              word: w.word,
              start: w.start,
              end: w.end,
              confidence: w.confidence ?? 1.0,
              is_keyword: w.is_keyword || w.is_power || false,
              is_power: w.is_power || false,
            })),
          },
        },
      };

      // Define default font/style info
      const fontInfo = {
        fontFamily: "Inter-Bold",
        fontUrl: "https://fonts.gstatic.com/s/inter/v13/UcCO3FwrK3iLTeHuS_fvQtMwCp50KnMw2boKoduKmMEVuFuYAZ9hiA.woff2",
        fontSize: 32,
      };

      const generateOptions = {
        containerWidth: 800,
        linesPerCaption: 1,
        parentId: parentClipId,
        displayFrom: displayFrom,
      };

      await loadFonts([{ family: fontInfo.fontFamily, url: fontInfo.fontUrl }]);
      const captions = generateCaptions(captionsInput, fontInfo, generateOptions);

      // 5. Add to sequence subtitle track
      const state = engineStore.getState();
      const subtitleTracks = selectTracksByGroup("subtitle")(state);

      let track = subtitleTracks[0];
      const createCmds: EditorCommand[] = [];
      if (!track) {
        track = createTrack("caption", { name: "S1", order: 0 });
        createCmds.push(addTrack(track));
      }

      const clipIds: string[] = [];
      for (const captionItem of captions) {
        const id = captionItem.id || nanoid();
        const displayStart = typeof captionItem.display?.from === "number" ? captionItem.display.from : displayFrom;
        const displayEnd = typeof captionItem.display?.to === "number" ? captionItem.display.to : displayStart + 2000;

        const clip: Clip = {
          id,
          type: "caption",
          trackId: track.id,
          name: captionItem.name || "Caption",
          display: { from: displayStart, to: displayEnd },
          trim: { from: 0, to: displayEnd - displayStart },
          transform: {
            x: 0,
            y: 0,
            scaleX: DEFAULT_CAPTION_SCALE,
            scaleY: DEFAULT_CAPTION_SCALE,
            rotate: 0,
            opacity: 1,
            flipX: false,
            flipY: false,
            anchorX: 0.5,
            anchorY: 0.5,
          },
          details: {
            ...captionItem.details,
            // Additional power word settings
            appearedColor: "#FFFFFF",
            activeColor: "#A0D83E",
            activeFillColor: "transparent",
            color: "#FFFFFF",
            borderColor: "#000000",
            borderWidth: 2,
          },
          appliedEffects: [],
          effectIds: [],
          keyframeIds: [],
          metadata: {
            ...captionItem.metadata,
            words: captionItem.details.words,
          },
        };
        createCmds.push(addClip(clip, track.id));
        clipIds.push(id);
      }

      // One auto-caption gesture, one ordered native batch: the Rust reducer
      // declines an ADD_CLIP whose lane does not exist yet, and a direct
      // engineStore write never reached Rust at all (native preview showed no
      // captions while the timeline showed them).
      void dispatchEditorCommands(createCmds);
      void dispatchEditorCommand(setSelection(clipIds));
      setStatusText("Captions added successfully!");
    } catch (err: any) {
      console.error("Auto Caption failed:", err);
      setError(err.message || "An unexpected error occurred during captioning.");
    } finally {
      setIsGenerating(false);
    }
  }, []);

  return {
    generateAutoCaption,
    isGenerating,
    progress,
    statusText,
    error,
  };
}
