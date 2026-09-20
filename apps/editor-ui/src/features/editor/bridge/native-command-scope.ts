/**
 * bridge/native-command-scope.ts
 *
 * WHICH COMMANDS MAY CROSS INTO RUST — the one place that answers it.
 *
 * ── The bug this exists to remove ──
 *
 * The dispatch facade (Lock 1) routes an already-built `EditorCommand` to the
 * native store whenever the process runs inside the Tauri shell. That is the
 * right default: in native mode Rust owns the state, so every content command
 * belongs there.
 *
 * But the TypeScript `EditorCommand` union and the Rust `EditorCommand` enum
 * are not the same set. Two TS variants are **runtime-reference carriers**:
 *
 *     SET_PLAYER_REF        -> stores the live Remotion/player instance
 *     SET_SCENE_MOVEABLE_REF -> stores the live scene-moveable instance
 *
 * Their payload is a JavaScript object reference (`ref: unknown`) — an
 * identity that exists only inside this process. There is no meaningful Rust
 * representation of it: serializing a React instance is either impossible or a
 * meaningless number, and storing it in `Project` would corrupt the project
 * JSON contract that parity depends on. They are, by construction, UI/runtime
 * local.
 *
 * Routing them to Rust produced:
 *
 *     [dispatch-facade] native dispatch failed
 *     invalid command: unknown variant `SET_PLAYER_REF`
 *
 * The tempting "fix" — add the variant to the Rust enum — is the wrong one: it
 * would give Rust a state slot it can never read, and would hide the real
 * defect, which is that the TS side never declared its own command scope.
 *
 * ── The rule ──
 *
 * A command is **natively routable** iff Rust's `EditorCommand` can express it.
 * This module states the exception list explicitly, and
 * `tests/native-command-scope-contract.test.ts` DERIVES the same set from
 * `engine-core.ts` + `commands.rs` and fails if the two disagree — so adding a
 * new TS-only command cannot silently reintroduce the leak; the test names the
 * command that needs classifying.
 *
 * Both the facade (a documented early-out) and the content router (a structural
 * choke point that no call site can bypass) consult this module, so a new
 * caller cannot route around the rule by importing the router directly.
 */

/** One command that must never be mirrored to Rust, with the reason why. */
export interface UiOnlyCommand {
	/** The TS `EditorCommand.type` string. */
	readonly type: string;
	/** Why this command cannot exist in Rust. Kept short and specific. */
	readonly reason: string;
}

/**
 * Commands whose payload is a live JavaScript reference, so they are owned by
 * the UI/runtime and never by the native store.
 *
 * Additions here MUST be justified by the same criterion — "Rust cannot
 * represent this value" — not by convenience. A command that merely has no
 * Rust handler yet is a *native gap*, not a UI-only command, and belongs in
 * the Rust enum instead (see the plan's Phase 1 command-protocol track).
 */
export const NATIVE_UI_ONLY_COMMANDS: readonly UiOnlyCommand[] = [
	{
		type: "SET_PLAYER_REF",
		reason:
			"Payload is the live player instance (a Remotion/player ref). A JS object " +
			"identity has no Rust representation, and `Project` must stay serializable " +
			"for parity — Rust owns the playback clock and renderer instead.",
	},
	{
		type: "SET_SCENE_MOVEABLE_REF",
		reason:
			"Payload is the live scene-moveable instance (a drag/gesture controller ref). " +
			"Same as SET_PLAYER_REF: runtime identity, not project state.",
	},
] as const;

/** Fast membership set derived from {@link NATIVE_UI_ONLY_COMMANDS}. */
const UI_ONLY_TYPES: ReadonlySet<string> = new Set(
	NATIVE_UI_ONLY_COMMANDS.map((entry) => entry.type),
);

/** The minimal shape needed to classify: every command carries a `type`. */
export interface TypedCommand {
	readonly type: string;
}

/**
 * True when this command is owned by the UI/runtime and must not be sent to
 * the native store.
 *
 * Accepts any `{ type }` so it can be used on a full `EditorCommand` without
 * narrowing the caller's type.
 */
export function isNativeUiOnly(command: TypedCommand): boolean {
	return UI_ONLY_TYPES.has(command.type);
}

/**
 * True when this command may be mirrored to Rust — i.e. the native store can
 * express it. The inverse of {@link isNativeUiOnly}, named positively because
 * that is how call sites read: "should this cross the boundary?".
 */
export function isNativelyRoutable(command: TypedCommand): boolean {
	return !isNativeUiOnly(command);
}

/**
 * The declared UI-only command types, for tests and diagnostics. Read-only:
 * callers must not mutate the returned set.
 */
export function nativeUiOnlyCommandTypes(): ReadonlySet<string> {
	return UI_ONLY_TYPES;
}
