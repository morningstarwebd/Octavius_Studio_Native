/**
 * bridge/native-history-actions.ts
 *
 * One undo/redo implementation shared by the navbar buttons, menu bar and
 * keyboard shortcuts. In the shell Rust owns history; off-shell the local
 * engine stacks still drive undo.
 *
 * Wire contract (matches native-history-client / native-authority-hydrate):
 *   null   → off-shell, use the local engine stack
 *   false  → native stack empty, nothing to apply
 *   true   → Rust applied it; hydrate Rust truth into the local stores
 */

import { engineStore } from "../engine/engine-core";
import { syncStoreTruthToNativeClock } from "../player/native-transport-driver";
import { showEditorNotice } from "../editor-notice";
import { nativePersistenceClient } from "./native-persistence-client";
import { nativeHistoryClient } from "./native-history-client";
import { hydrateFromNativeProject } from "./native-authority-hydrate";
import { isPreviewModeActive } from "../preview-mode";

/**
 * AX-5: resolves whether anything was actually undone/redone. Callers that
 * report an outcome to the user or the model (slash commands, AI tools)
 * must branch on this — unconditional "Undid last action." over an empty
 * stack was a fake success.
 */
async function applyNativeHistory(direction: "undo" | "redo"): Promise<boolean> {
	const label = direction === "undo" ? "Undo" : "Redo";
	if (isPreviewModeActive()) {
		showEditorNotice(`${label} is disabled during historical preview.`);
		return false;
	}
	const applied =
		direction === "undo"
			? await nativeHistoryClient.undo()
			: await nativeHistoryClient.redo();

	if (applied === null) {
		const hadLocalEntry =
			direction === "undo" ? engineStore.canUndo : engineStore.canRedo;
		if (direction === "undo") engineStore.undo();
		else engineStore.redo();
		syncStoreTruthToNativeClock();
		return hadLocalEntry;
	}
	if (!applied) return false; // empty native stack: buttons already reflect it

	const project = await nativePersistenceClient.getProject();
	if (!project) {
		showEditorNotice(`${label} applied natively but the project could not be re-read.`);
		return false;
	}
	await hydrateFromNativeProject(project);
	return true;
}

export async function performUndo(): Promise<boolean> {
	try {
		return await applyNativeHistory("undo");
	} catch (error) {
		console.error("[history] native undo failed", error);
		showEditorNotice(`Undo failed: ${error instanceof Error ? error.message : error}`);
		return false;
	}
}

export async function performRedo(): Promise<boolean> {
	try {
		return await applyNativeHistory("redo");
	} catch (error) {
		console.error("[history] native redo failed", error);
		showEditorNotice(`Redo failed: ${error instanceof Error ? error.message : error}`);
		return false;
	}
}
