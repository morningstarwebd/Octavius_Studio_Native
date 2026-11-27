/**
 * FilmCraft clip-context-menu adoption rows.
 * Pure row factory so the menu component stays under the line limit.
 */

export interface AdoptedClipMenuItem {
  label?: string;
  icon?: any;
  onClick?: () => void;
  disabled?: boolean;
  tooltip?: string;
  checked?: boolean;
  separator?: boolean;
  submenu?: AdoptedClipMenuItem[];
}

export interface AdoptedClipActions {
  onPasteAttributes: () => void;
  onRemoveAttributes: () => void;
  onFillFrame: () => void;
  onTimeInterpolation: (value: "frameSampling" | "frameBlending" | "opticalFlow") => void;
}

/** Rows to merge into the existing clip menu, in FilmCraft group order. */
export function adoptedClipRows(a: AdoptedClipActions): AdoptedClipMenuItem[] {
  return [
    { label: "Paste Attributes...", onClick: a.onPasteAttributes },
    { label: "Remove Attributes...", onClick: a.onRemoveAttributes },
    {
      label: "Edit Original",
      disabled: true,
      tooltip: "Opening the source in an external editor is not wired in this build",
    },
    {
      label: "Join Through Edits",
      disabled: true,
      tooltip: "Joining through edits needs a range-join command; use Merge Clips for adjacent clips",
    },
    {
      label: "Reveal in Project",
      disabled: true,
      tooltip: "Revealing an asset in the project panel is not wired in this build",
    },
    {
      label: "Time Interpolation",
      submenu: [
        { label: "Frame Sampling", onClick: () => a.onTimeInterpolation("frameSampling") },
        { label: "Frame Blending", onClick: () => a.onTimeInterpolation("frameBlending") },
        { label: "Optical Flow", onClick: () => a.onTimeInterpolation("opticalFlow") },
      ],
    },
    { label: "Fill Frame", onClick: a.onFillFrame },
    {
      label: "Frame Hold Options...",
      disabled: true,
      tooltip: "Frame holds need a source-frame lock that this build does not store",
    },
    {
      label: "Nest...",
      disabled: true,
      tooltip: "Nesting requires a nested-sequence entity; this editor has one sequence",
    },
    {
      label: "Make Subsequence",
      disabled: true,
      tooltip: "Subsequences are unavailable in this single-sequence editor",
    },
  ];
}
