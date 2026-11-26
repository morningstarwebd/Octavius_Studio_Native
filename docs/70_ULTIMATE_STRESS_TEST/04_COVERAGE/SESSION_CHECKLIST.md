# Session checklist — one line per planned step

Mark `[x]` only when the step record and its evidence exist. `[!]` = failed/blocked with
a findings entry. `[ ]` = not run.

## P0 — Baseline
- [x] git HEAD / status / branch recorded
- [x] environment table filled (`01_PLAN/ENVIRONMENT.md`)
- [x] pre_test localStorage snapshot + hash
- [x] on-disk project files listed + hashed
- [x] Defender state, free disk, tool versions recorded

## P1 — Launch
- [x] shell build log (exit code, duration)
- [x] runtime 9876 log + hello result
- [x] Tauri launch log
- [x] CDP target list captured
- [x] `isNativeShell()` gate result recorded
- [x] tracing started + observers installed + perf probe armed

## P2 — Media
- [x] M01–M48 generated with exit codes
- [x] every file ffprobe-verified
- [x] `INVENTORY.md` complete with hashes
- [x] total bytes under cap
- [x] negative truncated copy created only after main inventory

## P3 — Import
- [x] P3-A single file
- [x] P3-B 48-file batch
- [x] P3-C 10 repeated drops
- [x] P3-D search/list/grid
- [x] time-to-ready, heap, DOM, errors captured per sub-run

## P4 — Timeline
- [x] base fixture injected + payload hash (CK1)
- [x] 56 tracks added via modal
- [x] ≥1,000 clips placed (injected vs UI labelled)
- [x] 36 markers with labels/notes/colours
- [x] 9 tools exercised
- [x] split/cut/ripple/duplicate/group/merge/nest/labels/speed/scale
- [x] in/out set and cleared
- [x] snap on/off; zoom 0.01/100/Fit
- [x] full-timeline beyond-viewport screenshot (CK2)

## P5 — Editing features
- [x] every video effect applied
- [x] every audio effect applied
- [x] 100+ effect instances peak
- [x] bypass/enable/remove all + per-row menu
- [x] param drags on all custom panels
- [x] every available transition applied; pending-kernel rejections recorded
- [x] all transition detail controls
- [x] ≥400 keyframes
- [x] ≥20 curves with handles; 4 modes; bezier copy/paste
- [x] 12 masks; auto mask frame/all; native vs fallback recorded (CK3)
- [x] 40 text layers + all animation families
- [x] 600 captions at 1 s + 300 at 100 ms
- [x] 12 subtitle animations + 24+ templates + per-word edits

## P6 — Transport & panels
- [x] 60 s play/pause cycles
- [x] 100 frame steps
- [x] 40 ruler scrubs, snap on/off
- [x] rate changes
- [x] preview quality 4 caps
- [x] expand/collapse 5 panels ×3
- [x] 100/390/410 ms grace-boundary repeats
- [x] Escape close + scrim/blur/reveal timing
- [x] 4 workspace switches

## P7 — Source / render
- [x] source drop, in/out, 20 frame steps, 10 play cycles
- [x] extract audio only / video only
- [x] render in/out at worst-case work area
- [x] cache states 25/50/75/100%
- [x] cancel + clear + tier/capacity
- [x] auto cut silence both settings

## P8 — VCS / crash
- [x] VCS kill-switch evidence recorded
- [x] candidate clone → mutate → validate → publish/reject
- [x] reachable VCS UI exercised or blocked with reason
- [x] renderer kill + fresh reopen (CK4/CK5/CK6)
- [x] runtime kill mid-save
- [x] Tauri shell kill
- [x] N1–N7 negative tests

## P9 — Export
- [x] bounded native export + ffprobe + hash (CK7)
- [x] control export from simple region
- [x] WS hello + package/bake frames
- [x] Premiere connector ZIP
- [x] DaVinci connector ZIP
- [x] cancel mid-export + restart

## P10 — Report
- [x] teardown + transcript stop
- [x] pre-test state restored and hash == CK0
- [x] evidence manifest with zero missing
- [x] benchmark results labelled
- [x] findings register
- [x] silent-data-loss audit
- [x] prioritised backlog
- [x] final report with eight states and explicit limits
