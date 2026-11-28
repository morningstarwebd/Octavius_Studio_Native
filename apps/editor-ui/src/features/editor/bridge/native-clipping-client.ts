/**
 * bridge/native-clipping-client.ts
 *
 * Typed IPC client for the offline "Clip this video" pipeline. The webview is
 * only a view/controller: all analysis, rendering, persistence and timeline
 * mutation happen in the Rust shell. Command names stay as literals inside
 * `invokeNative` so the bridge-wiring gate can see them.
 */

import { invokeNative } from "./native-invoke";
import { listenNativeEvent } from "./native-event-bridge";

export const CLIPPING_PROGRESS_EVENT = "octavius://clipping-progress";
export const CLIPPING_DONE_EVENT = "octavius://clipping-done";

export interface ClippingProgressDto {
  job_id: string;
  phase: string;
  stage: string;
  percent: number;
  completed: number;
  total: number;
}

export interface ClippingDoneDto {
  job_id: string;
  clip_id: string;
  ok: boolean;
  cancelled: boolean;
  error: string | null;
  preview_count: number;
}

export interface ClippingStartDto {
  job_id: string;
  clip_id: string;
  status: string;
}

export interface ClippingStatusDto {
  job_id: string;
  clip_id: string;
  status: string;
  phase: string;
  stage: string;
  percent: number;
  preview_count: number;
  error: string | null;
}

export interface ClipCandidateDto {
  id: string;
  title: string;
  source_in_ms: number;
  source_out_ms: number;
  duration_ms: number;
  total_score: number;
  transcript_snippet: string;
  lines: string[];
  story_name: string | null;
  output_path: string;
}

export interface ClippingRankEvidence {
  candidate_id: string;
  rank: number;
  duration_span_s: number;
  rendered_duration_s: number;
  raw_score: number;
  hook_quality_score: number;
  hook_quality_confidence: number;
  narrative_score: number;
  narrative_confidence: number;
  context_score: number;
  context_confidence: number;
  density_score: number;
  density_confidence: number;
  retention_score: number;
  retention_confidence: number;
  novelty_score: number;
  novelty_confidence: number;
  final_score: number;
  overall_confidence: number;
}

export type ClippingEliminationStage =
  | "candidate_generation"
  | "hard_constraints"
  | "global_optimization"
  | "source_range_validation";

/** Discriminated union mirroring the Rust `EliminationReason` tagged enum. */
export type ClippingEliminationReason =
  | { reason: "non_chronological"; hook_start_s: number; body_start_s: number; ending_start_s: number }
  | { reason: "segment_overlap"; hook_end_s: number; body_start_s: number; body_end_s: number; ending_start_s: number }
  | { reason: "excessive_gap"; side: "hook_body" | "body_ending"; gap_s: number; maximum_s: number }
  | { reason: "candidate_score_too_low"; observed: number; minimum: number }
  | { reason: "duration_too_short"; observed_s: number; minimum_s: number }
  | { reason: "duration_too_long"; observed_s: number; maximum_s: number }
  | { reason: "raw_score_too_low"; observed: number; minimum: number }
  | { reason: "top_k_cap"; position: number; limit: number }
  | { reason: "source_range_not_visible"; hook_start_s: number; ending_end_s: number }
  | { reason: "render_range_invalid"; start_s: number; end_s: number }
  | { reason: "source_range_non_finite"; start_s: number; end_s: number }
  | { reason: "source_range_negative"; start_s: number; end_s: number }
  | { reason: "source_range_empty"; start_s: number; end_s: number }
  | { reason: "source_range_exceeds_media"; start_s: number; end_s: number; media_duration_s: number };

export interface ClippingEliminationEvidence {
  candidate_id: string;
  stage: ClippingEliminationStage;
  reason: ClippingEliminationReason;
}

export interface ClipSetDto {
  clip_id: string;
  asset_fingerprint: string;
  source_name: string;
  main_topic: string;
  candidates: ClipCandidateDto[];
  ranking_evidence: ClippingRankEvidence[];
  eliminations: ClippingEliminationEvidence[];
  stories: string[];
  created_at: string;
  updated_at: string;
}

export interface ClippingImportDto {
  success: boolean;
  error: string | null;
  clip_ids: string[];
  project: unknown;
  rejections: ClippingEliminationEvidence[];
}

/** Resolve `null` (no native shell) into a typed error instead of a fake success. */
function settle<T>(pending: Promise<T> | null, command: string): Promise<T> {
  if (!pending) return Promise.reject(new Error(`${command} is unavailable outside the native shell`));
  return pending;
}

export function startClipping(
  clipId: string,
  language?: string,
): Promise<ClippingStartDto> {
  return settle(
    invokeNative<ClippingStartDto>("octavius_clipping_start", {
      clipId,
      language: language ?? null,
    }),
    "octavius_clipping_start",
  );
}

export function cancelClipping(jobId: string): Promise<void> {
  return settle(invokeNative<void>("octavius_clipping_cancel", { jobId }), "octavius_clipping_cancel");
}

export function clippingStatus(jobId: string): Promise<ClippingStatusDto> {
  return settle(
    invokeNative<ClippingStatusDto>("octavius_clipping_status", { jobId }),
    "octavius_clipping_status",
  );
}

export function clippingResults(clipId: string): Promise<ClipSetDto | null> {
  return settle(
    invokeNative<ClipSetDto | null>("octavius_clipping_results", { clipId }),
    "octavius_clipping_results",
  );
}

export function deleteClipping(clipId: string): Promise<void> {
  return settle(invokeNative<void>("octavius_clipping_delete", { clipId }), "octavius_clipping_delete");
}

export function importClipping(
  clipId: string,
  candidateIds: string[],
  expectedRevision?: number | null,
): Promise<ClippingImportDto> {
  return settle(
    invokeNative<ClippingImportDto>("octavius_clipping_import", {
      clipId,
      candidateIds,
      expectedRevision: expectedRevision ?? null,
    }),
    "octavius_clipping_import",
  );
}

/** Subscribe to live progress. Returns an idempotent unsubscribe function. */
export function listenClippingProgress(
  handler: (event: ClippingProgressDto) => void,
): (() => void) | null {
  return listenNativeEvent<ClippingProgressDto>(CLIPPING_PROGRESS_EVENT, handler);
}

/** Subscribe to terminal job outcome. Returns an idempotent unsubscribe function. */
export function listenClippingDone(handler: (event: ClippingDoneDto) => void): (() => void) | null {
  return listenNativeEvent<ClippingDoneDto>(CLIPPING_DONE_EVENT, handler);
}
