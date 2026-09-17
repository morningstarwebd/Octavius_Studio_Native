/**
 * render/shared/evaluation-context.ts — Immutable evaluation context
 *
 * Single context object passed to all evaluation stages.
 * Immutable by convention (TypeScript readonly, no Object.freeze).
 * Contains diagnostics for tracking warnings/errors during evaluation.
 */

import type { ExportSnapshot, ExportClip, ExportTrack } from "../export/types";

// ─── Types ──────────────────────────────────────────────────────────────────

export interface EvaluationDiagnostic {
  readonly severity: "error" | "warning" | "info";
  readonly code: string;
  readonly message: string;
  readonly clipId?: string;
  readonly frame?: number;
}

export interface EvaluationContext {
  readonly snapshot: ExportSnapshot;
  readonly time: number;
  readonly clipMap: ReadonlyMap<string, ExportClip>;
  readonly trackMap: ReadonlyMap<string, ExportTrack>;
  readonly diagnostics: readonly EvaluationDiagnostic[];
}

// ─── Factory ────────────────────────────────────────────────────────────────

export function createContext(
  snapshot: ExportSnapshot,
  time: number
): EvaluationContext {
  const clipMap = new Map(snapshot.clips.map(c => [c.id, c]));
  const trackMap = new Map(snapshot.tracks.map(t => [t.id, t]));

  return {
    snapshot,
    time,
    clipMap,
    trackMap,
    diagnostics: [],
  };
}

export function addDiagnostic(
  context: EvaluationContext,
  diagnostic: EvaluationDiagnostic
): EvaluationContext {
  return {
    ...context,
    diagnostics: [...context.diagnostics, diagnostic],
  };
}

export function addError(
  context: EvaluationContext,
  code: string,
  message: string,
  clipId?: string,
  frame?: number
): EvaluationContext {
  return addDiagnostic(context, {
    severity: "error",
    code,
    message,
    clipId,
    frame,
  });
}

export function addWarning(
  context: EvaluationContext,
  code: string,
  message: string,
  clipId?: string,
  frame?: number
): EvaluationContext {
  return addDiagnostic(context, {
    severity: "warning",
    code,
    message,
    clipId,
    frame,
  });
}

export function addInfo(
  context: EvaluationContext,
  code: string,
  message: string,
  clipId?: string,
  frame?: number
): EvaluationContext {
  return addDiagnostic(context, {
    severity: "info",
    code,
    message,
    clipId,
    frame,
  });
}
