# Unverified and Blocked

Every item below is something this investigation could **not** establish, with the exact evidence needed to resolve it. Nothing here is a guess and nothing is marked verified.

## A. Environment-blocked

| ID | Question | Why blocked | Evidence needed to resolve |
|---|---|---|---|
| U-01 | Does the full application start, render and edit correctly in a live WebView2 window? | No GUI application launch was performed (a window would appear on the user's desktop, and this host records WebView2 cold-start unreliability, KI-02). | Launch `octavius_tauri_shell` on a qualified host with a startup log; drive the UI with a browser-level E2E harness (none exists in the repo - zero jsdom/Playwright specs). |
| U-02 | Are playback FPS, seek latency, dropped frames within budget? | Requires a running app and media; not launched here. Historical logs only. | Instrumented run on the target hardware with a fixed media fixture and checksum. |
| U-03 | Does the full `octavius-playback` suite pass? | Repo records say the full suite cannot run single-process on this 8 GB host (KI-01, allocator abort). Only the frame-cache subset was runnable. | Partitioned run with `--test-threads=1` and recorded per-partition results; ≥16 GB host for the full run. |
| U-04 | Does the Tauri shell test suite (1,386 attributes) pass? | Building the shell is blocked in this environment by `whisper-rs-sys` needing libclang, and a full shell build is very heavy on 8 GB. | Shell build with a valid `LIBCLANG_PATH`, then `cargo test -p octavius-tauri-shell`. |
| U-05 | Does the complete export workspace suite pass? | 2,199 + 176 tests; only `ner-renderer`, `ner-evaluation` and `ner-gpu` subsets were run here. | `cargo test` in `rust/export` on a qualified host, partitioned if needed. |
| U-06 | Is the windowed audio session fast enough after fixes? | The historical instrumentation (2.4–3.5 s prep, up to 34 s) is from logs, not re-measured here. | Run the session with `prep_us/assemble_us/finish_us` instrumentation on a fixed project and record the distribution. |
| U-07 | Does merged-clip GPU rendering actually produce transparent output at runtime? | Source mechanism is confirmed (D-01), but no runtime render was executed to capture the blank frame. | A GPU render of a two-child compound clip with pixel assertions; add the missing golden. |

## B. Access-blocked

| ID | Question | Why blocked | Evidence needed |
|---|---|---|---|
| U-08 | How does Octavius compare with Premiere Pro and DaVinci Resolve on identical hardware? | Neither product is installed here; Adobe's hardware-decode help page returned HTTP 403; the Resolve reference manual PDF was not parsed. | Same machine, same media checksums, same timeline settings; run both products and record numbers. Until then, only capability comparison is legitimate. |
| U-09 | Does the "offline workspace MCP" mentioned in the assignment exist? | No workspace MCP server is connected in this session; repository access was through direct file tools. | Configure the MCP server and re-run the census through it. |
| U-10 | What does the DaVinci Resolve reference manual say about the investigated subsystems? | 4,000+ page PDF, not parsed in this pass. | Bounded PDF parse of the relevant chapters, with page numbers recorded. |

## C. Evidence-gap

| ID | Question | Current state | Evidence needed |
|---|---|---|---|
| U-11 | Caption accuracy / real Whisper inference quality (D-43) | Eval is `#[ignore]`; no model or audio fixture is committed. | Commit a licence-clean audio fixture + model reference, run the ignored eval, record WER/CER. |
| U-12 | Exact composition of the observed 11 uploads vs 41 mediaAssets project | Inventory mechanisms explain how they diverge; the specific project JSON was not inspected. | The project file and its asset directory listing. |
| U-13 | Is the DNS-rebinding SSRF gap exploitable (D-39)? | Source shows only literal-IP checks; no exploit was written. | An adversarial test with a hostname resolving to loopback, run against the real command. |
| U-14 | Magnitude of the VFR decode mismatch (D-26) | `vfr` is probed but decoders use average fps; no VFR fixture was rendered. | A true VFR fixture with known frame timestamps, decoded and compared frame-by-frame. |
| U-15 | Root cause of NEW-02 (three-representation hash mismatch) | Four VCS tests fail: VCS snapshot hash != disk project hash. Candidates: decode normalization vs canonicalization, save-time synthesis, publication order. | Instrument the three hashes after each publication step; compare `canonicalize_project(decode(bytes))` with `canonicalize_project(project)`. |
| U-16 | Is the Hann² noise-reduction gain real? | Math strongly supports ≈ +3.5 dB at unity for Hann analysis + Hann synthesis at 50% overlap; no runtime measurement. | Render white noise through the noise-reduction stack at unity and measure RMS before/after. |
| U-17 | Does the software-decode latch affect measured playback here? | Marker confirmed present since 2026-12-18; no playback was run. | Playback run with and without the marker and a hardware-decode-capable pipeline. |
| U-18 | Legal sufficiency of the FFmpeg GPL distribution (D-37) | Licence text and bundling are confirmed; no corresponding-source offer was found in packaging/release docs. Legal judgement was not performed. | Licence review; ship notices + source offer (or change the FFmpeg build). |
| U-19 | Does a clean-machine install/update/uninstall work? | No installer test exists; the MSI is an untracked build artifact. | Install the MSI on a clean Windows VM, verify launch, upgrade, rollback and user-data preservation. |
| U-20 | Which of the three project representations is "wrong" in NEW-02? | Unknown. | See U-15; then decide whether the snapshot, the disk file or the test fixture is incorrect. |

## D. Deliberately not claimed

- No arbitrary percentage score of "completeness" is asserted as measurement. Where the prior audit used judgement-weighted percentages, this report states the measured facts and classifies subsystems with evidence instead.
- No benchmark number is compared across different hardware or workloads.
- A passing test suite is not treated as proof of production integration, and a registered command is not treated as a reachable feature.
