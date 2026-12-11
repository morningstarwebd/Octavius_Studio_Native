# PRG-05 Follow-up — Timeline Trim Verification

| Field | Value |
|---|---|
| Verdict | **INCONCLUSIVE** — edge-drag trim produced no visible boundary change in 3 controlled attempts; cannot distinguish unsupported-for-clip-type vs input-method limitation vs trim-handle miss |
| Date | 2026-12-11 ~22:34–23:35 IST |
| Evidence | `evidence/` in this folder (screenshots 01–71) |
| App | Installed MSI `C:\Program Files (x86)\OctaviusStudio\OctaviusStudio.exe` (PID 31960), CDP `http://tauri.localhost/` |

## Procedure performed

1. Launched installed app (no dev server). Closed leftover Export dialog (01).
2. Created fresh project via File → New → Project… → "PRG05 Trim Verification"
   (1920×1080·30 fps), Create + Confirm (02–19). Toast confirmed creation.
3. Imported test media via visible Import button → native Open dialog →
   `f12-h264-probe.mp4`; asset listed in Project Media (VIDEOS (3),
   0:01 · 1280×720 · 10 fps) (20). (Already in global library; deduped.)
4. Placed asset on timeline via double-click: two 1 s clips placed
   back-to-back (total 00:00:02:00); second deleted via select+Delete →
   single clip 0–1 s, total 00:00:01:00 (21–26). Zoom/scroll adjusted until
   clip edges distinguishable (27–38). Initial state at (38): clip on V1,
   left edge at track start, right edge at playhead 00:00:01:00.
5. **Deviation (recorded):** clicking the clip body opened a Source popover;
   closing it coincided with the app reverting the unsaved fresh project to
   previously loaded projects (seeded clip663/vd6s projects, shots 40–45).
   Save-As stabilization attempts failed on native-dialog focus (typed
   shortcuts created Text clips instead; no file written to
   `%TEMP%\opencode\prg05trim\`). Seeded disk projects were never saved over.
6. Trim attempts executed on the then-loaded project's visible Text clip
   (T1 track, five 5 s "Text" clips, total 00:00:25:00; last clip 20–25 s),
   zoomed so clip width ≈110 CSS px (04:00–30:00 ruler, shots 64–65).

## Trim attempts (exact)

| # | Edge | Zoom / clip width | Method | Result |
|---|---|---|---|---|
| 1 | Right edge of last Text clip (25 s boundary) at frac (0.663, 0.888), drag to (0.630, 0.888), 16 steps | 5 s ≈ 137 px img; clip ≈110 CSS px | CDP Input drag | Playhead sought to 00:00:22:06; boundary unchanged at 25 s; total still 00:00:25:00 (66) |
| 2 | Right edge, press at frac 0.667, drag to 0.615, 20 steps | same | CDP Input drag | Playhead sought to 00:00:20:28; boundary unchanged; total 25.00 (67) |
| 3 | Right edge at wider zoom (ruler 16:00–24:00, 2 s ≈ 125 px img), hover-approach + 1.4 s dwell on edge, press at frac 0.792, slow drag (24×110 ms) to 0.735 | clip ≈250 CSS px | CDP Input hover+drag | No observable change (70) |
| — | Clip-body click (selection precondition test) | — | CDP click at clip centre | Only sought playhead (00:00:08:05); Effect Controls stayed "No clip selected" (71) — body click does not select this clip |

Left-edge trim not attempted (procedure step 11 requires right-edge success
first). Playback-around-boundary check not applicable (no boundary moved).

## Conclusion

**INCONCLUSIVE.** Timeline trim by edge drag could not be demonstrated:
three controlled drags at two zoom levels produced zero boundary movement
(total duration pinned at 00:00:25:00). The evidence cannot distinguish
among: (a) edge trim unsupported/unresponsive for Text clips, (b) trim-handle
hit zone missed by CDP Input coordinates, (c) CDP drag not engaging the
app's trim gesture. No source changes were made; no cause is guessed.

**Effect on PRG-05 status:** Timeline remains **PARTIAL** (place/split
verified in PRG-05 re-verification; trim/move-by-mouse still undemonstrated).
Earlier fresh-project steps (create/import/place) were reproduced this
session (shots 17–21, 38) before the unsaved-project revert described above.
