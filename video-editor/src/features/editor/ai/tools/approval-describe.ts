/**
 * Builds a human-readable description of a pending approval so the
 * ToolApprovalCard can say WHAT WILL HAPPEN (e.g. "Delete 'Interview' from the
 * timeline?") instead of just the tool name. This is the shared description
 * source for BOTH LLM-driven approvals and slash-command approvals.
 *
 * All resolvers here are synchronous and read the live engine state; no command
 * is dispatched.
 */
import { resolveClipStrict, resolveUploadStrict, resolveFolderStrict } from "./resolve";
import { resolveClipSet, resolveUploadSet } from "./semantic-resolve";

function clipLabel(ref?: string): string | null {
  if (!ref) return null;
  const r = resolveClipStrict(ref);
  return r.match ? `"${r.match.name}"` : null;
}

function uploadLabel(ref?: string): string | null {
  if (!ref) return null;
  const r = resolveUploadStrict(ref);
  return r.match ? `"${r.match.fileName}"` : null;
}

function folderLabel(ref?: string): string | null {
  if (!ref) return null;
  const r = resolveFolderStrict(ref);
  return r.match ? `"${r.match.name}"` : null;
}

/** Returns a sentence describing the pending action, or null to fall back to the humanized tool name. */
export function describePendingAction(toolName: string, args: unknown): string | null {
  const a = (args ?? {}) as Record<string, unknown>;
  switch (toolName) {
    case "delete_clip": {
      const ref = typeof a.clipId === "string" ? a.clipId : "";
      const setRes = resolveClipSet(ref);
      if (setRes.status === "set" && setRes.clips.length > 0) {
        return `Delete ${setRes.clips.length} clips (${setRes.label}) from the timeline?`;
      }
      const label = clipLabel(ref);
      return label ? `Delete ${label} from the timeline?` : null;
    }
    case "remove_media": {
      const label = uploadLabel(typeof a.fileId === "string" ? a.fileId : (a.fileName as string));
      return label ? `Remove ${label} from media?` : null;
    }
    case "remove_effect": {
      const label = clipLabel(typeof a.clipId === "string" ? a.clipId : undefined);
      const kind = typeof a.kind === "string" ? a.kind : "effect";
      return label ? `Remove ${kind} from ${label}?` : null;
    }
    case "remove_silence": {
      const label = clipLabel(typeof a.clipId === "string" ? a.clipId : undefined);
      return label ? `Remove silence from ${label}?` : null;
    }
    case "remove_transition":
      return "Remove the transition?";
    case "transcribe_media": {
      const label = uploadLabel(typeof a.fileId === "string" ? a.fileId : (a.fileName as string));
      return label ? `Transcribe ${label}?` : null;
    }
    case "import_media": {
      const sources = Array.isArray(a.sources) ? a.sources.length : 0;
      return `Import ${sources} media source(s)?`;
    }
    case "move_media_to_folder": {
      const setRes = resolveUploadSet(typeof a.ref === "string" ? a.ref : "");
      const folder = folderLabel(typeof a.folderId === "string" ? a.folderId : (a.folderName as string));
      if (setRes.status === "set" && setRes.uploads.length > 0) {
        return `Move ${setRes.uploads.length} files${folder ? ` into ${folder}` : ""}?`;
      }
      const ids = Array.isArray(a.fileIds) ? a.fileIds.length : 0;
      return `Move ${ids} file(s)${folder ? ` into ${folder}` : ""}?`;
    }
    case "apply_effect": {
      const label = clipLabel(typeof a.clipId === "string" ? a.clipId : undefined);
      const kind = typeof a.kind === "string" ? a.kind : "effect";
      return label ? `Apply ${kind} to ${label}?` : null;
    }
    case "apply_transition": {
      const a1 = clipLabel(typeof a.clipId === "string" ? a.clipId : undefined);
      const a2 = clipLabel(typeof a.clipId2 === "string" ? a.clipId2 : undefined);
      if (a1 && a2) return `Apply transition between ${a1} and ${a2}?`;
      if (a1) return `Apply transition to ${a1}?`;
      return "Apply transition?";
    }
    case "trim_clip": {
      const label = clipLabel(typeof a.clipId === "string" ? a.clipId : undefined);
      return label ? `Trim ${label}?` : null;
    }
    case "split_clip": {
      const label = clipLabel(typeof a.clipId === "string" ? a.clipId : undefined);
      return label ? `Split ${label}?` : null;
    }
    case "move_clip": {
      const label = clipLabel(typeof a.clipId === "string" ? a.clipId : undefined);
      return label ? `Move ${label} on the timeline?` : null;
    }
    case "update_clip_properties": {
      const label = clipLabel(typeof a.clipId === "string" ? a.clipId : undefined);
      return label ? `Update properties of ${label}?` : null;
    }
    case "add_to_timeline": {
      const label = uploadLabel(typeof a.fileId === "string" ? a.fileId : (a.fileName as string));
      return label ? `Add ${label} to the timeline?` : null;
    }
    case "add_marker": {
      const time = typeof a.timeMs === "number" ? a.timeMs : null;
      return `Add a marker${time != null ? ` at ${time}ms` : ""}?`;
    }
    case "add_text": {
      const text = typeof a.text === "string" ? a.text : "";
      return `Add text${text ? ` "${text.slice(0, 32)}"` : ""} to the timeline?`;
    }
    case "update_text": {
      const label = clipLabel(typeof a.clipId === "string" ? a.clipId : undefined);
      return label ? `Edit text ${label}?` : null;
    }
    case "update_track": {
      const label = folderLabel(typeof a.trackId === "string" ? a.trackId : (a.name as string));
      return label ? `Update track ${label}?` : null;
    }
    case "link_clips":
      return `Link ${Array.isArray(a.clipIds) ? a.clipIds.length : 2} clips together?`;
    case "unlink_clips":
      return `Unlink ${Array.isArray(a.clipIds) ? a.clipIds.length : 2} clips?`;
    case "clear_markers":
      return "Clear all timeline markers?";
    case "select_clip": {
      const label = clipLabel(typeof a.clipId === "string" ? a.clipId : undefined);
      return label ? `Select ${label}?` : "Clear the selection?";
    }
    case "set_playhead": {
      const time = typeof a.timeMs === "number" ? a.timeMs : null;
      return `Move the playhead${time != null ? ` to ${time}ms` : ""}?`;
    }
    case "undo":
      return "Undo the last action?";
    case "redo":
      return "Redo the last action?";
    case "remove_mask":
      return `Remove a mask${typeof a.maskId === "string" ? ` (${a.maskId})` : ""}?`;
    case "remove_audio_effect":
      return `Remove the audio effect${typeof a.kind === "string" ? ` "${a.kind}"` : ""}?`;
    case "reset_color_grading_module":
      return `Reset the ${typeof a.module === "string" ? a.module : "selected"} grading module?`;
    case "set_global_grading":
      return a.enabled === false ? "Disable the global grading layer?" : "Apply a project-wide global grade?";
    case "reset_audio_ducking":
      return "Remove the volume keyframes (ducking) from the music track?";
    case "undo_agent_task":
      return "Undo the agent's last completed task (revert everything it changed)?";
    case "redo_agent_task":
      return "Re-apply the last un-done agent task?";
    case "create_skill":
      return `Save the skill "${typeof a.name === "string" ? a.name : ""}" for future edits?`;
    case "inspect_frame":
      return "Capture and visually inspect the current preview frame?";
    default:
      return null;
  }
}
