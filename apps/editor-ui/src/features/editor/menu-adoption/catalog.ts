/**
 * FilmCraft adoption catalogue - exact labels, order, gates and tooltips.
 * Data only; React-free and contract-testable.
 */

import type { AdoptionContext, AdoptionSection, AdoptedMenuItem, ClipRef } from "./plan";

const NA = (reason: string) => reason;

function activeClip(ctx: AdoptionContext): ClipRef | null {
  const id = ctx.selectedIds[0];
  return id ? ctx.clips[id] ?? null : null;
}

function hasRange(ctx: AdoptionContext): boolean {
  return ctx.markIn != null && ctx.markOut != null && ctx.markOut > ctx.markIn;
}

function gapCount(ctx: AdoptionContext): number {
  const byTrack = new Map<string, ClipRef[]>();
  for (const clip of Object.values(ctx.clips)) {
    if (clip.type === "transition") continue;
    const list = byTrack.get(clip.trackId) ?? [];
    list.push(clip);
    byTrack.set(clip.trackId, list);
  }
  let count = 0;
  for (const list of byTrack.values()) {
    list.sort((a, b) => a.from - b.from);
    for (let i = 1; i < list.length; i += 1) {
      if (list[i].from > list[i - 1].to + 1) count += 1;
    }
  }
  return count;
}

/** Build the adopted rows. Order inside each section is the FilmCraft order. */
export function buildAdoptionSections(ctx: AdoptionContext): AdoptionSection[] {
  const clip = activeClip(ctx);
  const clipMissing = NA("Select a clip in the timeline first");
  const noRange = NA("Set Mark In and Mark Out first");
  const noSelection = NA("Select at least one clip first");
  const noClipboard = NA("Copy or cut a clip first");
  const gaps = gapCount(ctx);

  return [
    {
      menu: "File",
      after: "New",
      replace: true,
      items: [
        {
          id: "file.new",
          label: "New",
          submenu: [
            { id: "file.newProject", label: "Project…", shortcut: "Ctrl+Alt+N" },
            { id: "file.newSequence", label: "Sequence…", shortcut: "Ctrl+N" },
            { id: "file.newSeparator", label: "", separator: true },
            { id: "file.newTrack", label: "Add Track…" },
          ],
        },
      ],
    },
    {
      menu: "File",
      after: "Save As…",
      items: [
        { id: "file.saveCopy", label: "Save a Copy…", shortcut: "Ctrl+Alt+S" },
        { id: "file.saveAll", label: "Save All" },
      ],
    },
    {
      menu: "File",
      after: "Export",
      items: [
        {
          id: "export.interchange",
          label: "Export Interchange",
          submenu: [
            { id: "export.edl", label: "EDL…" },
            { id: "export.fcpxml", label: "Final Cut Pro XML…" },
          ],
        },
      ],
    },
    {
      menu: "File",
      after: "Get Media File Properties",
      replace: true,
      items: [
        {
          id: "file.properties",
          label: "Get Media File Properties for Selection…",
          shortcut: "Ctrl+Shift+H",
          disabled: !clip,
          tooltip: clip ? undefined : noSelection,
        },
        { id: "file.projectSettings", label: "Project Settings" },
      ],
    },
    {
      menu: "Edit",
      after: "Paste",
      items: [
        { id: "edit.pasteInsert", label: "Paste Insert", shortcut: "Ctrl+Shift+V", disabled: !ctx.hasClipboard, tooltip: ctx.hasClipboard ? undefined : "Copy or cut a clip first" },
        { id: "edit.pasteAttributes", label: "Paste Attributes…", shortcut: "Ctrl+Alt+V", disabled: !ctx.hasClipboard || !clip, tooltip: !clip ? noSelection : (!ctx.hasClipboard ? noClipboard : undefined) },
        { id: "edit.removeAttributes", label: "Remove Attributes…", disabled: !clip, tooltip: clip ? undefined : noSelection },
      ],
    },
    {
      menu: "Edit",
      after: "Clear",
      items: [
        { id: "edit.rippleDelete", label: "Ripple Delete", shortcut: "Shift+Delete", disabled: ctx.selectedIds.length === 0, tooltip: ctx.selectedIds.length ? undefined : noSelection },
        { id: "edit.selectAllMatching", label: "Select All Matching", disabled: !clip, tooltip: clip ? undefined : noSelection },
        { id: "edit.findNext", label: "Find Next" },
      ],
    },
    {
      menu: "Edit",
      after: "Preferences",
      replace: true,
      items: [
        { id: "edit.preferences", label: "Preferences…", shortcut: "Ctrl+," },
      ],
    },
    {
      menu: "Clip",
      after: "Unlink",
      items: [
        { id: "clip.rename", label: "Rename…", disabled: !clip, tooltip: clip ? undefined : clipMissing },
        { id: "clip.makeSubclip", label: "Make Subclip…", shortcut: "Ctrl+U", disabled: !clip || !hasRange(ctx), tooltip: clip && hasRange(ctx) ? undefined : noRange },
      ],
    },
    {
      menu: "Clip",
      after: "Speed/Duration…",
      replace: true,
      items: [
        { id: "clip.speedDuration", label: "Speed/Duration…", shortcut: "Ctrl+R", disabled: !clip, tooltip: clip ? undefined : clipMissing },
        {
          id: "clip.timeInterpolation",
          label: "Time Interpolation",
          disabled: !clip,
          tooltip: clip ? undefined : clipMissing,
          submenu: [
            { id: "clip.interp.frameSampling", label: "Frame Sampling" },
            { id: "clip.interp.frameBlending", label: "Frame Blending" },
            { id: "clip.interp.opticalFlow", label: "Optical Flow" },
          ],
        },
      ],
    },
    {
      menu: "Clip",
      after: "Enable",
      items: [
        { id: "clip.audioGain", label: "Audio Gain…", shortcut: "G", disabled: !clip || clip.type !== "audio", tooltip: clip?.type === "audio" ? undefined : "Select an audio clip first" },
        { id: "clip.extractAudio", label: "Extract Audio", disabled: !clip || clip.type !== "video", tooltip: clip?.type === "video" ? undefined : "Select a video clip first" },
      ],
    },
    {
      menu: "Clip",
      after: "Add Track…",
      items: [
        { id: "clip.scaleToFrame", label: "Scale to Frame Size", disabled: !clip, tooltip: clip ? undefined : clipMissing },
        { id: "clip.fitToFrame", label: "Fit to Frame", disabled: !clip, tooltip: clip ? undefined : clipMissing },
        { id: "clip.fillFrame", label: "Fill Frame", disabled: !clip, tooltip: clip ? undefined : clipMissing },
      ],
    },
    {
      menu: "Sequence",
      after: "Sequence Settings…",
      replace: true,
      items: [
        { id: "sequence.settings", label: "Sequence Settings…" },
        { id: "sequence.addEdit", label: "Add Edit", shortcut: "Ctrl+K", disabled: !clip, tooltip: clip ? undefined : clipMissing },
        {
          id: "sequence.addEditAll",
          label: "Add Edit to All Tracks",
          shortcut: "Ctrl+Shift+K",
          disabled: !Object.values(ctx.clips).some((c) => c.from < ctx.playheadMs && c.to > ctx.playheadMs),
          tooltip: "Position the playhead inside a clip first",
        },
        { id: "sequence.lift", label: "Lift", shortcut: ";", disabled: true, tooltip: "Lift (delete without ripple) needs a range-edit command with keyframe partitioning; use Ripple Delete or Extract" },
        { id: "sequence.extract", label: "Extract", shortcut: "'", disabled: !hasRange(ctx) && ctx.selectedIds.length === 0, tooltip: hasRange(ctx) || ctx.selectedIds.length ? undefined : noRange },
        { id: "sequence.closeGap", label: "Close Gap", disabled: gaps === 0, tooltip: gaps ? undefined : "There are no gaps on the timeline" },
        {
          id: "sequence.gotoGap",
          label: "Go to Gap",
          submenu: [
            { id: "sequence.nextGap", label: "Next in Sequence", shortcut: "Shift+;" },
            { id: "sequence.prevGap", label: "Previous in Sequence", shortcut: "Ctrl+Shift+;" },
          ],
        },
      ],
    },
    {
      menu: "Sequence",
      after: "Cancel Preview Render",
      items: [
        { id: "sequence.snap", label: "Snap in Timeline", shortcut: "S", checked: ctx.snapEnabled },
        { id: "sequence.applyVideoTransition", label: "Apply Video Transition…", shortcut: "Ctrl+D", disabled: !clip, tooltip: clip ? undefined : "Select a video or image clip first" },
      ],
    },
    {
      menu: "Markers",
      after: "Add Marker",
      items: [
        { id: "markers.markClip", label: "Mark Clip", shortcut: "X", disabled: !clip, tooltip: clip ? undefined : clipMissing },
        { id: "markers.markSelection", label: "Mark Selection", shortcut: "/", disabled: ctx.selectedIds.length === 0, tooltip: ctx.selectedIds.length ? undefined : noSelection },
        { id: "markers.clearIn", label: "Clear In", disabled: ctx.markIn == null, tooltip: ctx.markIn != null ? undefined : "No Mark In set" },
        { id: "markers.clearOut", label: "Clear Out", disabled: ctx.markOut == null, tooltip: ctx.markOut != null ? undefined : "No Mark Out set" },
        { id: "markers.gotoIn", label: "Go to In", disabled: ctx.markIn == null, tooltip: ctx.markIn != null ? undefined : "No Mark In set" },
        { id: "markers.gotoOut", label: "Go to Out", disabled: ctx.markOut == null, tooltip: ctx.markOut != null ? undefined : "No Mark Out set" },
      ],
    },
    {
      menu: "Markers",
      after: "Clear All Markers",
      items: [
        { id: "markers.addRange", label: "Add Range Marker", shortcut: "Ctrl+Shift+M", disabled: !hasRange(ctx), tooltip: hasRange(ctx) ? undefined : noRange },
        { id: "markers.addChapter", label: "Add Chapter Marker…", disabled: !ctx.hasMarkers && ctx.markIn == null, tooltip: "Set a mark or add a marker first" },
      ],
    },
    {
      menu: "Window",
      after: "Reset to Saved Layout",
      replace: true,
      items: [
        { id: "workspace.save", label: "Save Workspace…" },
        { id: "workspace.reset", label: "Reset to Saved Layout" },
        {
          id: "workspace.load",
          label: "Load Workspace",
          disabled: ctx.savedWorkspaces.length === 0,
          tooltip: ctx.savedWorkspaces.length ? undefined : "No saved workspaces yet",
          submenu: ctx.savedWorkspaces.map((name) => ({ id: `workspace.load:${name}`, label: name })),
        },
        {
          id: "workspace.delete",
          label: "Delete Workspace",
          disabled: ctx.savedWorkspaces.length === 0,
          tooltip: ctx.savedWorkspaces.length ? undefined : "No saved workspaces yet",
          submenu: ctx.savedWorkspaces.map((name) => ({ id: `workspace.delete:${name}`, label: name })),
        },
      ],
    },
    {
      menu: "Graphics & Titles",
      after: "New Layer",
      replace: true,
      items: [
        {
          id: "gfx.newLayer",
          label: "New Layer",
          submenu: [
            { id: "gfx.text", label: "Text", shortcut: "Ctrl+T" },
            {
              id: "gfx.rectangle",
              label: "Rectangle",
              disabled: true,
              tooltip: "Shape layers need a vector render layer; this build renders text, video and colour mattes only",
            },
            {
              id: "gfx.ellipse",
              label: "Ellipse",
              disabled: true,
              tooltip: "Shape layers need a vector render layer; this build renders text, video and colour mattes only",
            },
            {
              id: "gfx.legacyTitler",
              label: "Legacy Titler",
              disabled: true,
              tooltip: "Legacy Titler is a FilmCraft-era title tool; this editor uses the Text panel",
            },
          ],
        },
      ],
    },
    {
      menu: "Graphics & Titles",
      after: "Captions",
      replace: true,
      items: [
        { id: "gfx.captions", label: "Add Caption at Playhead", shortcut: "Ctrl+Alt+C" },
      ],
    },
    {
      menu: "View",
      after: "Show/Hide Rulers",
      items: [
        { id: "view.guides", label: "Show/Hide Guides" },
        { id: "view.snapGuides", label: "Snap to Clip Edges", checked: ctx.guidesSnap, tooltip: "Magnetic snapping while holding Shift or while this toggle is on; composition guides are overlays only" },
        {
          id: "view.playbackResolution",
          label: "Playback Resolution",
          submenu: [
            { id: "view.res.full", label: "Full" },
            { id: "view.res.half", label: "1/2" },
            { id: "view.res.quarter", label: "1/4" },
          ],
        },
      ],
    },
    {
      menu: "Help",
      after: "Keyboard Shortcuts",
      items: [
        { id: "help.guide", label: "User Guide" },
        { id: "help.requirements", label: "System Requirements" },
        { id: "help.about", label: "About" },
      ],
    },
  ];
}

/**
 * Insert adopted rows into the existing menu tree. Rows are inserted after the
 * named anchor so the resulting order is deterministic and testable.
 */
