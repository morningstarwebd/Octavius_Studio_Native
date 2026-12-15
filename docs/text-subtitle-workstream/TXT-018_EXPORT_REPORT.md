# TXT-018 — Native preview & export comparison report

Evidence: Audit E (pipeline source map), campaign executions below,
independent ffprobe/frame inspection by campaign session. Native preview
presentation NOT TESTED (display-blocked, proven); export executed headless
through the canonical in-process pipeline.

## Export executions at campaign identity (all exit 0 unless noted)
| Run | Log | Result |
|---|---|---|
| ner-evaluation full | TXT-018-rust-eval.log | 381 lib + 110 binary PASS |
| Golden gate (caption_template_suite_resolves) | TXT-018-golden-gate.log | 62/62 PASS, fixtures unchanged |
| ner-runtime phase* (4) | TXT-018-export-phase.log | PASS: phase0 caption→pixels (with-caption 155652B/30f), phase0 transition, phase5 MP4+WebM config, phase6 native-h264 (104052B) |
| ner-runtime transport parity (13) | TXT-018-transport-parity.log | PASS incl parity_text_is_exact, parity_colormatte_is_exact (old WS vs new lib pixel-exact) |
| typography_e2e (L6) | TXT-018-typography-e2e.log | PASS, real MP4 written (ffmpeg present) |
| muxer export_formats (4) | TXT-018-muxer-formats.log | PASS, real playable file per format family |
| certification_export_test | TXT-018-certification.log | **FAIL** artifact hash mismatch project.snapshot.json (1e6077… actual vs 0f01c8… manifest), committed drift (N9) |
| e2e_export (8) | TXT-018-e2e-export.log | PASS incl gpu/cpu/torture/av-sync |

## Independent inspection (campaign session, not test asserts)
- `typography_e2e.mp4` (campaign-produced): ffprobe h264 640×360@30,
  0.333s, 29378B. Decoded frames: text rasterized (yellow "Hello World"
  visible, 4.3% non-black px), f5↔f8 differ 1372px (motion present).
  Frame PNGs + SHA-256 in evidence index. Note: fixture text sits clipped
  at frame top with overlapping words in this frame — fixture layout
  observation, not verdicted as exporter defect (needs fixture intent).
- Committed certification `final.mp4` (prior provenance, clean tree):
  h264 640×360 0.67s; frame content 7.1% non-bg. Inspected as artifact
  only; NOT campaign-produced evidence.
- phase0 test internally asserts decoded-pixel caption diff (>200px >24) —
  log-preserved; outputs temp-cleaned, not retained (stated honestly).

## Pipeline facts (source-proven, Audit E)
Canonical run_export_job: preflight fail-closed → preload → audio mix →
font store → backend select (CPU fallback valid; GPU-transitions hard-fail
without GPU) → per-frame evaluate (rational times, font-store measurer in
daemon path) → render (CPU render_text both backends; GPU uploads CPU
raster) → ffmpeg libx264 pipe (default) / opt-in native-h264 → ffprobe
validate → atomic promote. No one-shot CLI binary exists (daemon WS only;
bootstrap --token mismatch dead). Headless export via library/example/tests only.

## Native preview
Library path exists (render_monitor/PreviewRenderContext; font-store
measurer; 0.5× raster while playing; evaluate_scene measurer=None
heuristic — D11). Tauri presentation (WebView PNG or Win32 HWND surface)
and GPUI cannot run headless (window required; GPUI panics without
display). No octavius-app caller found for PreviewRenderContext.
**Native runtime: NOT TESTED. Preview↔export pixel parity: NOT TESTED**
(no paired captures possible without display/native session).

## Export fidelity limits (explicit)
Text/shape/effect pixel fidelity vs TS preview NOT TESTED at campaign
identity. Structural divergences proven in source (D2,D5,D6,D9,D10,D12,D15,
N5,N6) mean preview≠export in those configurations by construction.
Process exit never used as PASS here — PASS above rests on ffprobe +
decoded-pixel assertions (test-internal + campaign-independent for typo e2e).
