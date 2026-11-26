# Risk register

| ID | Risk | Likelihood | Impact | Mitigation | Status |
|---|---|---|---|---|---|
| R01 | GitHub/Windows path or long build fails before any test | Medium | High | Debug build first; log all build output; fall back to web lane with label | Open |
| R02 | WebView2 refuses `--remote-debugging-port` | Medium | High | Try env var before launch; verify `/json`; document fallback lane | Open |
| R03 | 48 generated files exceed disk (60 GB free) | Medium | High | Target 12–18 GB, cap 20 GB; delete only failed generations, record them | Open |
| R04 | Native ingest of multi-GB file is slow/blocks UI | High | Medium | That is the finding; time it, do not bypass it; keep batch and single runs separate | Open |
| R05 | Fixture injection deletes user project state | Medium | Critical | Snapshot `acs_project_v1` + files at CK0; separate fixture key; restore at teardown | Open |
| R06 | `VCS_ENABLED=false` makes VCS phase untestable | Certain | Medium | Record kill-switch evidence; remediation item; do not edit source mid-run | Open |
| R07 | Static fallback produces false "feature broken" results | High | High | Every step carries `lane`; native claims only from Tauri lane | Open |
| R08 | Long CDP round trips misread as animation slowness | High | Medium | Use `Animation.getTiming()`/`Tracing`, not wall-clock samples | Open |
| R09 | Perf mode disables instrumentation | Medium | Medium | Ban `?perf=quiet`/`?perf=1`; verify probe armed at P1 | Open |
| R10 | 100+ effect instances crash renderer | Medium | High | Save checkpoint before; crash is a P0 finding; preserve logs and screenshot | Open |
| R11 | Full 4–5 h export too slow for the session | High | Medium | Bounded 2 min real export + long-run stability; label duration honestly | Open |
| R12 | Secrets appear in captured logs/screenshots | Medium | Medium | Redact published copies only; originals stay local in `07_RAW/` | Open |
| R13 | Prior harness selector bug repeats false negative | Certain (if reused blindly) | Medium | Use corrected expansion selector; verify with a known-good expansion | Open |
| R14 | Defender skews performance numbers | High | Medium | Record Defender state; label every benchmark row; never compare to unlabelled figures | Open |
| R15 | Debug build numbers presented as production | High | High | Label debug/release on every row; do not extrapolate | Open |
| R16 | Missing artifact silently omitted from report | Medium | High | Evidence manifest hashes all `07_RAW/` files; DoD requires zero missing | Open |
| R17 | Process kill damages OS/machine rather than test project | Low | Critical | Kill only recorded PIDs of this run; candidate project only; stop condition in charter | Open |
| R18 | "Seamless like Premiere" claimed without competitor measurement | High | High | No invented competitor numbers; mark not measured unless a real baseline exists | Open |

## Known environment facts that are NOT defects (do not re-file)

From the 30-minute static-export run: no native blob ingest, no WS on 9876,
frozen timecode, no `<video>` mounted, context menu has no `role=menu`,
`data-clip-id` empty, loader drops `adjustment`/`colormatte` clips.
These are expected in that lane; if they reproduce in the Tauri lane, they become defects.
