/**
 * combine-resolution.ts
 *
 * Pure helper for the EO16 / KI-19 stale-head and explicit-resolution guard.
 *
 * The combine dialog must never invent a conflict resolution. A missing choice
 * is not "keep mine" — it is an unanswered question, and submitting it would
 * silently discard the incoming version line's edit. Keeping this rule out of
 * the React component makes it directly unit-testable.
 */
import type { MergeConflict } from "../bridge/native-vcs-client";

export type ConflictChoice = "ours" | "theirs";

export interface CombineResolutionPlan {
  /** Every conflict has an explicit choice; combine may be submitted. */
  complete: boolean;
  /** Conflict ids still awaiting an explicit choice (submission must block). */
  unresolved: string[];
  /** Only explicitly chosen values; never a manufactured default. */
  choices: Record<string, ConflictChoice>;
}

/**
 * Plans the resolution payload for a conflict set. A conflict with no explicit
 * `"ours"` / `"theirs"` selection stays unresolved — there is deliberately no
 * default, so `complete` is false and the caller must block submission.
 * Choices for ids that are not in the conflict set are ignored.
 */
export function planCombineResolutions(
  conflicts: readonly MergeConflict[],
  selected: Readonly<Record<string, ConflictChoice | undefined>>,
): CombineResolutionPlan {
  const choices: Record<string, ConflictChoice> = {};
  const unresolved: string[] = [];
  for (const conflict of conflicts) {
    const choice = selected[conflict.conflict_id];
    if (choice === "ours" || choice === "theirs") {
      choices[conflict.conflict_id] = choice;
    } else {
      unresolved.push(conflict.conflict_id);
    }
  }
  return { complete: unresolved.length === 0, unresolved, choices };
}

export interface CombineFailure {
  /** Stable native category (`stale_head`, `conflict_rejected`, …) or null. */
  category: string | null;
  /** Human-readable message safe to show in a notice. */
  message: string;
}

/**
 * Normalizes a rejected native invoke into `{ category, message }`. The shell
 * returns `VcsCommandError { category, message }`, but an invoke timeout or a
 * plain `Error` can also arrive, so this accepts every shape without throwing.
 */
export function describeCombineFailure(error: unknown): CombineFailure {
  if (typeof error === "string") {
    return { category: null, message: error };
  }
  if (error instanceof Error) {
    return { category: null, message: error.message };
  }
  if (error && typeof error === "object") {
    const record = error as { category?: unknown; message?: unknown };
    const category = typeof record.category === "string" ? record.category : null;
    const message =
      typeof record.message === "string" ? record.message : JSON.stringify(error);
    return { category, message };
  }
  return { category: null, message: String(error) };
}