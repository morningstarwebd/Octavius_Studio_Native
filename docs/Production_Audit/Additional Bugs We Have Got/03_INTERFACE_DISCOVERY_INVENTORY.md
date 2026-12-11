# Interface Discovery Inventory — Summary

Full atomic inventory: `..\Evidence\03_INTERFACE_INVENTORY.csv` (496 records: 362 unique actionable controls from baseline/workspace/dialog UIA dumps + 134 menu items from menu-open dumps).

## Discovered structure (independent pass, Phase A)
- **Menubar**: File, Edit, Clip, Sequence, Markers, Graphics & Titles, View, Window, Help (+ Edit/Agenting/Color/Audio workspace tabs, Agent X, Export).
- **File menu**: New▸, Open Project…, Open Production… (disabled), Open Team Project… (disabled), Open Recent▸, Close/Close Project/Close All (disabled), Save (Ctrl+S), Save As…, Save a Copy…, Save All, Save as Template… (disabled), Revert (disabled), Link Media/Make Offline (disabled), Import… (Ctrl+I), Import Recent File (disabled), Export▸, Export Interchange▸, Get Media File Properties…, Project Settings, Sequence Settings….
- **Edit**: Undo/Redo, Cut/Copy/Paste/Paste Attributes…/Remove Attributes…, Select All/Deselect/Select All Matching, Clear/Clear In and Out, Ripple Delete, Duplicate, Find/Find Next, Mark In/Out, Preferences….
- **Clip**: Enable, Link/Unlink, Group/Ungroup, Label▸, Speed/Duration…, Time Interpolation, Scale to Frame Size, Fill/Fit to Frame, Maximize, Audio Gain…, Extract Audio, Nest…, Make Subclip…, Rename…, Rotoscope Subject….
- **Sequence**: Sequence Settings…, Add Edit (Ctrl+K), Add Edit to All Tracks, Lift (;), Extract ('), Close Gap, Go to Gap, Add/Delete Tracks…, Render Previews In-to-Out (Enter), Cancel Preview Render, Remove Edit(s), Snap in Timeline, Apply Video Transition….
- **Markers**: Mark Clip/Selection, Go to In/Out/Next/Previous, Add Chapter/Range Marker, Edit/Delete/Clear markers, Clear In/Out.
- **Graphics & Titles**: Add Caption at Playhead (Ctrl+Alt+C), New Layer, Essential Graphics, Track Matte Key.
- **View**: Full Screen, Fit in View, Playback Resolution▸, Show/Hide Rulers/Guides, Snap to Clip Edges, zoom %.
- **Window**: workspace load/save/delete/reset, panel toggles (Timeline, Project Panel, Source Monitor, Preview, Video Scopes, Keyframe Panel, Rotoscope Panel, Browser).
- **Help**: Keyboard Shortcuts (dialog verified), User Guide, System Requirements, About (About/Contributors/Models tabs).
- **Panels**: Source Monitor (transport, In/Out, Insert/Overwrite, extract icons, Fit/1/2, wrench), Program Monitor (transport, View menu, safe margins, volume), Media (Search, Import, Record, sort menu, list/grid toggles, Create New: Folder/Adjustment Layer/Color Matte), Effects browser (122 effects, 32 audio, 112 transitions), Transitions/Keyframes/Curve tabs, Effect Controls (Motion/Opacity/Mask/Blend/Time Remapping/Adjustments/Audio/Crop/Applied Effects), Text/Subtitle (Edit/Animations/Presets)/Recording tabs, Timeline (track headers S1/V1…/A1…, tools, zoom slider+Fit, markers, in/out).
- **Workspaces**: Color (Gallery/LUTs/Looks/Presets/Stills, Viewer, Scopes, Effects Stack, wheels/curves/qualifier/mask/tracker/lens, keyframes), Audio (Library, Channel Console w/ Parametric EQ/Compressor/Limiter/Stereo, Master, Analysis), Agenting (chat-style panel).
- **Dialogs**: New Project (name/preset/width/height/FPS), Project Settings (General/Scratch Disks/Ingest Settings; name/width/height/FPS spinners), Preferences (guides toggle, auto-keyframe, quiet perf mode, playback resolution segmented), Keyboard Shortcuts (search, Export/Import), About, Color Matte picker, Export popover (format + Export only), Confirm-clear dialog.

Evidence: A02 baseline dump (556 UIA elements), Amenu-*.csv/png (8 menus), A04/A05/A07 workspace dumps, A09/A10 context menus, A11–A18 dialogs.
