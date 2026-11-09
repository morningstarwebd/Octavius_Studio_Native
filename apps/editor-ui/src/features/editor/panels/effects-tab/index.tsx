// Split module entry point (mechanical restructure — public API unchanged).
/**
 * effects-tab.tsx
 * ──────────────────────────────────────────────────────────────
 * The "Effects" tab for the Project Panel.
 * Drop this next to the existing ProjectPanel media content and
 * wrap both in a two-tab layout (Media | Effects).
 *
 * INTEGRATION:
 *  1. Import this component in project-panel.tsx
 *  2. Add a state: const [tab, setTab] = useState<"media" | "effects">("media")
 *  3. Show <TabBar> at the top of the panel
 *  4. Conditionally render <EffectsTab /> or the existing media content
 *
 * DRAG TO TIMELINE:
 *  Dragging an effect card sets drag data that the timeline's drop handler
 *  reads to apply the effect to the clip under the cursor.
 *
 * DRAGGING A TRANSITION:
 *  Dragging a transition card sets drag data with type "transition" which
 *  the timeline reads to insert a transition between two clips.
 */
export { default } from "./part_02";
