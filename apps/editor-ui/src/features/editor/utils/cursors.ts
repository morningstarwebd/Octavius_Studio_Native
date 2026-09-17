// Cursor icons mirroring the Lucide icons used in the editor toolbar so the
// on-canvas cursor matches the selected tool button.
//
// Each SVG mirrors the 24x24 Lucide outline (stroke only, no fill) and is
// converted to a data URL we can pass to the CSS `cursor: url(...)` property.
// A 24x24 image is used; the cursor hotspot targets the visual centre of the
// icon (12, 12) so it lines up with the pointer for the most natural feel.

const svg = (paths: string): string =>
  `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' width='24' height='24' fill='none' stroke='white' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' style='filter:drop-shadow(0 0 1px rgba(0,0,0,0.85));'>${paths}</svg>`;

const enc = (raw: string): string =>
  `url("data:image/svg+xml;utf8,${encodeURIComponent(raw)}") 12 12, crosshair`;

export const SCISSORS_CURSOR = enc(
  // Lucide <Scissors />
  svg(
    `<circle cx='6' cy='6' r='3'/><path d='M8.12 8.12 12 12'/><path d='M20 4 8.12 15.88'/><circle cx='6' cy='18' r='3'/><path d='M14.8 14.8 20 20'/>`
  )
);

export const PEN_CURSOR = enc(
  // Lucide <Pen />
  svg(
    `<path d='M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z'/>`
  )
);

export const SQUARE_CURSOR = enc(
  // Lucide <Square />
  svg(`<rect x='3' y='3' width='18' height='18' rx='2' ry='2'/>`)
);

export const TOOL_CURSORS = {
  select: "default",
  trackSelect: "cell",
  rippleEdit: "ew-resize",
  razor: SCISSORS_CURSOR,
  pen: PEN_CURSOR,
  rectangle: SQUARE_CURSOR,
  hand: "grab",
  text: "text",
} as const;

export type ToolCursorKey = keyof typeof TOOL_CURSORS;

export function getToolCursor(tool: string): string {
  if (tool in TOOL_CURSORS) {
    return (TOOL_CURSORS as Record<string, string>)[tool] ?? "default";
  }
  return "default";
}