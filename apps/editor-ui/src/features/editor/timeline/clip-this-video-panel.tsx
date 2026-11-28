"use client";

/**
 * clip-this-video-panel.tsx — the two surfaces the clipping subsystem needs:
 *  1. a progress view (stage + percent + cancel) while the native job runs;
 *  2. a results view (video preview, transcript lines, selection, import).
 *
 * Both are Radix dialogs inside the existing editor shell — no second Tauri
 * window and no web app. All analysis/rendering/persistence is native.
 */

import type React from "react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { ProgressBar } from "@/components/ui/progress-bar";
import { Film, Scissors, Trash2 } from "lucide-react";
import {
  cancelClipping,
  clippingResults,
  deleteClipping,
  importClipping,
  listenClippingDone,
  listenClippingProgress,
  startClipping,
  type ClipSetDto,
  type ClippingDoneDto,
  type ClippingProgressDto,
} from "../bridge/native-clipping-client";
import { nativeHistoryClient } from "../bridge/native-history-client";

interface ClipThisVideoPanelProps {
  clipId: string;
  clipName: string;
  onClose: () => void;
}

type View = "checking" | "start" | "working" | "results" | "error";

/** Tauri asset protocol URL for a shell-owned file. */
function previewUrl(path: string): string {
  const normalized = path.replace(/\\/g, "/").replace(/^\/([A-Za-z]:)/, "$1");
  return `http://asset.localhost/${normalized}`;
}

function formatSeconds(ms: number): string {
  return `${(ms / 1000).toFixed(1)}s`;
}

const ClipThisVideoPanel: React.FC<ClipThisVideoPanelProps> = ({
  clipId,
  clipName,
  onClose,
}) => {
  const [view, setView] = useState<View>("checking");
  const [jobId, setJobId] = useState<string | null>(null);
  // Ref is updated synchronously when a job starts; React state alone can
  // lag behind the first progress events emitted by the native worker.
  const jobIdRef = useRef<string | null>(null);
  const [progress, setProgress] = useState(0);
  const [stage, setStage] = useState("");
  const [set, setResult] = useState<ClipSetDto | null>(null);
  const [selected, setSelected] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  // Existing results are reopened instead of recomputed — they stay until
  // the user explicitly deletes them.
  useEffect(() => {
    let alive = true;
    void clippingResults(clipId)
      .then((stored) => {
        if (!alive) return;
        if (stored && stored.candidates.length > 0) {
          setResult(stored);
          setSelected(stored.candidates.map((candidate) => candidate.id));
          setView("results");
        } else {
          setView("start");
        }
      })
      .catch((reason: unknown) => {
        if (!alive) return;
        setError(reason instanceof Error ? reason.message : String(reason));
        setView("error");
      });
    return () => {
      alive = false;
    };
  }, [clipId]);

  const onProgress = useCallback((event: ClippingProgressDto) => {
    // Ignore events until this panel owns a job, and never accept another
    // job's events. Percent never moves backwards (monotonic UI contract).
    const expected = jobIdRef.current;
    if (!expected || event.job_id !== expected) return;
    setProgress((current) => Math.max(current, Math.max(0, Math.min(100, event.percent))));
    setStage(event.stage || event.phase);
  }, []);

  const onDone = useCallback((event: ClippingDoneDto) => {
    const expected = jobIdRef.current;
    if (!expected || event.job_id !== expected) return;
    if (!event.ok) {
      setError(event.error ?? (event.cancelled ? "Clipping cancelled" : "Clipping failed"));
      setView("error");
      return;
    }
    void clippingResults(clipId)
      .then((stored) => {
        if (!stored || stored.candidates.length === 0) {
          setError("Clipping finished but produced no clips");
          setView("error");
          return;
        }
        setResult(stored);
        setSelected(stored.candidates.map((candidate) => candidate.id));
        setView("results");
      })
      .catch((reason: unknown) => {
        setError(reason instanceof Error ? reason.message : String(reason));
        setView("error");
      });
  }, [clipId]);

  useEffect(() => {
    const offProgress = listenClippingProgress(onProgress);
    const offDone = listenClippingDone(onDone);
    return () => {
      offProgress?.();
      offDone?.();
    };
  }, [onProgress, onDone]);

  const handleStart = useCallback(async () => {
    setBusy(true);
    setError(null);
    setProgress(0);
    setStage("Starting offline analysis…");
    setView("working");
    try {
      const started = await startClipping(clipId);
      jobIdRef.current = started.job_id;
      setJobId(started.job_id);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
      setView("error");
    } finally {
      setBusy(false);
    }
  }, [clipId]);

  const handleCancel = useCallback(async () => {
    if (!jobId) return;
    try {
      await cancelClipping(jobId);
      setStage("Cancelling…");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  }, [jobId]);

  const toggle = useCallback((id: string) => {
    setSelected((current) =>
      current.includes(id) ? current.filter((value) => value !== id) : [...current, id],
    );
  }, []);

  const handleImport = useCallback(async () => {
    if (selected.length === 0) {
      setError("Select at least one clip to import");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const revision = await nativeHistoryClient.storeRevision();
      const result = await importClipping(clipId, selected, revision);
      if (!result.success) {
        setError(result.error ?? "Import failed");
        return;
      }
      onClose();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  }, [clipId, onClose, selected]);

  const handleDelete = useCallback(async () => {
    const confirmed = window.confirm(
      "Delete these generated clips and their video files? Clips already imported into the timeline must be removed first — native refuses deletion while the files are in use.",
    );
    if (!confirmed) return;
    setBusy(true);
    try {
      await deleteClipping(clipId);
      setResult(null);
      setSelected([]);
      setView("start");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  }, [clipId]);

  const orderedSelected = useMemo(() => {
    if (!set) return [];
    return set.candidates.filter((candidate) => selected.includes(candidate.id));
  }, [selected, set]);

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="flex max-h-[86vh] w-[min(1100px,94vw)] flex-col overflow-hidden">
        <DialogTitle className="flex items-center gap-2 text-lg font-semibold">
          <Scissors className="h-5 w-5" /> Clip this video
        </DialogTitle>
        <DialogDescription className="text-sm text-muted-foreground">
          {clipName} — offline analysis, no network required.
        </DialogDescription>

        {view === "checking" && <div className="py-10 text-center">Checking saved results…</div>}

        {view === "start" && (
          <div className="flex flex-col items-center gap-4 py-10">
            <Film className="h-10 w-10 text-muted-foreground" />
            <p className="max-w-lg text-center text-sm text-muted-foreground">
              Analyze this clip locally and generate up to 20 short videos. Each one keeps its
              hook / body / ending cuts and transcript lines. Results stay in the app until you
              delete them.
            </p>
            <Button onClick={() => void handleStart()} disabled={busy}>
              Analyze clip
            </Button>
          </div>
        )}

        {view === "working" && (
          <div className="flex flex-col items-center gap-4 py-10">
            <div className="text-5xl font-semibold">{Math.round(progress)}%</div>
            <div className="font-medium">{stage || "Analyzing…"}</div>
            <ProgressBar value={progress} />
            <Button variant="outline" onClick={() => void handleCancel()} disabled={!jobId}>
              Cancel
            </Button>
          </div>
        )}

        {view === "error" && (
          <div className="flex flex-col items-center gap-4 py-10">
            <div className="text-sm text-red-500">{error}</div>
            <Button variant="outline" onClick={() => void handleStart()}>Try again</Button>
          </div>
        )}

        {view === "results" && set && (
          <>
            <div className="flex items-center justify-between border-b pb-2 text-sm text-muted-foreground">
              <span>
                {set.candidates.length} clips · topic: {set.main_topic || "—"} · {orderedSelected.length} selected
              </span>
              <Button size="sm" variant="ghost" onClick={() => void handleDelete()} disabled={busy}>
                <Trash2 className="mr-1 h-4 w-4" /> Delete results
              </Button>
            </div>
            <div className="grid flex-1 grid-cols-1 gap-3 overflow-y-auto py-3 md:grid-cols-2 lg:grid-cols-3">
              {set.candidates.map((candidate) => {
                const isSelected = selected.includes(candidate.id);
                const evidence = set.ranking_evidence.find((item) => item.candidate_id === candidate.id);
                return (
                  <button
                    type="button"
                    key={candidate.id}
                    onClick={() => toggle(candidate.id)}
                    className={`flex flex-col overflow-hidden rounded-lg border text-left transition-colors ${
                      isSelected ? "border-primary bg-primary/5" : "border-border hover:border-primary/50"
                    }`}
                  >
                    <video
                      className="aspect-video w-full bg-black object-cover"
                      src={previewUrl(candidate.output_path)}
                      controls
                      preload="metadata"
                    />
                    <div className="flex flex-col gap-1 p-3">
                      <div className="flex items-center justify-between text-sm font-medium">
                        <span className="truncate">{candidate.title}</span>
                        <span className="ml-2 shrink-0 text-muted-foreground">
                          {formatSeconds(candidate.duration_ms)}
                        </span>
                      </div>
                      <div className="text-xs text-muted-foreground">
                        score {candidate.total_score.toFixed(3)}
                        {evidence
                          ? ` · final ${evidence.final_score.toFixed(3)} · rank #${evidence.rank}`
                          : ""}
                        {candidate.story_name ? ` · ${candidate.story_name}` : ""}
                      </div>
                      <p className="line-clamp-2 text-xs">{candidate.transcript_snippet}</p>
                      <ul className="mt-1 space-y-0.5 text-[11px] text-muted-foreground">
                        {candidate.lines.map((line, index) => (
                          <li key={index} className="truncate">• {line}</li>
                        ))}
                      </ul>
                    </div>
                  </button>
                );
              })}
            </div>
            <div className="flex items-center justify-between border-t pt-3">
              <Button variant="ghost" onClick={onClose}>Close</Button>
              <Button onClick={() => void handleImport()} disabled={busy || selected.length === 0}>
                Import {orderedSelected.length} to timeline
              </Button>
            </div>
          </>
        )}

        {error && view !== "error" && (
          <div className="text-sm text-red-500">{error}</div>
        )}
      </DialogContent>
    </Dialog>
  );
};

export default ClipThisVideoPanel;
