import type { PendingCandidate, PendingKind } from "../runtime/pending-tasks";

/**
 * Tool preconditions (locked plan 05.1).
 *
 * The rule that makes Agent X trustworthy: a value the agent cannot safely
 * invent is ASKED FOR, never defaulted. `user-choice` does not mean "render a
 * control" — it means "ask the human in natural language".
 */
export type FieldClass =
	| "required"
	| "optional"
	| "auto-derivable"
	| "user-choice";

/**
 * Does this input still need an answer?
 *
 * @param value    the value the model supplied (undefined/null/"" = missing)
 * @param cls      the field's declared class
 * @param derivable true when exactly one safe derivation exists (e.g. a
 *                 single selected clip, a single compatible track)
 */
export function needsInput(
	value: unknown,
	cls: FieldClass,
	derivable: boolean,
): boolean {
	if (value !== undefined && value !== null && value !== "") return false;
	if (cls === "optional") return false;
	if (cls === "auto-derivable") return !derivable;
	// `required` and `user-choice` always ask.
	return true;
}

export interface NeedsInputArgs {
	tool: string;
	kind: PendingKind;
	resolved: Record<string, unknown>;
	missing: string[];
	question: string;
	choices?: string[];
	candidates?: PendingCandidate[];
	intent?: string;
}

/**
 * The single NEEDS_INPUT contract.
 *
 * Returning this from `execute` means: nothing was mutated, the task is still
 * open, and the agent must ask `question`. The task envelope must not open an
 * engine batch for it.
 */
export function needsInputResult(args: NeedsInputArgs) {
	return {
		ok: false as const,
		needsInput: true as const,
		tool: args.tool,
		intent: args.intent ?? args.tool,
		kind: args.kind,
		resolved: args.resolved,
		missing: args.missing,
		question: args.question,
		...(args.choices ? { choices: args.choices } : {}),
		...(args.candidates ? { candidates: args.candidates } : {}),
	};
}

/** Narrowing helper for consumers that must branch on the ask. */
export function isNeedsInput(
	value: unknown,
): value is { needsInput: true; missing: string[]; question: string } {
	return (
		typeof value === "object" &&
		value !== null &&
		(value as { needsInput?: unknown }).needsInput === true
	);
}
