"use client";

import React, { useState, useEffect } from "react";
import { AlertTriangle, Clock, RefreshCw, X, ShieldAlert } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  RecoveryCandidate,
  nativeVcsClient,
} from "../bridge/native-vcs-client";
import { hydrateFromNativeProject } from "../bridge/native-authority-hydrate";
import { showEditorNotice } from "../editor-notice";

export default function RecoveryDialog() {
  const [candidates, setCandidates] = useState<RecoveryCandidate[]>([]);
  const [open, setOpen] = useState<boolean>(false);
  const [recovering, setRecovering] = useState<boolean>(false);

  useEffect(() => {
    const scan = async () => {
      try {
        const found = await nativeVcsClient.scanRecovery();
        if (found && found.length > 0) {
          setCandidates(found);
          setOpen(true);
        }
      } catch (err) {
        // Silent failure if off-shell or non-crash startup
      }
    };

    void scan();
  }, []);

  if (!open || candidates.length === 0) return null;

  const candidate = candidates[0];

  const handleRecover = async () => {
    setRecovering(true);
    try {
      const restored = await nativeVcsClient.recoverCandidate(candidate.path);
      if (restored) {
        await hydrateFromNativeProject(restored);
        showEditorNotice("Crashed session recovered successfully.");
        setOpen(false);
      }
    } catch (err) {
      console.error("[Recovery] Failed:", err);
      showEditorNotice(`Recovery failed: ${err instanceof Error ? err.message : err}`);
    } finally {
      setRecovering(false);
    }
  };

  const handleDiscard = () => {
    setOpen(false);
  };

  return (
    <div className="fixed inset-0 z-[700] flex items-center justify-center bg-black/85 backdrop-blur-md animate-in fade-in duration-200">
      <div className="relative w-full max-w-md rounded-xl border border-amber-500/40 bg-[#141418] p-6 text-white shadow-2xl shadow-amber-500/10">
        <div className="flex items-start gap-3.5 pb-4 border-b border-[#2A2A32]">
          <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-amber-500/15 text-amber-400">
            <ShieldAlert className="h-5 w-5" />
          </div>
          <div>
            <h3 className="text-base font-semibold text-white">Unsaved Work Detected</h3>
            <p className="text-xs text-[#8A8A96] mt-0.5">
              Octavius detected a recovery snapshot from an interrupted session.
            </p>
          </div>
        </div>

        <div className="my-5 rounded-lg border border-[#25252D] bg-[#101014] p-4 text-xs space-y-2">
          <div className="flex justify-between text-[#8A8A96]">
            <span>Project Name:</span>
            <span className="font-semibold text-white">{candidate.projectName}</span>
          </div>
          <div className="flex justify-between text-[#8A8A96]">
            <span>Last Modified:</span>
            <span className="font-medium text-white">
              {new Date(candidate.updatedUnixMs).toLocaleString()}
            </span>
          </div>
          <div className="flex justify-between text-[#8A8A96]">
            <span>Unsaved Changes:</span>
            <span className="font-semibold text-amber-400">{candidate.revision} edits</span>
          </div>
        </div>

        <div className="flex items-center justify-end gap-2.5 pt-2">
          <Button
            variant="ghost"
            size="sm"
            onClick={handleDiscard}
            disabled={recovering}
            className="text-xs text-[#8A8A96] hover:text-white"
          >
            Discard
          </Button>

          <Button
            size="sm"
            onClick={handleRecover}
            disabled={recovering}
            className="h-8 bg-amber-500 hover:bg-amber-600 text-xs font-semibold text-black shadow-sm"
          >
            {recovering ? "Recovering..." : "Recover Project"}
          </Button>
        </div>
      </div>
    </div>
  );
}
