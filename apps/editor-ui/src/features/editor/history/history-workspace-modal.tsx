"use client";

import React, { useState, useEffect, useCallback } from "react";
import {
  GitBranch,
  GitCommit,
  GitMerge,
  History as HistoryIcon,
  Layers,
  Sparkles,
  X,
  Search,
  CheckCircle2,
  AlertCircle,
  Clock,
  ArrowRight,
  Bookmark,
  RefreshCw,
  Plus,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  nativeVcsClient,
  VcsStateReport,
  GraphView,
  CommitSummary,
  SemanticDiffReport,
} from "../bridge/native-vcs-client";
import { hydrateFromNativeProject } from "../bridge/native-authority-hydrate";
import { showEditorNotice } from "../editor-notice";
import HistoryGraphTab from "./history-graph-tab";
import HistoryVersionsTab from "./history-versions-tab";
import HistoryCompareTab from "./history-compare-tab";
import CombineDialog from "./combine-dialog";
import SaveVersionDialog from "./save-version-dialog";

interface HistoryWorkspaceModalProps {
  open: boolean;
  onClose: () => void;
  onVersionSaved?: () => void;
}

export type HistoryTab = "graph" | "versions" | "compare";

export default function HistoryWorkspaceModal({
  open,
  onClose,
  onVersionSaved,
}: HistoryWorkspaceModalProps) {
  const [activeTab, setActiveTab] = useState<HistoryTab>("graph");
  const [vcsState, setVcsState] = useState<VcsStateReport | null>(null);
  const [graphData, setGraphData] = useState<GraphView | null>(null);
  const [versionsList, setVersionsList] = useState<CommitSummary[]>([]);
  const [loading, setLoading] = useState<boolean>(false);
  const [compareTargetId, setCompareTargetId] = useState<string | null>(null);

  // Dialogs
  const [saveDialogOpen, setSaveDialogOpen] = useState<boolean>(false);
  const [combineDialogOpen, setCombineDialogOpen] = useState<boolean>(false);

  const refreshData = useCallback(async () => {
    setLoading(true);
    try {
      const [state, graph, versions] = await Promise.all([
        nativeVcsClient.getCurrentState(),
        nativeVcsClient.getGraph(),
        nativeVcsClient.listVersions(),
      ]);
      setVcsState(state);
      setGraphData(graph);
      setVersionsList(versions ?? []);
    } catch (err) {
      console.error("[History] Failed to refresh VCS data:", err);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (open) {
      void refreshData();
    }
  }, [open, refreshData]);

  // Listen for background VCS change events
  useEffect(() => {
    const handleVcsChange = () => {
      if (open) void refreshData();
    };
    window.addEventListener("octavius-vcs-changed", handleVcsChange);
    return () => window.removeEventListener("octavius-vcs-changed", handleVcsChange);
  }, [open, refreshData]);

  // Support closing modal with Escape key
  useEffect(() => {
    if (!open) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [open, onClose]);

  const handleRestore = async (commitId: string) => {
    try {
      const restored = await nativeVcsClient.restoreVersion(commitId, true);
      if (restored) {
        await hydrateFromNativeProject(restored);
        showEditorNotice("Project restored to selected version.");
        await refreshData();
        if (onVersionSaved) onVersionSaved();
      }
    } catch (err) {
      console.error("[History] Restore failed:", err);
      showEditorNotice(`Restore failed: ${err instanceof Error ? err.message : err}`);
    }
  };

  const handleSelectForCompare = (commitId: string) => {
    setCompareTargetId(commitId);
    setActiveTab("compare");
  };

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-[500] flex items-center justify-center bg-black/80 backdrop-blur-md animate-in fade-in duration-200">
      <div className="relative flex h-[92vh] w-[95vw] max-w-[1400px] flex-col rounded-xl border border-[#2A2A32] bg-[#0E0E10] text-[#E0E0E6] shadow-2xl overflow-hidden">
        {/* Header Bar */}
        <div className="flex h-16 items-center justify-between border-b border-[#2A2A32] bg-[#141418] px-6">
          <div className="flex items-center gap-4">
            <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-[#7C6AFE]/15 text-[#7C6AFE]">
              <HistoryIcon className="h-5 w-5" />
            </div>
            <div>
              <div className="flex items-center gap-2.5">
                <h2 className="text-base font-semibold tracking-tight text-white">
                  Version History & Branch Lines
                </h2>
                {vcsState && (
                  <span
                    className="flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-medium"
                    style={{
                      backgroundColor: `${vcsState.current_branch.color}20`,
                      color: vcsState.current_branch.color,
                      border: `1px solid ${vcsState.current_branch.color}40`,
                    }}
                  >
                    <GitBranch className="h-3 w-3" />
                    {vcsState.current_branch.name}
                  </span>
                )}
                {vcsState?.is_dirty && (
                  <span className="flex items-center gap-1 text-xs text-amber-400 font-medium bg-amber-400/10 px-2 py-0.5 rounded-full border border-amber-400/20">
                    <span className="h-1.5 w-1.5 rounded-full bg-amber-400 animate-pulse" />
                    Unsaved Edits
                  </span>
                )}
              </div>
              <p className="text-xs text-[#8A8A96]">
                Review timeline changes, manage version lines, create milestones, and compare edits.
              </p>
            </div>
          </div>

          {/* Action CTAs */}
          <div className="flex items-center gap-2.5">
            <Button
              variant="outline"
              size="sm"
              onClick={refreshData}
              disabled={loading}
              className="h-8 border-[#2A2A32] bg-[#1A1A22] text-xs text-[#A0A0B0] hover:bg-[#252530] hover:text-white"
            >
              <RefreshCw className={`h-3.5 w-3.5 mr-1.5 ${loading ? "animate-spin" : ""}`} />
              Refresh
            </Button>

            <Button
              variant="outline"
              size="sm"
              onClick={() => setCombineDialogOpen(true)}
              className="h-8 border-[#2A2A32] bg-[#1A1A22] text-xs text-[#A0A0B0] hover:bg-[#252530] hover:text-white"
            >
              <GitMerge className="h-3.5 w-3.5 mr-1.5 text-[#4ECDC4]" />
              Combine Lines
            </Button>

            <Button
              size="sm"
              onClick={() => setSaveDialogOpen(true)}
              className="h-8 bg-[#7C6AFE] text-xs font-medium text-white hover:bg-[#6855F4] shadow-sm shadow-[#7C6AFE]/20"
            >
              <Plus className="h-3.5 w-3.5 mr-1.5" />
              Save Version
            </Button>

            <div className="h-5 w-[1px] bg-[#2A2A32] mx-1" />

            <button
              onClick={onClose}
              className="rounded-lg p-1.5 text-[#8A8A96] hover:bg-[#252530] hover:text-white transition-colors"
            >
              <X className="h-5 w-5" />
            </button>
          </div>
        </div>

        {/* Tab Navigation */}
        <div className="flex h-11 items-center border-b border-[#2A2A32] bg-[#111115] px-6 gap-2">
          <button
            onClick={() => setActiveTab("graph")}
            className={`flex items-center gap-2 h-8 px-4 rounded-md text-xs font-medium transition-all ${
              activeTab === "graph"
                ? "bg-[#7C6AFE]/20 text-[#A89AFF] border border-[#7C6AFE]/40"
                : "text-[#8A8A96] hover:bg-white/5 hover:text-white"
            }`}
          >
            <GitBranch className="h-3.5 w-3.5" />
            Graph View
          </button>

          <button
            onClick={() => setActiveTab("versions")}
            className={`flex items-center gap-2 h-8 px-4 rounded-md text-xs font-medium transition-all ${
              activeTab === "versions"
                ? "bg-[#7C6AFE]/20 text-[#A89AFF] border border-[#7C6AFE]/40"
                : "text-[#8A8A96] hover:bg-white/5 hover:text-white"
            }`}
          >
            <GitCommit className="h-3.5 w-3.5" />
            Version List ({versionsList.length})
          </button>

          <button
            onClick={() => setActiveTab("compare")}
            className={`flex items-center gap-2 h-8 px-4 rounded-md text-xs font-medium transition-all ${
              activeTab === "compare"
                ? "bg-[#7C6AFE]/20 text-[#A89AFF] border border-[#7C6AFE]/40"
                : "text-[#8A8A96] hover:bg-white/5 hover:text-white"
            }`}
          >
            <Layers className="h-3.5 w-3.5" />
            Compare Changes
          </button>
        </div>

        {/* Tab Body */}
        <div className="flex-1 overflow-hidden bg-[#0E0E10]">
          {activeTab === "graph" && (
            <HistoryGraphTab
              graph={graphData}
              activeBranchId={vcsState?.current_branch.id}
              onRestore={handleRestore}
              onCompare={handleSelectForCompare}
              onRefresh={refreshData}
            />
          )}

          {activeTab === "versions" && (
            <HistoryVersionsTab
              versions={versionsList}
              currentCommitId={vcsState?.head_commit?.commit_id}
              onRestore={handleRestore}
              onCompare={handleSelectForCompare}
              onRefresh={refreshData}
            />
          )}

          {activeTab === "compare" && (
            <HistoryCompareTab
              versions={versionsList}
              defaultTargetId={compareTargetId}
              onRestore={handleRestore}
            />
          )}
        </div>
      </div>

      {/* Save Version Dialog */}
      <SaveVersionDialog
        open={saveDialogOpen}
        onClose={() => setSaveDialogOpen(false)}
        onSaved={async () => {
          setSaveDialogOpen(false);
          await refreshData();
          if (onVersionSaved) onVersionSaved();
        }}
      />

      {/* Combine Lines Dialog */}
      <CombineDialog
        open={combineDialogOpen}
        currentBranch={vcsState?.current_branch}
        onClose={() => setCombineDialogOpen(false)}
        onCombined={async () => {
          setCombineDialogOpen(false);
          await refreshData();
          if (onVersionSaved) onVersionSaved();
        }}
      />
    </div>
  );
}
