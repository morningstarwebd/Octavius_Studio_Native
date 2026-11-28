"use client";

import { useEffect, useMemo, useState } from "react";
import { Search, Loader2, Check, AlertTriangle, Image as ImageIcon, ExternalLink } from "@/components/shared/premium-lucide";
import { useMediaSearchStore } from "../state/media-search-store";
import { MediaResultCard } from "./MediaResultCard";

function TypedQuery({ text, active }: { text: string; active: boolean }) {
  const [shown, setShown] = useState("");
  useEffect(() => {
    if (!active) {
      setShown(text);
      return;
    }
    setShown("");
    let i = 0;
    const id = setInterval(() => {
      i += 1;
      setShown(text.slice(0, i));
      if (i >= text.length) clearInterval(id);
    }, 22);
    return () => clearInterval(id);
  }, [text, active]);
  return (
    <span className="font-mono text-[12px] text-white">
      {shown}
      {active && shown.length < text.length ? <span className="ml-0.5 animate-pulse text-[#B9A3FF]">▌</span> : null}
    </span>
  );
}

function SkeletonCard() {
  return (
    <div className="animate-pulse rounded-xl border border-white/10 bg-[#18181B] p-3">
      <div className="flex gap-3">
        <div className="h-7 w-7 rounded-md bg-white/10" />
        <div className="flex-1 space-y-2">
          <div className="flex gap-2">
            <div className="h-12 w-20 rounded-md bg-white/10" />
            <div className="flex-1 space-y-1.5">
              <div className="h-3 w-3/4 rounded bg-white/10" />
              <div className="h-2 w-1/2 rounded bg-white/10" />
            </div>
          </div>
          <div className="h-2 w-full rounded bg-white/5" />
        </div>
      </div>
      <div className="mt-3 grid grid-cols-3 gap-1.5">
        <div className="h-7 rounded-md bg-white/5" />
        <div className="h-7 rounded-md bg-white/5" />
        <div className="h-7 rounded-md bg-white/10" />
      </div>
    </div>
  );
}

export function MediaSearchPanel({ runId }: { runId: string }) {
  const run = useMediaSearchStore((s) => s.runs[runId]);

  if (!run) {
    return <div className="rounded-lg border border-white/10 bg-[#18181B] p-3 text-[12px] text-white/40">No media search run found.</div>;
  }

  const isSearching = run.state === "SEARCHING" || run.state === "RECEIVING" || run.state === "ANALYZING";
  const isReady = run.state === "READY" || run.state === "COMPLETED";
  const isFailed = run.state === "FAILED";
  const showSkeletons = isSearching && run.results.length === 0 && run.skeletonCount > 0;
  const skeletonCount = Math.min(run.skeletonCount || 6, 6);
  const query = run.normalizedQuery ?? run.query;

  return (
    <div className="flex w-full flex-col gap-3 rounded-xl border border-white/10 bg-[#18181B] p-3">
      {/* Search workspace header — browser-like */}
      <div className="flex items-center gap-2">
        {isSearching ? <Loader2 className="h-4 w-4 animate-spin text-white/50" /> : isReady ? <Check className="h-3.5 w-3.5 text-emerald-400" /> : isFailed ? <AlertTriangle className="h-4 w-4 text-amber-400" /> : <Search className="h-4 w-4 text-white/50" />}
        <span className="text-[12px] font-medium text-white">
          {isSearching ? "Searching Pexels" : isReady ? `Found ${run.totalResults ?? run.results.length} videos` : isFailed ? "Search failed" : "Media search"}
        </span>
        {!isFailed ? <span className="ml-auto text-[11px] text-white/35">{run.results.length} results</span> : null}
      </div>

      {/* Search box — animated real query */}
      <div className="flex items-center gap-2 rounded-lg border border-white/[0.08] bg-white/[0.03] px-3 py-2">
        <Search className="h-3.5 w-3.5 shrink-0 text-white/30" />
        <div className="min-w-0 flex-1 truncate">
          <TypedQuery text={query} active={isSearching} />
        </div>
        <span className="shrink-0 rounded bg-white/[0.06] px-1.5 py-0.5 text-[10px] text-white/40">Pexels</span>
      </div>

      {/* Activity */}
      {isSearching ? (
        <div className="rounded-lg border border-white/[0.06] bg-white/[0.02] px-3 py-2 text-[11px] leading-snug text-white/45">
          {run.state === "SEARCHING" ? "Preparing search…" : run.state === "ANALYZING" ? "Reviewing results…" : "Fetching results…"}
          {run.providerOrder.length ? ` · ${run.providerOrder.join(", ")}` : ""}
        </div>
      ) : null}

      {/* Error */}
      {isFailed ? (
        <div className="rounded-md bg-amber-500/10 px-3 py-2 text-[12px] leading-relaxed text-amber-200">
          <div className="font-medium">{run.error ?? "Search failed"}</div>
          {run.errorCode === "PROVIDER_NOT_CONFIGURED" ? (
            <div className="mt-1 text-[11px] text-amber-200/70">
              Add your Pexels API key in Media Sources — it stays in memory for this session only.
            </div>
          ) : run.errorCode === "PROVIDER_AUTH_FAILED" ? (
            <div className="mt-1 text-[11px] text-amber-200/70">Check your Pexels API key in Media Sources settings.</div>
          ) : run.errorCode === "PROVIDER_RATE_LIMITED" ? (
            <div className="mt-1 text-[11px] text-amber-200/70">Rate limited — wait a moment and retry.</div>
          ) : null}
        </div>
      ) : null}

      {/* Skeletons */}
      {showSkeletons ? (
        <div className="space-y-2">
          {Array.from({ length: skeletonCount }).map((_, i) => (
            <SkeletonCard key={i} />
          ))}
        </div>
      ) : null}

      {/* Results */}
      {run.results.length > 0 ? (
        <div className="space-y-2">
          <div className="text-[11px] font-medium text-white/50">
            {isSearching ? `Found ${run.results.length} so far — more coming…` : `${run.results.length} results — Preview, Open, or Import:`}
          </div>
          {run.results.map((r, idx) => (
            <MediaResultCard key={r.id} result={r} index={idx + 1} />
          ))}
        </div>
      ) : isReady ? (
        <div className="rounded-lg border border-dashed border-white/10 p-4 text-center">
          <ImageIcon className="mx-auto h-5 w-5 text-white/20" />
          <div className="mt-2 text-[12px] text-white/40">No matching videos were found.</div>
          <div className="mt-1 text-[11px] text-white/30">Try a broader query or check your Pexels key.</div>
        </div>
      ) : null}
    </div>
  );
}
