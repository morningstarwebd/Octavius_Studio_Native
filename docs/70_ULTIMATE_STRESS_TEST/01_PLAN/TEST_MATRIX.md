# Test matrix — feature × stress axis

Every cell is a planned action. Result column is filled during the run with
`Pass | Fail | Blocked | N-A` plus a step id. This is the index; the exhaustive
per-option list is `../04_COVERAGE/UI_OPTION_CENSUS.md`.

| # | Feature area | Stress axis | Action | Measure | Runbook |
|---|---|---|---|---|---|
| 1 | Media panel | Volume | 48-file batch import | time-to-ready, heap, errors | R03 |
| 2 | Media panel | Codec/res/FPS mix | verify ffprobe metadata in UI | metadata correctness | R03 |
| 3 | Media panel | Repeat | 10 drops into loaded project | DOM/heap growth | R03 |
| 4 | Media panel | Search | search + list/grid toggle | filter latency | R03 |
| 5 | Timeline | Track scale | 50–60 tracks | track count, layout time | R04 |
| 6 | Timeline | Clip scale | ~1,000 clips | node count, paint time | R04 |
| 7 | Timeline | Duration | 4–5 h sequence | ruler/canvas geometry | R04 |
| 8 | Timeline | Tools | V/C/B/A/Y/P/R/H/T | each tool outcome | R04 |
| 9 | Timeline | Edit ops | cut/split/ripple/duplicate/group/merge/nest | clip-count deltas | R04 |
| 10 | Timeline | Markers | 30+ add/edit/colour/navigate/clear | marker state | R04 |
| 11 | Timeline | Snap | on/off at min/max zoom | snap threshold behaviour | R04 |
| 12 | Timeline | Zoom | 0.01–100 + Fit | zoom math, paint | R04 |
| 13 | Timeline | In/Out | mark in/out, clear | work-area range | R04 / R09 |
| 14 | Transport | Endurance | 60 s play/pause cycles | timecode, frame drops | R05 |
| 15 | Transport | Step | 100 frame steps | ms/step | R05 |
| 16 | Transport | Scrub | ruler drag with snap on/off | latency, long tasks | R05 |
| 17 | Transport | Rate | rate changes if exposed | ack from native | R05 |
| 18 | Panels | Expansion | all floating ids, repeated | rect, timing, scrim | R05 |
| 19 | Panels | Boundary | repeat at 400 ms grace | reentrancy failures | R05 |
| 20 | Workspaces | Switch | color/audio/agenting/edit/compact | mount/unmount cost | R05 |
| 21 | Effects | Catalog | apply every video effect | applied/rejected count | R06 |
| 22 | Effects | Audio | apply every audio effect | applied/rejected count | R06 |
| 23 | Effects | Volume | 100+ instances | heap, render, param latency | R06 |
| 24 | Effects | Param | drag param, copy/paste, bypass/all | coalescing behaviour | R06 |
| 25 | Transitions | Catalog | every available transition | apply/attempt result | R06 |
| 26 | Transitions | Params | alignment/duration/easing/reverse/advanced | UI + native state | R06 |
| 27 | Keyframes | Volume | many properties × many keys | store size, render | R07 |
| 28 | Keyframes | Curves | 4 modes, bezier copy/paste | staging/batch calls | R07 |
| 29 | Masks | Rotoscope | auto mask frame/all | native vs browser path | R07 |
| 30 | Text | Layers | many text layers + all animations | DOM/heap, animation frames | R08 |
| 31 | Subtitles | Density | caption per second + per word maps | store size, render cost | R08 |
| 32 | Subtitles | Templates | 12 animations, 24+ presets | apply result | R08 |
| 33 | Source monitor | In/Out | set in/out, frame step, play/pause | loop correctness | R09 |
| 34 | Source monitor | Extract | extract audio only / video only | output artifacts | R09 |
| 35 | Preview | Render in/out | render, status, cancel, clear | cache states | R09 |
| 36 | Preview | Quality | Perf/Balanced/Quality/Full | delivered frame cap | R05 / R09 |
| 37 | Preview | Auto cut | Less/More, Keep/Remove/Transition | cut count, native leg | R09 |
| 38 | VCS | Save | save version + thumbnail | native readback | R10 |
| 39 | VCS | History | graph, branches, compare, milestones | reachable UI | R10 |
| 40 | VCS | Candidate | clone→mutate→validate→publish/reject | active project unchanged | R10 |
| 41 | Crash | Renderer | kill mid-edit, fresh reopen | hash + clip count | R12 |
| 42 | Crash | Runtime | kill mid-export | partial artifact policy | R12 |
| 43 | Negative | Invalid data | bad timebase, duplicate id, missing ref | typed errors | R12 |
| 44 | Export | Native | bounded real MP4 export | throughput, output probe | R11 |
| 45 | Export | WS 9876 | package/bake submit | handshake frames | R11 |
| 46 | Export | Connector | Premiere/DaVinci ZIP | ZIP contents | R11 |
| 47 | Export | Cancel | cancel + restart | no invalid publication | R11 |
| 48 | Observability | All | perf probe + native telemetry | metric completeness | `05_CAPTURE/` |

## Coverage rule

A row may be `N-A` only when the feature is absent from the product **and** source
absence is shown. A row may be `Blocked` only when an environment gate prevents it
**and** the gate is recorded with evidence. `Fail` always carries a findings entry.
