// Part 2 of the split module (mechanical; logic unchanged).
import { ENGINE, SETTINGS, TOOLS } from "./part_01";
import { CAPABILITIES } from "../capability-map";


/**
 * Aliases that are COMPLETE on their own — they take no arguments, so Enter
 * should run them immediately instead of only completing them to "/alias ".
 * Without this, `/import` + Enter appeared to do nothing (the first Enter
 * completed the alias, the second ran it).
 */
export const NO_ARG_SLASH_COMMANDS = new Set<string>([
	"import",
	"export",
	"play",
	"pause",
	"stop",
	"select-all",
	"usage",
	"context",
	"skill",
	"duck",
	"undo",
	"redo",
	"undo-agent",
	"redo-agent",
	"help",
	"?",
]);

/** True when `alias` is a complete command needing no further input. */
export function isNoArgSlashCommand(alias: string): boolean {
	return NO_ARG_SLASH_COMMANDS.has(alias.toLowerCase());
}

/** Command palette entries for the AI input dropdown (P5): alias → tool id + label. */
export interface SlashPaletteEntry {
	alias: string;
	toolId: string;
	description?: string;
}

export const SLASH_PALETTE: SlashPaletteEntry[] = [
	...Object.keys(TOOLS).map((alias) => {
		const { name } = TOOLS[alias]("");
		return {
			alias,
			toolId: name,
			description: CAPABILITIES.find((c) => c.id === name)?.label,
		};
	}),
	...Object.keys(ENGINE).map((alias) => ({
		alias,
		toolId: `engine:${alias}`,
		description: alias,
	})),
	...Object.keys(SETTINGS).map((alias) => ({
		alias,
		toolId: `settings:${alias}`,
		description: alias,
	})),
	{ alias: "help", toolId: "help", description: "Show available commands" },
];
