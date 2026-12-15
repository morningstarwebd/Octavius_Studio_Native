# TXT-039 — Renderer parity matrix

Same canonical clip, five surfaces. ● matches authored state ·
◐ partial/divergent · ○ absent/not tested · — surface does not exist.

| Aspect | Dock (TS) | Cards (TS) | Browser monitor | Native monitor | Export |
|---|---|---|---|---|---|
| Live edit at stationary playhead | ● (A1/A2 proven) | n/a (re-render on clip change) | — (TXT-036 gap) | ◐ D039-04 hypothesis | n/a (offline render) |
| Content exactness (`words[]` empty) | ○ first-token only (D039-02) | ◐ uses words[] paths | — | ◐ carried: renders text (TXT-035 New Text) | ○ NOT TESTED (C8) |
| Authored line breaks | ● 2 rows proven | ● same derivation | — | ● (TXT-030 timed renders) | ● TXT-031 (F1 set) |
| Unauthored wrapping | ○ wraps at panel width (D039-01) | ◐ tile width | — | ○ NOT TESTED w/ long fixture | ○ NOT TESTED w/ long fixture |
| Italic/weight/decoration | ● absent→normal/400/none; toggles live | ● inherits dock resolution | — | ● TXT-030 timed ladder incl. styles | ● TXT-031 |
| Timed word colour/animation | ○ static by design (D039-08) | ● animated (TXT-037 sampling) | — | ● streaming (TXT-035 play) | ● TXT-031 settled frames |
| Stroke layers | ● TXT-032D/034 pixels | ◐ subpixel (TXT-037) | — | ● TXT-030/032B | ● TXT-032B |
| Positioning/align | ● right-align live proven | ● same resolution | — | ◐ factory defaults (D039-05) | ◐ defaults untested for absent keys |

Reading: dock is the only surface proven live-updating end-to-end
this slice, yet it diverges on layout width and empty-words content.
Native monitor is the only surface with timed evaluation + live
frames, but its sync trigger from edits is the open D039-04 question.
Export parity for the new defect fixtures is the largest untested
cell — roadmap C8.
