"use client";

/** Dialog host for the menu-adoption batch (kept out of the hook for line limits). */

import React from "react";
import { engineStore } from "../engine/engine-core";
import { clearAll, setCanvas, setFps, setGuides } from "../engine/commands";
import { confirmEditor, showEditorNotice } from "../editor-notice";
import { getClipboard } from "../timeline/clip-clipboard";
import { isNativeShell } from "../bridge/native-event-bridge";
import { setPreviewQuality } from "../player/preview-quality";
import { perfModeEnabled, setPerfMode } from "../utils/perf-mode";
import { attributeCommands, audioGainCommand, type AttributeFlags } from "./actions";
import type { AdoptionContext } from "./plan";
import type { NewProjectDraft } from "./dialogs";
import {
  AttributesDialog,
  AudioGainDialog,
  NewProjectDialog,
  PreferencesDialog,
  ProjectSettingsDialog,
  SimpleInfoDialog,
  TransitionPickerDialog,
} from "./dialogs";
import { nanoid } from "nanoid";
import { transitionCommand } from "./actions";

export type DialogState =
  | null
  | { kind: "new"; variant: "project" | "sequence" }
  | { kind: "settings" }
  | { kind: "preferences" }
  | { kind: "attributes"; title: "Paste Attributes" | "Remove Attributes"; remove: boolean }
  | { kind: "transition" }
  | { kind: "gain"; clipId: string; initial: number }
  | { kind: "info"; title: string; variant: "about" | "requirements" | "guide" };

export function AdoptionDialogs({ dialog, setDialog, ctx, dispatch, projectName, onProjectNameChange }: {
  dialog: DialogState;
  setDialog: (d: DialogState) => void;
  ctx: AdoptionContext;
  dispatch: (cmd: any) => void;
  projectName?: string;
  onProjectNameChange?: (name: string) => void;
}) {
  const close = () => setDialog(null);
  return (
    <>
      {dialog?.kind === "new" && (
        <NewProjectDialog
          kind={dialog.variant}
          onClose={close}
          onConfirm={async (draft: NewProjectDraft) => {
            const ok = await confirmEditor("Clear the current timeline and create a new one?");
            close();
            if (!ok) return;
            dispatch(clearAll());
            dispatch(setCanvas(draft.width, draft.height));
            dispatch(setFps(draft.fps));
            onProjectNameChange?.(draft.name);
            showEditorNotice(`${dialog.variant === "project" ? "Project" : "Sequence"} created: ${draft.name}`);
          }}
        />
      )}
      {dialog?.kind === "settings" && (
        <ProjectSettingsDialog
          name={projectName ?? ""}
          fps={ctx.fps}
          canvas={ctx.canvas}
          onClose={close}
          onConfirm={(draft) => {
            dispatch(setCanvas(draft.width, draft.height));
            dispatch(setFps(draft.fps));
            if (draft.name.trim()) onProjectNameChange?.(draft.name.trim());
            close();
            showEditorNotice("Project settings updated.");
          }}
        />
      )}
      {dialog?.kind === "preferences" && (
        <PreferencesDialog
          onClose={close}
          onProjectSettings={() => setDialog({ kind: "settings" })}
          onToggleGuides={() => {
            const guides = (engineStore.getState() as any).ui?.guides?.visible ?? false;
            dispatch(setGuides({ visible: !guides }));
            showEditorNotice(guides ? "Guides hidden." : "Guides shown.");
          }}
          onPreviewQuality={(mode) => { setPreviewQuality(mode); showEditorNotice(`Playback resolution: ${mode}`); }}
          autoKeyframe={typeof localStorage === "undefined" || localStorage.getItem("octavius.autoKeyframe") !== "0"}
          perfMode={perfModeEnabled()}
          onAutoKeyframe={(v) => {
            try { localStorage.setItem("octavius.autoKeyframe", v ? "1" : "0"); } catch { /* storage unavailable */ }
            showEditorNotice(v ? "Auto keyframe on." : "Auto keyframe off.");
          }}
          onPerfMode={(v) => {
            try { localStorage.setItem("octavius:perf-mode", v ? "1" : "0"); } catch { /* storage unavailable */ }
            setPerfMode(v);
            showEditorNotice(v ? "Quiet perf mode enabled for next load." : "Quiet perf mode disabled.");
          }}
        />
      )}
      {dialog?.kind === "attributes" && (
        <AttributesDialog
          title={dialog.title}
          onClose={close}
          onConfirm={(flags: AttributeFlags) => {
            const source = getClipboard()?.[0] ?? {};
            const cmds = attributeCommands(ctx, source as any, flags, dialog.remove);
            cmds.forEach((cmd) => dispatch(cmd));
            close();
            showEditorNotice(cmds.length ? `${cmds.length} attribute edit${cmds.length === 1 ? "" : "s"} applied.` : "No matching attributes to apply.");
          }}
        />
      )}
      {dialog?.kind === "transition" && (
        <TransitionPickerDialog
          onClose={close}
          onSelect={(hostKind, name) => {
            const cmd = transitionCommand(ctx, hostKind, nanoid());
            close();
            if (cmd) {
              dispatch(cmd);
              showEditorNotice(`Applied ${name}.`);
            } else showEditorNotice("Select a video or image clip with a valid edit point first.");
          }}
        />
      )}
      {dialog?.kind === "gain" && (
        <AudioGainDialog
          initial={dialog.initial}
          onClose={close}
          onConfirm={(percent) => {
            const audioClip = ctx.clips[dialog.clipId];
            if (audioClip) dispatch(audioGainCommand(audioClip, percent));
            close();
          }}
        />
      )}
      {dialog?.kind === "info" && (
        <SimpleInfoDialog title={dialog.title} kind={dialog.variant} native={isNativeShell()} onClose={close} />
      )}
    </>
  );
}
