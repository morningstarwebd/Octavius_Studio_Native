import { setProjectName } from "./engine/commands";
import type { EditorCommand } from "./engine/engine-core";

/** Send one accepted name through the editor's local/native command path. */
export function acceptProjectName(
	name: string,
	dispatch: (command: EditorCommand) => void,
): boolean {
	const accepted = name.trim();
	if (!accepted) return false;
	dispatch(setProjectName(accepted));
	return true;
}
