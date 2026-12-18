"use client";

import React, { useState, useEffect, useRef } from "react";
import {
  GitMerge,
  X,
  AlertTriangle,
  CheckCircle2,
  ArrowRight,
  GitBranch,
} from "@/components/shared/premium-lucide";
import { Button } from "@/components/ui/button";
import {
  BranchRef,
  MergeConflict,
  nativeVcsClient,
} from "../bridge/native-vcs-client";
import { hydrateFromNativeProject } from "../bridge/native-authority-hydrate";
import { exitHistoricalPreview, isHistoricalPreviewActive } from "./historical-preview";
import { showEditorNotice } from "../editor-notice";
import {
  planCombineResolutions,
  describeCombineFailure,
  type ConflictChoice,
} from "./combine-resolution";

interface CombineDialogProps {
  open: boolean;
  currentBranch?: BranchRef;
  onClose: () => void;
  onCombined: () => Promise<void>;
}

export default function CombineDialog({
  open,
  currentBranch,
  onClose,
  onCombined,
}: CombineDialogProps) {
  const [branches, setBranches] = useState<BranchRef[]>([]);
  const [selectedBranchId, setSelectedBranchId] = useState<string>("");
  const [loading, setLoading] = useState<boolean>(false);
  const [conflicts, setConflicts] = useState<MergeConflict[] | null>(null);
  // KI-19: no conflict is pre-answered. An absent entry means "the user has
  // not chosen yet" and blocks submission — never a silent "ours".
  const [resolutions, setResolutions] = useState<
    Partial<Record<string, ConflictChoice>>
  >({});
  const [staleNotice, setStaleNotice] = useState<string | null>(null);
  // The active-branch HEAD captured when the dialog opened. Both the conflict
  // probe and the resolution apply validate against this exact base, so a HEAD
  // move during review fails closed at the native layer instead of merging
  // against a stale base.
  const expectedHeadRef = useRef<string | null>(null);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  // Fresh start every time the dialog opens. Enforces the phase machine:
  // pick-branch -> (conflicts) -> resolving; a reopen must never resume
  // a stale conflict list or half-applied resolutions.
  useEffect(() => {
    if (!open) return;
    setBranches([]);
    setSelectedBranchId("");
    setLoading(false);
    setConflicts(null);
    setResolutions({});
    setStaleNotice(null);
    expectedHeadRef.current = null;
  }, [open]);

  useEffect(() => {
    if (!open) return;

    // Capture the review base once per open. Later refreshes must not move the
    // expected head out from under the conflict set the user is resolving.
    if (expectedHeadRef.current === null) {
      expectedHeadRef.current = currentBranch?.head_commit_id ?? null;
    }

    const loadBranches = async () => {
      try {
        const graph = await nativeVcsClient.getGraph();
        if (graph) {
          // Unique branches from nodes
          const branchMap = new Map<string, BranchRef>();
          graph.nodes.forEach((n) => {
            if (n.branch_id !== currentBranch?.id && !branchMap.has(n.branch_id)) {
              branchMap.set(n.branch_id, {
                id: n.branch_id,
                name: n.branch_name,
                color: n.branch_color,
                head_commit_id: n.commit_id,
                created_from_commit_id: null,
                created_at: n.created_at,
                updated_at: n.created_at,
                archived: false,
              });
            }
          });
          const list = Array.from(branchMap.values());
          setBranches(list);
          if (list.length > 0) {
            setSelectedBranchId(list[0].id);
          }
        }
      } catch (err) {
        console.error("[Combine] Failed to load branches:", err);
      }
    };

    void loadBranches();
  }, [open, currentBranch]);

  if (!open) return null;

  const resolutionPlan = conflicts ? planCombineResolutions(conflicts, resolutions) : null;
  const activeHeadId = expectedHeadRef.current ?? currentBranch?.head_commit_id ?? null;

  const handleExecuteCombine = async () => {
    const targetBranch = branches.find((b) => b.id === selectedBranchId);
    if (!targetBranch || !targetBranch.head_commit_id) return;

    // KI-19: when conflicts exist, every one needs an explicit choice before we
    // submit. There is no default; an unanswered conflict blocks the combine.
    const plan = conflicts ? planCombineResolutions(conflicts, resolutions) : null;
    if (plan && !plan.complete) {
      showEditorNotice(
        `Choose a resolution for ${plan.unresolved.length} remaining conflict(s) before combining.`
      );
      return;
    }

    // KI-19: the authoritative stale-head guard. Never submit without an
    // expected head; the native layer rejects a moved base and mutates nothing.
    const expectedHeadId = expectedHeadRef.current ?? currentBranch?.head_commit_id ?? null;
    if (!expectedHeadId) {
      showEditorNotice(
        "Cannot combine: save a version first so the current version line has a HEAD to validate against."
      );
      return;
    }
    expectedHeadRef.current = expectedHeadId;

    if (isHistoricalPreviewActive()) await exitHistoricalPreview();
    setLoading(true);
    setStaleNotice(null);
    try {
      const outcome = await nativeVcsClient.combineBranches(
        targetBranch.head_commit_id,
        plan ? plan.choices : undefined,
        expectedHeadId
      );

      if (outcome) {
        if (outcome.type === "Success") {
          // The merge commit is the new active HEAD; a follow-up combine in the
          // same session must validate against it, not the pre-merge base.
          expectedHeadRef.current = outcome.commit_id;
          setConflicts(null);
          setResolutions({});
          setStaleNotice(null);
          await hydrateFromNativeProject(outcome.project);
          showEditorNotice(
            `Successfully combined "${targetBranch.name}" into "${currentBranch?.name}".`
          );
          await onCombined();
        } else if (outcome.type === "Conflict") {
          setConflicts(outcome.conflicts);
          // No default resolution — the user must answer every conflict.
          setResolutions({});
        }
      }
    } catch (err) {
      const failure = describeCombineFailure(err);
      if (failure.category === "stale_head") {
        // Fail closed: the version line moved while the user was reviewing.
        // Nothing was combined and nothing was mutated; drop the stale
        // conflict state so a stale resolution can never be applied. Release
        // the captured base so a retry validates against the refreshed HEAD.
        expectedHeadRef.current = null;
        setConflicts(null);
        setResolutions({});
        setStaleNotice(
          "The active version line changed while you were reviewing (another save landed). " +
            "Nothing was combined. Reopen Combine to review the latest state."
        );
        showEditorNotice("Combine rejected: the active version line moved. Nothing changed.");
      } else {
        console.error("[Combine] Failed:", err);
        showEditorNotice(`Combine failed: ${failure.message}`);
      }
    } finally {
      setLoading(false);
    }
  };

  const setConflictChoice = (conflictId: string, choice: "ours" | "theirs") => {
    setResolutions((prev) => ({
      ...prev,
      [conflictId]: choice,
    }));
  };

  return (
    <div className="fixed inset-0 z-[600] pointer-events-auto flex items-center justify-center bg-black/75 backdrop-blur-sm animate-in fade-in duration-150">
      <div className="relative pointer-events-auto w-full max-w-lg rounded-xl border border-[#272B31] bg-[#141418] p-6 text-white shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between pb-4 border-b border-[#272B31]">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-[#4ECDC4]/20 text-[#4ECDC4]">
              <GitMerge className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-semibold text-white">Combine Version Lines</h3>
              <p className="text-xs text-[#A1A6B0]">
                Bring edits from another version line into {currentBranch?.name}
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="rounded-lg p-1 text-[#A1A6B0] hover:bg-white/5 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Body */}
        <div className="mt-4 space-y-4">
          {staleNotice && (
            <div
              role="alert"
              className="flex items-start gap-2 p-3 rounded-lg bg-red-500/10 border border-red-500/20 text-red-300 text-xs"
            >
              <AlertTriangle className="h-4 w-4 shrink-0 mt-0.5" />
              <span>{staleNotice}</span>
            </div>
          )}
          {!conflicts ? (
            <div>
              <label className="text-xs font-medium text-[#A1A6B0] block mb-1.5">
                Select Source Version Line
              </label>
              {branches.length === 0 ? (
                <p className="text-xs text-[#777E89] py-4 text-center">
                  No other version lines exist in this project yet.
                </p>
              ) : (
                <div className="space-y-2">
                  {branches.map((b) => (
                    <div
                      key={b.id}
                      onClick={() => setSelectedBranchId(b.id)}
                      className={`flex items-center justify-between p-3 rounded-lg border cursor-pointer transition-colors ${
                        selectedBranchId === b.id
                          ? "border-[#4ECDC4] bg-[#4ECDC4]/10"
                          : "border-[#25252D] bg-[#17191E] hover:border-[#353540]"
                      }`}
                    >
                      <div className="flex items-center gap-2.5">
                        <span
                          className="h-2.5 w-2.5 rounded-full"
                          style={{ backgroundColor: b.color || "#4ECDC4" }}
                        />
                        <span className="text-xs font-semibold text-white">{b.name}</span>
                      </div>
                      <span className="text-[11px] text-[#A1A6B0]">
                        HEAD: {b.head_commit_id?.slice(0, 8) || "None"}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          ) : (
            /* Conflict Resolver UI */
            <div className="space-y-3">
              <div className="flex items-center gap-2 p-3 rounded-lg bg-amber-400/10 border border-amber-400/20 text-amber-400 text-xs">
                <AlertTriangle className="h-4 w-4 shrink-0" />
                <span>
                  {conflicts.length} conflict(s) detected.{" "}
                  {resolutionPlan && resolutionPlan.unresolved.length > 0
                    ? `${resolutionPlan.unresolved.length} still need an explicit choice.`
                    : "All conflicts have a choice."}
                </span>
              </div>

              <div className="max-h-60 overflow-y-auto space-y-2.5 pr-1">
                {conflicts.map((c) => {
                  const choice = resolutions[c.conflict_id];
                  return (
                    <div
                      key={c.conflict_id}
                      className="p-3 rounded-lg border border-[#25252D] bg-[#101114] text-xs space-y-2"
                    >
                      <div className="font-semibold text-white">{c.description}</div>
                      <div className="flex items-center gap-2">
                        <button
                          onClick={() => setConflictChoice(c.conflict_id, "ours")}
                          className={`flex-1 py-1 px-2.5 rounded text-[11px] font-medium border transition-colors ${
                            choice === "ours"
                              ? "bg-[#8B78D6] text-[#171321] border-[#8B78D6]"
                              : "bg-[#17191E] text-[#A0A0B0] border-[#272B31] hover:text-white"
                          }`}
                        >
                          Keep Current Line
                        </button>
                        <button
                          onClick={() => setConflictChoice(c.conflict_id, "theirs")}
                          className={`flex-1 py-1 px-2.5 rounded text-[11px] font-medium border transition-colors ${
                            choice === "theirs"
                              ? "bg-[#4ECDC4] text-black font-semibold border-[#4ECDC4]"
                              : "bg-[#17191E] text-[#A0A0B0] border-[#272B31] hover:text-white"
                          }`}
                        >
                          Use Incoming Line
                        </button>
                      </div>
                      {choice === undefined && (
                        <div className="text-[10px] text-amber-400/80">
                          Choose one to continue — nothing is kept by default.
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="mt-6 flex items-center justify-end gap-2 pt-4 border-t border-[#272B31]">
          <Button
            variant="outline"
            size="sm"
            onClick={onClose}
            disabled={loading}
            className="h-8 border-[#272B31] bg-[#17191E] text-xs text-[#A0A0B0] hover:bg-[#252530]"
          >
            Cancel
          </Button>
          <Button
            size="sm"
            onClick={handleExecuteCombine}
            disabled={
              loading ||
              branches.length === 0 ||
              !activeHeadId ||
              (resolutionPlan !== null && !resolutionPlan.complete)
            }
            className="h-8 bg-[#4ECDC4] hover:bg-[#3dbdb4] text-xs font-semibold text-black shadow-sm"
          >
            {conflicts ? "Apply Resolutions & Combine" : "Combine Lines"}
          </Button>
        </div>
      </div>
    </div>
  );
}
