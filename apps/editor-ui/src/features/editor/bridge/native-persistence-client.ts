/**
 * bridge/native-persistence-client.ts
 *
 * Native persistence surface (plan V2 Phase 8: File Save/Save As/Open on the
 * native project store).
 *
 * WHAT THIS IS
 * ------------
 * Injectable client over the EXISTING project endpoints
 * (`octavius_project_save/load`, `octavius_new_project`, `octavius_get_project`)
 * plus the dialog capability (`octavius_project_io_begin`, kind "save"|"open")
 * and the boot hydrate (`octavius_project_hydrate`).
 *
 * P0-7: the renderer never supplies a filesystem path. Rust opens the native
 * dialog and returns an opaque, single-use token; save/load present that token.
 *
 * AUTHORITY RULE (read before wiring callers):
 * - Save persists the NATIVE store — the migration authority. TS-only edits
 *   not yet mirrored are tracked migration debt (memory log), never silently
 *   merged; the save path must not pretend otherwise.
 * - Open hydrates the TS store LOCALLY via LOAD_PROJECT: the Rust reducer
 *   rejects LoadProject by design (full replace handled by the loader), so a
 *   facade round-trip would be a pointless IPC returning false.
 * - Boot hydrates the NATIVE store from the TS project
 *   (`octavius_project_hydrate`): the editor restores localStorage locally,
 *   and without this push the shell keeps an empty project after every
 *   reload while the UI shows clips — the native preview then renders black
 *   with zero skips (nothing to skip). Rejections propagate loudly (Lock 7).
 * - Autosave stays localStorage (recorded decision) until native
 *   autosave-to-file is explicitly enabled.
 *
 * CONVENTIONS: gate-visible literals, off-shell nulls, rejections propagate.
 */

import { invokeNative } from "./native-event-bridge";
import { nativeContentRouter } from "./native-content-driver";
import { defaultAudioParamSync } from "./audio-param-sync";

/** The injectable IPC entry point, so the client is testable without Tauri. */
export type NativeInvoke = <T>(
	command: string,
	args?: Record<string, unknown>,
) => Promise<T> | null;

/** `ProjectIo` wire shape. */
export interface NativeProjectIo {
	path: string;
	bytes: number;
}

/**
 * Opaque project JSON. Named (not inline `Record<string, unknown>`) so the
 * bridge-wiring gate's `invoke<T>(...)` regex — which cannot span nested
 * angle brackets — keeps seeing every command literal in this file.
 */
export type NativeProjectJson = Record<string, unknown>;

/** Picker dialog kind. */
export type ProjectPickerKind = "save" | "open";

/** Opaque dialog capability. `display` is a UI label, never a path. */
export interface ProjectIoBegin {
	token: string;
	display: string;
}

/**
 * Routes persistence intents to the native engine.
 *
 * Pure with respect to app state — hydration and UI feedback are the
 * caller's job.
 */
export interface NativePersistenceClient {
	/** Native save/open dialog; null when cancelled or off-shell. Rust keeps
	 * the selected path and returns only a single-use token. */
	beginProjectIo(kind: ProjectPickerKind): Promise<ProjectIoBegin | null>;
	/** Persist the NATIVE store using a dialog-issued capability token. */
	saveProject(token: string): Promise<NativeProjectIo | null>;
	/** Repeat-save to the path Rust retained; null when no file is open. */
	saveCurrentProject(): Promise<NativeProjectIo | null>;
	/** Load a dialog-selected file via its capability token. */
	loadProject(token: string): Promise<Record<string, unknown> | null>;
	/** Reset to a fresh project in the native store; returns it for hydration. */
	newProject(name?: string): Promise<Record<string, unknown> | null>;
	/** Read the native project (verification / hydration source). */
	getProject(): Promise<Record<string, unknown> | null>;
	/**
	 * Push a TS-shaped project object into the native store (boot hydrate).
	 * Returns the project Rust actually stored, for confirmation. Rejects
	 * loudly on shape mismatch — silently keeping the old store while the UI
	 * shows another project is the defect this exists to remove.
	 */
	hydrateProject(project: NativeProjectJson): Promise<Record<string, unknown> | null>;
}

/**
 * Build the client over an injectable `invoke`.
 *
 * Literals stay directly inside the invoke calls: the bridge-wiring gate
 * scans source text for `invoke("<command>")`.
 */
/**
 * Centralized project-switch / hydration fence: advances the native command
 * mailbox context epoch and resets audio parameter sync so stale queued
 * updates from a previous project or pre-undo/load state are cancelled.
 * `upload-store` and `agent-tasks` route through `nativeContentRouter` and
 * inherit this fence automatically.
 */
export function fenceProjectSwitch(): void {
	nativeContentRouter.resetForProjectSwitch?.();
	defaultAudioParamSync.reset();
}

export function createNativePersistenceClient(invoke: NativeInvoke): NativePersistenceClient {
	const settle = <T>(pending: Promise<T> | null): Promise<T | null> =>
		pending ?? Promise.resolve(null);

	return {
		beginProjectIo: (kind: ProjectPickerKind) =>
			settle(invoke<ProjectIoBegin | null>("octavius_project_io_begin", { operation: kind })),

		saveProject: (token: string) =>
			settle(invoke<NativeProjectIo>("octavius_project_save", { token })),

		saveCurrentProject: () =>
			settle(invoke<NativeProjectIo | null>("octavius_project_save_current")),

		loadProject: (token: string) => {
			fenceProjectSwitch();
			return settle(invoke<NativeProjectJson>("octavius_project_load", { token }));
		},

		newProject: (name?: string) => {
			fenceProjectSwitch();
			return settle(
				invoke<NativeProjectJson>("octavius_new_project", { name: name ?? null }),
			);
		},

		getProject: () => settle(invoke<NativeProjectJson>("octavius_get_project")),

		hydrateProject: (project: NativeProjectJson) => {
			fenceProjectSwitch();
			return settle(invoke<NativeProjectJson>("octavius_project_hydrate", { project }));
		},
	};
}

/** The client bound to the real IPC entry point. */
export const nativePersistenceClient: NativePersistenceClient =
	createNativePersistenceClient(invokeNative);
