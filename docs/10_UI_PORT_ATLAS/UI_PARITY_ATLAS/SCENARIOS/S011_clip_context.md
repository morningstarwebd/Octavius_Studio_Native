# S011 — Clip context menu (29 rows)

**React evidence:** `../captures/react/S011_clip_context.png`
**GPUI evidence:** `../captures/gpui/G009_clip_context_1600x900.png`,
`G010_label_submenu_1600x900.png`
**Measurement:** `../measurements/S011_clip_context.json`
**Source:** `DEEP_UI_AUDIT_AND_GPUI_GAP.md §3.4`; `08_MENUS_TOOLBARS.md`; `ui/context_menus.rs`

## Observed geometry

- Clip menu: rect **(670,262,220×623.5), z=10001**. 1 px separators divide groups.
- Label submenu: rect **(893,834,140×355)**, observed z = **110** — suspect value, must be
  re-measured before encoding (registry 06 row R25).

## Exact row set observed in the fresh capture

Top to bottom, with states:

1. Cut
2. Copy
3. Paste *(disabled)*
4. Paste Attributes… *(disabled)*
5. Remove Attributes… *(disabled)*
6. Clear
7. Ripple Delete
8. Render Previews In → Out
9. Auto Cut Silence
10. Rotoscope Subject…
11. Enable *(checked — violet check)*
12. Link
13. Group
14. Ungroup
15. Select Track Clips ▸
16. Add Track…
17. Synchronize *(disabled)*
18. Merge Clips *(disabled)*
19. Unlink *(disabled)*
20. Nest…
21. Make Subsequence *(disabled)*
22. Label ▸
23. Speed/Duration…
24–29. remaining rows below the fold (see `DEEP_UI_AUDIT_AND_GPUI_GAP.md §3.4` for the full verbatim set)

The menu floats above the navbar (z 200) and below the modal layer (z 10060).

## GPUI gap

`ui/context_menus.rs` has the chrome and the verify hooks (`clip_context`, `label_submenu`,
`track_context`) but the row set, checked/disabled states and exact rects require audit against
this capture. Baseline parity for context menus was ~5–10%. Status in registry 06 rows R24–R26:
implemented · GPUI-capture, row audit pending (WP-5).
