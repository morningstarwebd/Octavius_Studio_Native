// Split module entry point (mechanical restructure — public API unchanged).
/**
 * Slash-command layer.
 *
 * Slash commands are DETERMINISTIC ALIASES over the existing AI tools — they do
 * NOT implement any editing logic of their own. `/delete last clip` resolves to
 * the same `delete_clip` tool with `clipId: "last clip"`, which then goes through
 * the exact same semantic resolver, the same approval policy (APPROVAL_REQUIRED_TOOLS),
 * and the same tool .execute() that a natural-language request would.
 *
 * The trailing text after the command name is passed straight through as the
 * tool's primary reference argument, so positional/semantic references
 * ("last clip", "on V1", "at 32s") work identically whether typed or spoken.
 */
/**
 * Current playhead in ms, for commands where "no time given" means "here".
 * The old parsers used a literal `0`, so a bare `/cut`, `/move`, `/marker` or
 * `/go` silently operated on time zero instead of where the user was looking —
 * a data-destroying surprise (split at 0, move the clip to 0).
 */
export {
	parseSlashCommand,
	SLASH_COMMAND_NAMES,
} from "./part_01";
export type { SlashCommand } from "./part_01";
export {
	NO_ARG_SLASH_COMMANDS,
	isNoArgSlashCommand,
	SLASH_PALETTE,
} from "./part_02";
export type { SlashPaletteEntry } from "./part_02";
