import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-slash-convergence.test.ts — locked plan 10 §Phase 19.
 *
 * Slash commands are SHORTCUTS, not a second execution architecture:
 *
 *   /silence aggressive      ≡ "Remove silence aggressively."
 *   /silence                → the same clarification question as the NL path
 *
 * Both must reach the same `execute()` with the same preconditions, the same
 * PendingTask behaviour, the same verification and the same undo envelope.
 */
import { parseSlashCommand } from "../src/features/editor/ai/slash-commands";
import {
	SILENCE_INTENSITIES,
	isSilenceIntensity,
} from "../src/features/editor/ai/tools/silence-modes";

/** Parsed slash command narrowed to the tool-invocation branch. */
function toolCall(line: string): { name: string; args: Record<string, unknown> } {
	const cmd = parseSlashCommand(line) as
		| { name: string; args?: Record<string, unknown> }
		| null;
	assert.ok(cmd, `expected a tool slash command: ${line}`);
	return { name: cmd.name, args: cmd.args ?? {} };
}

test("/silence aggressive carries the mode to the tool", () => {
	const cmd = toolCall("/silence aggressive");
	assert.equal(cmd.name, "remove_silence");
	assert.equal(cmd.args.mode, "aggressive");
});

test("/silence aggressive <clip> carries BOTH the mode and the clip", () => {
	const cmd = toolCall("/silence aggressive the second clip on V2");
	assert.equal(cmd.args.mode, "aggressive");
	assert.equal(cmd.args.clipId, "the second clip on V2");
});

test("/silence <clip> does not mistake the clip for a mode", () => {
	const cmd = toolCall("/silence the interview clip");
	assert.equal(cmd.args.mode, undefined);
	assert.equal(cmd.args.clipId, "the interview clip");
});

test("bare /silence omits mode so the tool asks (no silent balanced default)", () => {
	const cmd = toolCall("/silence");
	assert.equal(cmd.name, "remove_silence");
	assert.equal(
		cmd.args.mode,
		undefined,
		"omitting mode is what triggers the clarification question",
	);
});

test("mode matching is case-insensitive", () => {
	const cmd = toolCall("/silence AGGRESSIVE");
	assert.equal(cmd.args.mode, "aggressive");
});

test("slash and the tool schema share ONE intensity list", () => {
	// If these lists ever diverge, `/silence <mode>` silently stops working.
	assert.deepEqual([...SILENCE_INTENSITIES], [
		"conservative",
		"balanced",
		"aggressive",
	]);
	for (const mode of SILENCE_INTENSITIES) assert.ok(isSilenceIntensity(mode));
	assert.equal(isSilenceIntensity("nuclear"), false);
	assert.equal(isSilenceIntensity(undefined), false);
});

test("every legal mode is accepted by the slash parser", () => {
	for (const mode of SILENCE_INTENSITIES) {
		const cmd = toolCall(`/silence ${mode}`);
		assert.equal(cmd.args.mode, mode);
	}
});
